//! Video, which three.js leaves to the browser.
//!
//! A `VideoTexture` wraps an `HTMLVideoElement` and a `VideoFrameTexture` takes
//! WebCodecs' `VideoFrame`s; three.js only uploads what they show. Outside a
//! browser something has to stand behind those names, so this module is the
//! part of them the ported pages touch: [`Video`], [`VideoDecoder`] and
//! [`VideoFrame`], over an MP4 reader and a small H.264 decoder of the crate's
//! own.
//!
//! It plays H.264 Constrained Baseline in MP4, without sound, and refuses other
//! streams with an error that names what it met; `h264`'s module comment has
//! the exact limits. An application with a decoder of its own does not need any
//! of this: [`VideoFrame::from_rgba`] and [`VideoFrameTexture`], or plain
//! [`Texture::set_data`], take its pixels.
//!
//! [`VideoFrameTexture`]: crate::VideoFrameTexture
//! [`Texture::set_data`]: crate::Texture::set_data

#[doc(hidden)]
pub mod h264;
pub(crate) mod mp4;
mod video;

pub use video::{EncodedVideoChunk, Video, VideoDecoder, VideoDecoderConfig, VideoFrame};
