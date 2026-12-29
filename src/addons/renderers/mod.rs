//! Host-neutral CSS2D projection and optional retained label presentation.
//! On wasm32 use `Css2DRenderer::with_dom_element` and `Css2DObject::with_html_element`.

#[cfg(target_arch = "wasm32")]
mod css2d_dom;
mod css2d_element;
mod css2d_renderer;

pub(crate) use css2d_element::detach_subtree;
pub use css2d_element::{Css2DBinding, Css2DElement, Css2DHook};
pub use css2d_renderer::{Css2DLabel, Css2DObject, Css2DRenderer};
