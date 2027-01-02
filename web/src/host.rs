//! The device a page's views share.

use std::cell::Cell;
use std::rc::Rc;

use three_rs::{Renderer, RendererParameters};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::HtmlCanvasElement;

use super::{window, App, Canvas, Error};

pub(crate) struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub lost: Cell<bool>,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // The browser frees GPU memory at its next collection otherwise.
        self.device.destroy();
    }
}

/// One WebGPU device, shared by every view made from it. Dropping the last
/// clone and the last view destroys it.
#[derive(Clone)]
pub struct Host(pub(crate) Rc<Gpu>);

impl Host {
    /// Asks the browser for an adapter and a device.
    ///
    /// `on_loss` runs if the device is lost while the host is alive. A lost
    /// host stays lost: make a new one, and new views on it.
    pub async fn new(on_loss: impl FnOnce(Error) + 'static) -> Result<Self, Error> {
        let gpu = js_sys::Reflect::get(&window()?.navigator(), &"gpu".into())?;
        if gpu.is_null() || gpu.is_undefined() {
            return Err(Error::NoAdapter("navigator.gpu is undefined".into()));
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: three_rs::BACKENDS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .map_err(|error| Error::NoAdapter(error.to_string()))?;
        let (device, queue) = Renderer::request_device(&adapter)
            .await
            .map_err(|error| Error::Browser(error.to_string()))?;
        let loss = device
            .as_webgpu()
            .ok_or_else(|| Error::Browser("the device is not the browser's".into()))?
            .lost();
        let gpu = Rc::new(Gpu {
            instance,
            adapter,
            device,
            queue,
            lost: Cell::new(false),
        });
        let weak = Rc::downgrade(&gpu);
        spawn_local(async move {
            let result = JsFuture::from(loss).await;
            if let Some(gpu) = weak.upgrade() {
                gpu.lost.set(true);
                on_loss(Error::DeviceLost(match result {
                    Ok(info) => format!("{:?}: {}", info.reason(), info.message()),
                    Err(error) => format!("{error:?}"),
                }));
            }
        });
        Ok(Self(gpu))
    }

    /// The shared device, for resources and error callbacks of the page's own.
    pub fn device(&self) -> &wgpu::Device {
        &self.0.device
    }

    /// A renderer on the shared device, for one [`App`].
    pub fn renderer(&self, parameters: RendererParameters) -> Renderer {
        let gpu = &self.0;
        Renderer::with_device(
            parameters,
            gpu.adapter.clone(),
            gpu.device.clone(),
            gpu.queue.clone(),
        )
    }

    /// Puts `app` on `canvas`. With `transparent` the page shows through
    /// wherever the frame's alpha is below 1; without it alpha is ignored.
    ///
    /// Fails if the app's renderer is not from this host, or the canvas
    /// already has a view or another kind of context.
    pub fn attach(
        &self,
        canvas: HtmlCanvasElement,
        app: impl App,
        transparent: bool,
    ) -> Result<Canvas, Error> {
        Canvas::new(self.clone(), canvas, Box::new(app), transparent)
    }
}
