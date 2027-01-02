//! Ports of `three.js/examples/jsm/geometries/`.
//!
//! `BoxLineGeometry`, `RoundedBoxGeometry` and `TeapotGeometry` are in
//! [`crate::geometries`]; `LoftGeometry` is
//! [`loft_geometry`](super::loft_geometry) and `TextGeometry` is
//! [`text_geometry`](super::text_geometry).

mod convex;
mod decal;
mod parametric;
pub mod parametric_functions;

pub use convex::convex_geometry;
pub use decal::decal_geometry;
pub use parametric::{parametric_geometry, parametric_geometry_default};

use crate::math::Vector3;

/// Appends `v` as three `f32`s, as `Float32BufferAttribute` narrows them.
fn push_vector3(array: &mut Vec<f32>, v: &Vector3) {
    array.extend(v.to_array().map(|c| c as f32));
}
