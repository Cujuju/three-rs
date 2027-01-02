//! three-rs views on a page's own canvases.
//!
//! Make one `Host` per page. It owns the WebGPU device, and every view
//! shares it. `Host::attach` puts an `App` on a canvas, `Canvas::run`
//! starts its frames and input, and `View` owns the two together with
//! whatever has to load first, so that one drop undoes all of it.
//!
//! A view follows its canvas' CSS size and the screen's pixel ratio, and draws
//! only when something changed unless `Options::continuous` is set.
//!
//! The crate is empty off `wasm32`, which is why nothing above is a link.
//! `web/examples/embedded_views.rs` uses all of it.
#![cfg(target_arch = "wasm32")]

mod canvas;
mod host;
mod input;
mod running;
mod view;

use three_rs::addons::controls::OrbitControls;
use three_rs::cameras::CameraMut;
use three_rs::Renderer;
use wasm_bindgen::JsValue;

pub use canvas::Canvas;
pub use host::Host;
pub use running::Running;
pub use view::View;

/// Why a host or a view could not go on.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The browser has no WebGPU, or no adapter for it.
    NoAdapter(String),
    /// The device is gone, and every view on its host with it.
    DeviceLost(String),
    /// Anything else the browser or wgpu refused.
    Browser(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAdapter(reason) => write!(f, "WebGPU adapter unavailable: {reason}"),
            Self::DeviceLost(reason) => write!(f, "WebGPU device lost: {reason}"),
            Self::Browser(reason) => f.write_str(reason),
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

/// What a view draws. It owns its scene, its camera and a renderer from
/// [`Host::renderer`].
pub trait App: 'static {
    fn renderer(&mut self) -> &mut Renderer;

    /// The canvas has a new size, in CSS pixels. The renderer and the controls
    /// already have it; the camera does not.
    fn resize(&mut self, width: f64, height: f64);

    /// Renders one frame, and returns whether to draw another: for damping,
    /// what `OrbitControls::update` returned.
    fn frame(&mut self, timestamp_ms: f64) -> bool;

    /// Calls `visit` with the controls the canvas' input drives and the camera
    /// they turn. A view whose app does not call it listens for no input.
    fn with_controls(&mut self, _visit: &mut dyn FnMut(&mut OrbitControls, CameraMut<'_>)) {}
}

/// How [`Canvas::run`] runs a view.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct Options {
    /// The pixel ratio to draw at. `None` follows `devicePixelRatio`.
    pub pixel_ratio: Option<f64>,
    /// The most the pixel ratio may be.
    pub max_pixel_ratio: Option<f64>,
    /// Let the canvas take focus, and pan with the arrow keys while it has it.
    pub keys: bool,
    /// Draw every animation frame, whether or not anything changed.
    pub continuous: bool,
}
