//! The browser's half of `new CanvasTexture( canvas )`, `new VideoTexture(
//! video )` and `new Texture( image )`: an image the page holds rather than
//! bytes, copied by `GPUQueue.copyExternalImageToTexture()`.

use js_sys::wasm_bindgen::{JsCast, JsValue};
use js_sys::{Function, Object, Reflect};

use super::{MinFilter, Texture, PLACEHOLDER_SIZE};

impl Texture {
    /// `new CanvasTexture( canvas )`, `new VideoTexture( video )`, `new
    /// VideoFrameTexture()` or `new Texture( image )`: a texture over an image
    /// the browser holds, copied on the GPU timeline without its pixels
    /// passing through wasm. `wasm32` only.
    ///
    /// A video or a `VideoFrame` starts with three's `VideoTexture` settings,
    /// no mipmaps and a linear `min_filter`; the rest with `Texture`'s. Set
    /// `ColorSpace::Srgb` for anything that is a picture.
    ///
    /// The source is not polled. Call
    /// [`set_needs_update`](Self::set_needs_update) when a canvas was redrawn
    /// or a video has a new frame. A source of another size gets a new GPU
    /// texture then, where three.js asks for `dispose()` first.
    ///
    /// A source with nothing to copy (a video that is loading or seeking, an
    /// image that is not complete, a closed frame, a canvas that is empty,
    /// tainted or has no context) leaves the last copy in place, or a
    /// transparent texel where there is none. A copy the browser refuses is
    /// logged once per version.
    pub fn from_external_image(source: wgpu::ExternalImageSource) -> Self {
        let is_video = matches!(
            source,
            wgpu::ExternalImageSource::HTMLVideoElement(_)
                | wgpu::ExternalImageSource::VideoFrame(_)
        );
        let (width, height) = ready_size(&source).unwrap_or(PLACEHOLDER_SIZE);
        let texture = Self::new(width, height, None);
        {
            let mut inner = texture.borrow_mut_inner();
            if is_video {
                inner.generate_mipmaps = false;
                inner.min_filter = MinFilter::Linear;
            }
            inner.external_image = Some(source);
        }
        texture
    }

    /// `texture.image = source; texture.needsUpdate = true`, which is also
    /// `VideoFrameTexture.setFrame( frame )`.
    ///
    /// Panics on a texture the renderer does not own, as
    /// [`set_data`](Self::set_data) does.
    pub fn set_external_image(&self, source: wgpu::ExternalImageSource) {
        let mut inner = self.borrow_mut_inner();
        assert!(
            inner.own_gpu,
            "three-rs: set_external_image on a texture the renderer does not own \
             (an external texture, or a render target's)"
        );
        // Otherwise the size stays that of the copy that stays on screen.
        if let Some((width, height)) = ready_size(&source) {
            inner.width = width;
            inner.height = height;
        }
        inner.data = None;
        inner.mipmaps.clear();
        inner.external_image = Some(source);
        inner.version += 1;
    }
}

/// The size of `source`, or `None` while it has no pixels to copy.
pub(crate) fn ready_size(source: &wgpu::ExternalImageSource) -> Option<(u32, u32)> {
    use wgpu::ExternalImageSource as Source;
    let (width, height) = match source {
        Source::HTMLVideoElement(video) => {
            if video.ready_state() < web_sys::HtmlMediaElement::HAVE_CURRENT_DATA {
                return None;
            }
            (video.video_width(), video.video_height())
        }
        Source::HTMLImageElement(image) => {
            if !image.complete() {
                return None;
            }
            (image.natural_width(), image.natural_height())
        }
        Source::VideoFrame(frame) => {
            // A closed frame keeps its display size.
            if frame.coded_width() == 0 || frame.coded_height() == 0 {
                return None;
            }
            (frame.display_width(), frame.display_height())
        }
        Source::HTMLCanvasElement(canvas) => (canvas.width(), canvas.height()),
        Source::OffscreenCanvas(canvas) => (canvas.width(), canvas.height()),
        Source::ImageBitmap(bitmap) => (bitmap.width(), bitmap.height()),
        Source::ImageData(data) => (data.width(), data.height()),
    };
    (width > 0 && height > 0).then_some((width, height))
}

/// `device.queue.copyExternalImageToTexture( { source, flipY }, { texture,
/// premultipliedAlpha }, size )`, into level 0. Whether it copied.
///
/// wgpu's own call panics on an exception, which a tainted canvas throws, so
/// this one goes to the JS queue and logs it.
pub(crate) fn copy(queue: &wgpu::Queue, gpu: &wgpu::Texture, texture: &Texture) -> bool {
    match try_copy(queue, gpu, texture) {
        Ok(()) => true,
        Err(error) => {
            let id = texture.id();
            let message =
                format!("three-rs: texture {id}: copyExternalImageToTexture failed: {error:?}");
            web_sys::console::warn_1(&JsValue::from_str(&message));
            false
        }
    }
}

fn try_copy(queue: &wgpu::Queue, gpu: &wgpu::Texture, texture: &Texture) -> Result<(), JsValue> {
    let inner = texture.borrow();
    let source: &Object = inner
        .external_image
        .as_ref()
        .expect("three-rs: the texture has an external image");
    let queue: &JsValue = queue
        .as_webgpu()
        .expect("three-rs: a browser's queue is WebGPU's")
        .as_ref();
    let gpu: &JsValue = gpu
        .as_webgpu()
        .expect("three-rs: a browser's texture is WebGPU's")
        .as_ref();

    let from = object(&[("source", source), ("flipY", &inner.flip_y.into())])?;
    let premultiplied = inner.premultiply_alpha.into();
    let to = object(&[("texture", gpu), ("premultipliedAlpha", &premultiplied)])?;
    let size = object(&[
        ("width", &inner.width.into()),
        ("height", &inner.height.into()),
    ])?;
    let copy: Function = Reflect::get(queue, &"copyExternalImageToTexture".into())?.dyn_into()?;
    copy.call3(queue, &from, &to, &size)?;
    Ok(())
}

fn object(fields: &[(&str, &JsValue)]) -> Result<Object, JsValue> {
    let object = Object::new();
    for (name, value) in fields {
        Reflect::set(&object, &JsValue::from_str(name), value)?;
    }
    Ok(object)
}
