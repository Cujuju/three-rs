//! [`Video`], [`VideoDecoder`] and what passes between them.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::h264::{self, YuvImage};
use super::mp4::{self, VideoTrack};
use super::{vp8, webm};
use crate::utils::now_ms;
use crate::Error;

/// WebCodecs' `VideoFrame`: one decoded picture and when it is shown. A clone
/// is the same picture.
#[derive(Clone, Debug)]
pub struct VideoFrame {
    pixels: Pixels,
    timestamp: f64,
}

#[derive(Clone, Debug)]
enum Pixels {
    Yuv {
        image: Rc<YuvImage>,
        /// The size it is shown at, which the container can set apart from
        /// the size it is coded in.
        width: u32,
        height: u32,
    },
    Rgba {
        width: u32,
        height: u32,
        data: Rc<[u8]>,
    },
}

impl VideoFrame {
    /// A frame from pixels decoded elsewhere: `width * height` RGBA8 texels,
    /// top row first, shown at `timestamp` microseconds.
    pub fn from_rgba(width: u32, height: u32, data: Vec<u8>, timestamp: f64) -> Self {
        assert_eq!(
            data.len(),
            width as usize * height as usize * 4,
            "three-rs: a {width}x{height} VideoFrame got {} bytes of RGBA",
            data.len()
        );
        Self {
            pixels: Pixels::Rgba {
                width,
                height,
                data: data.into(),
            },
            timestamp,
        }
    }

    /// `frame.displayWidth`.
    pub fn display_width(&self) -> u32 {
        match &self.pixels {
            Pixels::Yuv { width, .. } | Pixels::Rgba { width, .. } => *width,
        }
    }

    /// `frame.displayHeight`.
    pub fn display_height(&self) -> u32 {
        match &self.pixels {
            Pixels::Yuv { height, .. } | Pixels::Rgba { height, .. } => *height,
        }
    }

    /// `frame.timestamp`, in microseconds.
    pub fn timestamp(&self) -> f64 {
        self.timestamp
    }

    /// The pixels as `copyExternalImageToTexture()` writes them: RGBA8, sRGB
    /// encoded, top row first.
    pub fn to_rgba(&self) -> Vec<u8> {
        match &self.pixels {
            Pixels::Yuv {
                image,
                width,
                height,
            } => {
                // Neither container's colour elements are read, so this is
                // Chrome's guess for a stream that does not say.
                let matrix = if *height < 720 { &BT_601 } else { &BT_709 };
                let rgba = yuv_to_rgba(image, matrix);
                let (width, height) = (*width as usize, *height as usize);
                if (width, height) == (image.width, image.height) {
                    rgba
                } else {
                    resize(&rgba, image.width, image.height, width, height)
                }
            }
            Pixels::Rgba { data, .. } => data.to_vec(),
        }
    }
}

/// What limited-range chroma adds: `V` to red, `U` and `V` to green, `U` to
/// blue.
type Matrix = [f32; 4];
/// Chrome's guess for standard definition.
const BT_601: Matrix = [1.596_027, -0.391_762, -0.812_968, 2.017_232];
/// And for high.
const BT_709: Matrix = [1.792_741, -0.213_249, -0.532_909, 2.112_402];

/// Chroma is interpolated linearly between samples that sit in the middle of
/// their 2x2 luma block, as Chrome's conversion does whatever siting the stream
/// declares.
///
/// `tests/video_decode.rs` measures this against pixels read back from Chrome.
fn yuv_to_rgba(image: &YuvImage, &[rv, gu, gv, bu]: &Matrix) -> Vec<u8> {
    let (width, height) = (image.width, image.height);
    let (chroma_width, chroma_height) = (width.div_ceil(2), height.div_ceil(2));
    // The two chroma samples around luma sample `i` and the second's weight in
    // quarters: `( i + 0.5 ) / 2 - 0.5`.
    let around = |i: usize, len: usize| {
        let quarters = 2 * i as i32 - 1;
        let first = quarters.div_euclid(4);
        let clamp = |i: i32| i.clamp(0, len as i32 - 1) as usize;
        (clamp(first), clamp(first + 1), quarters.rem_euclid(4))
    };
    let columns: Vec<_> = (0..width).map(|x| around(x, chroma_width)).collect();

    let mut out = vec![255; width * height * 4];
    // A row of each chroma plane, interpolated down it, in quarters.
    let mut rows = [vec![0; chroma_width], vec![0; chroma_width]];
    for (y, out) in out.chunks_mut(width * 4).enumerate() {
        let (y0, y1, wy) = around(y, chroma_height);
        for (row, plane) in rows.iter_mut().zip([&image.u, &image.v]) {
            let line = |y: usize| &plane[y * chroma_width..][..chroma_width];
            for ((sum, &a), &b) in row.iter_mut().zip(line(y0)).zip(line(y1)) {
                *sum = (4 - wy) * i32::from(a) + wy * i32::from(b);
            }
        }
        let luma = &image.y[y * width..][..width];
        let pixels = out.as_chunks_mut::<4>().0;
        for ((pixel, &luma), &(x0, x1, wx)) in pixels.iter_mut().zip(luma).zip(&columns) {
            let [u, v] = [&rows[0], &rows[1]]
                .map(|row| ((4 - wx) * row[x0] + wx * row[x1]) as f32 / 16.0 - 128.0);
            let luma = (f32::from(luma) - 16.0) * (255.0 / 219.0);
            pixel[0] = to_byte(luma + rv * v);
            pixel[1] = to_byte(luma + gu * u + gv * v);
            pixel[2] = to_byte(luma + bu * u);
        }
    }
    out
}

/// To the nearest; the cast stops at 0 and 255. `f32::round` is a call on
/// x86-64, and this runs for every channel of every frame.
fn to_byte(value: f32) -> u8 {
    (value + 0.5) as u8
}

/// Linear interpolation of a picture's bytes to another size, which is how
/// Chrome shows one whose pixels are not square.
fn resize(rgba: &[u8], width: usize, height: usize, to_width: usize, to_height: usize) -> Vec<u8> {
    // The two samples around each of `to`, and the second's weight.
    let around = |from: usize, to: usize| -> Vec<(usize, usize, f32)> {
        let scale = from as f64 / to as f64;
        (0..to)
            .map(|i| {
                let at = ((i as f64 + 0.5) * scale - 0.5).clamp(0.0, (from - 1) as f64);
                let first = at as usize;
                (first, (first + 1).min(from - 1), at.fract() as f32)
            })
            .collect()
    };
    let columns = around(width, to_width);
    let mut out = vec![0; to_width * to_height * 4];
    let lines = around(height, to_height);
    for (&(y0, y1, wy), out) in lines.iter().zip(out.chunks_mut(to_width * 4)) {
        let [above, below] =
            [y0, y1].map(|y| rgba[y * width * 4..][..width * 4].as_chunks::<4>().0);
        let across = |row: &[[u8; 4]], &(x0, x1, wx): &(usize, usize, f32)| -> [f32; 4] {
            let (a, b) = (row[x0].map(f32::from), row[x1].map(f32::from));
            std::array::from_fn(|channel| a[channel] + (b[channel] - a[channel]) * wx)
        };
        let pixels = out.as_chunks_mut::<4>().0;
        for (pixel, column) in pixels.iter_mut().zip(&columns) {
            let mut value = across(above, column);
            if wy != 0.0 {
                let below = across(below, column);
                value = std::array::from_fn(|i| value[i] + (below[i] - value[i]) * wy);
            }
            *pixel = value.map(to_byte);
        }
    }
    out
}

/// WebCodecs' `VideoDecoderConfig`.
#[derive(Clone, Debug)]
pub struct VideoDecoderConfig {
    /// The codec's RFC 6381 name, e.g. `avc1.42c014`, or `vp8`.
    pub codec: String,
    /// The picture's width before any cropping the container asks for.
    pub coded_width: u32,
    /// The picture's height, likewise.
    pub coded_height: u32,
    /// The codec's own setup: for `avc1`, the body of the `avcC` box; `vp8`
    /// has none.
    pub description: Vec<u8>,
}

/// WebCodecs' `EncodedVideoChunk`.
#[derive(Clone, Debug)]
pub struct EncodedVideoChunk {
    /// `type === 'key'`: decoding can start here.
    pub key: bool,
    /// When the frame is shown, in microseconds.
    pub timestamp: f64,
    /// For how long, in microseconds.
    pub duration: f64,
    /// The coded picture.
    pub data: Vec<u8>,
}

/// The decoder of one stream.
enum Codec {
    Avc(Box<h264::Decoder>),
    Vp8(Box<vp8::Decoder>),
}

impl Codec {
    /// The one `codec` names, if there is one.
    fn new(codec: &str, description: &[u8]) -> Option<Result<Self, String>> {
        if codec.starts_with("avc1.") {
            let decoder = h264::Decoder::new(description);
            Some(decoder.map(|decoder| Self::Avc(Box::new(decoder))))
        } else if codec == "vp8" {
            Some(Ok(Self::Vp8(Box::default())))
        } else {
            None
        }
    }

    /// `None` for a VP8 frame that is not shown.
    fn decode(&mut self, data: &[u8]) -> Result<Option<YuvImage>, String> {
        match self {
            Self::Avc(decoder) => decoder.decode(data).map(Some),
            Self::Vp8(decoder) => decoder.decode(data),
        }
    }
}

/// WebCodecs' `VideoDecoder`.
///
/// The browser decodes on its own thread and calls `output( frame )` when a
/// frame is ready. Here nothing runs until it is asked for:
/// [`next_frame`](Self::next_frame) decodes the oldest queued chunk and returns
/// what `output` would have been given.
#[derive(Default)]
pub struct VideoDecoder {
    decoder: Option<Codec>,
    queue: VecDeque<EncodedVideoChunk>,
}

impl VideoDecoder {
    /// `new VideoDecoder( … )`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `decoder.configure( config )`. Fails on a stream the crate's decoder
    /// does not handle.
    pub fn configure(&mut self, config: &VideoDecoderConfig) -> Result<(), Error> {
        let codec = Codec::new(&config.codec, &config.description).ok_or_else(|| {
            Error::UnsupportedFormat {
                what: "VideoDecoderConfig.codec",
                value: config.codec.clone(),
            }
        })?;
        self.decoder = Some(codec.map_err(unsupported)?);
        Ok(())
    }

    /// `decoder.decode( chunk )`: queue it.
    pub fn decode(&mut self, chunk: EncodedVideoChunk) {
        self.queue.push_back(chunk);
    }

    /// `decoder.decodeQueueSize`.
    pub fn decode_queue_size(&self) -> usize {
        self.queue.len()
    }

    /// Decode the oldest queued chunk, and on past any that are not shown;
    /// `None` once the queue is empty.
    pub fn next_frame(&mut self) -> Option<Result<VideoFrame, Error>> {
        loop {
            let chunk = self.queue.pop_front()?;
            let decoded = match &mut self.decoder {
                Some(decoder) => decoder.decode(&chunk.data),
                None => Err("the VideoDecoder is not configured".into()),
            };
            match decoded {
                Ok(None) => {}
                Ok(Some(image)) => {
                    let (width, height) = (image.width as u32, image.height as u32);
                    return Some(Ok(VideoFrame {
                        pixels: Pixels::Yuv {
                            image: Rc::new(image),
                            width,
                            height,
                        },
                        timestamp: chunk.timestamp,
                    }));
                }
                Err(reason) => return Some(Err(unsupported(reason))),
            }
        }
    }

    /// `decoder.close()`: drop the queue and the codec.
    pub fn close(&mut self) {
        *self = Self::default();
    }
}

fn unsupported(reason: String) -> Error {
    Error::UnsupportedFormat {
        what: "video stream",
        value: reason,
    }
}

/// A silent `HTMLVideoElement`.
///
/// Its clock is [`now_ms`], so under [`pin_time`](crate::testing::pin_time) a
/// playing video stands still, as three.js' e2e harness makes it do.
/// Like the element it starts paused at 0.
pub struct Video {
    path: PathBuf,
    file: Vec<u8>,
    track: VideoTrack,
    decoder: Codec,
    /// `video.loop`.
    pub looping: bool,
    /// `currentTime` when `since` was taken, or while paused.
    position: f64,
    /// [`now_ms`] when playback last started from `position`.
    since: Option<f64>,
    /// The last frame decoded and its index.
    decoded: Option<(usize, VideoFrame)>,
}

impl Video {
    /// `<video src>`: read the file and its track, and set up the decoder.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let file = crate::io::read(path)?;
        let track = if webm::is_webm(&file) {
            webm::parse(&file)
        } else {
            mp4::parse(&file)
        };
        let track = track.map_err(|reason| Error::image(path, reason))?;
        let decoder = Codec::new(&track.codec, &track.description)
            .unwrap_or_else(|| Err(format!("codec {} is not supported", track.codec)))
            .map_err(|reason| Error::image(path, reason))?;
        if track.samples.is_empty() {
            return Err(Error::image(path, "the video track has no samples"));
        }
        Ok(Self {
            path: path.to_owned(),
            file,
            track,
            decoder,
            looping: false,
            position: 0.0,
            since: None,
            decoded: None,
        })
    }

    /// `video.videoWidth`.
    pub fn video_width(&self) -> u32 {
        self.track.display_width
    }

    /// `video.videoHeight`.
    pub fn video_height(&self) -> u32 {
        self.track.display_height
    }

    /// `video.duration`, in seconds.
    pub fn duration(&self) -> f64 {
        self.track.duration
    }

    /// `video.paused`.
    pub fn paused(&self) -> bool {
        self.since.is_none()
    }

    /// `video.play()`.
    pub fn play(&mut self) {
        self.since.get_or_insert_with(now_ms);
    }

    /// `video.pause()`.
    pub fn pause(&mut self) {
        self.position = self.current_time();
        self.since = None;
    }

    /// `video.currentTime`, in seconds.
    pub fn current_time(&self) -> f64 {
        let played = self.since.map_or(0.0, |since| (now_ms() - since) / 1e3);
        let time = self.position + played;
        if time < self.track.duration {
            time
        } else if self.looping && self.track.duration > 0.0 {
            time % self.track.duration
        } else {
            self.track.duration
        }
    }

    /// `video.currentTime = seconds`.
    pub fn set_current_time(&mut self, seconds: f64) {
        self.position = seconds.clamp(0.0, self.track.duration);
        if self.since.is_some() {
            self.since = Some(now_ms());
        }
    }

    /// The index of the frame on show at `current_time`.
    fn current_index(&self) -> usize {
        let ticks = self.current_time() * f64::from(self.track.timescale);
        self.track
            .samples
            .partition_point(|sample| sample.cts as f64 <= ticks)
            .saturating_sub(1)
    }

    /// The frame on show, decoding up to it from the frame before or from the
    /// last sync sample, whichever is nearer.
    pub fn current_frame(&mut self) -> Result<VideoFrame, Error> {
        let index = self.current_index();
        if let Some((decoded, frame)) = &self.decoded {
            if *decoded == index {
                return Ok(frame.clone());
            }
        }
        let samples = &self.track.samples;
        let sync = (0..=index).rev().find(|&i| samples[i].is_sync).unwrap_or(0);
        let (start, mut frame) = match self.decoded.take() {
            Some((decoded, frame)) if (sync..index).contains(&decoded) => {
                (decoded + 1, Some(frame))
            }
            _ => (sync, None),
        };
        for sample in &samples[start..=index] {
            let decoded = self.decoder.decode(&self.file[sample.range.clone()]);
            let decoded = decoded.map_err(|reason| Error::image(&self.path, reason))?;
            // One that is not shown leaves the picture before it on show.
            if let Some(image) = decoded {
                frame = Some(VideoFrame {
                    pixels: Pixels::Yuv {
                        image: Rc::new(image),
                        width: self.track.display_width,
                        height: self.track.display_height,
                    },
                    timestamp: 1e6 * sample.cts as f64 / f64::from(self.track.timescale),
                });
            }
        }
        let frame = frame
            .ok_or_else(|| Error::image(&self.path, "the video starts with a hidden frame"))?;
        self.decoded = Some((index, frame.clone()));
        Ok(frame)
    }
}
