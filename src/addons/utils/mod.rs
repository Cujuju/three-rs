//! Ports of `three.js/examples/jsm/utils/`.

mod buffer_geometry_utils;
mod unwrap_uvs;

pub use buffer_geometry_utils::{merge_vertices, remap_attribute, RemappedBuffers};
pub use unwrap_uvs::{
    unwrap_uvs, UnwrapChart, UnwrapMode, UnwrapUvsMesh, UnwrapUvsOptions, UnwrapUvsResult,
    UnwrapWarnings,
};
