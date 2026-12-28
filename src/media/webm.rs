//! The part of WebM (Matroska, RFC 9559, over EBML, RFC 8794) that finding a
//! video track's frames takes, which the browser does for a `<video>`.
//!
//! It walks the clusters from the start and has no use for cues. Laced blocks
//! and encoded (compressed or encrypted) tracks are refused.

use super::mp4::{Sample, VideoTrack};

type Result<T> = std::result::Result<T, String>;

// The element IDs, with their length markers, as the RFC writes them.
const EBML: u32 = 0x1A45_DFA3;
const SEGMENT: u32 = 0x1853_8067;
const INFO: u32 = 0x1549_A966;
const TIMESTAMP_SCALE: u32 = 0x2A_D7B1;
const DURATION: u32 = 0x4489;
const TRACKS: u32 = 0x1654_AE6B;
const TRACK_ENTRY: u32 = 0xAE;
const TRACK_NUMBER: u32 = 0xD7;
const TRACK_TYPE: u32 = 0x83;
const CODEC_ID: u32 = 0x86;
const CODEC_PRIVATE: u32 = 0x63A2;
const CONTENT_ENCODINGS: u32 = 0x6D80;
const VIDEO: u32 = 0xE0;
const PIXEL_WIDTH: u32 = 0xB0;
const PIXEL_HEIGHT: u32 = 0xBA;
const DISPLAY_WIDTH: u32 = 0x54B0;
const DISPLAY_HEIGHT: u32 = 0x54BA;
const DISPLAY_UNIT: u32 = 0x54B2;
const CLUSTER: u32 = 0x1F43_B675;
const TIMESTAMP: u32 = 0xE7;
const SIMPLE_BLOCK: u32 = 0xA3;
const BLOCK_GROUP: u32 = 0xA0;
const BLOCK: u32 = 0xA1;
const REFERENCE_BLOCK: u32 = 0xFB;

/// Whether `file` starts as a WebM file does.
pub(crate) fn is_webm(file: &[u8]) -> bool {
    file.starts_with(&EBML.to_be_bytes())
}

/// The coded frames of `file`'s video track and whether each is a key frame,
/// for the decoder's tests.
pub fn frames(file: &[u8]) -> Result<Vec<(&[u8], bool)>> {
    let samples = parse(file)?.samples;
    Ok(samples
        .into_iter()
        .map(|sample| (&file[sample.range], sample.is_sync))
        .collect())
}

/// Part of the file, and where in it that part is.
#[derive(Clone, Copy)]
struct Elements<'a> {
    file: &'a [u8],
    at: usize,
    end: usize,
}

impl<'a> Elements<'a> {
    fn body(&self) -> &'a [u8] {
        &self.file[self.at..self.end]
    }

    /// A variable-length integer of at most `longest` bytes: its value with
    /// the length marker and without, and its length.
    fn vint(&mut self, longest: usize) -> Result<(u64, u64, usize)> {
        let body = self.body();
        let len = body.first().map_or(9, |b| b.leading_zeros() as usize + 1);
        if len > longest || len > body.len() {
            return Err("WebM: a number is cut short or too long".into());
        }
        let marked = body[..len]
            .iter()
            .fold(0, |value, &byte| value << 8 | u64::from(byte));
        self.at += len;
        Ok((marked, marked & ((1 << (7 * len)) - 1), len))
    }

    /// The next element: its ID and contents. One of unknown size has all that
    /// is left.
    fn next(&mut self) -> Result<Option<(u32, Elements<'a>)>> {
        if self.at == self.end {
            return Ok(None);
        }
        let (id, _, _) = self.vint(4)?;
        let (_, size, len) = self.vint(8)?;
        let left = self.end - self.at;
        let size = match size {
            unknown if unknown == (1 << (7 * len)) - 1 => left,
            size => usize::try_from(size)
                .ok()
                .filter(|&size| size <= left)
                .ok_or("WebM: an element is longer than what holds it")?,
        };
        let contents = Elements {
            end: self.at + size,
            ..*self
        };
        self.at += size;
        Ok(Some((id as u32, contents)))
    }

    fn uint(&self) -> Result<u64> {
        let body = self.body();
        if body.len() > 8 {
            return Err("WebM: a number is too long".into());
        }
        Ok(body.iter().fold(0, |value, &b| value << 8 | u64::from(b)))
    }

    fn u32(&self) -> Result<u32> {
        u32::try_from(self.uint()?).map_err(|_| "WebM: a number is out of range".into())
    }

    fn float(&self) -> Result<f64> {
        match *self.body() {
            [a, b, c, d] => Ok(f64::from(f32::from_be_bytes([a, b, c, d]))),
            [a, b, c, d, e, f, g, h] => Ok(f64::from_be_bytes([a, b, c, d, e, f, g, h])),
            _ => Err("WebM: a float has an odd size".into()),
        }
    }
}

/// The file's first video track.
pub(crate) fn parse(file: &[u8]) -> Result<VideoTrack> {
    let mut top = Elements {
        file,
        at: 0,
        end: file.len(),
    };
    let mut segment = loop {
        match top.next()? {
            Some((SEGMENT, segment)) => break segment,
            Some(_) => {}
            None => return Err("WebM: the file has no segment".into()),
        }
    };

    // Nanoseconds in a tick.
    let mut scale = 1_000_000;
    let mut duration = None;
    let mut track: Option<(u64, VideoTrack)> = None;
    let mut samples: Vec<Sample> = Vec::new();
    // Clusters are read in line with what surrounds them, so that one of
    // unknown size ends where the next starts.
    let mut cluster_time = 0;
    while let Some((id, contents)) = segment.next()? {
        match id {
            INFO => {
                let mut info = contents;
                while let Some((id, value)) = info.next()? {
                    match id {
                        TIMESTAMP_SCALE => scale = value.u32()?,
                        DURATION => duration = Some(value.float()?),
                        _ => {}
                    }
                }
            }
            TRACKS => {
                let mut tracks = contents;
                while let Some((id, entry)) = tracks.next()? {
                    if id == TRACK_ENTRY && track.is_none() {
                        track = track_entry(entry)?;
                    }
                }
            }
            CLUSTER => segment.at = contents.at,
            TIMESTAMP => {
                cluster_time = i64::try_from(contents.uint()?)
                    .map_err(|_| "WebM: a cluster's time is out of range")?;
            }
            SIMPLE_BLOCK | BLOCK_GROUP => {
                let Some((number, _)) = &track else {
                    return Err("WebM: a block comes before the tracks".into());
                };
                samples.extend(if id == SIMPLE_BLOCK {
                    block(contents, *number, cluster_time, None)?
                } else {
                    block_group(contents, *number, cluster_time)?
                });
            }
            _ => {}
        }
    }

    let (_, mut track) = track.ok_or("WebM: the file has no video track")?;
    if scale == 0 || scale > 1_000_000_000 {
        return Err(format!(
            "WebM: a timestamp scale of {scale} is not supported"
        ));
    }
    track.timescale = 1_000_000_000 / scale;
    let ticks = duration.unwrap_or_else(|| samples.last().map_or(0.0, |last| last.cts as f64));
    track.duration = ticks * f64::from(scale) / 1e9;
    // A frame lasts until the next.
    let ends: Vec<i64> = samples
        .iter()
        .skip(1)
        .map(|next| next.cts)
        .chain([ticks as i64])
        .collect();
    for (sample, end) in samples.iter_mut().zip(ends) {
        sample.duration = end.saturating_sub(sample.cts).max(0) as u32;
    }
    track.samples = samples;
    Ok(track)
}

/// A `TrackEntry`'s number and what it says, if it is a video track.
fn track_entry(mut entry: Elements) -> Result<Option<(u64, VideoTrack)>> {
    let mut number = 0;
    let mut kind = 0;
    let mut codec = String::new();
    let mut description = Vec::new();
    let (mut width, mut height) = (0, 0);
    let (mut display_width, mut display_height) = (None, None);
    let mut display_unit = 0;
    let mut encoded = false;
    while let Some((id, value)) = entry.next()? {
        match id {
            TRACK_NUMBER => number = value.uint()?,
            TRACK_TYPE => kind = value.uint()?,
            CODEC_ID => codec = String::from_utf8_lossy(value.body()).into_owned(),
            CODEC_PRIVATE => description = value.body().to_vec(),
            CONTENT_ENCODINGS => encoded = true,
            VIDEO => {
                let mut video = value;
                while let Some((id, value)) = video.next()? {
                    match id {
                        PIXEL_WIDTH => width = value.u32()?,
                        PIXEL_HEIGHT => height = value.u32()?,
                        DISPLAY_WIDTH => display_width = Some(value.u32()?),
                        DISPLAY_HEIGHT => display_height = Some(value.u32()?),
                        DISPLAY_UNIT => display_unit = value.uint()?,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if kind != 1 {
        return Ok(None);
    }
    if encoded {
        return Err("WebM: the video track is compressed or encrypted".into());
    }
    let display = (
        display_width.unwrap_or(width),
        display_height.unwrap_or(height),
    );
    let (display_width, display_height) = match display_unit {
        0 => display,
        3 => at_aspect(width, height, display)?,
        _ => {
            return Err(format!(
                "WebM: display unit {display_unit} is not supported"
            ))
        }
    };
    let track = VideoTrack {
        // WebCodecs' names, where the two differ.
        codec: match codec.as_str() {
            "V_VP8" => "vp8".into(),
            _ => codec,
        },
        width,
        height,
        display_width,
        display_height,
        description,
        timescale: 0,
        samples: Vec::new(),
        duration: 0.0,
    };
    Ok(Some((number, track)))
}

/// The size of a `width` by `height` picture shown at an aspect ratio: the
/// side that is short of it grows, as in Chrome.
fn at_aspect(width: u32, height: u32, (across, down): (u32, u32)) -> Result<(u32, u32)> {
    if across == 0 || down == 0 {
        return Err("WebM: the display aspect ratio is zero".into());
    }
    let (w, h) = (u64::from(width), u64::from(height));
    let (across, down) = (u64::from(across), u64::from(down));
    let grown = (w.max(h * across / down), h.max(w * down / across));
    match (u32::try_from(grown.0), u32::try_from(grown.1)) {
        (Ok(width), Ok(height)) => Ok((width, height)),
        _ => Err("WebM: the display size is out of range".into()),
    }
}

/// A `BlockGroup`, whose frame is a key frame unless it names another.
fn block_group(group: Elements, track: u64, cluster_time: i64) -> Result<Option<Sample>> {
    let mut key = true;
    let mut found = None;
    let mut elements = group;
    while let Some((id, contents)) = elements.next()? {
        match id {
            BLOCK => found = Some(contents),
            REFERENCE_BLOCK => key = false,
            _ => {}
        }
    }
    match found {
        Some(contents) => block(contents, track, cluster_time, Some(key)),
        None => Ok(None),
    }
}

/// A block's frame, if it is `track`'s. A `SimpleBlock` says itself whether it
/// is a key frame.
fn block(
    mut contents: Elements,
    track: u64,
    cluster_time: i64,
    key: Option<bool>,
) -> Result<Option<Sample>> {
    let (_, number, _) = contents.vint(8)?;
    let &[high, low, flags, ..] = contents.body() else {
        return Err("WebM: a block ends early".into());
    };
    contents.at += 3;
    if number != track {
        return Ok(None);
    }
    if flags & 0x06 != 0 {
        return Err("WebM: laced video blocks are not supported".into());
    }
    Ok(Some(Sample {
        range: contents.at..contents.end,
        cts: cluster_time.saturating_add(i64::from(i16::from_be_bytes([high, low]))),
        duration: 0,
        is_sync: key.unwrap_or(flags & 0x80 != 0),
    }))
}
