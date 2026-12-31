//! Embedded WebGPU views. Create one [Host] per page, then [Host::attach]
//! a renderer from that host to each independently CSS-sized canvas.
//! [View] owns startup and teardown. See the embedded_views browser probe.
#![cfg(target_arch = "wasm32")]

mod canvas;
mod input;
mod running;

use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::rc::Rc;
use std::task::{Poll, Waker};

use three_rs::addons::controls::{OrbitCamera, OrbitControls};
use three_rs::addons::renderers::Css2DRenderer;
use three_rs::cameras::CameraMut;
use three_rs::{Renderer, RendererParameters};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::HtmlCanvasElement;

pub use canvas::Canvas;
pub use running::Running;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    NoAdapter(String),
    DeviceLost(String),
    Browser(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAdapter(s) => write!(f, "WebGPU adapter unavailable: {s}"),
            Self::DeviceLost(s) => write!(f, "WebGPU device lost: {s}"),
            Self::Browser(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for Error {}

impl From<JsValue> for Error {
    fn from(value: JsValue) -> Self {
        Self::Browser(format!("{value:?}"))
    }
}

fn window() -> Result<web_sys::Window, Error> {
    web_sys::window().ok_or_else(|| Error::Browser("no browser window".into()))
}

struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    lost: Cell<bool>,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.device.destroy();
    }
}

/// One device shared by its canvases. Drop the last host and view to release it.
#[derive(Clone)]
pub struct Host(Rc<Gpu>);

impl Host {
    /// Loss is terminal. Create a new host to recover.
    pub async fn new(on_loss: impl FnOnce(Error) + 'static) -> Result<Self, Error> {
        Self::with_parameters(RendererParameters::default(), on_loss).await
    }

    /// Set `track_timestamp` here and on each renderer that needs GPU timings.
    /// The shared device cannot gain features later.
    pub async fn with_parameters(
        parameters: RendererParameters,
        on_loss: impl FnOnce(Error) + 'static,
    ) -> Result<Self, Error> {
        let gpu = js_sys::Reflect::get(&window()?.navigator(), &"gpu".into())?;
        if gpu.is_null() || gpu.is_undefined() {
            return Err(Error::NoAdapter("navigator.gpu is undefined".into()));
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: three_rs::BACKENDS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: parameters.power_preference,
                ..Default::default()
            })
            .await
            .map_err(|e| Error::NoAdapter(e.to_string()))?;
        let (device, queue) = Renderer::request_device(&adapter, parameters)
            .await
            .map_err(|e| Error::Browser(e.to_string()))?;
        let lost = device
            .as_webgpu()
            .ok_or_else(|| Error::Browser("expected WebGPU".into()))?
            .lost();
        let host = Rc::new(Gpu {
            instance,
            adapter,
            device,
            queue,
            lost: Cell::new(false),
        });
        let weak = Rc::downgrade(&host);
        spawn_local(async move {
            let result = JsFuture::from(lost).await;
            if let Some(gpu) = weak.upgrade() {
                gpu.lost.set(true);
                let message = match result {
                    Ok(info) => format!("{:?}: {}", info.reason(), info.message()),
                    Err(e) => format!("{e:?}"),
                };
                on_loss(Error::DeviceLost(message));
            }
        });
        Ok(Self(host))
    }

    /// Register device-wide diagnostics before creating any renderer.
    pub fn device(&self) -> &wgpu::Device {
        &self.0.device
    }

    pub fn renderer(&self, parameters: RendererParameters) -> Renderer {
        let gpu = &self.0;
        Renderer::with_device(
            parameters,
            gpu.adapter.clone(),
            gpu.device.clone(),
            gpu.queue.clone(),
        )
    }

    /// For existing initializers that call Renderer::new. Adoption never spans an await.
    pub async fn initialize<T>(&self, init: impl Future<Output = T>) -> T {
        let gpu = &self.0;
        let mut init = std::pin::pin!(init);
        poll_fn(|cx| {
            three_rs::renderer::with_adopted_device(&gpu.adapter, &gpu.device, &gpu.queue, || {
                init.as_mut().poll(cx)
            })
        })
        .await
    }

    pub fn attach(
        &self,
        canvas: HtmlCanvasElement,
        app: impl App,
        transparent: bool,
    ) -> Result<Canvas, Error> {
        Canvas::new(self.clone(), canvas, Box::new(app), transparent)
    }
}

/// The app owns its scene, camera and renderer. The host sizes the renderer and
/// controls before resize. Return true from frame to request another frame.
pub trait App: 'static {
    fn renderer(&mut self) -> &mut Renderer;
    fn resize(&mut self, width: f64, height: f64);
    fn frame(&mut self, timestamp_ms: f64) -> bool;
    fn controls(&mut self) -> Option<(&mut OrbitControls, CameraMut<'_>)> {
        None
    }
    /// Override for orthographic, shared or switchable cameras.
    fn with_controls(&mut self, visit: &mut dyn FnMut(&mut OrbitControls, &mut dyn OrbitCamera)) {
        if let Some((controls, mut camera)) = self.controls() {
            visit(controls, &mut camera);
        }
    }
    /// Render labels here, after the scene. Supply a positioned canvas parent.
    fn labels(&mut self, _labels: &mut Css2DRenderer) {}
}

#[derive(Default)]
#[non_exhaustive]
pub struct Options {
    /// None tracks devicePixelRatio.
    pub pixel_ratio: Option<f64>,
    pub max_pixel_ratio: Option<f64>,
    /// Enable arrow-key panning on the focused canvas.
    pub keys: bool,
    pub continuous: bool,
    pub labels: bool,
}

type Startup = std::pin::Pin<Box<dyn Future<Output = Result<Running, Error>>>>;

struct Mount {
    startup: Option<Startup>,
    waiter: Option<Waker>,
    running: Option<Running>,
}

impl Drop for Mount {
    fn drop(&mut self) {
        if let Some(waiter) = self.waiter.take() {
            waiter.wake();
        }
    }
}

/// Disposing drops the startup future even if its current promise never settles.
pub struct View(Rc<RefCell<Mount>>);

impl View {
    pub fn mount(
        startup: impl Future<Output = Result<Running, Error>> + 'static,
        on_error: impl FnOnce(Error) + 'static,
    ) -> Self {
        let mount = Rc::new(RefCell::new(Mount {
            startup: Some(Box::pin(startup)),
            waiter: None,
            running: None,
        }));
        let weak = Rc::downgrade(&mount);
        spawn_local(async move {
            let result = poll_fn(|cx| {
                let Some(mount) = weak.upgrade() else {
                    return Poll::Ready(None);
                };
                let mut startup = mount
                    .borrow_mut()
                    .startup
                    .take()
                    .expect("three-rs-web: pending startup");
                match startup.as_mut().poll(cx) {
                    Poll::Pending => {
                        let mut state = mount.borrow_mut();
                        state.waiter = Some(cx.waker().clone());
                        state.startup = Some(startup);
                        Poll::Pending
                    }
                    Poll::Ready(result) => Poll::Ready(Some(result)),
                }
            })
            .await;
            if let (Some(mount), Some(result)) = (weak.upgrade(), result) {
                mount.borrow_mut().waiter = None;
                match result {
                    Ok(view) => mount.borrow_mut().running = Some(view),
                    Err(e) => on_error(e),
                }
            }
        });
        Self(mount)
    }

    pub fn invalidate(&self) -> Result<(), Error> {
        if let Some(view) = &self.0.borrow().running {
            view.invalidate()?;
        }
        Ok(())
    }

    /// PNG of the last rendered canvas, excluding DOM overlays.
    pub fn capture(&self) -> Result<String, Error> {
        self.0
            .borrow()
            .running
            .as_ref()
            .ok_or_else(|| Error::Browser("view is not ready".into()))?
            .capture()
    }

    pub fn dispose(self) {}
}
