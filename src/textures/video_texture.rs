//! Ports of `three.js/src/textures/VideoTexture.js` and `VideoFrameTexture.js`.
//!
//! Upstream both are `Texture` subclasses. Here each owns a [`Texture`] and
//! dereferences to it, so `&video_texture` goes wherever a `&Texture` does, and
//! `Texture`'s handle clones share its pixels.
//!
//! `WebGPURenderer` draws both as an ordinary `texture_2d<f32>` filled by
//! `copyExternalImageToTexture()`: there is no external-texture path to port.

use std::cell::RefCell;
use std::ops::Deref;
use std::rc::Rc;

use super::{MinFilter, Texture};
use crate::media::{Video, VideoFrame};
use crate::Error;

/// `Texture`'s defaults with `VideoTexture`'s own: `minFilter = LinearFilter`
/// and `generateMipmaps = false`.
fn video_texture(width: u32, height: u32) -> Texture {
    let blank = vec![0; width as usize * height as usize * 4];
    let texture = Texture::new(width, height, Some(blank));
    texture.set_min_filter(MinFilter::Linear);
    texture.set_generate_mipmaps(false);
    texture
}

/// `VideoTexture`: the frame a [`Video`] is showing.
pub struct VideoTexture {
    texture: Texture,
    /// `texture.image`, shared with the page as the element is.
    video: Rc<RefCell<Video>>,
    /// The timestamp of the frame last taken.
    shown: Option<f64>,
}

impl VideoTexture {
    /// `new VideoTexture( video )`. Transparent black until the first
    /// [`update`](Self::update).
    pub fn new(video: &Rc<RefCell<Video>>) -> Self {
        let (width, height) = {
            let video = video.borrow();
            (video.video_width(), video.video_height())
        };
        Self {
            texture: video_texture(width, height),
            video: video.clone(),
            shown: None,
        }
    }

    /// `texture.update()`: take the video's frame if it is not the one the
    /// texture has. Call it once per rendered frame.
    ///
    /// The browser does this through `video.requestVideoFrameCallback()`, which
    /// the upstream constructor registers; there is no event loop here to call
    /// one, so the page does. As there, a video that has not moved on costs no
    /// upload.
    pub fn update(&mut self) -> Result<(), Error> {
        let frame = self.video.borrow_mut().current_frame()?;
        if self.shown != Some(frame.timestamp()) {
            set_image(&self.texture, &frame);
            self.shown = Some(frame.timestamp());
        }
        Ok(())
    }
}

impl Deref for VideoTexture {
    type Target = Texture;

    fn deref(&self) -> &Texture {
        &self.texture
    }
}

/// `VideoFrameTexture`: a [`VideoFrame`] at a time, handed over by the page.
pub struct VideoFrameTexture {
    texture: Texture,
}

impl Default for VideoFrameTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoFrameTexture {
    /// `new VideoFrameTexture()`. Without a frame it draws as three.js' default
    /// texture does, one transparent black texel.
    pub fn new() -> Self {
        Self {
            texture: video_texture(1, 1),
        }
    }

    /// `texture.setFrame( frame )`. The page need not close the frame before:
    /// dropping it is enough.
    pub fn set_frame(&self, frame: &VideoFrame) {
        set_image(&self.texture, frame);
    }
}

impl Deref for VideoFrameTexture {
    type Target = Texture;

    fn deref(&self) -> &Texture {
        &self.texture
    }
}

/// `texture.image = frame; texture.needsUpdate = true`.
fn set_image(texture: &Texture, frame: &VideoFrame) {
    texture.set_size(frame.display_width(), frame.display_height());
    texture.set_data(frame.to_rgba());
}
