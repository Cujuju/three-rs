//! DEFLATE (RFC 1951) and its gzip and zlib wrappers: the half of
//! `three.js/examples/jsm/libs/fflate.module.js` the format loaders use.
//!
//! As upstream, checksums are skipped rather than verified. Unlike upstream a
//! gzip stream whose length differs from its trailer is an error, where fflate
//! would pad or cut it to that length.

use super::{reserve_within, MAX_DECODED_BYTES};
use crate::error::Error;

const MAX_CODE_BITS: usize = 15;
/// `hMap()`'s entries: the symbol above this many bits of code length.
const LENGTH_BITS: u32 = 4;
const LENGTH_MASK: u16 = (1 << LENGTH_BITS) - 1;
const END_OF_BLOCK: usize = 256;
const GZIP_HEADER_BYTES: usize = 10;
/// The CRC-32 and the uncompressed length.
const GZIP_TRAILER_BYTES: usize = 8;
const ZLIB_HEADER_BYTES: usize = 2;
/// The Adler-32.
const ZLIB_TRAILER_BYTES: usize = 4;

/// The order the code length code's lengths are stored in.
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
/// Base match length and extra bits of symbols 257 to 285.
const LENGTHS: [(usize, u32); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
/// Base distance and extra bits of the 30 distance symbols.
const DISTANCES: [(usize, u32); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];

/// What is wrong with a stream, for the caller to attribute to its loader.
pub(super) type Reason = &'static str;
const TRUNCATED: Reason = "unexpected EOF";
const BAD_BLOCK: Reason = "invalid block type";
const BAD_CODE: Reason = "invalid length/literal";
const BAD_DISTANCE: Reason = "invalid distance";
const TOO_LONG: Reason = "the data decompresses to more than expected";

/// The compressed bytes, least significant bit first.
struct Bits<'a> {
    data: &'a [u8],
    position: usize,
}

impl Bits<'_> {
    /// The next 16 bits, zeros past the end.
    fn peek(&self) -> u32 {
        let byte = self.position / 8;
        let word = (0..3).fold(0, |word, i| {
            word | u32::from(self.data.get(byte + i).copied().unwrap_or(0)) << (8 * i)
        });
        (word >> (self.position % 8)) & 0xffff
    }

    fn skip(&mut self, count: u32) -> Result<(), Reason> {
        self.position += count as usize;
        if self.position > self.data.len() * 8 {
            return Err(TRUNCATED);
        }
        Ok(())
    }

    /// Reads `count` bits, at most 16.
    fn take(&mut self, count: u32) -> Result<usize, Reason> {
        let value = self.peek() & ((1 << count) - 1);
        self.skip(count)?;
        Ok(value as usize)
    }
}

/// A Huffman code as a table indexed by the next `bits` bits; zero is unused.
struct Code {
    table: Vec<u16>,
    bits: usize,
}

impl Code {
    /// `hMap()`: the canonical code with these code lengths.
    fn new(lengths: &[u8]) -> Result<Self, Reason> {
        let bits = lengths.iter().copied().max().unwrap_or(0) as usize;
        let mut count = [0usize; MAX_CODE_BITS + 1];
        for &length in lengths {
            count[usize::from(length)] += 1;
        }
        count[0] = 0;
        let mut next = [0usize; MAX_CODE_BITS + 1];
        for length in 1..=bits {
            next[length] = (next[length - 1] + count[length - 1]) << 1;
            if next[length] + count[length] > 1 << length {
                return Err(BAD_CODE);
            }
        }

        let mut table = vec![0; 1 << bits];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length == 0 {
                continue;
            }
            let length = usize::from(length);
            let code = next[length] as u16;
            next[length] += 1;
            // Codes are stored most significant bit first.
            let first = usize::from(code.reverse_bits() >> (16 - length));
            let entry = ((symbol as u16) << LENGTH_BITS) | length as u16;
            for slot in table[first..].iter_mut().step_by(1 << length) {
                *slot = entry;
            }
        }
        Ok(Self { table, bits })
    }

    fn read(&self, bits: &mut Bits, unused: Reason) -> Result<usize, Reason> {
        let entry = self.table[bits.peek() as usize & ((1 << self.bits) - 1)];
        if entry == 0 {
            return Err(unused);
        }
        bits.skip(u32::from(entry & LENGTH_MASK))?;
        Ok(usize::from(entry >> LENGTH_BITS))
    }
}

/// The literal/length and distance codes of a fixed Huffman block.
fn fixed_codes() -> Result<(Code, Code), Reason> {
    let mut lengths = [8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Ok((Code::new(&lengths)?, Code::new(&[5; 32])?))
}

/// The codes a dynamic Huffman block starts with.
fn dynamic_codes(bits: &mut Bits) -> Result<(Code, Code), Reason> {
    let literals = bits.take(5)? + 257;
    let distances = bits.take(5)? + 1;
    let code_lengths = bits.take(4)? + 4;
    let mut lengths = [0; CODE_LENGTH_ORDER.len()];
    for &symbol in &CODE_LENGTH_ORDER[..code_lengths] {
        lengths[symbol] = bits.take(3)? as u8;
    }
    let code = Code::new(&lengths)?;

    let total = literals + distances;
    let mut lengths: Vec<u8> = Vec::with_capacity(total);
    while lengths.len() < total {
        let (value, repeat) = match code.read(bits, BAD_CODE)? {
            16 => {
                let previous = *lengths.last().ok_or(BAD_CODE)?;
                (previous, 3 + bits.take(2)?)
            }
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        lengths.resize(lengths.len() + repeat, value);
    }
    if lengths.len() > total {
        return Err(BAD_CODE);
    }
    Ok((
        Code::new(&lengths[..literals])?,
        Code::new(&lengths[literals..])?,
    ))
}

/// `inflt()`. Output past `limit` bytes is an error, found before it is stored.
pub(super) fn inflate_raw(data: &[u8], limit: usize) -> Result<Vec<u8>, Reason> {
    let mut bits = Bits { data, position: 0 };
    let mut out = Vec::new();
    let reserve = |out: &mut Vec<u8>, count| {
        let fits = reserve_within(out, count, limit);
        fits.then_some(()).ok_or(TOO_LONG)
    };
    loop {
        let last = bits.take(1)? == 1;
        let (literals, distances) = match bits.take(2)? {
            0 => {
                let start = bits.position.div_ceil(8);
                let header = data.get(start..start + 4).ok_or(TRUNCATED)?;
                let length = usize::from(u16::from_le_bytes([header[0], header[1]]));
                let end = start + 4 + length;
                let stored = data.get(start + 4..end).ok_or(TRUNCATED)?;
                reserve(&mut out, length)?;
                out.extend_from_slice(stored);
                bits.position = end * 8;
                if last {
                    return Ok(out);
                }
                continue;
            }
            1 => fixed_codes()?,
            2 => dynamic_codes(&mut bits)?,
            _ => return Err(BAD_BLOCK),
        };

        loop {
            let symbol = literals.read(&mut bits, BAD_CODE)?;
            if symbol < END_OF_BLOCK {
                reserve(&mut out, 1)?;
                out.push(symbol as u8);
                continue;
            }
            if symbol == END_OF_BLOCK {
                break;
            }
            let &(base, extra) = LENGTHS.get(symbol - END_OF_BLOCK - 1).ok_or(BAD_CODE)?;
            let length = base + bits.take(extra)?;
            let symbol = distances.read(&mut bits, BAD_DISTANCE)?;
            let &(base, extra) = DISTANCES.get(symbol).ok_or(BAD_DISTANCE)?;
            let distance = base + bits.take(extra)?;
            let from = out.len().checked_sub(distance).ok_or(BAD_DISTANCE)?;
            reserve(&mut out, length)?;
            if distance >= length {
                out.extend_from_within(from..from + length);
            } else {
                for i in from..from + length {
                    out.push(out[i]);
                }
            }
        }
        if last {
            return Ok(out);
        }
    }
}

/// `gzs()`: where a gzip member's compressed data starts.
fn gzip_data_start(data: &[u8]) -> Option<usize> {
    const EXTRA: u8 = 1 << 2;
    const NAME: u8 = 1 << 3;
    const COMMENT: u8 = 1 << 4;
    const HEADER_CRC: u8 = 1 << 1;

    let header = data.get(..GZIP_HEADER_BYTES)?;
    if header[..3] != [31, 139, 8] {
        return None;
    }
    let flags = header[3];
    let mut start = GZIP_HEADER_BYTES;
    if flags & EXTRA != 0 {
        let length = data.get(start..start + 2)?;
        start += 2 + usize::from(u16::from_le_bytes([length[0], length[1]]));
    }
    for flag in [NAME, COMMENT] {
        if flags & flag != 0 {
            start += data.get(start..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if flags & HEADER_CRC != 0 {
        start += 2;
    }
    Some(start)
}

/// `gunzipSync( data )`. A failure is attributed to `loader`.
pub(super) fn gunzip(data: &[u8], loader: &'static str) -> Result<Vec<u8>, Error> {
    let gunzip = || {
        let start = gzip_data_start(data).ok_or("invalid gzip data")?;
        let end = data.len().saturating_sub(GZIP_TRAILER_BYTES);
        let body = data.get(start..end).ok_or("invalid gzip data")?;
        // The trailer ends with the uncompressed length.
        let stated = data.last_chunk().ok_or("invalid gzip data")?;
        let stated = u32::from_le_bytes(*stated) as usize;
        let out = inflate_raw(body, stated.min(MAX_DECODED_BYTES))?;
        if out.len() != stated {
            return Err("the gzip data does not have its stated length");
        }
        Ok(out)
    };
    gunzip().map_err(|reason: Reason| Error::model(loader, reason))
}

/// `unzlibSync( data )` to at most `limit` bytes. A failure is attributed to
/// `loader`.
pub(super) fn unzlib(data: &[u8], limit: usize, loader: &'static str) -> Result<Vec<u8>, Error> {
    const DICTIONARY: u8 = 1 << 5;
    let unzlib = || {
        let body = data
            .len()
            .checked_sub(ZLIB_TRAILER_BYTES)
            .and_then(|end| data.get(ZLIB_HEADER_BYTES..end))
            .ok_or("invalid zlib data")?;
        let (cmf, flags) = (data[0], data[1]);
        let deflate = cmf & 15 == 8 && cmf >> 4 <= 7;
        if !deflate || u16::from_be_bytes([cmf, flags]) % 31 != 0 || flags & DICTIONARY != 0 {
            return Err("invalid zlib data");
        }
        inflate_raw(body, limit)
    };
    unzlib().map_err(|reason: Reason| Error::model(loader, reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// zlib's own output for each block type.
    #[rustfmt::skip]
    const STORED: &[u8] = &[120, 1, 1, 6, 0, 249, 255, 115, 116, 111, 114, 101, 100, 9, 60, 2, 146];
    #[rustfmt::skip]
    const FIXED: &[u8] = &[120, 1, 203, 72, 205, 201, 201, 87, 200, 64, 39, 1, 104, 3, 8, 177];
    /// The squares of 0 to 59, space separated.
    #[rustfmt::skip]
    const DYNAMIC: &[u8] = &[120, 218, 21, 142, 193, 1, 192, 48, 8, 2, 87, 97, 4, 81, 107, 116, 255, 197, 10, 47, 18, 5, 188, 0, 209, 56, 112, 144, 31, 106, 208, 135, 105, 44, 193, 8, 48, 165, 221, 218, 202, 113, 178, 200, 147, 159, 116, 15, 149, 45, 191, 210, 242, 117, 75, 183, 241, 229, 225, 123, 131, 145, 111, 164, 79, 255, 167, 249, 106, 127, 242, 221, 184, 87, 65, 134, 26, 72, 85, 209, 157, 76, 149, 179, 124, 165, 125, 238, 243, 221, 49, 192, 152, 228, 137, 136, 219, 102, 16, 97, 134, 41, 104, 226, 140, 67, 86, 52, 178, 131, 34, 83, 34, 199, 175, 231, 217, 122, 123, 242, 149, 19, 165, 126, 67, 139, 188, 212, 87, 189, 252, 1, 234, 45, 46, 146];

    #[test]
    fn inflates_every_block_type() {
        let squares: Vec<String> = (0..60).map(|i| (i * i).to_string()).collect();
        let squares = squares.join(" ");
        let streams: [(&[u8], &[u8]); 3] = [
            (STORED, b"stored"),
            (FIXED, b"hello hello hello hello"),
            (DYNAMIC, squares.as_bytes()),
        ];
        for (stream, expected) in streams {
            let length = expected.len();
            assert_eq!(unzlib(stream, length, "T").unwrap(), expected);
            // Any smaller limit is refused, whichever symbol passes it.
            for limit in 0..length {
                let error = unzlib(stream, limit, "T").unwrap_err();
                assert!(error.to_string().contains(TOO_LONG), "{error}");
            }
        }
    }

    #[test]
    fn gzip_stops_at_its_stated_length() {
        let gzip = |stated: u32| {
            let body = &FIXED[ZLIB_HEADER_BYTES..FIXED.len() - ZLIB_TRAILER_BYTES];
            let header = [31, 139, 8, 0, 0, 0, 0, 0, 0, 255];
            let checksum = [0; 4];
            [&header, body, &checksum, &stated.to_le_bytes()].concat()
        };
        assert_eq!(gunzip(&gzip(23), "T").unwrap(), b"hello hello hello hello");
        let error = gunzip(&gzip(22), "T").unwrap_err();
        assert!(error.to_string().contains(TOO_LONG), "{error}");
        assert!(gunzip(&gzip(24), "T").is_err());
    }

    #[test]
    fn damaged_streams_are_errors() {
        for end in 0..DYNAMIC.len() - ZLIB_TRAILER_BYTES {
            assert!(
                unzlib(&DYNAMIC[..end], usize::MAX, "T").is_err(),
                "cut at {end}"
            );
        }
        // Whatever a flipped byte decodes to, it must not panic.
        for at in 0..DYNAMIC.len() {
            for flip in [1, 0x10, 0xff] {
                let mut data = DYNAMIC.to_vec();
                data[at] ^= flip;
                let _ = unzlib(&data, usize::MAX, "T");
            }
        }
        assert!(gunzip(b"\x1f\x8b\x08", "T").is_err());
    }
}
