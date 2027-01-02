//! `unzipSync()` of `three.js/examples/jsm/libs/fflate.module.js` (fflate),
//! which the volume pages open `textures/3d/head256x256x109.zip` with.
//!
//! The archive walk is fflate's: the end record is searched for backwards, and
//! the central directory gives each entry's name, sizes, method and offset.
//! Inflating is `flate2`, which the PNG decoder already brings in.
//!
//! Not ported: the `filter` and `filenameDecoder` options, and Zip64, which is
//! an error here rather than a wrong size.

use std::collections::HashMap;
use std::io::Read;

use crate::error::Error;

fn invalid(reason: impl Into<String>) -> Error {
    Error::Zip {
        reason: reason.into(),
    }
}

/// `b2( data, at )`.
fn b2(data: &[u8], at: usize) -> Result<usize, Error> {
    data.get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
        .ok_or_else(|| invalid("invalid zip data"))
}

/// `b4( data, at )`.
fn b4(data: &[u8], at: usize) -> Result<usize, Error> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or_else(|| invalid("invalid zip data"))
}

/// `unzipSync( data )`: every file in the archive, by name.
pub fn unzip_sync(data: &[u8]) -> Result<HashMap<String, Vec<u8>>, Error> {
    Ok(unzip_entries(data)?.into_iter().collect())
}

/// [`unzip_sync`] in the archive's order, for the loaders that go by it.
pub(crate) fn unzip_entries(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut files = Vec::new();
    let l = data.len();

    // The end of central directory record: 22 bytes and a comment of up to
    // 65535.
    let last = l
        .checked_sub(22)
        .ok_or_else(|| invalid("invalid zip data"))?;
    let e = (l.saturating_sub(65558)..=last)
        .rev()
        .find(|&e| b4(data, e).is_ok_and(|signature| signature == 0x0605_4b50))
        .ok_or_else(|| invalid("invalid zip data"))?;

    let count = b2(data, e + 8)?;
    let mut o = b4(data, e + 16)?;

    for _ in 0..count {
        // `zh()`: one central directory header.
        let compression = b2(data, o + 10)?;
        let compressed = b4(data, o + 20)?;
        let size = b4(data, o + 24)?;
        let name_length = b2(data, o + 28)?;
        let extra_length = b2(data, o + 30)?;
        let comment_length = b2(data, o + 32)?;
        let offset = b4(data, o + 42)?;
        if [compressed, size, offset].contains(&0xffff_ffff) {
            return Err(invalid("Zip64 archives are not supported"));
        }
        let name = data
            .get(o + 46..o + 46 + name_length)
            .ok_or_else(|| invalid("invalid zip data"))?;
        let name = String::from_utf8_lossy(name).into_owned();
        o += 46 + name_length + extra_length + comment_length;

        // `slzh()`: past the local header, whose name and extra field have
        // lengths of their own.
        let start = offset + 30 + b2(data, offset + 26)? + b2(data, offset + 28)?;
        let body = data
            .get(start..start + compressed)
            .ok_or_else(|| invalid("invalid zip data"))?;

        let bytes = match compression {
            0 => body.to_vec(),
            8 => {
                // Deflate cannot expand more than this.
                if size > compressed.saturating_mul(1032) {
                    return Err(invalid("invalid zip data"));
                }
                let mut bytes = Vec::with_capacity(size);
                flate2::read::DeflateDecoder::new(body)
                    .take(size as u64)
                    .read_to_end(&mut bytes)
                    .map_err(|error| invalid(error.to_string()))?;
                if bytes.len() != size {
                    return Err(invalid("unexpected EOF"));
                }
                bytes
            }
            other => return Err(invalid(format!("unknown compression type {other}"))),
        };
        files.push((name, bytes));
    }
    Ok(files)
}

/// `gunzipSync( data )`. As upstream the output has the length the trailer
/// states; unlike upstream, any other length or a wrong checksum is an error.
pub fn gunzip_sync(data: &[u8]) -> Result<Vec<u8>, Error> {
    let invalid = |reason: String| Error::parse("fflate", reason);
    let stated = data
        .last_chunk()
        .map(|length| u64::from(u32::from_le_bytes(*length)))
        .ok_or_else(|| invalid("invalid gzip data".into()))?;
    let mut bytes = Vec::new();
    // One byte more, which also has the decoder check its trailer.
    flate2::read::GzDecoder::new(data)
        .take(stated + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(error.to_string()))?;
    if bytes.len() as u64 != stated {
        return Err(invalid(
            "the gzip data does not have its stated length".into(),
        ));
    }
    Ok(bytes)
}

/// `unzlibSync( data )`, to at most `limit` bytes: more is an error, as is a
/// wrong checksum, which upstream does not look at.
pub fn unzlib_sync(data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let invalid = |reason: String| Error::parse("fflate", reason);
    let limit = limit as u64;
    let mut bytes = Vec::new();
    flate2::read::ZlibDecoder::new(data)
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(error.to_string()))?;
    if bytes.len() as u64 > limit {
        return Err(invalid("the zlib data is longer than expected".into()));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// An archive of `( name, method, stored bytes, size )` entries.
    fn archive(entries: &[(&str, u16, Vec<u8>, u32)]) -> Vec<u8> {
        let (mut out, mut directory) = (Vec::new(), Vec::new());
        for (name, method, body, size) in entries {
            let offset = out.len() as u32;
            let sizes = [0, body.len() as u32, *size];
            let common = |to: &mut Vec<u8>| {
                to.extend(20u16.to_le_bytes());
                to.extend(0u16.to_le_bytes());
                to.extend(method.to_le_bytes());
                to.extend([0; 4]);
                sizes.iter().for_each(|v| to.extend(v.to_le_bytes()));
                to.extend((name.len() as u16).to_le_bytes());
            };
            out.extend(0x0403_4b50u32.to_le_bytes());
            common(&mut out);
            // A local extra field the central header does not have.
            out.extend(3u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend([9; 3]);
            out.extend(body);

            directory.extend(0x0201_4b50u32.to_le_bytes());
            directory.extend(20u16.to_le_bytes());
            common(&mut directory);
            directory.extend([0; 12]);
            directory.extend(offset.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend(&directory);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0; 4]);
        out.extend((entries.len() as u16).to_le_bytes());
        out.extend((entries.len() as u16).to_le_bytes());
        out.extend((directory.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(b"hi");
        out
    }

    #[test]
    fn stored_and_deflated_entries_are_read_by_name() {
        let plain: Vec<u8> = (0..5000u32).map(|i| (i % 7) as u8).collect();
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&plain).unwrap();
        let deflated = encoder.finish().unwrap();
        let zip = archive(&[
            ("a", 0, b"stored".to_vec(), 6),
            ("dir/b", 8, deflated.clone(), plain.len() as u32),
        ]);
        let files = unzip_sync(&zip).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files["a"], b"stored");
        assert_eq!(files["dir/b"], plain);

        let short = archive(&[("b", 8, deflated, plain.len() as u32 + 1)]);
        assert!(unzip_sync(&short).is_err());
    }

    #[test]
    fn gunzip_reads_exactly_the_stated_length() {
        let plain = [7; 3000];
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&plain).unwrap();
        let gzip = encoder.finish().unwrap();
        assert_eq!(gunzip_sync(&gzip).unwrap(), plain);

        let length_at = gzip.len() - 4;
        for stated in [2999u32, 3001] {
            let mut wrong = gzip.clone();
            wrong[length_at..].copy_from_slice(&stated.to_le_bytes());
            assert!(gunzip_sync(&wrong).is_err(), "{stated}");
        }
        for end in 0..gzip.len() {
            assert!(gunzip_sync(&gzip[..end]).is_err(), "cut at {end}");
        }
    }

    #[test]
    fn unzlib_stops_at_its_limit() {
        let plain = [7; 3000];
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&plain).unwrap();
        let zlib = encoder.finish().unwrap();
        assert_eq!(unzlib_sync(&zlib, 3000).unwrap(), plain);
        assert_eq!(unzlib_sync(&zlib, usize::MAX).unwrap(), plain);
        assert!(unzlib_sync(&zlib, 2999).is_err());
        assert!(unzlib_sync(&zlib[..zlib.len() - 1], 3000).is_err());
    }

    #[test]
    fn what_is_not_a_zip_is_an_error() {
        assert!(unzip_sync(b"").is_err());
        assert!(unzip_sync(&[0; 100]).is_err());
        let unknown = archive(&[("a", 12, vec![1], 1)]);
        assert_eq!(
            unzip_sync(&unknown).unwrap_err().to_string(),
            "cannot read the zip archive: unknown compression type 12"
        );
    }
}
