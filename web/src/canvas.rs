//! An app on a canvas.

use super::{App, Error, Host};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;
use wgpu::CompositeAlphaMode::{Opaque, PreMultiplied};

#[wasm_bindgen]
extern "C" {
    type Context;
    #[wasm_bindgen(method)]
    fn unconfigure(this: &Context);
}

thread_local! {
    /// A canvas has one WebGPU context, which a second view would reconfigure.
    static ATTACHED: js_sys::WeakSet = js_sys::WeakSet::new();
}

/// An app on a canvas, made by [`Host::attach`]. [`Canvas::run`] starts it; for
/// a still picture, render with [`Canvas::renderer`] and [`present`](Self::present).
/// Dropping it gives the canvas back.
pub struct Canvas {
    pub(crate) element: HtmlCanvasElement,
    pub(crate) app: Box<dyn App>,
    context: Context,
    /// The inline size and attributes to restore, once `resize` froze them.
    intrinsic: Option<(String, String, u32, u32)>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    pub(crate) host: Host,
}

impl Canvas {
    pub(crate) fn new(
        host: Host,
        element: HtmlCanvasElement,
        mut app: Box<dyn App>,
        transparent: bool,
    ) -> Result<Self, Error> {
        let gpu = &host.0;
        let renderer = app.renderer();
        if gpu.lost.get() {
            return Err(Error::DeviceLost("cannot attach".into()));
        }
        if renderer.device() != &gpu.device {
            return Err(Error::Browser(
                "renderer needs the host's live device".into(),
            ));
        }
        let context: Context = element
            .get_context("webgpu")?
            .ok_or_else(|| Error::Browser("no WebGPU canvas context".into()))?
            .unchecked_into();
        if ATTACHED.with(|set| set.has(&element)) {
            return Err(Error::Browser("canvas is already configured".into()));
        }
        let surface = gpu
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(element.clone()))
            .map_err(|e| Error::Browser(e.to_string()))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        // The renderer's canvas already holds sRGB-encoded bytes, which an
        // `-srgb` format would encode again.
        let format = caps
            .formats
            .first()
            .ok_or_else(|| Error::Browser("the canvas supports no format".into()))?
            .remove_srgb_suffix();
        let (width, height) = renderer.drawing_buffer_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, width.max(1), height.max(1))
            .ok_or_else(|| Error::Browser("no compatible canvas configuration".into()))?;
        config.format = format;
        // wgpu 30 passes PreMultiplied on to the browser but lists only Opaque
        // in the capabilities, so they are not consulted.
        config.alpha_mode = if transparent { PreMultiplied } else { Opaque };
        ATTACHED.with(|set| {
            set.add(&element);
        });
        let canvas = Self {
            element,
            app,
            context,
            surface,
            config,
            host,
            intrinsic: None,
        };
        canvas.configure()?;
        Ok(canvas)
    }

    fn configure(&self) -> Result<(), Error> {
        let device = &self.host.0.device;
        if self.config.width.max(self.config.height) > device.limits().max_texture_dimension_2d {
            return Err(Error::Browser(
                "canvas exceeds device texture limits".into(),
            ));
        }
        self.surface.configure(device, &self.config);
        Ok(())
    }

    pub(crate) fn resize(&mut self, width: f64, height: f64, ratio: f64) -> Result<(), Error> {
        let limit = f64::from(self.host.0.device.limits().max_texture_dimension_2d);
        if !ratio.is_finite()
            || (width.min(height) * ratio) < 1.0
            || (width.max(height) * ratio).floor() > limit
        {
            return Err(Error::Browser("invalid drawing buffer size".into()));
        }
        let renderer = self.app.renderer();
        renderer.set_pixel_ratio(ratio);
        renderer.set_size(width, height);
        self.app.resize(width, height);
        self.app
            .with_controls(&mut |controls, _| controls.set_element_size(width, height));
        (self.config.width, self.config.height) = self.app.renderer().drawing_buffer_size();
        let element = &self.element;
        let previous = (element.width(), element.height());
        self.configure()?;
        // configure writes width/height attributes. Freeze an intrinsic layout
        // before the next ResizeObserver delivery can multiply it by DPR again.
        if self.intrinsic.is_none()
            && (f64::from(element.client_width()) != width
                || f64::from(element.client_height()) != height)
        {
            let style = element.style();
            self.intrinsic = Some((
                style.get_property_value("width")?,
                style.get_property_value("height")?,
                previous.0,
                previous.1,
            ));
            style.set_property("width", &format!("{width}px"))?;
            style.set_property("height", &format!("{height}px"))?;
        }
        Ok(())
    }

    /// Shows the last frame the app rendered.
    pub fn present(&mut self) -> Result<(), Error> {
        if self.host.0.lost.get() {
            return Err(Error::DeviceLost("cannot present".into()));
        }
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            other => return Err(Error::Browser(format!("no canvas texture: {other:?}"))),
        };
        let view = texture.texture.create_view(&Default::default());
        let renderer = self.app.renderer();
        if !renderer.present(&view, self.config.format) {
            return Err(Error::Browser("nothing to present".into()));
        }
        renderer.queue().present(texture);
        Ok(())
    }

    /// The app's renderer.
    pub fn renderer(&mut self) -> &mut three_rs::Renderer {
        self.app.renderer()
    }

    pub(crate) fn capture(&mut self) -> Result<String, Error> {
        // The browser may discard the swap texture after compositing.
        self.present()?;
        Ok(self.element.to_data_url()?)
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.context.unconfigure();
        ATTACHED.with(|set| {
            set.delete(&self.element);
        });
        if let Some((width, height, w, h)) = self.intrinsic.take() {
            self.element.set_width(w);
            self.element.set_height(h);
            let _ = self.element.style().set_property("width", &width);
            let _ = self.element.style().set_property("height", &height);
        }
    }
}
