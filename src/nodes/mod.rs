//! Port of `three.js/src/nodes/` — the node system the WebGPU renderer builds
//! every material through. See `docs/nodes.md`.

pub(crate) mod alpha_hash;
pub mod batch;
pub mod builder;
pub mod clipping;
pub mod code;
pub mod display;
pub(crate) mod frame;
pub mod lighting;
pub mod materialx;
pub mod morph;
pub(crate) mod mrt;
pub mod node;
pub mod pmrem_node;
pub mod pmrem_utils;
mod rect_area_light;
pub(crate) mod reference;
pub mod reflector_node;
pub mod skinning;
pub mod tsl;
pub mod velocity;
pub mod wgsl;

pub use builder::{
    compute_dispatch, BindingDesc, ComputeFlow, ComputeProgram, MaterialFlow, NodeBuilder,
    NodeProgram, Stage as NodeShaderStage, UniformMember, Visibility,
};
pub(crate) use frame::UpdateNode;
pub use frame::{NodeFrameState, NodeUpdate, NodeUpdateType, UpdateReference};
pub use lighting::{LightRef, LightsNode};
pub use mrt::{get_texture_index, mrt, MrtNode};
pub use node::{
    BufferSource, ContextValue, CustomNode, DebugCallback, DebugInfo, Node, NodeFrame,
    NodeOverride, NodeRef, Object3DScope, StorageAccess, TextureSource, Type, UniformGroup,
    UniformGroupNode, UniformSource, UpdateType,
};
pub use rect_area_light::RectAreaLightNode;
pub use reference::{ReferenceObject, ReferenceValue, RendererProperty};
