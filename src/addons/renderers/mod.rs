//! Ports of `three.js/examples/jsm/renderers/`.
//!
//! [`Css2DRenderer`] and [`Css2DObject`] port the math, visibility and stacking
//! order of `CSS2DRenderer.js` without assuming a DOM or text renderer: each
//! [`Css2DRenderer::render`] call returns a [`Css2DLabel`] per label object in
//! the scene graph, and the host draws the visible labels with whatever UI
//! toolkit it uses.

mod css2d_renderer;

pub use css2d_renderer::{Css2DLabel, Css2DObject, Css2DRenderer};
