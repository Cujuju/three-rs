//! `uncompressPIZ()` of `EXRLoader.js`: a wavelet transform, Huffman coded.

use super::reader::Reader;
use super::{error, huffman, ExrChannel};
use crate::error::Error;

/// A bit for each 16-bit value.
const BITMAP_BYTES: usize = 1 << 13;
/// Blocks whose values fit this many bits use the signed transform.
const SMALL_VALUE_BITS: u32 = 14;

/// `reverseLutFromBitmap()`: the values in use, ascending. Zero always is.
fn values_in_use(bitmap: &[u8]) -> Vec<u16> {
    (0..=u16::MAX)
        .filter(|&value| {
            let byte = bitmap[usize::from(value >> 3)];
            value == 0 || byte & (1 << (value & 7)) != 0
        })
        .collect()
}

/// `wdec14()`: the pair a sum and a difference stand for.
fn decode_small(low: u16, high: u16) -> (u16, u16) {
    let (low, high) = (i32::from(low as i16), i32::from(high as i16));
    let a = low + (high & 1) + (high >> 1);
    (a as u16, (a - high) as u16)
}

/// `wdec16()`: the same, modulo 2^16.
fn decode_large(low: u16, high: u16) -> (u16, u16) {
    const OFFSET: u16 = 1 << 15;
    let b = low.wrapping_sub(high >> 1);
    (high.wrapping_add(b).wrapping_sub(OFFSET), b)
}

/// `wav2Decode()` of the `columns` by `lines` values that start at `start` and
/// are `step` apart, `row` between lines.
fn unwavelet(
    values: &mut [u16],
    start: usize,
    (columns, step): (usize, usize),
    (lines, row): (usize, usize),
    pair: fn(u16, u16) -> (u16, u16),
) {
    let mut undo = |a: usize, b: usize| {
        (values[a], values[b]) = pair(values[a], values[b]);
    };
    // The distance between the pairs of each level, coarsest first.
    let mut distance = (columns.min(lines) + 1).next_power_of_two() >> 2;
    while distance > 0 {
        let (right, down) = (step * distance, row * distance);
        let mut y = 0;
        while y + 2 * distance <= lines {
            let mut x = 0;
            while x + 2 * distance <= columns {
                let at = start + y * row + x * step;
                undo(at, at + down);
                undo(at + right, at + right + down);
                undo(at, at + right);
                undo(at + down, at + down + right);
                x += 2 * distance;
            }
            if columns & distance != 0 {
                let at = start + y * row + x * step;
                undo(at, at + down);
            }
            y += 2 * distance;
        }
        if lines & distance != 0 {
            let mut x = 0;
            while x + 2 * distance <= columns {
                let at = start + y * row + x * step;
                undo(at, at + right);
                x += 2 * distance;
            }
        }
        distance >>= 1;
    }
}

pub(super) fn uncompress(
    data: &[u8],
    channels: &[ExrChannel],
    columns: usize,
    lines: usize,
) -> Result<Vec<u8>, Error> {
    let mut reader = Reader::new(data);
    let first = usize::from(reader.u16()?);
    let last = usize::from(reader.u16()?);
    if last >= BITMAP_BYTES {
        return Err(error("Something is wrong with PIZ_COMPRESSION BITMAP_SIZE"));
    }
    let mut bitmap = [0; BITMAP_BYTES];
    if first <= last {
        bitmap[first..=last].copy_from_slice(reader.take(last - first + 1, 1)?);
    }
    let used = values_in_use(&bitmap);

    let length = reader.u32()? as usize;
    let halves: usize = channels.iter().map(|c| c.pixel_type.bytes() / 2).sum();
    let mut values = huffman::uncompress(reader.take(length, 1)?, columns * lines * halves)?;

    let pair = if used.len() <= 1 << SMALL_VALUE_BITS {
        decode_small
    } else {
        decode_large
    };
    // The channels follow one another, each with `step` halves a texel.
    let mut start = 0;
    let mut planes = Vec::with_capacity(channels.len());
    for channel in channels {
        let step = channel.pixel_type.bytes() / 2;
        let row = columns * step;
        for half in 0..step {
            unwavelet(
                &mut values,
                start + half,
                (columns, step),
                (lines, row),
                pair,
            );
        }
        planes.push((start, row));
        start += row * lines;
    }

    let mut out = Vec::with_capacity(values.len() * 2);
    for line in 0..lines {
        for (start, row) in &planes {
            let start = start + line * row;
            for index in &values[start..start + row] {
                let value = used.get(usize::from(*index)).copied().unwrap_or(0);
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
    }
    Ok(out)
}
