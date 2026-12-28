//! Ports of `three.js/examples/jsm/geometries/`.
//!
//! `BoxLineGeometry`, `RoundedBoxGeometry` and `TeapotGeometry` are in
//! [`crate::geometries`], and `TextGeometry` is
//! [`text_geometry`](super::text_geometry).

mod convex;
mod decal;
mod loft;
mod parametric;
pub mod parametric_functions;

pub use convex::convex_geometry;
pub use decal::decal_geometry;
pub use loft::{loft_geometry, LoftGeometryOptions};
pub use parametric::{parametric_geometry, parametric_geometry_default};
