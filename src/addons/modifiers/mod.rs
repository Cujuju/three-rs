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
