//! The compression of binary layers: LZ4 blocks, and integers as differences.
//!
//! What three makes of data that ends early is zeros; here it is an error.

use super::error;
use crate::error::Error;
use crate::loaders::byte_view::ByteView;

/// The most a chunk holds.
const CHUNK_BYTES: usize = 65_536;
/// A length whose next bytes add to it.
const LONG_LENGTH: usize = 15;
const MIN_MATCH: usize = 4;

/// A length's further bytes.
fn read_length(input: &mut &[u8], length: usize) -> usize {
    let mut total = length;
    if length == LONG_LENGTH {
        while let Some((&byte, rest)) = input.split_first() {
            *input = rest;
            total += usize::from(byte);
            if byte != u8::MAX {
                break;
            }
        }
    }
    total
}

/// `lz4DecompressBlock()`: appends at most `limit` bytes. As in three, matches
/// may reach into the chunk before, and a bad one ends the block.
fn decompress_block(mut input: &[u8], output: &mut Vec<u8>, limit: usize) {
    let end = output.len() + limit;
    while let Some((&token, rest)) = input.split_first() {
        input = rest;
        let length = read_length(&mut input, usize::from(token >> 4));
        let (literals, rest) = input.split_at(length.min(input.len()));
        let room = end - output.len();
        output.extend_from_slice(&literals[..literals.len().min(room)]);
        input = rest;
        let Some((&offset, rest)) = input.split_first_chunk() else {
            return;
        };
        input = rest;
        let length = MIN_MATCH + read_length(&mut input, usize::from(token & 0x0f));
        let offset = usize::from(u16::from_le_bytes(offset));
        let Some(start) = output.len().checked_sub(offset).filter(|_| offset > 0) else {
            return;
        };
        for i in 0..length.min(end - output.len()) {
            output.push(output[start + i]);
        }
    }
}

/// `decompressLZ4( input, uncompressedSize )`.
pub(super) fn decompress(input: &[u8], size: usize) -> Result<Vec<u8>, Error> {
    let truncated = || error("compressed data ends early");
    let (&chunks, mut rest) = input.split_first().ok_or_else(truncated)?;
    let mut output = Vec::new();
    if chunks == 0 {
        decompress_block(rest, &mut output, size);
        return Ok(output);
    }
    let mut sizes = Vec::new();
    for _ in 0..chunks {
        let (length, after) = rest.split_first_chunk().ok_or_else(truncated)?;
        sizes.push(u32::from_le_bytes(*length) as usize);
        rest = after;
    }
    for (i, length) in sizes.into_iter().enumerate() {
        let (chunk, after) = rest.split_at_checked(length).ok_or_else(truncated)?;
        let start = i * CHUNK_BYTES;
        if output.len() < start.min(size) {
            return Err(truncated());
        }
        decompress_block(chunk, &mut output, CHUNK_BYTES.min(size - start.min(size)));
        rest = after;
    }
    Ok(output)
}

/// `decompressIntegers32( compressedData, numInts )`.
pub(super) fn decompress_integers(input: &[u8], count: usize) -> Result<Vec<i32>, Error> {
    const COMMON_VALUE_BYTES: usize = 4;
    const CODES_IN_BYTE: usize = 4;
    let code_bytes = count.div_ceil(CODES_IN_BYTE);
    let size = count.checked_mul(size_of::<i32>());
    let size = size.and_then(|size| size.checked_add(code_bytes + COMMON_VALUE_BYTES));
    let data = decompress(input, size.unwrap_or(usize::MAX))?;
    let view = ByteView::new(&data, super::LOADER);

    let common = view.i32_le(0)?;
    let codes = view.slice(COMMON_VALUE_BYTES, code_bytes)?;
    let mut at = COMMON_VALUE_BYTES + code_bytes;
    let mut value = 0_i32;
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let code = codes[i / CODES_IN_BYTE] >> (i % CODES_IN_BYTE * 2) & 0b11;
        let (difference, length) = match code {
            0 => (common, 0),
            1 => (i32::from(view.u8(at)? as i8), 1),
            2 => (i32::from(view.i16_le(at)?), 2),
            _ => (view.i32_le(at)?, 4),
        };
        at += length;
        value = value.wrapping_add(difference);
        result.push(value);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_are_differences() {
        // Common value 1, then the codes 0, 1, 2, 3 and 0 with their values.
        let mut encoded = vec![1, 0, 0, 0, 0b1110_0100, 0, 0xfe, 0x00, 0x01];
        encoded.extend((-300_i32).to_le_bytes());
        let mut block = vec![0, (encoded.len() as u8) << 4];
        block.extend(&encoded);
        assert_eq!(
            decompress_integers(&block, 5).unwrap(),
            [1, -1, 255, -45, -44]
        );
        assert!(decompress_integers(&block, 6).is_ok());
        assert!(decompress_integers(&block, usize::MAX).is_err());
    }

    #[test]
    fn matches_may_overlap() {
        // Two literals, then nine bytes from two back.
        let block = [0, 0x25, b'a', b'b', 2, 0];
        assert_eq!(decompress(&block, 11).unwrap(), b"abababababa");
        assert_eq!(decompress(&block, 5).unwrap(), b"ababa");
        // One chunk, given its length.
        let chunk = [1, 5, 0, 0, 0, 0x25, b'a', b'b', 2, 0];
        assert_eq!(decompress(&chunk, 11).unwrap(), b"abababababa");
        assert!(decompress(&chunk[..8], 11).is_err());
    }
}
