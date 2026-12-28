//! Video, and a little of the 2D canvas, which three.js leaves to the browser.
//!
//! A `VideoTexture` wraps an `HTMLVideoElement` and a `VideoFrameTexture` takes
//! WebCodecs' `VideoFrame`s; three.js only uploads what they show. Outside a
//! browser something has to stand behind those names, so this module is the
//! part of them the ported pages touch: [`Video`], [`VideoDecoder`] and
//! [`VideoFrame`], over readers for MP4 and WebM and two small decoders of the
//! crate's own.
//!
//! It plays H.264 Constrained Baseline in MP4 and VP8 in WebM, without sound,
//! and refuses other streams with an error that names what it met; the module
//! comments of `h264` and `webm` have the exact limits. An application with a
//! decoder of its own does not need any of this: [`VideoFrame::from_rgba`] and
//! [`VideoFrameTexture`], or plain [`Texture::set_data`], take its pixels.
//!
//! [`Canvas2d`] and [`Path2d`] are what `webgpu_unwrap` draws its atlas with.
//!
//! [`VideoFrameTexture`]: crate::VideoFrameTexture
//! [`Texture::set_data`]: crate::Texture::set_data

mod canvas_2d;
#[doc(hidden)]
pub mod h264;
pub(crate) mod mp4;
mod video;
#[doc(hidden)]
pub mod vp8;
mod vp8_tables;
#[doc(hidden)]
pub mod webm;

pub use canvas_2d::{Canvas2d, Path2d};
pub use video::{EncodedVideoChunk, Video, VideoDecoder, VideoDecoderConfig, VideoFrame};
