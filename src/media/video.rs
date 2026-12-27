//! [`Video`], [`VideoDecoder`] and what passes between them.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::h264::{Decoder, YuvImage};
use super::mp4::{self, VideoTrack};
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
    Yuv(Rc<YuvImage>),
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
            Pixels::Yuv(image) => image.width as u32,
            Pixels::Rgba { width, .. } => *width,
        }
    }

    /// `frame.displayHeight`.
    pub fn display_height(&self) -> u32 {
        match &self.pixels {
            Pixels::Yuv(image) => image.height as u32,
            Pixels::Rgba { height, .. } => *height,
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
            Pixels::Yuv(image) => yuv_to_rgba(image),
            Pixels::Rgba { data, .. } => data.to_vec(),
        }
    }
}

/// BT.601, limited range, which is what Chrome takes a standard-definition
/// stream to be when it does not say. Chroma is interpolated linearly between
/// samples that sit in the middle of their 2x2 luma block, as Chrome's
/// conversion does whatever siting the stream declares.
///
/// `tests/video_decode.rs` measures this against pixels read back from Chrome.
fn yuv_to_rgba(image: &YuvImage) -> Vec<u8> {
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

    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let (y0, y1, wy) = around(y, chroma_height);
        for (x, &(x0, x1, wx)) in columns.iter().enumerate() {
            let chroma = |plane: &[u8]| {
                let at = |x: usize, y: usize| i32::from(plane[y * chroma_width + x]);
                let sum = (4 - wy) * ((4 - wx) * at(x0, y0) + wx * at(x1, y0))
                    + wy * ((4 - wx) * at(x0, y1) + wx * at(x1, y1));
                sum as f32 / 16.0 - 128.0
            };
            let (u, v) = (chroma(&image.u), chroma(&image.v));
            let luma = (f32::from(image.y[y * width + x]) - 16.0) * (255.0 / 219.0);
            let to_byte = |value: f32| value.round().clamp(0.0, 255.0) as u8;
            out.extend_from_slice(&[
                to_byte(luma + 1.596_027 * v),
                to_byte(luma - 0.391_762 * u - 0.812_968 * v),
                to_byte(luma + 2.017_232 * u),
                255,
            ]);
        }
    }
    out
}

/// WebCodecs' `VideoDecoderConfig`.
#[derive(Clone, Debug)]
pub struct VideoDecoderConfig {
    /// The codec's RFC 6381 name, e.g. `avc1.42c014`.
    pub codec: String,
    /// The picture's width before any cropping the container asks for.
    pub coded_width: u32,
    /// The picture's height, likewise.
    pub coded_height: u32,
    /// The codec's own setup: for `avc1`, the body of the `avcC` box.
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

/// WebCodecs' `VideoDecoder`.
///
/// The browser decodes on its own thread and calls `output( frame )` when a
/// frame is ready. Here nothing runs until it is asked for:
/// [`next_frame`](Self::next_frame) decodes the oldest queued chunk and returns
/// what `output` would have been given.
#[derive(Default)]
pub struct VideoDecoder {
    decoder: Option<Decoder>,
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
        if !config.codec.starts_with("avc1.") {
            return Err(Error::UnsupportedFormat {
                what: "VideoDecoderConfig.codec",
                value: config.codec.clone(),
            });
        }
        let decoder = Decoder::new(&config.description).map_err(unsupported)?;
        self.decoder = Some(decoder);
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

    /// Decode the oldest queued chunk; `None` once the queue is empty.
    pub fn next_frame(&mut self) -> Option<Result<VideoFrame, Error>> {
        let chunk = self.queue.pop_front()?;
        let decoded = match &mut self.decoder {
            Some(decoder) => decoder.decode(&chunk.data),
            None => Err("the VideoDecoder is not configured".into()),
        };
        Some(decoded.map_err(unsupported).map(|image| VideoFrame {
            pixels: Pixels::Yuv(Rc::new(image)),
            timestamp: chunk.timestamp,
        }))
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
    decoder: Decoder,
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
        let track = mp4::parse(&file).map_err(|reason| Error::image(path, reason))?;
        let decoder =
            Decoder::new(&track.description).map_err(|reason| Error::image(path, reason))?;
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
        self.track.width
    }

    /// `video.videoHeight`.
    pub fn video_height(&self) -> u32 {
        self.track.height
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
        let start = match self.decoded.take() {
            Some((decoded, _)) if (sync..index).contains(&decoded) => decoded + 1,
            _ => sync,
        };
        let mut image = None;
        for sample in &samples[start..=index] {
            let decoded = self.decoder.decode(&self.file[sample.range.clone()]);
            image = Some(decoded.map_err(|reason| Error::image(&self.path, reason))?);
        }
        let image = image.expect("three-rs: start is never past index");
        let frame = VideoFrame {
            pixels: Pixels::Yuv(Rc::new(image)),
            timestamp: 1e6 * samples[index].cts as f64 / f64::from(self.track.timescale),
        };
        self.decoded = Some((index, frame.clone()));
        Ok(frame)
    }
}
