//! Ports of `three.js/src/loaders`.

mod amf_loader;
mod animation_loader;
mod buffer_geometry_loader;
mod bvh_loader;
mod byte_view;
pub mod cache;
mod collada;
mod compressed_texture_loader;
mod configured_loader;
mod cube_texture_loader;
mod data_texture_loader;
mod data_view;
mod dds_loader;
#[doc(hidden)]
pub mod draco;
mod draco_loader;
mod exr;
mod fbx;
mod font_loader;
mod gcode_loader;
mod gif;
mod gltf_loader;
mod hdr_cube_texture_loader;
mod hdr_loader;
mod ies_loader;
mod inflate;
mod js_object;
mod js_text;
mod kmz_loader;
mod ksplat_loader;
mod ktx2_loader;
mod ktx_loader;
mod loader;
pub mod loader_utils;
mod loading_manager;
mod lut_3dl_loader;
mod lut_cube_loader;
mod lut_image_loader;
mod lut_text;
mod md2_loader;
mod mdd_loader;
#[doc(hidden)]
pub mod meshopt;
mod mtl_loader;
mod nfc;
mod nfc_table;
mod nrrd_loader;
mod obj_loader;
mod pcd_loader;
mod pdb_loader;
mod ply_loader;
mod pvr_loader;
mod splat_loader;
mod spz_loader;
mod stl_loader;
mod svg;
mod tds_loader;
pub(crate) mod texture_loader;
mod tga_loader;
mod three_mf;
mod tiff;
mod ultra_hdr_loader;
mod usd;
mod vox_loader;
mod xml;
mod xyz_loader;
mod zip;

pub use amf_loader::AmfLoader;
pub use animation_loader::AnimationLoader;
pub use buffer_geometry_loader::BufferGeometryLoader;
pub use bvh_loader::{Bvh, BvhLoader};
pub use collada::{Collada, ColladaJoint, ColladaJointType, ColladaKinematics, ColladaLoader};
pub use compressed_texture_loader::{CompressedTexData, CompressedTextureLoader};
pub use configured_loader::{ConfigureLoader, ConfiguredLoader};
pub use cube_texture_loader::CubeTextureLoader;
pub use data_texture_loader::{DataTextureLoader, TexData, TexelData};
pub use dds_loader::DdsLoader;
pub use draco_loader::DracoLoader;
pub use exr::{
    ExrAttribute, ExrChannel, ExrCompression, ExrData, ExrHeader, ExrLevelMode, ExrLoader,
    ExrPixelType, ExrTexData, ExrTiles,
};
pub use fbx::{Fbx, FbxImage, FbxLoader};
pub use font_loader::{Font, FontLoader, TextDirection};
pub use gcode_loader::GCodeLoader;
pub use gltf_loader::{
    Gltf, GltfCamera, GltfImage, GltfLoader, GltfMaterial, GltfPrimitive, GltfTexture,
};
pub use hdr_cube_texture_loader::HdrCubeTextureLoader;
pub use hdr_loader::{HdrData, HdrLoader, HdrTexData};
pub use ies_loader::IesLoader;
pub use kmz_loader::KmzLoader;
pub use ksplat_loader::KsplatLoader;
pub use ktx2_loader::{
    EngineFormat, EngineType, Ktx2Class, Ktx2ColorSpace, Ktx2Loader, Ktx2Support, Ktx2Texture,
};
pub use ktx_loader::KtxLoader;
pub use loader::{Loader, LoaderBase, DEFAULT_MATERIAL_NAME};
pub use loading_manager::{
    default_loading_manager, AbortController, AbortSignal, HandlerId, LoadingManager,
};
pub use lut_3dl_loader::{Lut3dl, Lut3dlLoader};
pub use lut_cube_loader::{LutCube, LutCubeLoader};
pub use lut_image_loader::{LutImage, LutImageLoader};
pub use md2_loader::{Md2, Md2Loader};
pub use mdd_loader::{Mdd, MddLoader};
pub use mtl_loader::{MaterialCreator, MtlLoader, MtlMaterialOptions};
pub use nrrd_loader::{Nrrd, NrrdHeader, NrrdLoader};
pub use obj_loader::{Obj, ObjLoader, ObjMaterialsLoader};
pub use pcd_loader::PcdLoader;
pub use pdb_loader::{Pdb, PdbAtom, PdbLoader};
pub use ply_loader::PlyLoader;
pub use pvr_loader::PvrLoader;
pub use splat_loader::SplatLoader;
pub use spz_loader::SpzLoader;
pub use stl_loader::{Stl, StlLoader};
pub use svg::{
    points_to_stroke, points_to_stroke_with_buffers, StrokeBuffers, StrokeLineCap, StrokeLineJoin,
    StrokeStyle, Svg, SvgGradient, SvgGradientKind, SvgGradientUnits, SvgLoader, SvgPath,
    SvgSpreadMethod, SvgStop, SvgStyle, SvgUnit, DEFAULT_ARC_DIVISIONS, DEFAULT_MIN_DISTANCE,
};
pub use tds_loader::TdsLoader;
pub use texture_loader::TextureLoader;
pub use tga_loader::{TgaLoader, TgaTexData};
pub use three_mf::{ThreeMfExtension, ThreeMfLoader, ThreeMfMesh};
pub use tiff::{TiffLoader, TiffTexData};
pub use ultra_hdr_loader::{UltraHdrData, UltraHdrLoader, UltraHdrMetadata, UltraHdrTexData};
#[allow(deprecated)]
pub use usd::{Usd, UsdLoader, UsdzLoader};
pub use vox_loader::{build_data_3d_texture, build_mesh, Vox, VoxChunk, VoxLoader};
pub use xml::{XmlAttribute, XmlElement, XmlNode};
pub use xyz_loader::XyzLoader;

/// The most a decoded image may take: 16384x8192 texels of four floats, as wide
/// as common adapters allow, or what an allocation can be on a 32-bit target.
/// A damaged header can ask for far more.
const MAX_DECODED_BYTES: usize = {
    const LARGEST_IMAGE: usize = 1 << 31;
    const LARGEST_ALLOCATION: usize = isize::MAX as usize;
    if LARGEST_IMAGE < LARGEST_ALLOCATION {
        LARGEST_IMAGE
    } else {
        LARGEST_ALLOCATION
    }
};

/// A buffer whose length is the product of `sizes`, or `None` if it would pass
/// [`MAX_DECODED_BYTES`] or there is no memory for it.
fn image_buffer<T: Clone>(sizes: &[usize], fill: T) -> Option<Vec<T>> {
    let length = sizes
        .iter()
        .try_fold(1usize, |product, size| product.checked_mul(*size))?;
    let bytes = length.checked_mul(size_of::<T>())?;
    let mut buffer = Vec::new();
    if bytes > MAX_DECODED_BYTES || buffer.try_reserve_exact(length).is_err() {
        return None;
    }
    buffer.resize(length, fill);
    Some(buffer)
}

/// Padded blocks and intermediate streams must fit the same byte budget as images.
fn decoded_limit<T>(values: usize) -> usize {
    values.min(MAX_DECODED_BYTES / size_of::<T>())
}

/// Makes room in a decoder's output for `count` more values. `false` if that
/// would exceed either limit or there is no memory for them.
fn reserve_within<T>(out: &mut Vec<T>, count: usize, limit: usize) -> bool {
    let limit = decoded_limit::<T>(limit);
    let Some(length) = out.len().checked_add(count).filter(|l| *l <= limit) else {
        return false;
    };
    if length <= out.capacity() {
        return true;
    }
    // Doubling, but never past the limit.
    let capacity = out.capacity().saturating_mul(2).clamp(length, limit);
    out.try_reserve_exact(capacity - out.len()).is_ok()
}

use std::path::Path;

use crate::error::Error;

/// `FileLoader`'s `text` response: UTF-8 with replacement characters for what
/// is not, less a byte order mark.
fn read_text(path: &Path) -> Result<String, Error> {
    let text = String::from_utf8_lossy(&crate::io::read(path)?).into_owned();
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}
