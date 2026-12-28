//! UTIF's byte-oriented decompressors. Each fills as much of `out` as its
//! data covers.

/// Copies what fits.
pub(super) fn copy(source: &[u8], out: &mut [u8]) {
    let length = source.len().min(out.len());
    out[..length].copy_from_slice(&source[..length]);
}

/// `_decodeLZW()`: codes most significant bit first, widened one code early.
pub(super) fn lzw(source: &[u8], out: &mut [u8]) {
    const CLEAR: usize = 256;
    const END: usize = 257;
    const FIRST_FREE: usize = 258;
    const FIRST_WIDTH: usize = 9;
    const LAST_WIDTH: usize = 12;

    // Each string is a stretch of the output: the one before it and a byte.
    let mut strings: Vec<(usize, usize)> = Vec::new();
    let mut previous: Option<(usize, usize)> = None;
    let mut width = FIRST_WIDTH;
    let mut bit = 0;
    let mut written = 0;
    while bit < source.len() * 8 && written < out.len() {
        let window = (0..3).fold(0, |window, i| {
            window << 8 | usize::from(source.get(bit / 8 + i).copied().unwrap_or(0))
        });
        let code = window >> (24 - bit % 8 - width) & ((1 << width) - 1);
        bit += width;
        match code {
            CLEAR => {
                strings.clear();
                previous = None;
                width = FIRST_WIDTH;
                continue;
            }
            END => break,
            _ => {}
        }

        if let Some((start, length)) = previous {
            if FIRST_FREE + strings.len() < 1 << LAST_WIDTH {
                strings.push((start, length + 1));
            }
        }
        let start = written;
        if code < CLEAR {
            out[written] = code as u8;
            written += 1;
        } else {
            // A code not in the table yet is the string just added.
            let string = strings.get(code - FIRST_FREE).or(strings.last());
            let Some(&(from, length)) = string else {
                break;
            };
            for i in from..from + length {
                if written == out.len() {
                    break;
                }
                out[written] = out[i];
                written += 1;
            }
        }
        previous = Some((start, written - start));
        if FIRST_FREE + strings.len() + 1 >= 1 << width && width < LAST_WIDTH {
            width += 1;
        }
    }
}

/// `_decodePackBits()`.
pub(super) fn pack_bits(mut source: &[u8], out: &mut [u8]) {
    let mut written = 0;
    while let Some((&length, rest)) = source.split_first() {
        source = rest;
        let length = length as i8;
        if length >= 0 {
            let (literal, rest) = source.split_at(source.len().min(length as usize + 1));
            copy(literal, &mut out[written..]);
            source = rest;
        } else if length > i8::MIN {
            let Some((&value, rest)) = source.split_first() else {
                break;
            };
            let end = out
                .len()
                .min(written + usize::from(length.unsigned_abs()) + 1);
            out[written..end].fill(value);
            source = rest;
        } else {
            continue;
        }
        written = out
            .len()
            .min(written + usize::from(length.unsigned_abs()) + 1);
    }
}

/// `_decodeThunder()`: 4-bit samples as runs and differences.
pub(super) fn thunder(source: &[u8], out: &mut [u8]) {
    /// Differences in 2 and 3 bits. `None` ends a byte early.
    const SMALL: [Option<i8>; 4] = [Some(0), Some(1), None, Some(-1)];
    const LARGE: [Option<i8>; 8] = [
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        None,
        Some(-3),
        Some(-2),
        Some(-1),
    ];
    let mut value = 0u8;
    let mut written = 0;
    let mut put = |value: u8| {
        if let Some(byte) = out.get_mut(written / 2) {
            *byte |= if written % 2 == 0 { value << 4 } else { value };
        }
        written += 1;
    };
    for byte in source {
        let low = byte & 0x3f;
        let differences = match byte >> 6 {
            0 => {
                (0..low).for_each(|_| put(value));
                continue;
            }
            3 => {
                value = low & 15;
                put(value);
                continue;
            }
            1 => [4, 2, 0].map(|shift| SMALL[usize::from(low >> shift & 3)]),
            _ => [
                LARGE[usize::from(low >> 3)],
                LARGE[usize::from(low & 7)],
                None,
            ],
        };
        for difference in differences.into_iter().flatten() {
            value = value.wrapping_add_signed(difference) & 15;
            put(value);
        }
    }
}

/// `_decodeLogLuv32()`: each row is the four bytes of its texels as run length
/// coded planes. A texel becomes three 16-bit samples: the log luminance, and
/// u and v in the high bytes.
pub(super) fn log_luv(source: &[u8], out: &mut [u8], columns: usize) {
    const TEXEL_BYTES: usize = 6;
    let mut source = source.iter().copied();
    let mut planes = vec![0; columns * 4];
    for row in out.chunks_exact_mut(columns * TEXEL_BYTES) {
        let mut at = 0;
        while at < planes.len() {
            let Some(length) = source.next() else {
                return;
            };
            let (count, run) = match length.checked_sub(126) {
                Some(count) if length >= 128 => (count, source.next()),
                _ => (length, None),
            };
            for _ in 0..count {
                let value = if run.is_some() { run } else { source.next() };
                if let Some(plane) = planes.get_mut(at) {
                    *plane = value.unwrap_or(0);
                }
                at += 1;
            }
        }
        let texels = row.as_chunks_mut::<TEXEL_BYTES>().0;
        for (x, texel) in texels.iter_mut().enumerate() {
            let [high, low, u, v] = [0, 1, 2, 3].map(|plane| planes[plane * columns + x]);
            *texel = [low, high, 0, u, 0, v];
        }
    }
}
