use super::{App, Error, Host};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;
use wgpu::CompositeAlphaMode::{Opaque, PreMultiplied};

#[wasm_bindgen]
extern "C" {
    type Context;
    #[wasm_bindgen(method, catch, js_name = getConfiguration)]
    fn configuration(this: &Context) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn configure(this: &Context, config: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method)]
    fn unconfigure(this: &Context);
}

/// A configured canvas. Keep this for a still frame, or call [Canvas::run].
pub struct Canvas {
    pub(crate) element: HtmlCanvasElement,
    pub(crate) app: Box<dyn App>,
    context: Context,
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
        if renderer.device() != &gpu.device || gpu.lost.get() {
            return Err(Error::Browser(
                "renderer needs the host's live device".into(),
            ));
        }
        let context: Context = element
            .get_context("webgpu")?
            .ok_or_else(|| Error::Browser("no WebGPU canvas context".into()))?
            .unchecked_into();
        if context.configuration()?.is_truthy() {
            return Err(Error::Browser("canvas is already configured".into()));
        }
        let surface = gpu
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(element.clone()))
            .map_err(|e| Error::Browser(e.to_string()))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let (format, color_space) = renderer
            .surface_output(&caps)
            .map_err(|e| Error::Browser(e.to_string()))?;
        let (width, height) = renderer.drawing_buffer_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, width.max(1), height.max(1))
            .ok_or_else(|| Error::Browser("no compatible canvas configuration".into()))?;
        config.format = format;
        config.color_space = color_space;
        config.alpha_mode = Opaque;
        let mut canvas = Self {
            element,
            app,
            context,
            surface,
            config,
            host,
        };
        if transparent {
            // wgpu 30's WebGPU get_capabilities lists only Opaque. Probe the actual
            // context with the same device, format and color space before opting in.
            if !caps.alpha_modes.contains(&PreMultiplied) {
                canvas.configure()?;
                let config = canvas.context.configuration()?;
                js_sys::Reflect::set(&config, &"alphaMode".into(), &"premultiplied".into())?;
                canvas.context.configure(&config)?;
                if js_sys::Reflect::get(&canvas.context.configuration()?, &"alphaMode".into())?
                    != "premultiplied"
                {
                    return Err(Error::Browser(
                        "canvas does not support premultiplied alpha".into(),
                    ));
                }
            }
            canvas.config.alpha_mode = PreMultiplied;
        }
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
        if !self.context.configuration()?.is_truthy() {
            return Err(Error::Browser("canvas configuration failed".into()));
        }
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
        self.app
            .renderer()
            .set_drawing_buffer_size(width, height, ratio);
        self.app.resize(width, height);
        if let Some((controls, _)) = self.app.controls() {
            controls.set_element_size(width, height);
        }
        (self.config.width, self.config.height) = self.app.renderer().drawing_buffer_size();
        self.configure()
    }

    /// Present a frame already rendered by the app, without advancing its clock.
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
    }
}
