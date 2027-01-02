//! Ports of `three.js/examples/jsm/modifiers/`, which build a changed copy of a
//! geometry. `CurveModifierGPU` is in
//! [`curve_modifier_gpu`](super::curve_modifier_gpu).

mod edge_split;
mod simplifier;
mod simplify;
mod tessellate;

pub use edge_split::EdgeSplitModifier;
pub use simplify::SimplifyModifier;
pub use tessellate::TessellateModifier;

use crate::core::{BufferAttribute, BufferGeometry};
use crate::Error;

/// `mergeVertices()`'s default tolerance.
const MERGE_TOLERANCE: f64 = 1e-4;

fn invalid(modifier: &'static str, reason: &str) -> Error {
    Error::InvalidGeometry {
        operation: modifier,
        reason: reason.into(),
    }
}

fn position<'a>(
    geometry: &'a BufferGeometry,
    modifier: &'static str,
) -> Result<&'a BufferAttribute, Error> {
    geometry
        .position()
        .ok_or_else(|| invalid(modifier, "the geometry has no position attribute"))
}

/// An array element as stored: a normalized integer is not divided.
fn raw_component(attribute: &BufferAttribute, index: usize, component: usize) -> f64 {
    let stride = attribute
        .data_buffer()
        .map_or(attribute.item_size, |data| data.stride());
    attribute
        .data()
        .get(attribute.offset() + index * stride + component)
}
