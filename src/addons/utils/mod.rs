//! Ports of `three.js/examples/jsm/utils/`.

mod buffer_geometry_utils;
mod impostor_atlas;
mod impostor_utils;
mod unwrap_uvs;

pub use buffer_geometry_utils::{merge_vertices, remap_attribute, RemappedBuffers};
pub use impostor_atlas::{ImpostorAtlas, ImpostorAtlasOptions, ImpostorBlendNode, ImpostorViews};
pub use impostor_utils::{impostor_blend_dither, impostor_blend_linear, ImpostorBlendInputs};
pub use unwrap_uvs::{
    unwrap_uvs, UnwrapChart, UnwrapMode, UnwrapUvsMesh, UnwrapUvsOptions, UnwrapUvsResult,
    UnwrapWarnings,
};
