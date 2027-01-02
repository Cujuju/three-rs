//! Ports of `three.js/examples/jsm/utils/`.

mod buffer_geometry_convert;
mod buffer_geometry_merge;
mod buffer_geometry_surface;
mod buffer_geometry_utils;
pub mod gaussian_splat_utils;
mod gutter_fill_generator;
mod impostor_atlas;
mod impostor_utils;
mod seam_stitch_generator;
mod unwrap_uvs;

pub use buffer_geometry_convert::{
    compute_mikktspace_tangents, deep_clone_attribute, deinterleave_attribute,
    deinterleave_geometry, estimate_bytes_used, interleave_attributes,
};
pub use buffer_geometry_merge::{
    merge_attributes, merge_geometries, merge_groups, to_triangles_draw_mode, DrawMode,
};
pub use buffer_geometry_surface::{
    compute_morphed_attributes, to_creased_normals, MorphedAttributes,
};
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

/// The error of a `BufferGeometryUtils` function.
fn invalid(reason: impl Into<String>) -> crate::Error {
    crate::Error::InvalidGeometry {
        operation: "BufferGeometryUtils",
        reason: reason.into(),
    }
}
