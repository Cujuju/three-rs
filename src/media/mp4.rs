//! The part of ISO/IEC 14496-12 (MP4) that finding a video track's samples
//! takes: what `mp4box` does for `examples/jsm/libs/demuxer_mp4.js`, and the
//! browser for a `<video>`.
//!
//! Fragmented files (`moof`) are not read, and edit lists are ignored, as
//! `mp4box`'s sample extraction ignores them.

/// One coded picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sample {
    /// Where its bytes are in the file.
    pub range: std::ops::Range<usize>,
    /// Composition time, in the track's timescale.
    pub cts: i64,
    /// How long it is shown, in the same units.
    pub duration: u32,
    /// Whether decoding can start here.
    pub is_sync: bool,
}

/// The first video track of a file.
#[derive(Clone, Debug)]
pub(crate) struct VideoTrack {
    /// RFC 6381's name, e.g. `avc1.42c014`, or `vp8`.
    pub codec: String,
    pub width: u32,
    pub height: u32,
    /// The size to show the picture at, where the container gives one.
    pub display_width: u32,
    pub display_height: u32,
    /// The body of the `avcC` box, or `CodecPrivate`.
    pub description: Vec<u8>,
    /// Ticks per second.
    pub timescale: u32,
    /// Samples in decoding order.
    pub samples: Vec<Sample>,
    /// The movie's length in seconds.
    pub duration: f64,
}

type Result<T> = std::result::Result<T, String>;

/// Big-endian fields out of a box's body.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.0.len() {
            return Err("MP4: a box ends early".into());
        }
        let (taken, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(taken)
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from(self.u32()?) << 32 | u64::from(self.u32()?))
    }

    /// The entry count of a table whose entries are `size` bytes, checked
    /// against what is there.
    fn count(&mut self, size: usize) -> Result<usize> {
        let count = self.u32()? as usize;
        if count > self.0.len() / size {
            return Err("MP4: a table is longer than its box".into());
        }
        Ok(count)
    }

    /// The next child box: its type and body.
    fn next_box(&mut self) -> Result<Option<([u8; 4], &'a [u8])>> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let size = self.u32()? as usize;
        let kind = self.take(4)?;
        let kind = [kind[0], kind[1], kind[2], kind[3]];
        let body = match size {
            0 => self.0.len(),
            1 => usize::try_from(self.u64()?)
                .ok()
                .and_then(|size| size.checked_sub(16))
                .ok_or("MP4: a box size is out of range")?,
            _ => size
                .checked_sub(8)
                .ok_or("MP4: a box size is out of range")?,
        };
        Ok(Some((kind, self.take(body)?)))
    }
}

/// The body of the first `kind` child of `body`.
fn find<'a>(body: &'a [u8], kind: &[u8; 4]) -> Result<Option<&'a [u8]>> {
    let mut fields = Fields(body);
    while let Some((found, body)) = fields.next_box()? {
        if found == *kind {
            return Ok(Some(body));
        }
    }
    Ok(None)
}

fn require<'a>(body: &'a [u8], kind: &[u8; 4]) -> Result<&'a [u8]> {
    find(body, kind)?.ok_or_else(|| format!("MP4: no {} box", String::from_utf8_lossy(kind)))
}

/// `timescale` and `duration` of an `mvhd` or `mdhd`, which share a layout.
fn time_header(body: &[u8]) -> Result<(u32, u64)> {
    let mut f = Fields(body);
    let version = f.u32()? >> 24;
    f.take(if version == 1 { 16 } else { 8 })?;
    let timescale = f.u32()?;
    let duration = if version == 1 {
        f.u64()?
    } else {
        u64::from(f.u32()?)
    };
    if timescale == 0 {
        return Err("MP4: a timescale is zero".into());
    }
    Ok((timescale, duration))
}

/// Read the first video track of `file`.
pub(crate) fn parse(file: &[u8]) -> Result<VideoTrack> {
    let moov = require(file, b"moov")?;
    let (movie_timescale, movie_duration) = time_header(require(moov, b"mvhd")?)?;
    let mut boxes = Fields(moov);
    while let Some((kind, trak)) = boxes.next_box()? {
        if kind != *b"trak" {
            continue;
        }
        let mdia = require(trak, b"mdia")?;
        if require(mdia, b"hdlr")?.get(8..12) != Some(b"vide") {
            continue;
        }
        let (timescale, _) = time_header(require(mdia, b"mdhd")?)?;
        let stbl = require(require(mdia, b"minf")?, b"stbl")?;
        let entry = sample_entry(require(stbl, b"stsd")?)?;
        return Ok(VideoTrack {
            timescale,
            samples: samples(stbl, file.len())?,
            duration: movie_duration as f64 / f64::from(movie_timescale),
            ..entry
        });
    }
    Err("MP4: no video track".into())
}

/// The first `stsd` entry, with the timing left empty.
fn sample_entry(stsd: &[u8]) -> Result<VideoTrack> {
    let mut f = Fields(stsd);
    f.take(8)?; // version, flags, entry_count
    let Some((kind, entry)) = f.next_box()? else {
        return Err("MP4: the video track has no sample entry".into());
    };
    let name = String::from_utf8_lossy(&kind).into_owned();
    if kind != *b"avc1" {
        return Err(format!(
            "MP4: the {name} codec is not supported (only avc1)"
        ));
    }
    let mut f = Fields(entry);
    f.take(24)?;
    let (width, height) = (u32::from(f.u16()?), u32::from(f.u16()?));
    f.take(50)?;
    let description = require(f.0, b"avcC")?.to_vec();
    let Some(profile) = description.get(1..4) else {
        return Err("MP4: the avcC box ends early".into());
    };
    Ok(VideoTrack {
        codec: format!(
            "{name}.{:02x}{:02x}{:02x}",
            profile[0], profile[1], profile[2]
        ),
        width,
        height,
        display_width: width,
        display_height: height,
        description,
        timescale: 1,
        samples: Vec::new(),
        duration: 0.0,
    })
}

/// The sample tables of `stbl`, joined.
fn samples(stbl: &[u8], file_len: usize) -> Result<Vec<Sample>> {
    let inconsistent = || "MP4: the sample tables disagree".to_string();

    let mut f = Fields(require(stbl, b"stsz")?);
    f.u32()?;
    let uniform = f.u32()?;
    let sizes: Vec<usize> = if uniform == 0 {
        let count = f.count(4)?;
        (0..count)
            .map(|_| f.u32().map(|size| size as usize))
            .collect::<Result<_>>()?
    } else {
        let count = f.u32()? as usize;
        // Every sample is at least a byte of the file.
        if count > file_len {
            return Err(inconsistent());
        }
        vec![uniform as usize; count]
    };

    let chunks: Vec<u64> = if let Some(stco) = find(stbl, b"stco")? {
        let mut f = Fields(stco);
        f.u32()?;
        let count = f.count(4)?;
        (0..count)
            .map(|_| f.u32().map(u64::from))
            .collect::<Result<_>>()?
    } else {
        let mut f = Fields(require(stbl, b"co64")?);
        f.u32()?;
        let count = f.count(8)?;
        (0..count).map(|_| f.u64()).collect::<Result<_>>()?
    };

    // `stsc`: runs of chunks with the same number of samples.
    let mut f = Fields(require(stbl, b"stsc")?);
    f.u32()?;
    let count = f.count(12)?;
    let mut runs = Vec::with_capacity(count);
    for _ in 0..count {
        let first = f.u32()? as usize;
        let per_chunk = f.u32()? as usize;
        f.u32()?;
        runs.push((first, per_chunk));
    }

    let mut ranges = Vec::with_capacity(sizes.len());
    let mut run = 0;
    'chunks: for (i, &offset) in chunks.iter().enumerate() {
        while runs.get(run + 1).is_some_and(|next| next.0 <= i + 1) {
            run += 1;
        }
        let per_chunk = runs.get(run).ok_or_else(inconsistent)?.1;
        let mut at = usize::try_from(offset).map_err(|_| inconsistent())?;
        for _ in 0..per_chunk {
            let Some(&size) = sizes.get(ranges.len()) else {
                break 'chunks;
            };
            let end = at.checked_add(size).filter(|end| *end <= file_len);
            let end = end.ok_or("MP4: a sample is outside the file")?;
            ranges.push(at..end);
            at = end;
        }
    }
    if ranges.len() != sizes.len() {
        return Err(inconsistent());
    }

    // `stts` and `ctts` are runs of samples with one value.
    let expand = |body: &[u8]| -> Result<Vec<u32>> {
        let mut f = Fields(body);
        f.u32()?;
        let count = f.count(8)?;
        let mut values = Vec::with_capacity(sizes.len());
        for _ in 0..count {
            let run = f.u32()? as usize;
            let value = f.u32()?;
            if run > sizes.len() - values.len() {
                return Err(inconsistent());
            }
            values.resize(values.len() + run, value);
        }
        if values.len() != sizes.len() {
            return Err(inconsistent());
        }
        Ok(values)
    };
    let durations = expand(require(stbl, b"stts")?)?;
    let offsets = match find(stbl, b"ctts")? {
        Some(ctts) => expand(ctts)?,
        None => vec![0; sizes.len()],
    };

    // No `stss` means every sample is a sync sample.
    let mut sync = vec![true; sizes.len()];
    if let Some(stss) = find(stbl, b"stss")? {
        sync.fill(false);
        let mut f = Fields(stss);
        f.u32()?;
        for _ in 0..f.count(4)? {
            let number = f.u32()? as usize;
            *number
                .checked_sub(1)
                .and_then(|i| sync.get_mut(i))
                .ok_or_else(inconsistent)? = true;
        }
    }

    let mut dts = 0i64;
    Ok(ranges
        .into_iter()
        .zip(durations.into_iter().zip(offsets))
        .zip(sync)
        .map(|((range, (duration, offset)), is_sync)| {
            let cts = dts + i64::from(offset as i32);
            dts += i64::from(duration);
            Sample {
                range,
                cts,
                duration,
                is_sync,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = (body.len() as u32 + 8).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }

    fn table(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_be_bytes()).collect()
    }

    fn stbl(stsz: &[u32], stsc: &[u32]) -> Vec<u8> {
        [
            boxed(b"stsz", &table(stsz)),
            boxed(b"stsc", &table(stsc)),
            boxed(b"stco", &table(&[0, 3, 100, 200, 300])),
            boxed(b"stts", &table(&[0, 2, 3, 512, 1, 256])),
            boxed(b"stss", &table(&[0, 2, 1, 3])),
        ]
        .concat()
    }

    #[test]
    fn joins_the_sample_tables() {
        let body = stbl(&[0, 0, 4, 10, 20, 30, 40], &[0, 2, 1, 2, 1, 2, 1, 1]);
        let samples = samples(&body, 1000).unwrap();
        let ranges: Vec<_> = samples.iter().map(|s| s.range.clone()).collect();
        assert_eq!(ranges, [100..110, 110..130, 200..230, 300..340]);
        assert_eq!(
            samples.iter().map(|s| s.cts).collect::<Vec<_>>(),
            [0, 512, 1024, 1536]
        );
        assert_eq!(samples[3].duration, 256);
        assert_eq!(
            samples.iter().map(|s| s.is_sync).collect::<Vec<_>>(),
            [true, false, true, false]
        );
    }

    #[test]
    fn refuses_tables_that_do_not_fit() {
        let sizes = [0, 0, 4, 10, 20, 30, 40];
        // Past the end of the file.
        assert!(samples(&stbl(&sizes, &[0, 2, 1, 2, 1, 2, 1, 1]), 320).is_err());
        // Chunks for three samples, sizes for four.
        assert!(samples(&stbl(&sizes, &[0, 1, 1, 1, 1]), 1000).is_err());
        // A count its box does not hold.
        assert!(samples(&stbl(&[0, 0, u32::MAX, 1], &[0, 1, 1, 1, 1]), 1000).is_err());
        assert!(parse(b"").is_err());
        assert!(parse(&[0, 0, 0, 3, b'm', b'o', b'o', b'v']).is_err());
    }
}
