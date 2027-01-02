//! Ports of `three.js/examples/jsm/utils/`.

mod buffer_geometry_utils;
mod gutter_fill_generator;
mod impostor_atlas;
mod impostor_utils;
mod seam_stitch_generator;
mod unwrap_uvs;

pub(crate) use buffer_geometry_utils::corner_vertices;
pub use buffer_geometry_utils::{merge_vertices, remap_attribute, RemappedBuffers};
pub use gutter_fill_generator::GutterFillGenerator;
pub use impostor_atlas::{ImpostorAtlas, ImpostorAtlasOptions, ImpostorBlendNode, ImpostorViews};
pub use impostor_utils::{impostor_blend_dither, impostor_blend_linear, ImpostorBlendInputs};
pub use seam_stitch_generator::SeamStitchGenerator;
pub use unwrap_uvs::{
    unwrap_uvs, UnwrapChart, UnwrapMode, UnwrapUvsMesh, UnwrapUvsOptions, UnwrapUvsResult,
    UnwrapWarnings,
};
