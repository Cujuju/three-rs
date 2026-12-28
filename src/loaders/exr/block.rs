//! The RLE, ZIP, PXR24 and B44 blocks of `EXRLoader.js`.

use super::{error, ExrChannel, ExrPixelType, LOADER};
use crate::error::Error;
use crate::extras::{from_half_float, to_half_float};
use crate::loaders::{inflate::unzlib, reserve_within};

/// `predictor()` and `interleaveScalar()`: undoes the differences, then deals
/// the two halves out to even and odd bytes.
fn unpredict(mut data: Vec<u8>) -> Vec<u8> {
    for i in 1..data.len() {
        data[i] = data[i - 1].wrapping_add(data[i]).wrapping_sub(128);
    }
    let (even, odd) = data.split_at(data.len().div_ceil(2));
    let mut out = Vec::with_capacity(data.len());
    for (i, byte) in even.iter().enumerate() {
        out.push(*byte);
        out.extend(odd.get(i));
    }
    out
}

/// `decodeRunLength()`. Output past `limit` bytes is an error, found before it
/// is stored.
pub(super) fn decode_runs(mut data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let truncated = || error("a run is cut short");
    let mut out = Vec::new();
    let reserve = |out: &mut Vec<u8>, count| {
        let fits = reserve_within(out, count, limit);
        fits.then_some(())
            .ok_or_else(|| error("the runs are longer than expected"))
    };
    while let Some((&length, rest)) = data.split_first() {
        let length = length as i8;
        let count = usize::from(length.unsigned_abs());
        if length < 0 {
            let (literal, rest) = rest.split_at_checked(count).ok_or_else(truncated)?;
            reserve(&mut out, count)?;
            out.extend_from_slice(literal);
            data = rest;
        } else {
            let (&value, rest) = rest.split_first().ok_or_else(truncated)?;
            reserve(&mut out, count + 1)?;
            out.resize(out.len() + count + 1, value);
            data = rest;
        }
    }
    Ok(out)
}

/// `uncompressRLE()`, to at most `limit` bytes.
pub(super) fn rle(data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    decode_runs(data, limit).map(unpredict)
}

/// `uncompressZIP()`, to at most `limit` bytes.
pub(super) fn zip(data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    unzlib(data, limit, LOADER).map(unpredict)
}

/// `uncompressPXR()`: each line of a channel as planes of bytes, most
/// significant first, of the differences between texels. Floats have lost
/// their last byte.
pub(super) fn pxr24(
    data: &[u8],
    channels: &[ExrChannel],
    columns: usize,
    lines: usize,
) -> Result<Vec<u8>, Error> {
    // The planes of a texel's bytes, and the bits each value has lost.
    let stored = |pixel_type| match pixel_type {
        ExrPixelType::Half => (2, 0),
        ExrPixelType::Float => (3, 8),
        ExrPixelType::Uint => (4, 0),
    };
    let texel: usize = channels.iter().map(|c| stored(c.pixel_type).0).sum();
    let raw = unzlib(data, columns * lines * texel, LOADER)?;
    let mut rest = &raw[..];
    let mut out = Vec::new();
    for _ in 0..lines {
        for channel in channels {
            let (planes, lost_bits) = stored(channel.pixel_type);
            let (bytes, after) = rest
                .split_at_checked(planes * columns)
                .ok_or_else(|| error("a PXR24 block is shorter than its texels"))?;
            rest = after;
            let mut value = 0u32;
            for x in 0..columns {
                let difference = (0..planes).fold(0u32, |difference, plane| {
                    difference << 8 | u32::from(bytes[plane * columns + x])
                });
                value = value.wrapping_add(difference << lost_bits);
                out.extend_from_slice(&value.to_le_bytes()[..channel.pixel_type.bytes()]);
            }
        }
    }
    Ok(out)
}

/// Texels along each side of a B44 block.
const B44_SIDE: usize = 4;
const B44_BYTES: usize = 14;
/// A B44A block whose texels are all the same.
const B44_FLAT_BYTES: usize = 3;
/// The third byte from which a B44A block is flat: a shift of 13.
const B44_FLAT: u8 = 13 << 2;

/// The 16 texels of a block as ordered magnitudes.
fn b44_texels(bytes: &[u8; B44_BYTES]) -> [u16; B44_SIDE * B44_SIDE] {
    const DIFFERENCE_BITS: u32 = 6;
    let word = bytes.iter().fold(0u128, |w, b| w << 8 | u128::from(*b));
    let mut left = 8 * B44_BYTES as u32;
    let mut take = |bits: u32| {
        left -= bits;
        (word >> left) as u32 & ((1 << bits) - 1)
    };
    let first = take(16);
    let shift = take(DIFFERENCE_BITS);
    let bias = 0x20u32.wrapping_shl(shift);

    let mut texels = [0u16; B44_SIDE * B44_SIDE];
    texels[0] = first as u16;
    // Down the first column, then along the rows a column at a time.
    let first_column = (1..B44_SIDE).map(|y| (y * B44_SIDE, B44_SIDE));
    let others = (1..B44_SIDE).flat_map(|x| (0..B44_SIDE).map(move |y| (y * B44_SIDE + x, 1)));
    for (at, back) in first_column.chain(others) {
        let difference = take(DIFFERENCE_BITS).wrapping_shl(shift).wrapping_sub(bias);
        texels[at] = texels[at - back].wrapping_add(difference as u16);
    }
    texels
}

/// The half an ordered magnitude stands for.
fn from_ordered(value: u16) -> u16 {
    if value & 0x8000 != 0 {
        value & 0x7fff
    } else {
        !value
    }
}

/// `b44LogTable`: undoes the exponential of a `pLinear` channel.
fn b44_log(value: u16) -> u16 {
    const EXPONENT: u16 = 0x7c00;
    const NEGATIVE_ZERO: u16 = 0x8000;
    let value = if value & EXPONENT == EXPONENT || value > NEGATIVE_ZERO {
        0.0
    } else {
        f64::from(from_half_float(value))
    };
    if value <= 0.0 {
        0
    } else {
        to_half_float(8.0 * value.ln())
    }
}

/// `uncompressB44()`. Subsampled halves are repeated over the texels they
/// cover; subsampled channels of other types are left at zero.
pub(super) fn b44(
    data: &[u8],
    channels: &[ExrChannel],
    columns: usize,
    lines: usize,
    flat_blocks: bool,
) -> Result<Vec<u8>, Error> {
    let truncated = || error("a B44 block is cut short");
    let texel: usize = channels.iter().map(|c| c.pixel_type.bytes()).sum();
    let line_bytes = columns * texel;
    let mut out = vec![0; lines * line_bytes];
    let mut rest = data;
    let mut plane = 0;
    for channel in channels {
        let (x_sampling, y_sampling) = (channel.x_sampling as usize, channel.y_sampling as usize);
        let width = columns.div_ceil(x_sampling);
        let height = lines.div_ceil(y_sampling);
        let bytes = channel.pixel_type.bytes();
        if channel.pixel_type != ExrPixelType::Half {
            for y in 0..height {
                let (line, after) = rest.split_at_checked(width * bytes).ok_or_else(truncated)?;
                rest = after;
                if (x_sampling, y_sampling) == (1, 1) {
                    let at = y * line_bytes + plane;
                    out[at..at + line.len()].copy_from_slice(line);
                }
            }
            plane += columns * bytes;
            continue;
        }

        for block_y in (0..height).step_by(B44_SIDE) {
            for block_x in (0..width).step_by(B44_SIDE) {
                let flat = flat_blocks && rest.get(2).is_some_and(|byte| *byte >= B44_FLAT);
                let texels = if flat {
                    let value = u16::from_be_bytes([rest[0], rest[1]]);
                    rest = &rest[B44_FLAT_BYTES..];
                    [value; B44_SIDE * B44_SIDE]
                } else {
                    let (bytes, after) = rest.split_first_chunk().ok_or_else(truncated)?;
                    rest = after;
                    b44_texels(bytes)
                };
                for (i, value) in texels.into_iter().enumerate() {
                    let (x, y) = (block_x + i % B44_SIDE, block_y + i / B44_SIDE);
                    if x >= width || y >= height {
                        continue;
                    }
                    let mut value = from_ordered(value);
                    if channel.p_linear {
                        value = b44_log(value);
                    }
                    let covered = |at: usize, sampling: usize, size: usize| {
                        at * sampling..((at + 1) * sampling).min(size)
                    };
                    for y in covered(y, y_sampling, lines) {
                        for x in covered(x, x_sampling, columns) {
                            let at = y * line_bytes + plane + x * bytes;
                            out[at..at + bytes].copy_from_slice(&value.to_le_bytes());
                        }
                    }
                }
            }
        }
        plane += columns * bytes;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_stop_at_the_limit() {
        // Four sevens, then two bytes as they are.
        let runs = [3, 7, 0xfe, 1, 2];
        assert_eq!(decode_runs(&runs, 6).unwrap(), [7, 7, 7, 7, 1, 2]);
        // In the literal, before it, and in the run.
        for limit in [5, 4, 3, 0] {
            let error = decode_runs(&runs, limit).unwrap_err();
            assert!(error.to_string().contains("longer"), "{error}");
        }
    }
}
