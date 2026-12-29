//! Port of `three.js/examples/jsm/loaders/GLTFLoader.js` — the data half.
//!
//! Synchronous and `Result`-based rather than promise-based: `GLTFParser`'s
//! dependency graph is a `Promise.all` fan-out only because XHR is async, and
//! nothing here is. The traversal order is the same, so names and indices come
//! out the same.
//!
//! What is ported: GLB container, buffers/bufferViews/accessors (every component
//! type, `normalized`, `byteStride`, `sparse`), meshes/primitives into
//! [`BufferGeometry`] with three.js' attribute renaming, nodes into the
//! `Object3D` tree, skins into [`Skeleton`], animations into [`AnimationClip`],
//! perspective and orthographic cameras into [`GltfCamera`] (on
//! [`Gltf::cameras`] and as camera nodes in the scene graph), and punctual
//! lights via `KHR_lights_punctual` (point, spot and directional lights, with
//! directional/spot targets attached as `(0, 0, -1)` children). Each
//! primitive's material is built as `GLTFParser.loadMaterial` builds it
//! (standard, physical or basic), and the parsed records stay on [`Gltf`] as
//! [`GltfMaterial`], [`GltfTexture`] and [`GltfImage`].
//!
//! `KHR_draco_mesh_compression` primitives are decoded by
//! [`draco`](crate::loaders::draco), to the typed arrays `DRACOLoader`
//! produces. `EXT_meshopt_compression` and `KHR_meshopt_compression`
//! bufferViews are decoded by [`meshopt`](crate::loaders::meshopt) when first read, as
//! `GLTFMeshoptCompression.loadBufferView` does, and `KHR_mesh_quantization`
//! needs nothing beyond the accessor reading above: every component type is
//! read and `normalized` applied, and this crate widens attributes to `f32`
//! anyway.
//!
//! A material with `KHR_materials_unlit` is a basic material, as
//! `GLTFMaterialsUnlitExtension` makes it a `MeshBasicMaterial`. It reads
//! `baseColorFactor`, `baseColorTexture` (as an sRGB `map`), `doubleSided` and
//! `alphaMode`, and nothing else. `webgpu_postprocessing_retro`'s
//! `coffeeMug.glb` is one.
//!
//! The PBR material extensions `KHR_materials_anisotropy`, `_clearcoat`,
//! `_diffuse_roughness`, `_dispersion`, `_emissive_strength`, `_ior`, `_iridescence`,
//! `_sheen`, `_specular`, `_transmission` and `_volume` are read into
//! [`GltfMaterial`] and onto the built material, as three's
//! `GLTFMaterials*Extension.extendMaterialParams` do. `KHR_texture_transform`
//! is read on every texture reference ([`GltfTextureRef`]),
//! `EXT_texture_webp` images are decoded (see `load_textures`), and
//! `KHR_texture_basisu` textures are transcoded by [`Ktx2Loader`]; see
//! [`GltfLoader::load_with_ktx2`] for which one.
//!
//! `primitive.mode` picks the object, as in `loadMesh`: [`Mesh`],
//! [`SkinnedMesh`], [`Line`] or [`Points`], strips and fans becoming triangle
//! lists. Primitives with the same accessors share one geometry, and nodes
//! naming one mesh, camera or light are clones of it. A node with
//! `EXT_mesh_gpu_instancing` holds [`InstancedMesh`]es, and
//! `EXT_materials_bump` fills `bump_map` and `bump_scale`.
//! `extras.pivot` restores the pivot of a `GLTFExporter` container.
//!
//! `SUPPORTED_EXTENSIONS` lists every extension above. A file that names any
//! other in `extensionsRequired` is refused with
//! [`GltfError::UnsupportedRequiredExtension`], where three only warns; one
//! that merely uses it loads without it, and unknown extensions on the root,
//! scenes and nodes are stored in `user_data["gltfExtensions"]` as in three.
//!
//! Not ported: `EXT_texture_avif`.

use std::cell::{OnceCell, RefCell};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::Value;

use super::loader::{path_url, LoaderBase, ParseFailure};
use super::loader_utils::ignores_base;
use crate::addons::buffer_geometry_utils::{to_triangles_draw_mode, DrawMode};
use crate::addons::skeleton_utils::rebind_cloned_skins;
use crate::animation::property_binding::sanitize_node_name;
use crate::animation::{AnimationClip, InterpolationMode, KeyframeTrack, SceneResolver};
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::{BufferAttribute, BufferGeometry, Index, Object3D, ObjectRef};
use crate::error::{Error, GltfError};
use crate::lights::{DirectionalLight, PointLight, SpotLight};
use crate::loaders::draco::{
    self, DracoArray, DracoArrayType, DracoAttribute, DracoPrimitive, Request as DracoRequest,
};
use crate::loaders::meshopt::{self, Filter as MeshoptFilter, Mode as MeshoptMode};
use crate::loaders::{Ktx2Loader, TextureLoader};
use crate::materials::{MaterialKind, MeshBasicNodeMaterial, Side};
use crate::math::{Color, ColorSpace, Matrix4, Quaternion, Vector2, Vector3, RAD2DEG};
use crate::objects::{
    normalize_geometry_skin_weights, Bone, Group, InstancedBufferAttribute, InstancedMesh, Line,
    Mesh, Payload, Points, Skeleton, SkinnedMesh,
};
use crate::textures::{MinFilter, Texture, TextureFilter, Wrapping};

/// Default perspective `aspectRatio` when glTF omits or zeroes it (`params.aspectRatio || 1`).
const DEFAULT_PERSPECTIVE_ASPECT: f64 = 1.0;
/// Default perspective `znear` when glTF omits or zeroes it (`params.znear || 1`).
const DEFAULT_PERSPECTIVE_ZNEAR: f64 = 1.0;
/// Default perspective `zfar` when glTF omits or zeroes it (`params.zfar || 2e6`).
const DEFAULT_PERSPECTIVE_ZFAR: f64 = 2e6;
/// Default `KHR_lights_punctual` spot `outerConeAngle` (`Math.PI / 4.0`).
const DEFAULT_SPOT_OUTER_CONE_ANGLE: f64 = std::f64::consts::FRAC_PI_4;
/// Local Z offset of a glTF directional/spot light's target child (`(0, 0, -1)`).
const LIGHT_TARGET_LOCAL_Z: f64 = -1.0;

/// The targets `addMorphTargets` reads; three.js has no morph tangents.
const MORPH_SEMANTICS: [&str; 3] = ["POSITION", "NORMAL", "COLOR_0"];

// `WEBGL_FILTERS` and `WEBGL_WRAPPINGS`' keys.
const GL_NEAREST: u64 = 9728;
const GL_LINEAR: u64 = 9729;
const GL_NEAREST_MIPMAP_NEAREST: u64 = 9984;
const GL_LINEAR_MIPMAP_NEAREST: u64 = 9985;
const GL_NEAREST_MIPMAP_LINEAR: u64 = 9986;
const GL_CLAMP_TO_EDGE: u64 = 33071;
const GL_MIRRORED_REPEAT: u64 = 33648;

/// `WEBGL_CONSTANTS` component types and `WEBGL_COMPONENT_TYPES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ComponentType {
    /// `5120` — `Int8Array`.
    Byte,
    /// `5121` — `Uint8Array`.
    UnsignedByte,
    /// `5122` — `Int16Array`.
    Short,
    /// `5123` — `Uint16Array`.
    UnsignedShort,
    /// `5125` — `Uint32Array`.
    UnsignedInt,
    /// `5126` — `Float32Array`.
    Float,
}

impl ComponentType {
    fn from_gl(value: i64) -> Result<Self, Error> {
        Ok(match value {
            5120 => Self::Byte,
            5121 => Self::UnsignedByte,
            5122 => Self::Short,
            5123 => Self::UnsignedShort,
            5125 => Self::UnsignedInt,
            5126 => Self::Float,
            other => return Err(GltfError::UnsupportedComponentType(other).into()),
        })
    }

    /// `BYTES_PER_ELEMENT`.
    pub fn byte_size(self) -> usize {
        match self {
            Self::Byte | Self::UnsignedByte => 1,
            Self::Short | Self::UnsignedShort => 2,
            Self::UnsignedInt | Self::Float => 4,
        }
    }

    /// The `normalized` divisor from `GLTFLoader`'s `getNormalizedComponentScale`.
    fn normalized_scale(self) -> f64 {
        match self {
            Self::Byte => 1.0 / 127.0,
            Self::UnsignedByte => 1.0 / 255.0,
            Self::Short => 1.0 / 32767.0,
            Self::UnsignedShort => 1.0 / 65535.0,
            // `THREE.GLTFLoader: Unsupported normalized accessor component type.`
            Self::UnsignedInt | Self::Float => 1.0,
        }
    }

    fn read(self, bytes: &[u8]) -> f64 {
        match self {
            Self::Byte => bytes[0] as i8 as f64,
            Self::UnsignedByte => bytes[0] as f64,
            Self::Short => i16::from_le_bytes([bytes[0], bytes[1]]) as f64,
            Self::UnsignedShort => u16::from_le_bytes([bytes[0], bytes[1]]) as f64,
            Self::UnsignedInt => {
                u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
            }
            Self::Float => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64,
        }
    }
}

/// `WEBGL_TYPE_SIZES`.
fn type_size(name: &str) -> Result<usize, Error> {
    Ok(match name {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        other => return Err(GltfError::UnsupportedAccessorType(other.to_string()).into()),
    })
}

/// `ATTRIBUTES` — glTF semantic to three.js attribute name. An unlisted
/// semantic falls through to its lowercased name, as in `GLTFLoader`.
fn attribute_name(semantic: &str) -> String {
    match semantic {
        "POSITION" => "position".into(),
        "NORMAL" => "normal".into(),
        "TANGENT" => "tangent".into(),
        "TEXCOORD_0" => "uv".into(),
        "TEXCOORD_1" => "uv1".into(),
        "TEXCOORD_2" => "uv2".into(),
        "TEXCOORD_3" => "uv3".into(),
        "COLOR_0" => "color".into(),
        "WEIGHTS_0" => "skinWeight".into(),
        "JOINTS_0" => "skinIndex".into(),
        other => other.to_lowercase(),
    }
}

/// `PATH_PROPERTIES` — glTF animation target path to three.js property name.
fn path_property(path: &str) -> Option<&'static str> {
    match path {
        "scale" => Some("scale"),
        "translation" => Some("position"),
        "rotation" => Some("quaternion"),
        "weights" => Some("morphTargetInfluences"),
        _ => None,
    }
}

/// The PBR half of a glTF material, kept as data until the crate has material
/// types. Field names follow `materials[ i ]` in the glTF JSON.
#[derive(Clone, Debug, Default)]
pub struct GltfMaterial {
    /// `materials[ i ].name`.
    pub name: String,
    /// `pbrMetallicRoughness.baseColorFactor`, defaulting to `[1,1,1,1]`.
    pub base_color_factor: [f64; 4],
    /// `pbrMetallicRoughness.baseColorTexture.index`.
    pub base_color_texture: Option<GltfTextureRef>,
    /// `pbrMetallicRoughness.metallicFactor`, defaulting to 1.
    pub metallic_factor: f64,
    /// `pbrMetallicRoughness.roughnessFactor`, defaulting to 1.
    pub roughness_factor: f64,
    /// `pbrMetallicRoughness.metallicRoughnessTexture`.
    pub metallic_roughness_texture: Option<GltfTextureRef>,
    /// `normalTexture`.
    pub normal_texture: Option<GltfTextureRef>,
    /// `normalTexture.scale`, defaulting to 1.
    pub normal_scale: f64,
    /// `occlusionTexture`.
    pub occlusion_texture: Option<GltfTextureRef>,
    /// `occlusionTexture.strength`, `None` when absent (three then leaves
    /// `aoMapIntensity` at the material's default of 1).
    pub occlusion_strength: Option<f64>,
    /// `emissiveTexture`.
    pub emissive_texture: Option<GltfTextureRef>,
    /// `emissiveFactor`, defaulting to `[0,0,0]`.
    pub emissive_factor: [f64; 3],
    /// `'OPAQUE'` / `'MASK'` / `'BLEND'`.
    pub alpha_mode: String,
    /// `alphaCutoff`, defaulting to 0.5.
    pub alpha_cutoff: f64,
    /// `doubleSided`.
    pub double_sided: bool,
    /// Extension names present on this material, so the rung worker can see what
    /// it is missing.
    pub extensions: Vec<String>,
    /// `KHR_materials_ior.ior`, defaulting to three.js' `1.5` when the
    /// extension is absent — its presence is what promotes the material to a
    /// `MeshPhysicalMaterial`.
    pub ior: Option<f64>,
    /// `KHR_materials_specular.specularFactor` (default 1).
    pub specular_factor: Option<f64>,
    /// `KHR_materials_specular.specularTexture`.
    pub specular_texture: Option<GltfTextureRef>,
    /// `KHR_materials_specular.specularColorFactor` (default `[1,1,1]`).
    pub specular_color_factor: [f64; 3],
    /// `KHR_materials_specular.specularColorTexture`.
    pub specular_color_texture: Option<GltfTextureRef>,
    /// `KHR_materials_sheen.sheenColorFactor` and `.sheenRoughnessFactor`.
    /// `Some` is the extension being present at all, which is what
    /// `GLTFMaterialsSheenExtension.getMaterialType()` promotes the material to
    /// a `MeshPhysicalMaterial` for — and what sets `sheen = 1`, since glTF has
    /// no intensity of its own.
    pub sheen: Option<GltfSheen>,
    /// `KHR_materials_sheen.sheenColorTexture`.
    pub sheen_color_texture: Option<GltfTextureRef>,
    /// `KHR_materials_sheen.sheenRoughnessTexture`.
    pub sheen_roughness_texture: Option<GltfTextureRef>,
    /// `KHR_materials_diffuse_roughness.diffuseRoughnessFactor` (default 0).
    /// `Some` is the extension being present, which promotes the material to
    /// a `MeshPhysicalMaterial` even at a factor of 0.
    pub diffuse_roughness_factor: Option<f64>,
    /// `KHR_materials_diffuse_roughness.diffuseRoughnessTexture`.
    pub diffuse_roughness_texture: Option<GltfTextureRef>,
    /// `KHR_materials_dispersion.dispersion`. An empty extension selects a physical material with zero dispersion.
    pub dispersion: Option<f64>,
    /// `KHR_materials_emissive_strength.emissiveStrength` (default 1), which
    /// three assigns straight to `material.emissiveIntensity`.
    pub emissive_strength: Option<f64>,
    /// `KHR_materials_anisotropy`: `anisotropyStrength` (default 0),
    /// `anisotropyRotation` (default 0, radians) and `anisotropyTexture`.
    pub anisotropy_strength: Option<f64>,
    /// `KHR_materials_anisotropy.anisotropyRotation`, radians, default 0.
    pub anisotropy_rotation: f64,
    /// `KHR_materials_anisotropy.anisotropyTexture`.
    pub anisotropy_texture: Option<GltfTextureRef>,
    /// `EXT_materials_bump.bumpFactor` (default 1). `Some` is the extension
    /// being present, which promotes the material to a `MeshPhysicalMaterial`.
    pub bump_factor: Option<f64>,
    /// `EXT_materials_bump.bumpTexture`, a height map.
    pub bump_texture: Option<GltfTextureRef>,
    /// `KHR_materials_iridescence`: `iridescenceFactor` (default 0),
    /// `iridescenceIor` (default 1.3) and the two ends of
    /// `iridescenceThicknessRange` (`[ 100, 400 ]` unless the extension names
    /// them).
    pub iridescence: Option<GltfIridescence>,
    /// `KHR_materials_iridescence.iridescenceTexture`, retained for explicit material references.
    pub iridescence_texture: Option<GltfTextureRef>,
    /// `KHR_materials_iridescence.iridescenceThicknessTexture`, a data map
    /// (G = thickness between the range's two ends).
    pub iridescence_thickness_texture: Option<GltfTextureRef>,
    /// `KHR_materials_clearcoat`: `clearcoatFactor` (default 0),
    /// `clearcoatRoughnessFactor` (default 0), `clearcoatTexture`,
    /// `clearcoatRoughnessTexture` and `clearcoatNormalTexture` with its
    /// `scale`.
    pub clearcoat_factor: Option<f64>,
    /// `KHR_materials_clearcoat.clearcoatRoughnessFactor`, default 0.
    pub clearcoat_roughness_factor: f64,
    /// `KHR_materials_clearcoat.clearcoatTexture`.
    pub clearcoat_texture: Option<GltfTextureRef>,
    /// `KHR_materials_clearcoat.clearcoatRoughnessTexture`.
    pub clearcoat_roughness_texture: Option<GltfTextureRef>,
    /// `KHR_materials_clearcoat.clearcoatNormalTexture`.
    pub clearcoat_normal_texture: Option<GltfTextureRef>,
    /// `KHR_materials_clearcoat.clearcoatNormalTexture.scale`, default 1.
    pub clearcoat_normal_scale: f64,
    /// `KHR_materials_transmission.transmissionFactor` (default 0).
    pub transmission_factor: Option<f64>,
    /// `KHR_materials_transmission.transmissionTexture`, a data map (R =
    /// transmission).
    pub transmission_texture: Option<GltfTextureRef>,
    /// `KHR_materials_volume`: `thicknessFactor` (default 0),
    /// `attenuationDistance` (default `Infinity`) and `attenuationColor`
    /// (default white).
    pub thickness_factor: Option<f64>,
    /// `KHR_materials_volume.thicknessTexture`, a data map (G = thickness).
    pub thickness_texture: Option<GltfTextureRef>,
    /// `KHR_materials_volume.attenuationDistance`, default `Infinity`.
    pub attenuation_distance: f64,
    /// `KHR_materials_volume.attenuationColor`, default white.
    pub attenuation_color: [f64; 3],
}

/// `KHR_materials_iridescence`'s scalar factors, with the extension's own
/// defaults — what `GLTFMaterialsIridescenceExtension.extendMaterialParams`
/// fills in.
#[derive(Clone, Copy, Debug)]
pub struct GltfIridescence {
    /// `iridescenceFactor`, default 0 — also `MeshPhysicalMaterial.iridescence`'s
    /// default, so an empty extension object leaves the material
    /// non-iridescent (but physical).
    pub factor: f64,
    /// `iridescenceIor`, default 1.3.
    pub ior: f64,
    /// `iridescenceThicknessRange` — `[ minimum, maximum ]` in nanometres,
    /// starting from `[ 100, 400 ]`.
    pub thickness_range: [f64; 2],
}

/// `KHR_materials_sheen`'s two factors, with the extension's own defaults
/// (`[ 0, 0, 0 ]` and `0`) already applied.
#[derive(Clone, Copy, Debug)]
pub struct GltfSheen {
    pub color_factor: [f64; 3],
    pub roughness_factor: f64,
}

/// One glTF *texture reference* — a `{ index, texCoord, extensions }` object on
/// a material, as distinct from the texture it points at. Two materials can
/// point at one texture through different references and get different
/// `Texture`s out, which is exactly what `KHR_texture_transform` is for.
#[derive(Clone, Debug)]
pub struct GltfTextureRef {
    pub index: usize,
    /// `textureDef.texCoord` — which `TEXCOORD_n` set to sample along.
    pub tex_coord: Option<usize>,
    /// `textureDef.extensions.KHR_texture_transform`.
    pub transform: Option<GltfTextureTransform>,
}

/// `KHR_texture_transform`. Every field is optional in the spec and three
/// branches on each being `undefined`, so they stay `Option` here: an absent
/// field is not the same as its default once
/// `GLTFTextureTransformExtension.extendTexture()`'s no-op test is involved.
#[derive(Clone, Copy, Debug, Default)]
pub struct GltfTextureTransform {
    pub offset: Option<[f64; 2]>,
    pub rotation: Option<f64>,
    pub scale: Option<[f64; 2]>,
    pub tex_coord: Option<usize>,
}

impl GltfTextureRef {
    /// A `{ index, texCoord, extensions }` object, or `None` when the material
    /// has no such reference.
    fn parse(def: Option<&Value>) -> Option<Self> {
        let def = def?;
        let index = def.get("index").and_then(Value::as_u64)? as usize;
        let transform =
            def.pointer("/extensions/KHR_texture_transform")
                .map(|t| GltfTextureTransform {
                    offset: pair(t.get("offset")),
                    rotation: t.get("rotation").and_then(Value::as_f64),
                    scale: pair(t.get("scale")),
                    tex_coord: t
                        .get("texCoord")
                        .and_then(Value::as_u64)
                        .map(|v| v as usize),
                });
        Some(Self {
            index,
            tex_coord: def
                .get("texCoord")
                .and_then(Value::as_u64)
                .map(|v| v as usize),
            transform,
        })
    }
}

/// A two-element JSON number array.
fn pair(value: Option<&Value>) -> Option<[f64; 2]> {
    let array = value?.as_array()?;
    Some([
        array.first().and_then(Value::as_f64)?,
        array.get(1).and_then(Value::as_f64)?,
    ])
}

/// `assignFinalMaterial`'s cache key —
/// `'ClonedMaterial:' + uuid + ':derivative-tangents:vertex-colors:flat-shading:'`
/// with the glTF material index standing in for the uuid, since the record is
/// the only thing this loader has to clone from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct MaterialVariant {
    /// `None` is `createDefaultMaterial`'s.
    material: Option<usize>,
    kind: PrimitiveKind,
    /// `GLTFMeshGpuInstancing` runs `assignFinalMaterial` a second time.
    instanced: bool,
    use_derivative_tangents: bool,
    use_vertex_colors: bool,
    use_flat_shading: bool,
}

/// One glTF image. Decoding is the [`crate::loaders::TextureLoader`]'s job; this
/// record carries the bytes and where they came from.
#[derive(Clone, Debug)]
pub struct GltfImage {
    /// `images[ i ].name`.
    pub name: String,
    /// `images[ i ].mimeType`, when the glTF says.
    pub mime_type: Option<String>,
    /// `images[ i ].uri`, for an external image.
    pub uri: Option<String>,
    /// The raw bytes, from the BIN chunk or the external file.
    pub data: Vec<u8>,
}

/// One glTF texture: which image, which sampler.
#[derive(Clone, Copy, Debug, Default)]
pub struct GltfTexture {
    /// The image the texture samples: `extensions.EXT_texture_webp.source`
    /// when the texture has one, `source` otherwise.
    pub source: Option<usize>,
    /// `textures[ i ].sampler` — index into `samplers`, `None` for the glTF
    /// default sampler.
    pub sampler: Option<usize>,
    /// `extensions.KHR_texture_basisu.source` — a KTX 2.0 image that, when
    /// present, takes the place of `source` (which is then a PNG/JPEG
    /// fallback, or absent).
    pub basisu_source: Option<usize>,
}

/// One drawable produced by a glTF primitive. `node` is the scene-graph node it
/// hangs off — the node itself when the mesh has one primitive, otherwise a
/// child named after the mesh (`mesh`, `mesh_1`, …, unique in the file). A mesh
/// that several nodes name is cloned per node, as `_getNodeRef` does.
pub struct GltfPrimitive {
    /// The scene-graph node this primitive hangs off.
    pub node: ObjectRef,
    /// The primitive's geometry — `BufferGeometryLoader`'s attributes and
    /// index, per `primitive.attributes` / `.indices`. Nodes that name the
    /// same glTF mesh share it.
    pub geometry: Rc<BufferGeometry>,
    /// Index into [`Gltf::materials`].
    pub material: Option<usize>,
    /// Index into [`Gltf::skins`], set when the glTF node has a `skin` and
    /// the geometry has the attributes to use it.
    pub skin: Option<usize>,
    /// `mesh.morphTargetInfluences`, from `meshDef.weights` / `primitive.targets`.
    /// Shared with the `SceneResolver` that binds the morph tracks.
    pub morph_target_influences: Rc<RefCell<Vec<f64>>>,
    /// `mesh.morphTargetDictionary`, from `meshDef.extras.targetNames`.
    pub morph_target_dictionary: Vec<(String, usize)>,
    kind: PrimitiveKind,
    /// `EXT_mesh_gpu_instancing`: draws an `InstancedMesh`.
    instances: Option<Rc<Instances>>,
}

/// `primitive.mode`, by the `WEBGL_CONSTANTS` it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrimitiveMode {
    Points,
    Lines,
    LineLoop,
    LineStrip,
    Triangles,
    TriangleStrip,
    TriangleFan,
}

impl PrimitiveMode {
    fn parse(primitive: &Value) -> Result<Self, Error> {
        let Some(mode) = primitive.get("mode") else {
            return Ok(Self::Triangles);
        };
        Ok(match mode.as_u64() {
            Some(0) => Self::Points,
            Some(1) => Self::Lines,
            Some(2) => Self::LineLoop,
            Some(3) => Self::LineStrip,
            Some(4) => Self::Triangles,
            Some(5) => Self::TriangleStrip,
            Some(6) => Self::TriangleFan,
            _ => return Err(GltfError::UnsupportedPrimitiveMode(mode.to_string()).into()),
        })
    }

    /// What `GLTFParser.loadMesh` constructs for the mode.
    ///
    /// **Divergence from three.js 5f610f5**: `LINE_LOOP` is a `Line` whose
    /// index returns to its first vertex. three builds a `LineLoop`, which
    /// `WebGPURenderer` refuses to draw.
    fn kind(self) -> PrimitiveKind {
        match self {
            Self::Points => PrimitiveKind::Points,
            Self::Lines => PrimitiveKind::LineSegments,
            Self::LineLoop | Self::LineStrip => PrimitiveKind::Line,
            Self::Triangles | Self::TriangleStrip | Self::TriangleFan => PrimitiveKind::Mesh,
        }
    }
}

/// The class `GLTFParser.loadMesh` gives a primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PrimitiveKind {
    Mesh,
    LineSegments,
    Line,
    Points,
}

/// A node's `EXT_mesh_gpu_instancing` attributes, as `GLTFMeshGpuInstancing`
/// reads them.
struct Instances {
    matrices: Vec<Matrix4>,
    /// `_COLOR_0`, as RGB.
    color: Option<Vec<f32>>,
    /// Every other attribute but the transform, under its glTF name.
    attributes: Vec<(String, BufferAttribute)>,
}

/// One camera loaded from a glTF asset (`GLTFParser.loadCamera`).
///
/// Both [`PerspectiveCamera`] and [`OrthographicCamera`] own a scene-graph
/// `node: ObjectRef`, so a loaded camera's node lives directly in `gltf.scene`
/// (when referenced once, or as a cloned instance via [`Gltf::camera`] when
/// shared across multiple nodes) and moves automatically with parent transforms
/// and animations.
///
/// **Note on [`Clone`]**: cloning [`GltfCamera::Perspective`] clones the inner
/// [`PerspectiveCamera`], which shares its `node: ObjectRef`, whereas cloning
/// [`GltfCamera::Orthographic`] clones the inner [`OrthographicCamera`], which
/// allocates a fresh detached `node`.
#[derive(Clone)]
pub enum GltfCamera {
    /// A glTF `perspective` camera.
    Perspective(PerspectiveCamera),
    /// A glTF `orthographic` camera.
    Orthographic(OrthographicCamera),
}

impl GltfCamera {
    /// The camera's scene-graph node (`is_camera: true`).
    pub fn node(&self) -> &ObjectRef {
        match self {
            Self::Perspective(camera) => &camera.node,
            Self::Orthographic(camera) => &camera.node,
        }
    }

    /// The inner [`PerspectiveCamera`], if this is a perspective camera.
    pub fn as_perspective(&self) -> Option<&PerspectiveCamera> {
        match self {
            Self::Perspective(camera) => Some(camera),
            Self::Orthographic(_) => None,
        }
    }

    /// The inner [`PerspectiveCamera`], mutably.
    pub fn as_perspective_mut(&mut self) -> Option<&mut PerspectiveCamera> {
        match self {
            Self::Perspective(camera) => Some(camera),
            Self::Orthographic(_) => None,
        }
    }

    /// The inner [`OrthographicCamera`], if this is an orthographic camera.
    pub fn as_orthographic(&self) -> Option<&OrthographicCamera> {
        match self {
            Self::Perspective(_) => None,
            Self::Orthographic(camera) => Some(camera),
        }
    }

    /// The inner [`OrthographicCamera`], mutably.
    pub fn as_orthographic_mut(&mut self) -> Option<&mut OrthographicCamera> {
        match self {
            Self::Perspective(_) => None,
            Self::Orthographic(camera) => Some(camera),
        }
    }

    /// `Camera.updateMatrixWorld()`.
    pub fn update_matrix_world(&mut self) {
        match self {
            Self::Perspective(camera) => camera.update_matrix_world(),
            Self::Orthographic(camera) => camera.update_matrix_world(),
        }
    }
}

/// The result of a load: `GLTF` as `GLTFLoader.parse`'s callback sees it, plus
/// the side tables this crate needs because `Object3D` carries no geometry.
pub struct Gltf {
    /// `gltf.scene` — `scenes[ json.scene || 0 ]`.
    pub scene: ObjectRef,
    /// `gltf.scenes`.
    pub scenes: Vec<ObjectRef>,
    /// One [`ObjectRef`] per glTF node index, in glTF order. When a node is
    /// reused across multiple scenes, this holds the original node attached to
    /// the first scene; later scenes hold cloned subtrees.
    pub nodes: Vec<ObjectRef>,
    /// `gltf.animations`.
    pub animations: Vec<AnimationClip>,
    /// `gltf.cameras` — one [`GltfCamera`] per valid `json.cameras` entry, in
    /// glTF order. When a camera is referenced by one node, its
    /// [`GltfCamera::node`] is that node in the scene; when shared by multiple
    /// nodes, `gltf.cameras` holds the unparented template (matching three.js)
    /// and each node's cloned camera is reached via [`Gltf::camera`] /
    /// [`Gltf::camera_mut`]. An entry of an unknown type or without a
    /// required parameter is warned and omitted, so later indices shift down
    /// (three.js keeps an `undefined` slot).
    pub cameras: Vec<GltfCamera>,
    /// One [`Skeleton`] per glTF skin index.
    pub skins: Vec<Rc<RefCell<Skeleton>>>,
    /// Every original primitive, in `json.nodes` order. Primitives cloned when
    /// a node is reused across scenes are reached via [`Gltf::primitive`] and
    /// registered by [`Gltf::scene_resolver_for`].
    pub primitives: Vec<GltfPrimitive>,
    /// The original skinned primitives' nodes, bound to their skeletons. Each
    /// carries a [`Payload::SkinnedMesh`](crate::objects::Payload::SkinnedMesh),
    /// so adding `gltf.scene` to a scene is enough for the renderer to draw
    /// them. When a skinned node is reused across scenes, later scenes hold
    /// cloned `SkinnedMesh` nodes bound to cloned skeletons.
    pub skinned_meshes: Vec<ObjectRef>,
    /// `gltf.parser.json.materials`.
    pub materials: Vec<GltfMaterial>,
    /// `gltf.parser.json.textures`.
    pub textures: Vec<GltfTexture>,
    /// `gltf.parser.json.images`.
    pub images: Vec<GltfImage>,
    /// `gltf.asset`.
    pub asset: Value,
    /// `gltf.userData` — root `extras` and unknown root `extensions` (under
    /// `"gltfExtensions"`).
    pub user_data: serde_json::Map<String, Value>,
    /// The parsed JSON, for anything not yet ported.
    pub json: Value,
    /// Cloned cameras attached to scene nodes when one `json.cameras` entry is
    /// shared by multiple nodes (`_getNodeRef`) or a camera node is cloned for
    /// a second scene (`loadScene`).
    camera_instances: Vec<GltfCamera>,
    /// Cloned primitives created when a node is shared across multiple scenes
    /// (`loadScene`), so [`Gltf::primitive`] and [`Gltf::scene_resolver_for`]
    /// find them while [`Gltf::primitives`] keeps `json.nodes` order.
    primitive_instances: Vec<GltfPrimitive>,
    /// `Object3D::id` of a node and of its clone in another scene
    /// (`loadScene`).
    node_clones: Vec<(u32, u32)>,
}

impl Gltf {
    /// The [`SceneResolver`] for this glTF: the scene as the animation root,
    /// with every primitive's `morphTargetInfluences` registered, so
    /// `mixer.clipAction( &gltf.animations[ 0 ], None, None )` writes into the
    /// tree.
    pub fn scene_resolver(&self) -> SceneResolver {
        self.scene_resolver_for(&self.scene)
    }

    /// Bind clips to a subtree moved out of `gltf.scene`, as in Face Cap.
    pub fn scene_resolver_for(&self, root: &ObjectRef) -> SceneResolver {
        let mut resolver = SceneResolver::new(root.clone());

        for primitive in self.primitives.iter().chain(&self.primitive_instances) {
            resolver.add_morph_target_influences(
                &primitive.node,
                primitive.morph_target_influences.clone(),
            );
        }
        for &(source, clone) in &self.node_clones {
            resolver.add_clone(source, clone);
        }

        resolver
    }

    /// The primitive hanging off a given scene-graph node, if any — the bridge
    /// the renderer needs, because `Object3D` carries no geometry.
    pub fn primitive(&self, node: &ObjectRef) -> Option<&GltfPrimitive> {
        self.primitives
            .iter()
            .chain(&self.primitive_instances)
            .find(|primitive| ObjectRef::ptr_eq(&primitive.node, node))
    }

    /// The [`GltfCamera`] hanging off a given scene-graph node, if any —
    /// covers both single-use cameras in [`Gltf::cameras`] and cloned instances
    /// of shared cameras in `gltf.scene`.
    pub fn camera(&self, node: &ObjectRef) -> Option<&GltfCamera> {
        self.cameras
            .iter()
            .chain(&self.camera_instances)
            .find(|camera| ObjectRef::ptr_eq(camera.node(), node))
    }

    /// Mutable counterpart to [`Gltf::camera`], so a caller can update or
    /// render through any camera found by traversing `gltf.scene`.
    pub fn camera_mut(&mut self, node: &ObjectRef) -> Option<&mut GltfCamera> {
        self.cameras
            .iter_mut()
            .chain(&mut self.camera_instances)
            .find(|camera| ObjectRef::ptr_eq(camera.node(), node))
    }
}

/// Port of `GLTFLoader` + `GLTFParser`.
pub struct GltfLoader {
    json: Value,
    /// The GLB `BIN` chunk, when there is one.
    glb_buffer: Option<Vec<u8>>,
    /// `buffers[ i ]`, resolved.
    buffers: Vec<Vec<u8>>,
    /// `bufferViews[ i ]` decoded out of its meshopt extension, filled
    /// the first time the view is read (three.js' `getDependency` cache).
    meshopt_views: Vec<OnceCell<Vec<u8>>>,
    /// The directory the .gltf/.glb sits in, for relative URIs.
    base: PathBuf,
    /// `GLTFParser.nodeNamesUsed`.
    node_names_used: HashMap<String, usize>,
    /// `GLTFParser.primitiveCache`, by [`primitive_key`].
    primitive_cache: HashMap<String, Rc<BufferGeometry>>,
    /// `loader.setKTX2Loader( ktx2Loader )`.
    ktx2_loader: Ktx2Loader,
    /// `GLTFParser.fileLoader`, whose manager every external file reports to.
    file_loader: LoaderBase,
}

impl GltfLoader {
    /// `loader.load( url )`, synchronously: read the file and parse it.
    pub fn load(path: impl AsRef<Path>) -> Result<Gltf, Error> {
        Self::load_with(path, &LoaderBase::default(), &Ktx2Loader::new())
    }

    /// `loader.setKTX2Loader( ktx2Loader ).load( url )`: [`load`](Self::load)
    /// with the `KTX2Loader` that `KHR_texture_basisu` textures go through —
    /// one that has run `detectSupport( renderer )`, so they transcode to a
    /// format the device samples compressed.
    ///
    /// **Divergence**: three refuses a `KHR_texture_basisu` asset when
    /// `setKTX2Loader` was never called ("setKTX2Loader must be called before
    /// loading KTX2 textures"). [`load`](Self::load) and
    /// [`parse`](Self::parse) instead use `Ktx2Loader::new()`, which
    /// transcodes to uncompressed RGBA — valid on every device — so the
    /// common case needs no renderer in hand to load a model.
    pub fn load_with_ktx2(path: impl AsRef<Path>, ktx2_loader: &Ktx2Loader) -> Result<Gltf, Error> {
        Self::load_with(path, &LoaderBase::default(), ktx2_loader)
    }

    /// `loader.load( url )` with the fields of `Loader`: its `manager` tracks
    /// the asset and every file it names, `path` prefixes `path`, and
    /// `resource_path`, when set, is where the named files are.
    ///
    /// As in three.js, the asset is two items: its file, and one that ends
    /// when the model is built, so that `on_load` does not fire early.
    pub fn load_with(
        path: impl AsRef<Path>,
        loader: &LoaderBase,
        ktx2_loader: &Ktx2Loader,
    ) -> Result<Gltf, Error> {
        let path = path.as_ref();
        let url = path_url(path);
        loader.manager.item_start(&url);
        let result = Self::open(path, loader, true).and_then(|mut parser| {
            parser.ktx2_loader = ktx2_loader.clone();
            parser.build()
        });
        if result.is_err() {
            loader.manager.item_error(&url);
        }
        loader.manager.item_end(&url);
        result
    }

    /// `loader.parse( data, path )`. Sniffs the GLB magic the way
    /// `GLTFLoader.parse` does.
    pub fn parse(data: &[u8], base: PathBuf) -> Result<Gltf, Error> {
        Self::read(data, base, LoaderBase::default(), true)?.build()
    }

    /// [`parse`](Self::parse) with a `KTX2Loader`; see
    /// [`load_with_ktx2`](Self::load_with_ktx2).
    pub fn parse_with_ktx2(
        data: &[u8],
        base: PathBuf,
        ktx2_loader: &Ktx2Loader,
    ) -> Result<Gltf, Error> {
        let mut loader = Self::read(data, base, LoaderBase::default(), true)?;
        loader.ktx2_loader = ktx2_loader.clone();
        loader.build()
    }

    /// Read the file and its buffers, without building anything.
    /// `check_extensions` is `check_required_extensions`, which only matters
    /// to a build: [`GltfLoader::draco_primitives`],
    /// [`GltfLoader::meshopt_buffer_views`] and [`GltfLoader::accessors`] read
    /// data alone, so an unread texture extension (WebP, AVIF) need not stop
    /// them.
    fn open(path: &Path, loader: &LoaderBase, check_extensions: bool) -> Result<Self, Error> {
        let data = loader.load_file(path, ParseFailure::Unreported, |_, data| Ok(data.to_vec()))?;
        let base = if loader.resource_path.as_os_str().is_empty() {
            let path = loader.path.join(path);
            path.parent().unwrap_or(Path::new(".")).to_path_buf()
        } else {
            loader.resource_path.clone()
        };
        let file_loader = LoaderBase {
            path: PathBuf::new(),
            ..loader.clone()
        };
        Self::read(&data, base, file_loader, check_extensions)
    }

    /// The container, the JSON and the buffers: everything before `build`.
    fn read(
        data: &[u8],
        base: PathBuf,
        file_loader: LoaderBase,
        check_extensions: bool,
    ) -> Result<Self, Error> {
        let (json, glb_buffer) = if data.len() >= 4 && &data[0..4] == b"glTF" {
            let (json, bin) = parse_glb(data)?;
            (json, bin)
        } else {
            let text = std::str::from_utf8(data).map_err(|_| GltfError::NotUtf8)?;
            let json: Value =
                serde_json::from_str(text).map_err(|source| Error::Json { path: None, source })?;
            (json, None)
        };

        if let Some(version) = json
            .pointer("/asset/version")
            .and_then(Value::as_str)
            .and_then(|v| v.split('.').next().map(str::to_string))
        {
            if version != "2" {
                return Err(GltfError::UnsupportedVersion(version).into());
            }
        }

        if check_extensions {
            check_required_extensions(&json)?;
        }

        let view_count = json
            .get("bufferViews")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let mut loader = Self {
            json,
            glb_buffer,
            buffers: Vec::new(),
            meshopt_views: (0..view_count).map(|_| OnceCell::new()).collect(),
            base,
            node_names_used: HashMap::new(),
            primitive_cache: HashMap::new(),
            ktx2_loader: Ktx2Loader::new(),
            file_loader,
        };

        loader.load_buffers()?;
        Ok(loader)
    }

    // --- buffers, buffer views, accessors ---------------------------------

    /// `fileLoader.load( LoaderUtils.resolveURL( uri, options.path ) )`.
    fn load_uri(&self, uri: &str) -> Result<Vec<u8>, Error> {
        let url = if ignores_base(uri) {
            PathBuf::from(uri)
        } else {
            self.base.join(uri)
        };
        self.file_loader
            .load_file(&url, ParseFailure::Unreported, |_, data| Ok(data.to_vec()))
    }

    /// `GLTFParser.loadBuffer`.
    fn load_buffers(&mut self) -> Result<(), Error> {
        let buffers = self
            .json
            .get("buffers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        for buffer in &buffers {
            match buffer.get("uri").and_then(Value::as_str) {
                // The meshopt extensions' fallback buffer: it has no data
                // of its own, and three.js never loads it, because every view
                // on it is compressed and read from the extension's buffer.
                None if meshopt_extension(buffer)
                    .is_some_and(|(_, e)| e.get("fallback") == Some(&Value::Bool(true))) =>
                {
                    self.buffers.push(Vec::new());
                }
                None => {
                    // the GLB BIN chunk
                    let bin = self.glb_buffer.clone().ok_or(GltfError::NoBinChunk)?;
                    self.buffers.push(bin);
                }
                Some(uri) if uri.starts_with("data:") => {
                    self.buffers.push(decode_data_uri(uri)?);
                }
                Some(uri) => {
                    self.buffers.push(self.load_uri(uri)?);
                }
            }
        }

        Ok(())
    }

    /// `GLTFParser.loadBufferView`, after `GLTFMeshoptCompression`'s
    /// `loadBufferView` has had first refusal.
    fn buffer_view(&self, index: usize) -> Result<&[u8], Error> {
        let view =
            self.json
                .pointer(&format!("/bufferViews/{index}"))
                .ok_or(GltfError::MissingIndex {
                    kind: "bufferView",
                    index,
                })?;

        if let Some((name, extension)) = meshopt_extension(view) {
            return self.meshopt_buffer_view(index, name, extension);
        }

        self.buffer_range(
            index,
            json_usize(view, "buffer").unwrap_or(0),
            json_usize(view, "byteOffset").unwrap_or(0),
            json_usize(view, "byteLength").unwrap_or(0),
        )
    }

    /// `byteLength` bytes of `buffers[ buffer ]` from `byteOffset`, for
    /// bufferView `index`.
    fn buffer_range(
        &self,
        index: usize,
        buffer: usize,
        offset: usize,
        length: usize,
    ) -> Result<&[u8], Error> {
        let buffer = self.buffers.get(buffer).ok_or(GltfError::MissingIndex {
            kind: "buffer",
            index: buffer,
        })?;

        offset
            .checked_add(length)
            .and_then(|end| buffer.get(offset..end))
            .ok_or_else(|| GltfError::BufferViewOutOfRange { index }.into())
    }

    /// `GLTFMeshoptCompression.loadBufferView`: `decodeGltfBuffer( count,
    /// byteStride, source, mode, filter )` over the extension's own byte
    /// range, decoded once and kept.
    ///
    /// three.js registers the plugin whatever `extensionsUsed` says, so the
    /// extension on the bufferView is what decides, as it does there. It
    /// falls back to the uncompressed view only when no decoder was set,
    /// which cannot happen here.
    fn meshopt_buffer_view(
        &self,
        index: usize,
        name: &str,
        extension: &Value,
    ) -> Result<&[u8], Error> {
        let cell = &self.meshopt_views[index];
        if let Some(decoded) = cell.get() {
            return Ok(decoded);
        }

        let error = |reason: String| -> Error {
            GltfError::Meshopt {
                buffer_view: index,
                reason,
            }
            .into()
        };
        let field = |key: &'static str| {
            json_usize(extension, key).ok_or(GltfError::MissingField {
                what: match (name, key) {
                    (KHR_MESHOPT, "buffer") => "KHR_meshopt_compression.buffer",
                    (KHR_MESHOPT, "count") => "KHR_meshopt_compression.count",
                    (KHR_MESHOPT, _) => "KHR_meshopt_compression.byteStride",
                    (_, "buffer") => "EXT_meshopt_compression.buffer",
                    (_, "count") => "EXT_meshopt_compression.count",
                    _ => "EXT_meshopt_compression.byteStride",
                },
            })
        };

        let source = self.buffer_range(
            index,
            field("buffer")?,
            json_usize(extension, "byteOffset").unwrap_or(0),
            json_usize(extension, "byteLength").unwrap_or(0),
        )?;
        let mode = extension.get("mode").and_then(Value::as_str).unwrap_or("");
        let mode =
            MeshoptMode::parse(mode).ok_or_else(|| error(format!("unknown mode {mode:?}")))?;
        let filter = extension
            .get("filter")
            .and_then(Value::as_str)
            .unwrap_or("NONE");
        let filter = MeshoptFilter::parse(filter)
            .ok_or_else(|| error(format!("unknown filter {filter:?}")))?;

        let decoded = meshopt::decode_gltf_buffer(
            field("count")?,
            field("byteStride")?,
            source,
            mode,
            filter,
        )
        .map_err(error)?;

        Ok(cell.get_or_init(|| decoded))
    }

    /// Every meshopt-compressed bufferView of a glTF, decoded, with
    /// its index: the bytes `GLTFMeshoptCompression.loadBufferView` resolves
    /// to in three.js.
    ///
    /// For comparing against three.js (`tests/gltf_meshopt.rs`); a load goes
    /// through [`GltfLoader::load`].
    #[doc(hidden)]
    pub fn meshopt_buffer_views(path: impl AsRef<Path>) -> Result<Vec<(usize, Vec<u8>)>, Error> {
        let loader = Self::open(path.as_ref(), &LoaderBase::default(), false)?;
        let mut out = Vec::new();

        for (index, view) in loader
            .json
            .get("bufferViews")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if meshopt_extension(view).is_some() {
                out.push((index, loader.buffer_view(index)?.to_vec()));
            }
        }

        Ok(out)
    }

    /// Every accessor of a glTF, as [`GltfLoader::accessor`] reads it.
    ///
    /// For comparing against three.js' `loadAccessor`
    /// (`tests/gltf_meshopt.rs`); a load goes through [`GltfLoader::load`].
    #[doc(hidden)]
    pub fn accessors(path: impl AsRef<Path>) -> Result<Vec<(Vec<f64>, usize)>, Error> {
        let loader = Self::open(path.as_ref(), &LoaderBase::default(), false)?;
        let count = loader
            .json
            .get("accessors")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);

        (0..count).map(|index| loader.accessor(index)).collect()
    }

    /// `bufferViews[ i ].byteStride`.
    fn buffer_view_stride(&self, index: usize) -> Option<usize> {
        self.json
            .pointer(&format!("/bufferViews/{index}"))
            .and_then(|view| json_usize(view, "byteStride"))
    }

    /// `GLTFParser.loadAccessor`, as f64s: `itemSize`, `normalized`,
    /// `byteStride` (interleaved views included) and `sparse` all applied.
    pub(crate) fn accessor(&self, index: usize) -> Result<(Vec<f64>, usize), Error> {
        let accessor = self
            .json
            .pointer(&format!("/accessors/{index}"))
            .ok_or(GltfError::MissingIndex {
                kind: "accessor",
                index,
            })?
            .clone();

        let item_size = type_size(accessor.get("type").and_then(Value::as_str).ok_or(
            GltfError::MissingField {
                what: "accessor type",
            },
        )?)?;
        let component_type = ComponentType::from_gl(
            accessor
                .get("componentType")
                .and_then(Value::as_i64)
                .ok_or(GltfError::MissingField {
                    what: "accessor componentType",
                })?,
        )?;
        let count = json_usize(&accessor, "count").unwrap_or(0);
        let normalized = accessor
            .get("normalized")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let mut values = vec![0.0; count * item_size];

        // `// Ignore empty accessors, which may be used to declare runtime
        // information about attributes coming from another source (e.g. Draco
        // compression extension).`
        if let Some(view_index) = json_usize(&accessor, "bufferView") {
            let bytes = self.buffer_view(view_index)?;
            let element_size = component_type.byte_size();
            let default_stride = element_size * item_size;
            let stride = self
                .buffer_view_stride(view_index)
                .unwrap_or(default_stride);
            let offset = json_usize(&accessor, "byteOffset").unwrap_or(0);

            for i in 0..count {
                for c in 0..item_size {
                    let at = offset + i * stride + c * element_size;
                    values[i * item_size + c] = component_type.read(&bytes[at..at + element_size]);
                }
            }
        }

        // `// Sparse accessors`
        if let Some(sparse) = accessor.get("sparse") {
            let sparse_count = json_usize(sparse, "count").unwrap_or(0);

            let indices_type = ComponentType::from_gl(
                sparse
                    .pointer("/indices/componentType")
                    .and_then(Value::as_i64)
                    .ok_or(GltfError::MissingField {
                        what: "sparse indices componentType",
                    })?,
            )?;
            let indices_view = sparse
                .pointer("/indices/bufferView")
                .and_then(Value::as_u64)
                .ok_or(GltfError::MissingField {
                    what: "sparse indices bufferView",
                })? as usize;
            let indices_offset = sparse
                .pointer("/indices/byteOffset")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let values_view = sparse
                .pointer("/values/bufferView")
                .and_then(Value::as_u64)
                .ok_or(GltfError::MissingField {
                    what: "sparse values bufferView",
                })? as usize;
            let values_offset = sparse
                .pointer("/values/byteOffset")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;

            let index_bytes = self.buffer_view(indices_view)?.to_vec();
            let value_bytes = self.buffer_view(values_view)?.to_vec();
            let index_size = indices_type.byte_size();
            let value_size = component_type.byte_size();

            for i in 0..sparse_count {
                let at = indices_offset + i * index_size;
                let target = indices_type.read(&index_bytes[at..at + index_size]) as usize;

                for c in 0..item_size {
                    let at = values_offset + (i * item_size + c) * value_size;
                    values[target * item_size + c] =
                        component_type.read(&value_bytes[at..at + value_size]);
                }
            }
        }

        if normalized {
            let scale = component_type.normalized_scale();
            for value in &mut values {
                *value *= scale;
            }
        }

        Ok((values, item_size))
    }

    /// An accessor as a [`BufferAttribute`].
    pub(crate) fn attribute(&self, index: usize) -> Result<BufferAttribute, Error> {
        let (values, item_size) = self.accessor(index)?;
        let normalized = self
            .json
            .pointer(&format!("/accessors/{index}/normalized"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        // `MathUtils.denormalize`: the lowest signed value is -1, not below.
        let floor = if normalized { -1.0 } else { f64::NEG_INFINITY };
        Ok(BufferAttribute::new(
            values.iter().map(|&v| v.max(floor) as f32).collect(),
            item_size,
        ))
    }

    /// An accessor as a `BufferGeometry` index, in the width the accessor
    /// declares.
    ///
    /// `loadAccessor` builds the typed array from `componentType` and nothing
    /// else, so an `UNSIGNED_INT` index stays a `Uint32Array` however small its
    /// values are — `PrimaryIonDrive.glb` has 45 022 vertices and still indexes
    /// them with 32-bit indices. Narrowing "when it fits" would be invisible on
    /// screen and wrong against three's own parse, which is what
    /// `tests/gltf_primary_ion_drive.rs` reads.
    fn index_attribute(&self, index: usize) -> Result<Index, Error> {
        let (values, _) = self.accessor(index)?;
        let component_type = self
            .json
            .pointer(&format!("/accessors/{index}/componentType"))
            .and_then(Value::as_i64)
            .map(ComponentType::from_gl)
            .transpose()?;

        Ok(match component_type {
            Some(ComponentType::UnsignedInt) => {
                Index::U32(values.iter().map(|&v| v as u32).collect())
            }
            _ => Index::U16(values.iter().map(|&v| v as u16).collect()),
        })
    }

    // --- the build ---------------------------------------------------------

    fn build(&mut self) -> Result<Gltf, Error> {
        let materials = self.load_materials();
        let textures = self.load_textures();
        let images = self.load_images()?;

        // `GLTFParser.loadNode` / `_loadNodeShallow`: every node first, so the
        // parent/child wiring and the skin joints can look them up by index.
        let node_defs = self
            .json
            .get("nodes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let scene_defs = self
            .json
            .get("scenes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let skin_defs = self
            .json
            .get("skins")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let animation_defs = self
            .json
            .get("animations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        // `GLTFParser._markDefs` + `GLTFLightsExtension._markDefs`: mark skin
        // joints and count references to shared cameras and punctual lights so
        // `_getNodeRef` knows when to clone.
        let mut joints = vec![false; node_defs.len()];
        for skin in &skin_defs {
            for joint in skin
                .get("joints")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                let joint_idx = checked_index(joint, node_defs.len(), "node")?;
                joints[joint_idx] = true;
            }
        }

        let mut camera_refs = NodeRefCache::default();
        let mut light_refs = NodeRefCache::default();
        let mut mesh_refs = NodeRefCache::default();
        let mut skinned_meshes = HashSet::new();
        for node_def in &node_defs {
            if let Some(mesh_index) = optional_index(node_def.get("mesh"), "mesh")? {
                mesh_refs.add_ref(mesh_index);
                // `meshDef.isSkinnedMesh`: one skinned node is enough.
                if node_def.get("skin").is_some() {
                    skinned_meshes.insert(mesh_index);
                }
            }
            if let Some(camera_index) = node_camera_index(node_def)? {
                camera_refs.add_ref(camera_index);
            }
            if let Some(light_index) = node_light_index(node_def)? {
                light_refs.add_ref(light_index);
            }
        }

        let normalized_primitives = self.skinned_primitive_keys(&skinned_meshes);

        let mut pass = NodePass {
            node_defs: &node_defs,
            skin_defs: &skin_defs,
            joints: &joints,
            camera_refs,
            light_refs,
            mesh_refs,
            skinned_meshes: &skinned_meshes,
            normalized_primitives: &normalized_primitives,
            meshes: HashMap::new(),
            cameras: HashMap::new(),
            lights: HashMap::new(),
            camera_instances: Vec::new(),
            mesh_attachments: Vec::new(),
            nodes: vec![None; node_defs.len()],
            visit_state: vec![VisitState::Unvisited; node_defs.len()],
        };

        // `GLTFParser.parse` reserves names in this order: each scene with its
        // nodes depth first (children, then the skin's joints), animation
        // targets, unreferenced cameras, meshes. three.js never loads a node
        // that nothing refers to; here it loads last, so it can't take a name.
        let mut scenes = Vec::with_capacity(scene_defs.len());
        for scene_def in &scene_defs {
            let scene = Object3D::new_node();
            {
                let mut object = scene.borrow_mut();
                if let Some(name) = scene_def
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    object.name = self.create_unique_name(Some(name));
                }
                object.object_type = "Group";
                object.is_group = true;
                assign_extras_to_user_data(&mut object.user_data, scene_def);
                add_unknown_extensions_to_user_data(&mut object.user_data, scene_def);
            }
            scenes.push(scene);

            for root in scene_def
                .get("nodes")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                let node_idx = checked_index(root, node_defs.len(), "node")?;
                self.visit_node_tree(&mut pass, node_idx)?;
            }
        }

        for anim in &animation_defs {
            for channel in anim
                .get("channels")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                if let Some(node_idx) = channel
                    .get("target")
                    .map(|t| optional_index(t.get("node"), "node"))
                    .transpose()?
                    .flatten()
                {
                    self.visit_node_tree(&mut pass, node_idx)?;
                }
            }
        }

        // `getDependencies( 'camera' )`: every camera, referenced or not.
        let camera_count = self
            .json
            .get("cameras")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        for index in 0..camera_count {
            self.ensure_camera(index, &mut pass.cameras)?;
        }

        // Meshes load before child nodes are attached, so the primitives of a
        // multi-primitive mesh precede `nodeDef.children` in the `Group`.
        // `gltf.primitives` stays in `json.nodes` order.
        let mut primitives_by_node: Vec<Vec<GltfPrimitive>> =
            (0..node_defs.len()).map(|_| Vec::new()).collect();
        self.load_attached_meshes(&mut pass, &mut primitives_by_node)?;
        // Remember which nodes had their tree loaded by scenes or animations,
        // and which were reached at all (including shallow-loaded skin joints),
        // so nodes swept only below cannot adopt referenced nodes as children.
        let loaded_tree: Vec<bool> = pass
            .visit_state
            .iter()
            .map(|&s| s == VisitState::Visited)
            .collect();
        let referenced: Vec<bool> = pass.nodes.iter().map(Option::is_some).collect();
        for index in 0..node_defs.len() {
            self.visit_node_tree(&mut pass, index)?;
        }
        self.load_attached_meshes(&mut pass, &mut primitives_by_node)?;
        let primitives: Vec<GltfPrimitive> = primitives_by_node.into_iter().flatten().collect();

        let NodePass {
            cameras: mut camera_cache,
            mut camera_instances,
            nodes,
            ..
        } = pass;
        let nodes: Vec<ObjectRef> = nodes.into_iter().map(Option::unwrap).collect();
        let mut cameras: Vec<GltfCamera> = (0..camera_count)
            .filter_map(|index| camera_cache.remove(&index).flatten())
            .collect();

        // `loadNode` sees the merged mesh and node extras. Its first child
        // comes from nodeDef.children, after any generated mesh primitives.
        let mut pivot_children = Vec::new();
        for (index, node_def) in node_defs.iter().enumerate() {
            let Some(children) = node_def.get("children").and_then(Value::as_array) else {
                continue;
            };
            for (ordinal, child) in children.iter().enumerate() {
                let child_idx = checked_index(child, nodes.len(), "node")?;
                // Nodes whose trees three.js never loaded must not adopt nodes
                // that a scene, animation, or skin already loaded.
                if !loaded_tree[index] && referenced[child_idx] {
                    continue;
                }
                nodes[index].add(&nodes[child_idx]);
                if ordinal == 0 && loaded_tree[index] && restore_node_pivot(&nodes[index]) {
                    pivot_children.push(child_idx);
                }
            }
        }

        // A parent's reset must follow the child's own pivot adjustment,
        // regardless of their order in json.nodes.
        for child in pivot_children {
            nodes[child].borrow_mut().position = Vector3::ZERO;
        }

        // skins
        let mut skins = Vec::new();
        for skin_def in &skin_defs {
            let inverse_bind_matrices = match json_usize(skin_def, "inverseBindMatrices") {
                Some(accessor) => Some(self.accessor(accessor)?.0),
                None => None,
            };

            let mut bones = Vec::new();
            let mut bone_inverses = Vec::new();

            for (i, joint) in skin_def
                .get("joints")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .enumerate()
            {
                let joint = checked_index(joint, nodes.len(), "node")?;
                bones.push(nodes[joint].clone());

                let mut matrix = Matrix4::identity();
                if let Some(values) = &inverse_bind_matrices {
                    matrix.from_array(values, i * 16);
                }
                bone_inverses.push(matrix);
            }

            skins.push(Rc::new(RefCell::new(Skeleton::new(
                bones,
                Some(bone_inverses),
            ))));
        }

        let mut skinned_meshes = Vec::new();
        let mut texture_cache = TextureCache::default();
        // `GLTFParser.cache`'s `'ClonedMaterial:<uuid>:<variant>'` entries, keyed
        // on the same three flags `assignFinalMaterial` spells into that string.
        let mut material_cache: HashMap<MaterialVariant, MeshBasicNodeMaterial> = HashMap::new();

        for primitive in &primitives {
            // `GLTFParser.loadMaterial`, then `assignFinalMaterial`'s variant.
            let material = self.final_material(
                &mut texture_cache,
                &mut material_cache,
                primitive,
                &materials,
                &textures,
                &images,
            )?;

            let node = primitive.node.clone();

            // three.js builds the drawable and `_loadNodeShallow` then *becomes*
            // it (`objects.length === 1` → `node = objects[ 0 ]`), so the
            // payload goes on the node that already exists here.
            let Some(skin) = primitive.skin else {
                let (object_type, payload) = primitive.payload(material);
                let mut object = node.borrow_mut();
                object.object_type = object_type;
                object.payload = payload;
                continue;
            };

            // The primitive's node *becomes* the `SkinnedMesh`: three.js
            // constructs one and puts it in the tree, and here the tree node
            // already exists (the skin's joints and the animation bindings
            // point at it), so the payload is installed on it.
            let mut mesh = SkinnedMesh::of(primitive.geometry.clone(), Some(material));
            mesh.morph_target_influences = primitive.morph_target_influences.clone();
            mesh.morph_target_dictionary = primitive.morph_target_dictionary.clone();

            {
                let mut object = node.borrow_mut();
                object.object_type = "SkinnedMesh";
                object.payload = crate::objects::Payload::SkinnedMesh(Box::new(mesh));
            }

            // `mesh.bind( skeleton, _identityMatrix )`: glTF joint transforms
            // are already relative to the skin, so the bind matrix is identity
            // and it is `bindMatrixInverse` (tracked from `matrixWorld`, the
            // `AttachedBindMode` default) that does the work.
            let skeleton = skins
                .get(skin)
                .ok_or(GltfError::MissingIndex {
                    kind: "skin",
                    index: skin,
                })?
                .clone();
            SkinnedMesh::bind(&node, skeleton, Some(Matrix4::identity()));

            skinned_meshes.push(node);
        }

        // `GLTFParser.loadScene`: attach roots to each scene, cloning any node
        // that already has a parent (reused across scenes) via
        // `SkeletonUtils.clone` semantics. One clone lookup is shared across
        // all roots cloned for the same scene so sibling `[mesh, armature]`
        // roots rebind to that scene's own cloned bones.
        let mut primitive_instances = Vec::new();
        let mut node_clones = Vec::new();
        for (scene, scene_def) in scenes.iter().zip(&scene_defs) {
            let mut clone_lookup = HashMap::new();
            let mut cloned_pairs = Vec::new();
            for root in scene_def
                .get("nodes")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                let node_idx = checked_index(root, nodes.len(), "node")?;
                let node = &nodes[node_idx];
                if node.parent().is_some() {
                    let cloned = clone_scene_subtree(
                        node,
                        &cameras,
                        &mut camera_instances,
                        &primitives,
                        &mut primitive_instances,
                        &mut clone_lookup,
                        &mut cloned_pairs,
                    );
                    scene.add(&cloned);
                } else {
                    scene.add(node);
                }
            }
            rebind_cloned_skins(&cloned_pairs, &clone_lookup);
            node_clones.extend(
                cloned_pairs
                    .iter()
                    .map(|(source, clone)| (source.borrow().id, clone.borrow().id)),
            );
        }

        // `GLTFParser.parse`: update world matrices (and `SkinnedMesh` bind
        // matrix inverses) on every loaded scene and camera.
        for scene in &scenes {
            scene.update_matrix_world(true);
        }
        for camera in &mut cameras {
            camera.update_matrix_world();
        }
        for camera in &mut camera_instances {
            camera.update_matrix_world();
        }

        let animations = self.load_animations(&nodes, &primitives)?;

        let scene_index = json_usize(&self.json, "scene").unwrap_or(0);
        let scene = scenes
            .get(scene_index)
            .cloned()
            .ok_or(GltfError::MissingField { what: "scenes" })?;

        let mut user_data = serde_json::Map::new();
        add_unknown_extensions_to_user_data(&mut user_data, &self.json);
        assign_extras_to_user_data(&mut user_data, &self.json);

        Ok(Gltf {
            scene,
            scenes,
            nodes,
            animations,
            cameras,
            skins,
            primitives,
            skinned_meshes,
            materials,
            textures,
            images,
            asset: self.json.get("asset").cloned().unwrap_or(Value::Null),
            user_data,
            json: self.json.clone(),
            camera_instances,
            primitive_instances,
            node_clones,
        })
    }

    /// `GLTFParser.loadCamera`, cached by camera index.
    ///
    /// A camera three.js can't build either warns and is skipped: no `type`, an
    /// unknown `type`, or a missing required parameter (for which three.js
    /// returns a camera with a `NaN` projection).
    fn ensure_camera(
        &mut self,
        index: usize,
        cache: &mut HashMap<usize, Option<GltfCamera>>,
    ) -> Result<(), Error> {
        if cache.contains_key(&index) {
            return Ok(());
        }

        let camera_def = self
            .json
            .pointer(&format!("/cameras/{index}"))
            .ok_or(GltfError::MissingIndex {
                kind: "camera",
                index,
            })?
            .clone();

        let Some(camera) = build_camera(&camera_def) else {
            eprintln!("THREE.GLTFLoader: Missing camera parameters.");
            cache.insert(index, None);
            return Ok(());
        };

        if let Some(name) = camera_def
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            camera.node().borrow_mut().name = self.create_unique_name(Some(name));
        }

        assign_extras_to_user_data(&mut camera.node().borrow_mut().user_data, &camera_def);

        cache.insert(index, Some(camera));
        Ok(())
    }

    /// `GLTFLightsExtension._loadLight`, cached by light index.
    fn ensure_light(
        &mut self,
        index: usize,
        cache: &mut HashMap<usize, ObjectRef>,
    ) -> Result<(), Error> {
        if cache.contains_key(&index) {
            return Ok(());
        }

        let light_def = self
            .json
            .pointer(&format!("/extensions/KHR_lights_punctual/lights/{index}"))
            .ok_or(GltfError::MissingIndex {
                kind: "light",
                index,
            })?
            .clone();

        // `color.setRGB( r, g, b, LinearSRGBColorSpace )`: glTF light colours
        // are already linear sRGB, matching `Color::new`.
        let color = light_def
            .get("color")
            .and_then(Value::as_array)
            .and_then(|c| {
                Some(Color::new(
                    c.first()?.as_f64()?,
                    c.get(1)?.as_f64()?,
                    c.get(2)?.as_f64()?,
                ))
            })
            .unwrap_or_else(|| Color::new(1.0, 1.0, 1.0));

        let intensity = light_def
            .get("intensity")
            .and_then(Value::as_f64)
            .unwrap_or(1.0);
        let range = light_def
            .get("range")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);

        let light_type = light_def.get("type").and_then(Value::as_str).unwrap_or("");

        let light_node = match light_type {
            "directional" => {
                let node = DirectionalLight::new(color, intensity);
                attach_light_target(&node);
                node
            }
            "point" => PointLight::new(color, intensity, range),
            "spot" => {
                let node = SpotLight::new(color, intensity);
                let spot = light_def.get("spot");
                let inner = spot
                    .and_then(|s| s.get("innerConeAngle"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let outer = spot
                    .and_then(|s| s.get("outerConeAngle"))
                    .and_then(Value::as_f64)
                    .unwrap_or(DEFAULT_SPOT_OUTER_CONE_ANGLE);
                {
                    let mut object = node.borrow_mut();
                    let light = object
                        .light_mut()
                        .expect("three-rs: SpotLight::new builds a light");
                    light.distance = range;
                    light.angle = outer;
                    light.penumbra = 1.0 - inner / outer;
                }
                attach_light_target(&node);
                node
            }
            other => return Err(GltfError::UnsupportedLightType(other.to_string()).into()),
        };

        // Reset default `(0, 1, 0)` on `DirectionalLight` / `SpotLight` to the
        // origin so node-level transforms apply cleanly.
        light_node.borrow_mut().position.set(0.0, 0.0, 0.0);

        let raw_name = light_def
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("light_{index}"));
        let unique_name = self.create_unique_name(Some(&raw_name));
        {
            let mut object = light_node.borrow_mut();
            object.name = unique_name;
            assign_extras_to_user_data(&mut object.user_data, &light_def);
        }

        cache.insert(index, light_node);
        Ok(())
    }

    /// `GLTFParser.createUniqueName`.
    fn create_unique_name(&mut self, original: Option<&str>) -> String {
        let sanitized = sanitize_node_name(original.unwrap_or(""));

        match self.node_names_used.get_mut(&sanitized) {
            Some(count) => {
                *count += 1;
                format!("{sanitized}_{count}")
            }
            None => {
                self.node_names_used.insert(sanitized.clone(), 0);
                sanitized
            }
        }
    }

    /// `GLTFParser.loadNode` DFS order: `_loadNodeShallow`, children, then
    /// `loadSkin`'s joint `_loadNodeShallow` calls. Rejects cycles in
    /// `children` with [`GltfError::CyclicNodeHierarchy`].
    fn visit_node_tree(&mut self, pass: &mut NodePass, index: usize) -> Result<(), Error> {
        let node_defs = pass.node_defs;
        if index >= node_defs.len() {
            return Err(GltfError::MissingIndex {
                kind: "node",
                index,
            }
            .into());
        }
        match pass.visit_state[index] {
            VisitState::Visited => return Ok(()),
            VisitState::Visiting => {
                return Err(GltfError::CyclicNodeHierarchy { node: index }.into());
            }
            VisitState::Unvisited => {}
        }
        pass.visit_state[index] = VisitState::Visiting;

        self.load_node_shallow(pass, index)?;

        for child in node_defs[index]
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let child_idx = checked_index(child, node_defs.len(), "node")?;
            self.visit_node_tree(pass, child_idx)?;
        }

        // Mark visited before skin joints so an ancestor bone referenced by a
        // descendant's skin is not mistaken for a `children` cycle.
        pass.visit_state[index] = VisitState::Visited;

        if let Some(skin_idx) = optional_index(node_defs[index].get("skin"), "skin")? {
            let skin_def = pass
                .skin_defs
                .get(skin_idx)
                .ok_or(GltfError::MissingIndex {
                    kind: "skin",
                    index: skin_idx,
                })?;
            for joint in skin_def
                .get("joints")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                let joint_idx = checked_index(joint, node_defs.len(), "node")?;
                self.load_node_shallow(pass, joint_idx)?;
            }
        }

        Ok(())
    }

    /// `GLTFParser._loadNodeShallow`: memoized shallow parse of a single node,
    /// reserving `nodeDef.name`, then camera and light names in three.js order.
    fn load_node_shallow(&mut self, pass: &mut NodePass, index: usize) -> Result<(), Error> {
        if pass.nodes[index].is_some() {
            return Ok(());
        }
        let node_def = &pass.node_defs[index];

        // `_loadNodeShallow`: reserve `nodeDef.name` before its dependencies so
        // the node keeps the intended name. An unnamed node keeps `''` and does
        // not reserve a name.
        let node_name = match node_def.get("name").and_then(Value::as_str) {
            Some(name) if !name.is_empty() => self.create_unique_name(Some(name)),
            _ => String::new(),
        };

        let mesh_index = optional_index(node_def.get("mesh"), "mesh")?;
        let skin_index = optional_index(node_def.get("skin"), "skin")?;
        if let Some(skin_idx) = skin_index {
            if skin_idx >= pass.skin_defs.len() {
                return Err(GltfError::MissingIndex {
                    kind: "skin",
                    index: skin_idx,
                }
                .into());
            }
        }
        let camera_index = node_camera_index(node_def)?;
        let light_index = node_light_index(node_def)?;

        let camera_node = match camera_index {
            Some(cam_idx) => {
                self.ensure_camera(cam_idx, &mut pass.cameras)?;
                match pass.cameras.get(&cam_idx).and_then(Option::as_ref) {
                    Some(template) if pass.camera_refs.is_shared(cam_idx) => {
                        let instance = clone_camera_instance(template);
                        let use_idx = pass.camera_refs.next_use(cam_idx);
                        instance
                            .node()
                            .borrow_mut()
                            .name
                            .push_str(&format!("_instance_{use_idx}"));
                        let node = instance.node().clone();
                        pass.camera_instances.push(instance);
                        Some(node)
                    }
                    Some(template) => Some(template.node().clone()),
                    None => None,
                }
            }
            None => None,
        };

        let light_node = match light_index {
            Some(l_idx) => {
                self.ensure_light(l_idx, &mut pass.lights)?;
                if pass.light_refs.is_shared(l_idx) {
                    let instance = clone_light_instance(&pass.lights[&l_idx]);
                    let use_idx = pass.light_refs.next_use(l_idx);
                    instance
                        .borrow_mut()
                        .name
                        .push_str(&format!("_instance_{use_idx}"));
                    Some(instance)
                } else {
                    Some(pass.lights[&l_idx].clone())
                }
            }
            None => None,
        };

        let attachment_count = usize::from(mesh_index.is_some())
            + usize::from(camera_node.is_some())
            + usize::from(light_node.is_some());

        let node = if pass.joints[index] {
            // `_loadNodeShallow`: a joint stays a `Bone` and every attachment
            // (including a single mesh) hangs off it as a child.
            let bone = Bone::new();
            if let Some(mesh) = mesh_index {
                let holder = Object3D::new_node();
                bone.add(&holder);
                pass.mesh_attachments.push(MeshAttachment {
                    node: index,
                    mesh,
                    target: holder,
                    skin: skin_index,
                });
            }
            if let Some(cam) = camera_node {
                bone.add(&cam);
            }
            if let Some(light) = light_node {
                bone.add(&light);
            }
            bone
        } else if attachment_count > 1 {
            let group = Group::new();
            if let Some(mesh) = mesh_index {
                let holder = Object3D::new_node();
                group.add(&holder);
                pass.mesh_attachments.push(MeshAttachment {
                    node: index,
                    mesh,
                    target: holder,
                    skin: skin_index,
                });
            }
            if let Some(cam) = camera_node {
                group.add(&cam);
            }
            if let Some(light) = light_node {
                group.add(&light);
            }
            group
        } else if let Some(cam) = camera_node {
            cam
        } else if let Some(light) = light_node {
            light
        } else {
            let plain = Object3D::new_node();
            if let Some(mesh) = mesh_index {
                pass.mesh_attachments.push(MeshAttachment {
                    node: index,
                    mesh,
                    target: plain.clone(),
                    skin: skin_index,
                });
            }
            plain
        };

        {
            let mut object = node.borrow_mut();
            if !node_name.is_empty() {
                if let Some(raw_name) = node_def.get("name").and_then(Value::as_str) {
                    object
                        .user_data
                        .insert("name".to_string(), Value::String(raw_name.to_string()));
                }
                object.name = node_name;
            }
            assign_extras_to_user_data(&mut object.user_data, node_def);
            add_unknown_extensions_to_user_data(&mut object.user_data, node_def);
            apply_node_transform(&mut object, node_def);
        }

        pass.nodes[index] = Some(node);
        Ok(())
    }

    /// Loads the meshes queued by [`Self::load_node_shallow`], in that order.
    fn load_attached_meshes(
        &mut self,
        pass: &mut NodePass,
        primitives_by_node: &mut [Vec<GltfPrimitive>],
    ) -> Result<(), Error> {
        for attached in pass.mesh_attachments.drain(..) {
            let node_weights: Option<Vec<f64>> = pass.node_defs[attached.node]
                .get("weights")
                .and_then(Value::as_array)
                .map(|w| w.iter().filter_map(Value::as_f64).collect());
            let template = match pass.meshes.entry(attached.mesh) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let skinned = pass.skinned_meshes.contains(&attached.mesh);
                    let normalized = pass.normalized_primitives;
                    entry.insert(self.load_mesh(attached.mesh, skinned, normalized)?)
                }
            };
            let instances = self.load_instances(&pass.node_defs[attached.node], template)?;
            let instance = pass
                .mesh_refs
                .is_shared(attached.mesh)
                .then(|| pass.mesh_refs.next_use(attached.mesh));
            primitives_by_node[attached.node] = template.attach(
                &attached.target,
                attached.skin,
                instance,
                node_weights.as_deref(),
                instances,
            );
        }
        Ok(())
    }

    /// `GLTFParser.loadMesh` + `loadGeometries` + `addPrimitiveAttributes`.
    /// `skinned` is `meshDef.isSkinnedMesh`.
    ///
    /// **Divergence from three.js 5f610f5**: a node with no `skin` that shares
    /// a skinned mesh gets a plain `Mesh` over the same geometry. three gives
    /// it a `SkinnedMesh` with no skeleton, which cannot be drawn.
    fn load_mesh(
        &mut self,
        index: usize,
        skinned: bool,
        normalized: &HashSet<String>,
    ) -> Result<MeshTemplate, Error> {
        let mesh_def = self
            .json
            .pointer(&format!("/meshes/{index}"))
            .ok_or(GltfError::MissingIndex {
                kind: "mesh",
                index,
            })?
            .clone();

        let primitive_defs = mesh_def
            .get("primitives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let weights: Vec<f64> = mesh_def
            .get("weights")
            .and_then(Value::as_array)
            .map(|w| w.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();

        let target_names: Vec<String> = mesh_def
            .pointer("/extras/targetNames")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        // `GLTFParser.loadMesh` gives every primitive a unique name derived
        // from `meshDef.name || ('mesh_' + meshIndex)`.
        let fallback = format!("mesh_{index}");
        let base_name = mesh_def
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&fallback);
        let mut primitives = Vec::new();

        for (i, primitive) in primitive_defs.iter().enumerate() {
            let mode = PrimitiveMode::parse(primitive)?;
            let kind = mode.kind();
            let geometry = self.load_geometry(index, i, primitive, mode, normalized)?;

            let skinned = skinned
                && kind == PrimitiveKind::Mesh
                && {
                    let has_attributes =
                        geometry.has_attribute("skinIndex") && geometry.has_attribute("skinWeight");
                    if !has_attributes {
                        eprintln!(
                        "THREE.GLTFLoader: Missing skinIndex or skinWeight attributes. Skinning disabled."
                    );
                    }
                    has_attributes
                };

            // `mesh.name = parser.createUniqueName( meshDef.name || ( 'mesh_' + meshIndex ) )`
            let name = self.create_unique_name(Some(base_name));

            // `updateMorphTargets( mesh, meshDef )`
            let target_count = geometry
                .morph_attributes()
                .next()
                .map_or(0, |(_, targets)| targets.len());
            let mut morph_target_influences = vec![0.0; target_count];
            // `Mesh.updateMorphTargets()` names the targets by number.
            let mut morph_target_dictionary =
                (0..target_count).map(|i| (i.to_string(), i)).collect();
            if target_count > 0 {
                apply_morph_weights(&mut morph_target_influences, &weights);
                if target_names.len() == target_count {
                    morph_target_dictionary = target_names.iter().cloned().zip(0..).collect();
                } else if !target_names.is_empty() {
                    eprintln!(
                        "THREE.GLTFLoader: Invalid extras.targetNames length. Ignoring names."
                    );
                }
            }

            let mut user_data = serde_json::Map::new();
            assign_extras_to_user_data(&mut user_data, &mesh_def);
            add_unknown_extensions_to_user_data(&mut user_data, primitive);

            primitives.push(PrimitiveTemplate {
                name,
                geometry,
                material: json_usize(primitive, "material"),
                kind,
                skinned,
                user_data,
                morph_target_influences,
                morph_target_dictionary,
            });
        }

        // `meshDef.extensions` goes on the mesh when it is alone, else on the
        // `Group`.
        let mut group_user_data = serde_json::Map::new();
        add_unknown_extensions_to_user_data(
            match primitives.as_mut_slice() {
                [primitive] => &mut primitive.user_data,
                _ => &mut group_user_data,
            },
            &mesh_def,
        );

        Ok(MeshTemplate {
            primitives,
            group_user_data,
        })
    }

    /// The cache keys of every primitive a skinned mesh draws as a
    /// `SkinnedMesh`: `loadMesh` normalizes the skin weights of those
    /// geometries in place, for every mesh that shares them.
    fn skinned_primitive_keys(&self, skinned_meshes: &HashSet<usize>) -> HashSet<String> {
        skinned_meshes
            .iter()
            .filter_map(|mesh| self.json.pointer(&format!("/meshes/{mesh}/primitives")))
            .filter_map(Value::as_array)
            .flatten()
            .filter(|primitive| {
                PrimitiveMode::parse(primitive).is_ok_and(|mode| mode.kind() == PrimitiveKind::Mesh)
            })
            .map(primitive_key)
            .collect()
    }

    /// `GLTFParser.loadGeometries` for one primitive: its cached geometry, or
    /// a new one with strips and fans converted to triangles. `normalized`
    /// holds the keys from [`Self::skinned_primitive_keys`].
    fn load_geometry(
        &mut self,
        mesh: usize,
        index: usize,
        primitive: &Value,
        mode: PrimitiveMode,
        normalized: &HashSet<String>,
    ) -> Result<Rc<BufferGeometry>, Error> {
        let key = primitive_key(primitive);
        if let Some(geometry) = self.primitive_cache.get(&key) {
            return Ok(geometry.clone());
        }

        let mut geometry = self.build_geometry(mesh, index, primitive)?;
        match mode {
            PrimitiveMode::TriangleStrip => {
                to_triangles_draw_mode(&mut geometry, DrawMode::TriangleStrip);
            }
            PrimitiveMode::TriangleFan => {
                to_triangles_draw_mode(&mut geometry, DrawMode::TriangleFan);
            }
            PrimitiveMode::LineLoop => close_line_loop(&mut geometry),
            _ => {}
        }
        // Before the geometry is shared, so every instance sees the same one.
        if geometry.has_attribute("skinIndex") && normalized.contains(&key) {
            normalize_geometry_skin_weights(&mut geometry);
        }

        let geometry = Rc::new(geometry);
        self.primitive_cache.insert(key, geometry.clone());
        Ok(geometry)
    }

    /// `addPrimitiveAttributes` + `addMorphTargets`, after the Draco decoder.
    fn build_geometry(
        &self,
        mesh: usize,
        index: usize,
        primitive: &Value,
    ) -> Result<BufferGeometry, Error> {
        let mut geometry = BufferGeometry::new();

        // `GLTFDracoMeshCompressionExtension.decodePrimitive`, then
        // `addPrimitiveAttributes` fills in whatever it did not set.
        if let Some(draco) = self.draco_primitive(mesh, index, primitive)? {
            for attribute in &draco.attributes {
                geometry.set_attribute(&attribute.name, draco_buffer_attribute(attribute));
            }
            geometry.index = draco.index.map(|v| BufferAttribute::uint32(v, 1, false));
        }

        for (semantic, accessor) in primitive
            .get("attributes")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
        {
            let Some(accessor) = accessor.as_u64() else {
                continue;
            };
            let name = attribute_name(&semantic);
            // `if ( threeAttributeName in geometry.attributes ) continue;`
            if geometry.get_attribute(&name).is_some() {
                continue;
            }
            let mut attribute = self.attribute(accessor as usize)?;
            // `JOINTS_0` is an unnormalized `Uint8`/`Uint16` accessor and
            // stays one in three.js all the way to
            // `WebGPUAttributeUtils.createAttribute()`; `skinning()` reads
            // it as a `uvec4`.
            if name == "skinIndex" {
                let values = attribute.array().iter().map(|v| *v as u32).collect();
                attribute = BufferAttribute::uint32(values, attribute.item_size, false);
            }
            geometry.set_attribute(&name, attribute);
        }

        // `if ( primitiveDef.indices !== undefined && ! geometry.index )`
        if let (Some(accessor), None) = (json_usize(primitive, "indices"), &geometry.index) {
            geometry.index = Some(self.index_attribute(accessor)?.into());
        }

        // `// Relative morph targets`
        let targets = primitive
            .get("targets")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        for semantic in MORPH_SEMANTICS {
            if !targets.iter().any(|target| target.get(semantic).is_some()) {
                continue;
            }
            geometry.morph_targets_relative = true;

            let name = attribute_name(semantic);
            let mut attributes = Vec::new();
            for target in &targets {
                attributes.push(match json_usize(target, semantic) {
                    Some(accessor) => self.attribute(accessor)?,
                    // **Divergence from three.js 5f610f5**: a target without
                    // the semantic is no displacement, as glTF defines it.
                    // three adds the base attribute as if it were a delta.
                    None => geometry.get_attribute(&name).map_or_else(
                        || BufferAttribute::new(Vec::new(), 3),
                        |base| {
                            let zeros = vec![0.0; base.count() * base.item_size];
                            BufferAttribute::new(zeros, base.item_size)
                        },
                    ),
                });
            }
            geometry.set_morph_attribute(&name, attributes);
        }

        Ok(geometry)
    }

    /// `GLTFMeshGpuInstancing.createNodeMesh`'s per-instance data, or `None`
    /// when the node is not instanced: no attributes, or a mesh with points
    /// or lines in it, which three.js then draws once.
    fn load_instances(
        &self,
        node_def: &Value,
        mesh: &MeshTemplate,
    ) -> Result<Option<Rc<Instances>>, Error> {
        let Some(accessors) = node_def
            .pointer("/extensions/EXT_mesh_gpu_instancing/attributes")
            .and_then(Value::as_object)
            .filter(|accessors| !accessors.is_empty())
        else {
            return Ok(None);
        };
        if mesh
            .primitives
            .iter()
            .any(|p| p.kind != PrimitiveKind::Mesh)
        {
            return Ok(None);
        }

        let mut attributes = Vec::with_capacity(accessors.len());
        for (name, accessor) in accessors {
            let accessor = accessor.as_u64().ok_or(GltfError::MissingField {
                what: "EXT_mesh_gpu_instancing attribute accessor",
            })? as usize;
            attributes.push((name.clone(), self.attribute(accessor)?));
        }
        // The extension requires equal counts; the smallest is in every range.
        let count = attributes.iter().map(|(_, a)| a.count()).min().unwrap_or(0);

        let mut take = |name: &str| {
            let at = attributes.iter().position(|(key, _)| key == name)?;
            Some(attributes.swap_remove(at).1)
        };
        let translation = take("TRANSLATION");
        let rotation = take("ROTATION");
        let scale = take("SCALE");
        // **Divergence from three.js 5f610f5**: the alpha of a four-component
        // colour is dropped. three keeps it and then reads the array three
        // floats at a time, so every instance but the first is miscoloured.
        let color = take("_COLOR_0").filter(|a| a.item_size >= 3).map(|a| {
            (0..count)
                .flat_map(|i| (0..3).map(move |c| (i, c)))
                .map(|(i, c)| a.get_component(i, c) as f32)
                .collect()
        });

        let matrices = (0..count)
            .map(|i| {
                let position = translation
                    .as_ref()
                    .map_or(Vector3::ZERO, |a| a.get_vector3(i));
                let quaternion = rotation.as_ref().map_or_else(Quaternion::default, |a| {
                    Quaternion::new(a.get_x(i), a.get_y(i), a.get_z(i), a.get_w(i))
                });
                let scale = scale
                    .as_ref()
                    .map_or(Vector3::new(1.0, 1.0, 1.0), |a| a.get_vector3(i));
                let mut matrix = Matrix4::identity();
                matrix.compose(&position, &quaternion, &scale);
                matrix
            })
            .collect();

        let attributes = attributes
            .into_iter()
            .map(|(name, a)| {
                let array = a.array().clone();
                (name, BufferAttribute::new_instanced(array, a.item_size))
            })
            .collect();
        Ok(Some(Rc::new(Instances {
            matrices,
            color,
            attributes,
        })))
    }

    /// `GLTFDracoMeshCompressionExtension.decodePrimitive` for mesh `mesh`'s
    /// primitive `index`, or `None` when it is not Draco-compressed.
    ///
    /// Every attribute the extension lists is requested by its unique id,
    /// as the typed array its accessor's `componentType` names, and then
    /// takes the accessor's `normalized`. An extension attribute with no
    /// accessor in `primitive.attributes` has no type to ask for; three.js
    /// throws there (`TypedArray` is `undefined` in `decodeAttribute`), and
    /// so does this.
    fn draco_primitive(
        &self,
        mesh: usize,
        index: usize,
        primitive: &Value,
    ) -> Result<Option<DracoPrimitive>, Error> {
        let Some(extension) = primitive.pointer("/extensions/KHR_draco_mesh_compression") else {
            return Ok(None);
        };
        let draco_error = |reason: String| -> Error {
            GltfError::Draco {
                mesh,
                primitive: index,
                reason,
            }
            .into()
        };

        let buffer_view = json_usize(extension, "bufferView").ok_or(GltfError::MissingField {
            what: "KHR_draco_mesh_compression.bufferView",
        })?;
        let accessors = primitive.get("attributes").and_then(Value::as_object);

        let mut requests = Vec::new();
        for (semantic, unique_id) in extension
            .get("attributes")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let name = attribute_name(semantic);
            let unique_id = unique_id
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .ok_or_else(|| draco_error(format!("bad unique id for {semantic}")))?;
            let accessor = accessors
                .and_then(|accessors| accessors.get(semantic))
                .and_then(Value::as_u64)
                .and_then(|accessor| self.json.pointer(&format!("/accessors/{accessor}")))
                .ok_or_else(|| {
                    draco_error(format!("{semantic} has no accessor to take a type from"))
                })?;
            let component_type = accessor
                .get("componentType")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let array_type = DracoArrayType::from_component_type(component_type)
                .ok_or(GltfError::UnsupportedComponentType(component_type as i64))?;

            requests.push(DracoRequest {
                name,
                unique_id,
                array_type,
                normalized: accessor.get("normalized").and_then(Value::as_bool) == Some(true),
            });
        }

        let data = self.buffer_view(buffer_view)?;
        draco::decode_primitive(data, &requests)
            .map(Some)
            .map_err(draco_error)
    }

    /// The Draco primitives of a glTF, as `DRACOLoader` hands them to
    /// `GLTFLoader`: typed arrays, `normalized` flags and index as three.js
    /// has them, before this crate's [`BufferAttribute`] widens them to
    /// `f32`. Each comes with its mesh and primitive index.
    ///
    /// For comparing against three.js (`tests/gltf_draco.rs`); a load goes
    /// through [`GltfLoader::load`].
    #[doc(hidden)]
    pub fn draco_primitives(
        path: impl AsRef<Path>,
    ) -> Result<Vec<(usize, usize, DracoPrimitive)>, Error> {
        let loader = Self::open(path.as_ref(), &LoaderBase::default(), false)?;
        let mut out = Vec::new();

        for (m, mesh) in loader
            .json
            .get("meshes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            for (p, primitive) in mesh
                .get("primitives")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                if let Some(draco) = loader.draco_primitive(m, p, primitive)? {
                    out.push((m, p, draco));
                }
            }
        }

        Ok(out)
    }

    /// `GLTFParser.loadMaterial`, as a data record.
    fn load_materials(&self) -> Vec<GltfMaterial> {
        let mut materials = Vec::new();

        for material_def in self
            .json
            .get("materials")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let pbr = material_def.get("pbrMetallicRoughness");

            let base_color_factor = pbr
                .and_then(|pbr| pbr.get("baseColorFactor"))
                .and_then(Value::as_array)
                .map(|v| {
                    let mut out = [1.0; 4];
                    for (i, slot) in out.iter_mut().enumerate() {
                        if let Some(value) = v.get(i).and_then(Value::as_f64) {
                            *slot = value;
                        }
                    }
                    out
                })
                .unwrap_or([1.0; 4]);

            let emissive_factor = material_def
                .get("emissiveFactor")
                .and_then(Value::as_array)
                .map(|v| {
                    let mut out = [0.0; 3];
                    for (i, slot) in out.iter_mut().enumerate() {
                        if let Some(value) = v.get(i).and_then(Value::as_f64) {
                            *slot = value;
                        }
                    }
                    out
                })
                .unwrap_or([0.0; 3]);

            materials.push(GltfMaterial {
                bump_factor: material_def
                    .pointer("/extensions/EXT_materials_bump")
                    .map(|bump| {
                        bump.get("bumpFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(1.0)
                    }),
                bump_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/EXT_materials_bump/bumpTexture"),
                ),
                name: material_def
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                base_color_factor,
                base_color_texture: GltfTextureRef::parse(
                    pbr.and_then(|pbr| pbr.get("baseColorTexture")),
                ),
                metallic_factor: pbr
                    .and_then(|pbr| pbr.get("metallicFactor"))
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0),
                roughness_factor: pbr
                    .and_then(|pbr| pbr.get("roughnessFactor"))
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0),
                metallic_roughness_texture: GltfTextureRef::parse(
                    pbr.and_then(|pbr| pbr.get("metallicRoughnessTexture")),
                ),
                normal_texture: GltfTextureRef::parse(material_def.get("normalTexture")),
                normal_scale: material_def
                    .pointer("/normalTexture/scale")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0),
                occlusion_texture: GltfTextureRef::parse(material_def.get("occlusionTexture")),
                occlusion_strength: material_def
                    .pointer("/occlusionTexture/strength")
                    .and_then(Value::as_f64),
                emissive_texture: GltfTextureRef::parse(material_def.get("emissiveTexture")),
                emissive_factor,
                alpha_mode: material_def
                    .get("alphaMode")
                    .and_then(Value::as_str)
                    .unwrap_or("OPAQUE")
                    .to_string(),
                alpha_cutoff: material_def
                    .get("alphaCutoff")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.5),
                double_sided: material_def
                    .get("doubleSided")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                extensions: material_def
                    .get("extensions")
                    .and_then(Value::as_object)
                    .map(|map| map.keys().cloned().collect())
                    .unwrap_or_default(),
                // `GLTFMaterialsIor.extendParams`
                ior: material_def
                    .pointer("/extensions/KHR_materials_ior/ior")
                    .and_then(Value::as_f64),
                // `GLTFMaterialsSpecular.extendParams`
                specular_factor: material_def
                    .pointer("/extensions/KHR_materials_specular")
                    .map(|specular| {
                        specular
                            .get("specularFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(1.0)
                    }),
                specular_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_specular/specularTexture"),
                ),
                specular_color_factor: material_def
                    .pointer("/extensions/KHR_materials_specular/specularColorFactor")
                    .and_then(Value::as_array)
                    .map(|v| {
                        let mut out = [1.0; 3];
                        for (i, slot) in out.iter_mut().enumerate() {
                            if let Some(value) = v.get(i).and_then(Value::as_f64) {
                                *slot = value;
                            }
                        }
                        out
                    })
                    .unwrap_or([1.0; 3]),
                specular_color_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_specular/specularColorTexture"),
                ),
                // `GLTFMaterialsSheenExtension.extendMaterialParams`, which
                // starts from `sheenColor = black`, `sheenRoughness = 0` and
                // `sheen = 1` before reading the two factors.
                sheen: material_def
                    .pointer("/extensions/KHR_materials_sheen")
                    .map(|sheen| GltfSheen {
                        color_factor: sheen
                            .get("sheenColorFactor")
                            .and_then(Value::as_array)
                            .map(|v| {
                                let mut out = [0.0; 3];
                                for (i, slot) in out.iter_mut().enumerate() {
                                    if let Some(value) = v.get(i).and_then(Value::as_f64) {
                                        *slot = value;
                                    }
                                }
                                out
                            })
                            .unwrap_or([0.0; 3]),
                        roughness_factor: sheen
                            .get("sheenRoughnessFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0),
                    }),
                sheen_color_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_sheen/sheenColorTexture"),
                ),
                sheen_roughness_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_sheen/sheenRoughnessTexture"),
                ),
                // `GLTFMaterialsDiffuseRoughnessExtension.extendMaterialParams`
                diffuse_roughness_factor: material_def
                    .pointer("/extensions/KHR_materials_diffuse_roughness")
                    .map(|extension| {
                        extension
                            .get("diffuseRoughnessFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    }),
                diffuse_roughness_texture: GltfTextureRef::parse(material_def.pointer(
                    "/extensions/KHR_materials_diffuse_roughness/diffuseRoughnessTexture",
                )),
                dispersion: material_def
                    .pointer("/extensions/KHR_materials_dispersion")
                    .map(|ext| ext.get("dispersion").and_then(Value::as_f64).unwrap_or(0.0)),
                // `GLTFMaterialsEmissiveStrength.extendMaterialParams`
                emissive_strength: material_def
                    .pointer("/extensions/KHR_materials_emissive_strength/emissiveStrength")
                    .and_then(Value::as_f64),
                // `GLTFMaterialsAnisotropy.extendMaterialParams`
                anisotropy_strength: material_def
                    .pointer("/extensions/KHR_materials_anisotropy")
                    .map(|ext| {
                        ext.get("anisotropyStrength")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    }),
                anisotropy_rotation: material_def
                    .pointer("/extensions/KHR_materials_anisotropy/anisotropyRotation")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                anisotropy_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_anisotropy/anisotropyTexture"),
                ),
                // `GLTFMaterialsIridescenceExtension.extendMaterialParams`:
                // the range starts at `[ 100, 400 ]` and each end is
                // overwritten only when the extension names it.
                iridescence: material_def
                    .pointer("/extensions/KHR_materials_iridescence")
                    .map(|ext| {
                        let field = |name: &str, default: f64| {
                            ext.get(name).and_then(Value::as_f64).unwrap_or(default)
                        };
                        GltfIridescence {
                            factor: field("iridescenceFactor", 0.0),
                            ior: field("iridescenceIor", 1.3),
                            thickness_range: [
                                field("iridescenceThicknessMinimum", 100.0),
                                field("iridescenceThicknessMaximum", 400.0),
                            ],
                        }
                    }),
                iridescence_texture: GltfTextureRef::parse(
                    material_def
                        .pointer("/extensions/KHR_materials_iridescence/iridescenceTexture"),
                ),
                iridescence_thickness_texture: GltfTextureRef::parse(
                    material_def.pointer(
                        "/extensions/KHR_materials_iridescence/iridescenceThicknessTexture",
                    ),
                ),
                // `GLTFMaterialsClearcoat.extendMaterialParams`
                clearcoat_factor: material_def
                    .pointer("/extensions/KHR_materials_clearcoat")
                    .map(|ext| {
                        ext.get("clearcoatFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    }),
                clearcoat_roughness_factor: material_def
                    .pointer("/extensions/KHR_materials_clearcoat/clearcoatRoughnessFactor")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                clearcoat_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_clearcoat/clearcoatTexture"),
                ),
                clearcoat_roughness_texture: GltfTextureRef::parse(
                    material_def
                        .pointer("/extensions/KHR_materials_clearcoat/clearcoatRoughnessTexture"),
                ),
                clearcoat_normal_texture: GltfTextureRef::parse(
                    material_def
                        .pointer("/extensions/KHR_materials_clearcoat/clearcoatNormalTexture"),
                ),
                clearcoat_normal_scale: material_def
                    .pointer("/extensions/KHR_materials_clearcoat/clearcoatNormalTexture/scale")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0),
                // `GLTFMaterialsTransmission.extendMaterialParams`
                transmission_factor: material_def
                    .pointer("/extensions/KHR_materials_transmission")
                    .map(|ext| {
                        ext.get("transmissionFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    }),
                transmission_texture: GltfTextureRef::parse(
                    material_def
                        .pointer("/extensions/KHR_materials_transmission/transmissionTexture"),
                ),
                // `GLTFMaterialsVolume.extendMaterialParams`
                thickness_factor: material_def
                    .pointer("/extensions/KHR_materials_volume")
                    .map(|ext| {
                        ext.get("thicknessFactor")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    }),
                thickness_texture: GltfTextureRef::parse(
                    material_def.pointer("/extensions/KHR_materials_volume/thicknessTexture"),
                ),
                attenuation_distance: material_def
                    .pointer("/extensions/KHR_materials_volume/attenuationDistance")
                    .and_then(Value::as_f64)
                    .unwrap_or(f64::INFINITY),
                attenuation_color: material_def
                    .pointer("/extensions/KHR_materials_volume/attenuationColor")
                    .and_then(Value::as_array)
                    .map(|v| {
                        let mut out = [1.0; 3];
                        for (i, slot) in out.iter_mut().enumerate() {
                            if let Some(value) = v.get(i).and_then(Value::as_f64) {
                                *slot = value;
                            }
                        }
                        out
                    })
                    .unwrap_or([1.0; 3]),
            });
        }

        materials
    }

    /// `GLTFParser.loadTexture`, as a data record.
    ///
    /// `GLTFParser.loadTexture` asks the texture extensions first, and
    /// `GLTFTextureWebPExtension.loadTexture` answers for any texture that
    /// carries `EXT_texture_webp`, with the extension's `source`; the
    /// texture's own `source` (a PNG or JPEG fallback, when there is one) is
    /// then never read. The port decodes WebP (issue #179), so it always
    /// takes that branch, as a browser does.
    ///
    /// `EXT_texture_avif` is not read: the port has no AVIF decoder, so a
    /// file that requires it is refused by `check_required_extensions`, and
    /// one that only uses it gets the texture's fallback `source`. That is
    /// what three.js does in a browser without AVIF support.
    fn load_textures(&self) -> Vec<GltfTexture> {
        self.json
            .get("textures")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .map(|texture| GltfTexture {
                source: texture.pointer("/extensions/EXT_texture_webp").map_or_else(
                    || json_usize(texture, "source"),
                    |webp| json_usize(webp, "source"),
                ),
                sampler: json_usize(texture, "sampler"),
                basisu_source: texture
                    .pointer("/extensions/KHR_texture_basisu")
                    .and_then(|extension| json_usize(extension, "source")),
            })
            .collect()
    }

    /// `GLTFParser.loadImageSource`: the bytes, not the decoded texture.
    fn load_images(&self) -> Result<Vec<GltfImage>, Error> {
        let mut images = Vec::new();

        for image_def in self
            .json
            .get("images")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let uri = image_def
                .get("uri")
                .and_then(Value::as_str)
                .map(str::to_string);

            let data = match (&uri, json_usize(&image_def, "bufferView")) {
                (Some(uri), _) if uri.starts_with("data:") => decode_data_uri(uri)?,
                (Some(uri), _) => match self.load_uri(uri) {
                    Err(error @ Error::Aborted { .. }) => return Err(error),
                    result => result.unwrap_or_default(),
                },
                (None, Some(view)) => self.buffer_view(view)?.to_vec(),
                (None, None) => Vec::new(),
            };

            images.push(GltfImage {
                name: image_def
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                mime_type: image_def
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                uri,
                data,
            });
        }

        Ok(images)
    }

    /// `GLTFParser.loadTexture` + the sampler half of `assignTexture`: the
    /// decoded [`Texture`] for a glTF texture index.
    ///
    /// three.js caches by texture index inside `getDependency( 'texture', i )`,
    /// so one `Texture` object is shared by every slot that names the index —
    /// Michelle's ORM map reaches `metalnessMap` and `roughnessMap` as the same
    /// object, and the renderer therefore builds one mip chain, not two. The
    /// colour space is set by the *slot*, last write winning, exactly as
    /// `assignTexture( ..., colorSpace )` does.
    fn load_texture(
        &self,
        cache: &mut TextureCache,
        textures: &[GltfTexture],
        images: &[GltfImage],
        index: usize,
    ) -> Result<Option<Texture>, Error> {
        let Some(def) = textures.get(index) else {
            return Ok(None);
        };
        // `GLTFTextureBasisUExtension.loadTexture` runs before the default
        // `loadTexture`, and wins when the texture has the extension: the
        // KTX 2.0 image goes through `KTX2Loader` and `source`, if any, is
        // never read.
        let basisu = def.basisu_source.filter(|&source| source < images.len());
        let Some(source) = basisu.or(def.source) else {
            return Ok(None);
        };
        let Some(image) = images.get(source) else {
            return Ok(None);
        };

        // `( sourceDef.uri || sourceDef.bufferView ) + ':' + textureDef.sampler`
        let image_key = match image.uri.as_deref().filter(|uri| !uri.is_empty()) {
            Some(uri) => ImageKey::Uri(uri.to_string()),
            None => ImageKey::BufferView(
                self.json
                    .pointer(&format!("/images/{source}"))
                    .and_then(|image| json_usize(image, "bufferView")),
            ),
        };
        let key = (image_key, def.sampler);
        if let Some(texture) = cache.textures.get(&key) {
            return Ok(texture.clone());
        }

        // `loadImageSource`: one decode per image. The cache keeps it as decoded
        // and each sampler gets a clone, so no slot's colour space reaches another.
        let decoded = match cache.sources.entry(source) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let decoded = if basisu.is_some() {
                    let ktx2 = self.ktx2_loader.parse(&image.data);
                    ktx2.and_then(|ktx2| ktx2.into_texture())
                } else {
                    TextureLoader::new().from_bytes(&image.data, image.mime_type.as_deref())
                };
                // three.js logs, resolves the texture to `null`, and leaves
                // the material's slot empty.
                let decoded = decoded
                    .inspect_err(|error| {
                        let name = image.uri.as_deref().filter(|uri| !uri.starts_with("data:"));
                        eprintln!(
                            "THREE.GLTFLoader: Couldn't load texture {}: {error}",
                            name.map_or_else(|| format!("image {source}"), str::to_string)
                        );
                    })
                    .ok();
                entry.insert(decoded)
            }
        };
        let texture = decoded.as_ref().map(Texture::clone_texture);
        if let Some(texture) = &texture {
            self.apply_sampler(texture, def.sampler);
        }

        cache.textures.insert(key, texture.clone());
        Ok(texture)
    }

    /// `GLTFParser.loadTextureImage`'s texture parameters: `flipY` off, since
    /// glTF UVs start at the top left, and the sampler through `WEBGL_FILTERS`
    /// and `WEBGL_WRAPPINGS`.
    fn apply_sampler(&self, texture: &Texture, sampler: Option<usize>) {
        let sampler = sampler.and_then(|i| self.json.pointer(&format!("/samplers/{i}")));
        let parameter = |name: &str| sampler.and_then(|s| s.get(name)).and_then(Value::as_u64);

        let mag_filter = match parameter("magFilter") {
            Some(GL_NEAREST | GL_NEAREST_MIPMAP_NEAREST | GL_NEAREST_MIPMAP_LINEAR) => {
                TextureFilter::Nearest
            }
            _ => TextureFilter::Linear,
        };
        let min_filter = match parameter("minFilter") {
            Some(GL_NEAREST) => MinFilter::Nearest,
            Some(GL_LINEAR) => MinFilter::Linear,
            Some(GL_NEAREST_MIPMAP_NEAREST) => MinFilter::NearestMipmapNearest,
            Some(GL_LINEAR_MIPMAP_NEAREST) => MinFilter::LinearMipmapNearest,
            Some(GL_NEAREST_MIPMAP_LINEAR) => MinFilter::NearestMipmapLinear,
            _ => MinFilter::LinearMipmapLinear,
        };
        let wrapping = |name: &str| match parameter(name) {
            Some(GL_CLAMP_TO_EDGE) => Wrapping::ClampToEdge,
            Some(GL_MIRRORED_REPEAT) => Wrapping::MirroredRepeat,
            _ => Wrapping::Repeat,
        };

        let compressed = texture.borrow().format.is_compressed();
        texture.set_flip_y(false);
        texture.set_mag_filter(mag_filter);
        texture.set_min_filter(min_filter);
        texture.set_wrapping(wrapping("wrapS"), wrapping("wrapT"));
        texture.set_generate_mipmaps(
            !compressed && !matches!(min_filter, MinFilter::Nearest | MinFilter::Linear),
        );
    }

    fn uses_extension(&self, name: &str) -> bool {
        self.json
            .get("extensionsUsed")
            .and_then(Value::as_array)
            .is_some_and(|used| used.iter().any(|used| used == name))
    }

    /// `GLTFParser.assignTexture` — the texture a material *reference* names,
    /// which is not always the texture the reference's `index` names.
    ///
    /// Three clones the `Texture` twice over: once when `textureDef.texCoord`
    /// is past 0, and again in
    /// `GLTFTextureTransformExtension.extendTexture()` when the transform is
    /// not a no-op against what the texture already has (mrdoob/three.js#21819
    /// is why the no-op test exists at all — cloning unconditionally broke
    /// texture sharing). The clone is what lets two materials sample one image
    /// through two different uv transforms, which `SheenChair.glb` does: its
    /// occlusion map is `texCoord: 1` on every material, and its fabric samples
    /// the base colour at `offset ( -3, 3 ) scale ( 7, 7 )`.
    fn assign_texture(
        &self,
        cache: &mut TextureCache,
        textures: &[GltfTexture],
        images: &[GltfImage],
        map_def: &GltfTextureRef,
        color_space: ColorSpace,
    ) -> Result<Option<Texture>, Error> {
        let Some(mut texture) = self.load_texture(cache, textures, images, map_def.index)? else {
            return Ok(None);
        };

        // `parser.extensions` holds only what `extensionsUsed` names.
        let transform = map_def
            .transform
            .as_ref()
            .filter(|_| self.uses_extension("KHR_texture_transform"));
        // A transform overrides the channel. Clone even when it resets a nonzero texCoord.
        let channel = map_def.tex_coord.unwrap_or_default();
        let effective = transform.and_then(|t| t.tex_coord).unwrap_or(channel);
        if channel > 0 || effective != channel {
            texture = texture.clone_texture();
            if !texture.try_set_channel(effective) {
                return Err(GltfError::UnsupportedTexCoord(effective).into());
            }
        }
        if let Some(transform) = transform {
            let no_op = transform.offset.is_none()
                && transform.rotation.is_none()
                && transform.scale.is_none();

            if !no_op {
                texture = texture.clone_texture();

                if let Some([x, y]) = transform.offset {
                    texture.set_offset(x, y);
                }
                if let Some(rotation) = transform.rotation {
                    texture.set_rotation(rotation);
                }
                if let Some([x, y]) = transform.scale {
                    texture.set_repeat(x, y);
                }

                if let Some(rotation) = transform.rotation {
                    // glTF composes the uv transform as `T * R * S` and three.js
                    // as `T * S * R`, so a rotated transform cannot go through
                    // `updateMatrix()`. Three writes the matrix itself and sets
                    // `matrixAutoUpdate = false`; here the matrix is simply the
                    // last write, and nothing recomputes it afterwards
                    // (`Texture::set_matrix`).
                    let (c, sin) = (rotation.cos(), rotation.sin());
                    let repeat = transform.scale.unwrap_or([1.0, 1.0]);
                    let offset = transform.offset.unwrap_or([0.0, 0.0]);
                    let mut matrix = crate::math::Matrix3::identity();
                    matrix.set(
                        repeat[0] * c,
                        repeat[1] * sin,
                        offset[0],
                        -repeat[0] * sin,
                        repeat[1] * c,
                        offset[1],
                        0.0,
                        0.0,
                        1.0,
                    );
                    texture.set_matrix(matrix);
                }
            }
        }

        if color_space == ColorSpace::Srgb {
            texture.set_color_space(color_space);
        }

        Ok(Some(texture))
    }

    /// `GLTFParser.assignFinalMaterial`: the glTF material, then the variant
    /// clone the geometry asks for, out of a cache keyed exactly as three's
    /// `'ClonedMaterial:<uuid>:derivative-tangents:vertex-colors:flat-shading:'`
    /// is.
    ///
    /// Two primitives that share a glTF material *and* want the same variant get
    /// the same material here, which is what stops `PrimaryIonDrive.glb`'s six
    /// primitives from building six materials for its three. The port's copy is
    /// a clone rather than a shared handle, because a [`crate::objects::Mesh`]
    /// owns its material by value; pipelines are still shared, because the
    /// program cache is keyed on the generated WGSL, not on the material.
    fn final_material(
        &self,
        texture_cache: &mut TextureCache,
        material_cache: &mut HashMap<MaterialVariant, MeshBasicNodeMaterial>,
        primitive: &GltfPrimitive,
        materials: &[GltfMaterial],
        textures: &[GltfTexture],
        images: &[GltfImage],
    ) -> Result<MeshBasicNodeMaterial, Error> {
        let variant = MaterialVariant {
            material: primitive.material,
            kind: primitive.kind,
            instanced: primitive.instances.is_some(),
            // `geometry.attributes.tangent === undefined`, and the two beside it.
            use_derivative_tangents: !primitive.geometry.has_attribute("tangent"),
            use_vertex_colors: primitive.geometry.has_attribute("color"),
            use_flat_shading: !primitive.geometry.has_attribute("normal"),
        };

        if let Some(cached) = material_cache.get(&variant) {
            return Ok(cached.clone());
        }

        let mut material = match primitive.material {
            // `createDefaultMaterial`
            None => MeshBasicNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 1.0, 1.0),
            Some(index) => {
                let def = materials.get(index).ok_or(GltfError::MissingIndex {
                    kind: "material",
                    index,
                })?;
                if def.extensions.iter().any(|n| n == "KHR_materials_unlit") {
                    self.build_unlit_material(texture_cache, def, textures, images)?
                } else {
                    self.build_material(texture_cache, def, textures, images)?
                }
            }
        };
        match primitive.kind {
            PrimitiveKind::Mesh => {}
            PrimitiveKind::LineSegments | PrimitiveKind::Line => {
                material =
                    flat_color_material(MeshBasicNodeMaterial::line(material.color), material);
            }
            PrimitiveKind::Points => {
                material = flat_color_material(MeshBasicNodeMaterial::points(), material);
                material.size_attenuation = false;
            }
        }

        if variant.use_vertex_colors {
            material.vertex_colors = true;
        }
        if variant.use_flat_shading {
            material.flat_shading = true;
        }
        // `if ( material.normalScale && useDerivativeTangents )` — only a
        // standard material has a `normalScale`. An instanced mesh's is flipped
        // twice, which is back where it started.
        let has_normal_scale = matches!(
            material.kind,
            MaterialKind::Standard | MaterialKind::Physical
        );
        if variant.use_derivative_tangents && !variant.instanced && has_normal_scale {
            // mrdoob/three.js#11438: the derivative TBN frame `setupNormal()`
            // falls back to has the opposite handedness. three flips the scale
            // whenever the material *has* a `normalScale` — which every
            // standard material does — not only when it has a normal map, so
            // `circle2_constant2_0` comes out of three's own parse with
            // `normalScale ( 1, -1 )` and no map to apply it to.
            material.normal_scale.y *= -1.0;
            // `if ( cachedMaterial.clearcoatNormalScale ) …` — every
            // `MeshPhysicalMaterial` has one, map or not.
            if material.kind == MaterialKind::Physical {
                material.clearcoat_normal_scale.y *= -1.0;
            }
        }

        material_cache.insert(variant, material.clone());

        Ok(material)
    }

    /// `GLTFParser.loadMaterial` for a material with `KHR_materials_unlit`:
    /// `GLTFMaterialsUnlitExtension.getMaterialType()` is `MeshBasicMaterial`,
    /// and its `extendParams()` reads only `baseColorFactor` (white and opaque
    /// when absent) and `baseColorTexture`, as an sRGB `map`.
    ///
    /// `loadMaterial()`'s shared tail still applies: `doubleSided` and
    /// `alphaMode`. Its normal, occlusion and emissive arms are each guarded
    /// by `materialType !== MeshBasicMaterial`, so an unlit material reads
    /// none of them, and it reads none of the PBR extensions either.
    fn build_unlit_material(
        &self,
        cache: &mut TextureCache,
        material: &GltfMaterial,
        textures: &[GltfTexture],
        images: &[GltfImage],
    ) -> Result<MeshBasicNodeMaterial, Error> {
        let mut out = MeshBasicNodeMaterial::new();
        // `materialParams.color.setRGB( …, LinearSRGBColorSpace )` and
        // `materialParams.opacity = array[ 3 ]`. `base_color_factor` already
        // defaults to `[ 1, 1, 1, 1 ]`, the extension's own `new Color( 1, 1,
        // 1 )` and `opacity = 1`.
        let [r, g, b, a] = material.base_color_factor;
        out.color = Color::new(r, g, b);
        out.opacity = a;
        out.side = if material.double_sided {
            Side::Double
        } else {
            Side::Front
        };
        // `alphaMode`, as in `build_material`.
        if material.alpha_mode == "BLEND" {
            out.transparent = true;
            out.depth_write = false;
        } else if material.alpha_mode == "MASK" {
            out.alpha_test = material.alpha_cutoff;
        }
        if let Some(map_def) = &material.base_color_texture {
            out.map = self.assign_texture(cache, textures, images, map_def, ColorSpace::Srgb)?;
        }
        Ok(out)
    }

    /// `GLTFParser.loadMaterial` selects a physical material when a physical extension is present.
    ///
    /// The variant clone that follows it — `vertexColors`, `flatShading` and the
    /// `normalScale.y` flip — is [`Self::final_material`]'s half.
    fn build_material(
        &self,
        cache: &mut TextureCache,
        material: &GltfMaterial,
        textures: &[GltfTexture],
        images: &[GltfImage],
    ) -> Result<MeshBasicNodeMaterial, Error> {
        let [r, g, b, a] = material.base_color_factor;

        // `materialParams.color.setRGB( ..., LinearSRGBColorSpace )` — the
        // factor is already linear, so no transfer is applied.
        let physical = material.ior.is_some()
            || material.specular_factor.is_some()
            || material.sheen.is_some()
            || material.diffuse_roughness_factor.is_some()
            || material.dispersion.is_some()
            || material.anisotropy_strength.is_some()
            || material.iridescence.is_some()
            || material.clearcoat_factor.is_some()
            || material.transmission_factor.is_some()
            || material.thickness_factor.is_some()
            || material.bump_factor.is_some();
        let mut out = if physical {
            MeshBasicNodeMaterial::physical(
                Color::new(r, g, b),
                material.roughness_factor,
                material.metallic_factor,
            )
        } else {
            MeshBasicNodeMaterial::standard(
                Color::new(r, g, b),
                material.roughness_factor,
                material.metallic_factor,
            )
        };

        out.opacity = a;
        out.side = if material.double_sided {
            Side::Double
        } else {
            Side::Front
        };

        // `alphaMode`. `BLEND` is the pair three.js writes together — a
        // transparent material that does *not* write depth, which is what puts
        // `HoloFillDark` in the render list's transparent half and lets the
        // opaque geometry behind it through. `MASK` is `materialParams.alphaTest
        // = alphaCutoff`, the `materialAlphaTest` discard (`bath_day.glb`'s
        // foliage and rug fringe).
        if material.alpha_mode == "BLEND" {
            out.transparent = true;
            out.depth_write = false;
        } else {
            out.transparent = false;
            if material.alpha_mode == "MASK" {
                out.alpha_test = material.alpha_cutoff;
            }
        }

        // `materialParams.emissive = new Color().setRGB( ..., LinearSRGBColorSpace )`
        // — the factor is already linear, as `baseColorFactor` is.
        let [er, eg, eb] = material.emissive_factor;
        out.emissive = Color::new(er, eg, eb);
        // `GLTFMaterialsEmissiveStrength`: `materialParams.emissiveIntensity =
        // emissiveStrength`. The lamp filament's 25 is what makes it glow past
        // white before tone mapping.
        if let Some(strength) = material.emissive_strength {
            out.emissive_intensity = strength;
        }

        if let Some(map_def) = &material.base_color_texture {
            out.map = self.assign_texture(cache, textures, images, map_def, ColorSpace::Srgb)?;
        }

        // `metalnessMap` and `roughnessMap` are the same glTF texture: B is
        // metalness, G is roughness, and the material reads the channels.
        if let Some(map_def) = &material.metallic_roughness_texture {
            let map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
            out.metalness_map = map.clone();
            out.roughness_map = map;
        }

        // `emissiveTexture` — an sRGB colour map, multiplied into
        // `emissive * emissiveIntensity` by `MaterialNode.EMISSIVE`.
        if let Some(map_def) = &material.emissive_texture {
            out.emissive_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::Srgb)?;
        }

        // `occlusionTexture` → `aoMap`, and `materialParams.aoMapIntensity =
        // occlusionTexture.strength` when the strength is given: `pool.glb`'s
        // `SPWallsFloorStairs` sets it to 0, which turns the map off.
        //
        // `occlusionTexture.texCoord` is 1 on every `SheenChair.glb` material,
        // so the `aoMap` here really is sampled along `uv1` —
        // `Texture::channel`, and the `uv1` attribute the mesh loader already
        // names from `TEXCOORD_1`.
        if let Some(map_def) = &material.occlusion_texture {
            out.ao_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
            if let Some(strength) = material.occlusion_strength {
                out.ao_map_intensity = strength;
            }
        }

        if let Some(map_def) = &material.normal_texture {
            out.normal_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
            out.normal_scale = Vector2::new(material.normal_scale, material.normal_scale);
        }

        // `GLTFMaterialsBumpExtension.extendMaterialParams`.
        if let Some(factor) = material.bump_factor {
            out.bump_scale = factor;
        }
        if let Some(map_def) = &material.bump_texture {
            out.bump_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
        }

        if let Some(ior) = material.ior {
            out.ior = ior;
        }
        if let Some(factor) = material.specular_factor {
            out.specular_intensity = factor;
        }
        let [sr, sg, sb] = material.specular_color_factor;
        out.specular_color = Color::new(sr, sg, sb);
        let mut assign = |reference: &Option<GltfTextureRef>, space| match reference {
            Some(map) => self.assign_texture(cache, textures, images, map, space),
            None => Ok(None),
        };
        out.specular_color_map = assign(&material.specular_color_texture, ColorSpace::Srgb)?;
        out.specular_intensity_map = assign(&material.specular_texture, ColorSpace::NoColorSpace)?;

        // `GLTFMaterialsSheenExtension`. glTF has no sheen *intensity*, so the
        // extension's presence is `sheen = 1` and the factors are the colour
        // and the roughness.
        if let Some(sheen) = material.sheen {
            out.sheen = 1.0;
            let [r, g, b] = sheen.color_factor;
            out.sheen_color = Color::new(r, g, b);
            out.sheen_roughness = sheen.roughness_factor;
        }

        out.sheen_color_map = assign(&material.sheen_color_texture, ColorSpace::Srgb)?;
        out.sheen_roughness_map =
            assign(&material.sheen_roughness_texture, ColorSpace::NoColorSpace)?;
        out.diffuse_roughness_map = assign(
            &material.diffuse_roughness_texture,
            ColorSpace::NoColorSpace,
        )?;
        out.iridescence_map = assign(&material.iridescence_texture, ColorSpace::NoColorSpace)?;
        out.iridescence_thickness_map = assign(
            &material.iridescence_thickness_texture,
            ColorSpace::NoColorSpace,
        )?;

        if let Some(dispersion) = material.dispersion {
            out.dispersion = dispersion;
        }
        if let Some(factor) = material.diffuse_roughness_factor {
            out.diffuse_roughness = factor;
        }

        // `GLTFMaterialsAnisotropy.extendMaterialParams`. The texture is a
        // data map (RG = the direction, B = the strength), so it stays linear.
        if let Some(strength) = material.anisotropy_strength {
            out.anisotropy = strength;
            out.anisotropy_rotation = material.anisotropy_rotation;
        }
        if let Some(map_def) = &material.anisotropy_texture {
            out.anisotropy_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
        }

        if let Some(iridescence) = material.iridescence {
            out.iridescence = iridescence.factor;
            out.iridescence_ior = iridescence.ior;
            out.iridescence_thickness_range = iridescence.thickness_range;
        }

        // `GLTFMaterialsClearcoat.extendMaterialParams`.
        if let Some(factor) = material.clearcoat_factor {
            out.clearcoat = factor;
            out.clearcoat_roughness = material.clearcoat_roughness_factor;
        }
        // Both are data maps (R = the factor, G = the roughness).
        if let Some(map_def) = &material.clearcoat_texture {
            out.clearcoat_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
        }
        if let Some(map_def) = &material.clearcoat_roughness_texture {
            out.clearcoat_roughness_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
        }
        if let Some(map_def) = &material.clearcoat_normal_texture {
            out.clearcoat_normal_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
            let scale = material.clearcoat_normal_scale;
            out.clearcoat_normal_scale = Vector2::new(scale, scale);
        }

        // `GLTFMaterialsTransmission` / `GLTFMaterialsVolume`.
        if let Some(factor) = material.transmission_factor {
            out.transmission = factor;
        }
        if let Some(map_def) = &material.transmission_texture {
            out.transmission_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
        }
        if let Some(factor) = material.thickness_factor {
            out.thickness = factor;
            out.attenuation_distance = material.attenuation_distance;
            let [ar, ag, ab] = material.attenuation_color;
            out.attenuation_color = Color::new(ar, ag, ab);
        }
        if let Some(map_def) = &material.thickness_texture {
            out.thickness_map =
                self.assign_texture(cache, textures, images, map_def, ColorSpace::NoColorSpace)?;
        }

        Ok(out)
    }

    /// `GLTFParser.loadAnimation`.
    fn load_animations(
        &self,
        nodes: &[ObjectRef],
        primitives: &[GltfPrimitive],
    ) -> Result<Vec<AnimationClip>, Error> {
        // `object.morphTargetInfluences`, which points and lines have too.
        let morphing: HashSet<_> = primitives
            .iter()
            .filter(|primitive| !primitive.morph_target_influences.borrow().is_empty())
            .map(|primitive| primitive.node.borrow().id)
            .collect();
        // The primitives of a mesh on several nodes repeat their names.
        let mut names = HashSet::new();
        let repeated_names: HashSet<_> = primitives
            .iter()
            .map(|primitive| primitive.node.borrow().name.clone())
            .filter(|name| !names.insert(name.clone()))
            .collect();
        let mut clips = Vec::new();

        for (index, animation_def) in self
            .json
            .get("animations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            let name = animation_def
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("animation_{index}"));

            let samplers = animation_def
                .get("samplers")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            let mut tracks = Vec::new();

            for channel in animation_def
                .get("channels")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                let Some(sampler) = json_usize(channel, "sampler").and_then(|i| samplers.get(i))
                else {
                    continue;
                };
                let Some(target) = channel.get("target") else {
                    continue;
                };
                let Some(node_index) = json_usize(target, "node") else {
                    continue;
                };
                let Some(node) = nodes.get(node_index) else {
                    continue;
                };
                let Some(path) = target.get("path").and_then(Value::as_str) else {
                    continue;
                };
                let Some(property) = path_property(path) else {
                    continue;
                };

                let input = json_usize(sampler, "input").ok_or(GltfError::MissingField {
                    what: "sampler input",
                })?;
                let output = json_usize(sampler, "output").ok_or(GltfError::MissingField {
                    what: "sampler output",
                })?;

                let (times, _) = self.accessor(input)?;
                let (mut values, _) = self.accessor(output)?;
                // GLTFParser._getArrayFromAccessor stores normalized samples
                // in Float32Array before interpolating. Ordinary float samples
                // already went through that rounding in the file.
                if self.json["accessors"][output]["normalized"] == true {
                    for value in &mut values {
                        *value = f64::from(*value as f32);
                    }
                }

                let interpolation_name = sampler
                    .get("interpolation")
                    .and_then(Value::as_str)
                    .unwrap_or("LINEAR");
                let is_cubic_spline = interpolation_name == "CUBICSPLINE";
                let interpolation = match interpolation_name {
                    "STEP" => Some(InterpolationMode::Discrete),
                    "CUBICSPLINE" => None,
                    _ => Some(InterpolationMode::Linear),
                };

                // `GLTFParser._createAnimationTracks` + `collectMorphTargets`:
                // for `weights`, emit one track per morph-target mesh on the
                // node or its direct children when it is a `Group` (matching
                // three.js: do not descend into grandchild groups). Unnamed
                // nodes bind via their unique `Object3D::id` key (three's
                // `node.uuid` fallback) rather than an empty string that would
                // resolve to the scene root.
                let mut target_nodes = Vec::new();
                if property == "morphTargetInfluences" {
                    target_nodes.push(node.clone());
                    if node.borrow().is_group {
                        target_nodes.extend(node.children().iter().cloned());
                    }
                    target_nodes.retain(|node| morphing.contains(&node.borrow().id));
                } else {
                    target_nodes.push(node.clone());
                }

                for target_node in target_nodes {
                    let track_name = format!(
                        "{}.{}",
                        animation_target_key(&target_node, &repeated_names),
                        property
                    );
                    let track = match property {
                        "quaternion" => KeyframeTrack::quaternion(
                            &track_name,
                            times.clone(),
                            values.clone(),
                            interpolation,
                        ),
                        "morphTargetInfluences" => KeyframeTrack::number(
                            &track_name,
                            times.clone(),
                            values.clone(),
                            interpolation,
                        ),
                        _ => KeyframeTrack::vector(
                            &track_name,
                            times.clone(),
                            values.clone(),
                            interpolation,
                        ),
                    };

                    match track {
                        Ok(mut track) => {
                            if is_cubic_spline {
                                track.set_gltf_cubic_spline();
                            }
                            tracks.push(track);
                        }
                        // `THREE.KeyframeTrack: no keyframes in track` — skip it
                        Err(_) => continue,
                    }
                }
            }

            clips.push(AnimationClip::from_tracks(
                &sanitize_node_name(&name),
                tracks,
            ));
        }

        Ok(clips)
    }
}

/// `nodes[ i ].matrix` or its TRS triple.
fn apply_node_transform(object: &mut Object3D, node_def: &Value) {
    if let Some(matrix) = node_def.get("matrix").and_then(Value::as_array) {
        let values: Vec<f64> = matrix.iter().filter_map(Value::as_f64).collect();
        let mut m = Matrix4::identity();
        m.from_array(&values, 0);
        object.apply_matrix4(&m);
        return;
    }

    if let Some(values) = node_def.get("translation").and_then(Value::as_array) {
        let values: Vec<f64> = values.iter().filter_map(Value::as_f64).collect();
        object.position.from_array(&values, 0);
    }

    if let Some(values) = node_def.get("rotation").and_then(Value::as_array) {
        let values: Vec<f64> = values.iter().filter_map(Value::as_f64).collect();
        object.quaternion.from_array(&values, 0);
        object.sync_rotation_from_quaternion();
    }

    if let Some(values) = node_def.get("scale").and_then(Value::as_array) {
        let values: Vec<f64> = values.iter().filter_map(Value::as_f64).collect();
        object.scale.from_array(&values, 0);
    }
}

/// `GLTFBinaryExtension` — the GLB container.
fn parse_glb(data: &[u8]) -> Result<(Value, Option<Vec<u8>>), Error> {
    if data.len() < 12 {
        return Err(GltfError::BadHeader.into());
    }

    let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    if version < 2 {
        return Err(GltfError::LegacyBinary.into());
    }

    let mut json = None;
    let mut bin = None;
    let mut at = 12;

    while at + 8 <= data.len() {
        let length =
            u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
        let chunk_type =
            u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]);
        at += 8;

        let chunk = data.get(at..at + length).ok_or(GltfError::TruncatedChunk)?;

        match chunk_type {
            // `BINARY_EXTENSION_CHUNK_TYPES.JSON`
            0x4E4F_534A => {
                let text = std::str::from_utf8(chunk).map_err(|_| GltfError::NotUtf8)?;
                json = Some(
                    serde_json::from_str(text)
                        .map_err(|source| Error::Json { path: None, source })?,
                );
            }
            // `BINARY_EXTENSION_CHUNK_TYPES.BIN`
            0x004E_4942 => bin = Some(chunk.to_vec()),
            // `// Clients must ignore chunks with unknown types.`
            _ => {}
        }

        at += length;
    }

    let json = json.ok_or(GltfError::NoJsonChunk)?;
    Ok((json, bin))
}

/// A `data:` URI, base64 or percent-encoded.
fn decode_data_uri(uri: &str) -> Result<Vec<u8>, Error> {
    let (header, payload) = uri
        .split_once(',')
        .ok_or_else(|| GltfError::BadDataUri(uri.to_string()))?;

    if header.ends_with(";base64") {
        decode_base64(payload)
    } else {
        Ok(payload.as_bytes().to_vec())
    }
}

/// `atob`, for the `data:` URIs glTF embeds buffers in.
pub(super) fn decode_base64(input: &str) -> Result<Vec<u8>, Error> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut accumulator: u32 = 0;
    let mut bits = 0;

    for c in input.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }

        let value = TABLE
            .iter()
            .position(|&t| t == c)
            .ok_or(GltfError::BadBase64(c as char))? as u32;

        accumulator = (accumulator << 6) | value;
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            out.push((accumulator >> bits) as u8);
        }
    }

    Ok(out)
}

/// A decoded Draco attribute as this crate stores it: widened to `f32`, and
/// a `normalized` one scaled into range the way [`GltfLoader::accessor`]
/// scales an uncompressed one. `skinIndex` stays integer, as it does there.
fn draco_buffer_attribute(attribute: &DracoAttribute) -> BufferAttribute {
    let scale = if attribute.normalized {
        match attribute.array {
            DracoArray::I8(_) => ComponentType::Byte,
            DracoArray::U8(_) => ComponentType::UnsignedByte,
            DracoArray::I16(_) => ComponentType::Short,
            DracoArray::U16(_) => ComponentType::UnsignedShort,
            DracoArray::U32(_) => ComponentType::UnsignedInt,
            DracoArray::F32(_) => ComponentType::Float,
        }
        .normalized_scale()
    } else {
        1.0
    };
    let values: Vec<f32> = attribute
        .array
        .to_f64()
        .into_iter()
        .map(|value| (value * scale) as f32)
        .collect();

    if attribute.name == "skinIndex" {
        let values = values.iter().map(|v| *v as u32).collect();
        BufferAttribute::uint32(values, attribute.item_size, false)
    } else {
        BufferAttribute::new(values, attribute.item_size)
    }
}

/// Three-color DFS state for `visit_node_tree` cycle detection.
#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Unvisited,
    Visiting,
    Visited,
}

/// The state of one pass over `json.nodes`, which `GLTFParser` keeps in its
/// caches and pending promises.
struct NodePass<'a> {
    node_defs: &'a [Value],
    skin_defs: &'a [Value],
    /// `nodeDef.isBone`, by node index.
    joints: &'a [bool],
    camera_refs: NodeRefCache,
    light_refs: NodeRefCache,
    mesh_refs: NodeRefCache,
    /// `meshDef.isSkinnedMesh`, by mesh index.
    skinned_meshes: &'a HashSet<usize>,
    /// [`GltfLoader::skinned_primitive_keys`].
    normalized_primitives: &'a HashSet<String>,
    /// `getDependency( 'mesh' )`'s cache, by mesh index.
    meshes: HashMap<usize, MeshTemplate>,
    /// By camera index; `None` for one that was skipped.
    cameras: HashMap<usize, Option<GltfCamera>>,
    lights: HashMap<usize, ObjectRef>,
    camera_instances: Vec<GltfCamera>,
    mesh_attachments: Vec<MeshAttachment>,
    nodes: Vec<Option<ObjectRef>>,
    visit_state: Vec<VisitState>,
}

/// `GLTFParser.loadMesh`'s result: what every node naming the mesh shares.
struct MeshTemplate {
    primitives: Vec<PrimitiveTemplate>,
    /// `group.userData`, when there is not exactly one primitive.
    group_user_data: serde_json::Map<String, Value>,
}

/// `GLTFParser.textureCache` and `sourceCache`. `None` is an image that did
/// not load.
#[derive(Default)]
struct TextureCache {
    /// By `loadTextureImage`'s key: the image and the sampler index.
    textures: HashMap<(ImageKey, Option<usize>), Option<Texture>>,
    /// By image index.
    sources: HashMap<usize, Option<Texture>>,
}

/// `sourceDef.uri || sourceDef.bufferView`.
#[derive(PartialEq, Eq, Hash)]
enum ImageKey {
    Uri(String),
    BufferView(Option<usize>),
}

struct PrimitiveTemplate {
    name: String,
    geometry: Rc<BufferGeometry>,
    material: Option<usize>,
    kind: PrimitiveKind,
    /// Built as a `SkinnedMesh`: the mesh is skinned and has both attributes.
    skinned: bool,
    user_data: serde_json::Map<String, Value>,
    morph_target_influences: Vec<f64>,
    morph_target_dictionary: Vec<(String, usize)>,
}

impl MeshTemplate {
    /// `_getNodeRef( meshCache )` and `createNodeMesh`'s `nodeDef.weights`:
    /// puts the mesh on `target`. `instance` is the clone's number, `None`
    /// when only one node names the mesh.
    ///
    /// **Divergence from three.js 5f610f5**: points and lines on several nodes
    /// keep their morph weights and tracks, as on one node. three's
    /// `Points.copy` and `Line.copy` lose them.
    fn attach(
        &self,
        target: &ObjectRef,
        skin: Option<usize>,
        instance: Option<usize>,
        node_weights: Option<&[f64]>,
        instances: Option<Rc<Instances>>,
    ) -> Vec<GltfPrimitive> {
        let single = match self.primitives.as_slice() {
            [primitive] => Some(primitive),
            _ => None,
        };
        {
            let mut object = target.borrow_mut();
            if single.is_none() {
                object.object_type = "Group";
                object.is_group = true;
            }
            // `nodeDef.name`, already set, overrides the mesh's own name.
            if object.name.is_empty() {
                let mut name = single.map_or_else(String::new, |p| p.name.clone());
                if let Some(instance) = instance {
                    name.push_str(&format!("_instance_{instance}"));
                }
                object.name = name;
            }
            // So does `nodeDef.extras`, key by key.
            let user_data = single.map_or(&self.group_user_data, |p| &p.user_data);
            let node_user_data = std::mem::replace(&mut object.user_data, user_data.clone());
            overlay_user_data(&mut object.user_data, node_user_data);
        }

        self.primitives
            .iter()
            .map(|primitive| {
                let node = if single.is_some() {
                    target.clone()
                } else {
                    let child = Object3D::new_node();
                    {
                        let mut object = child.borrow_mut();
                        object.name = primitive.name.clone();
                        object.user_data = primitive.user_data.clone();
                    }
                    target.add(&child);
                    child
                };

                let mut influences = primitive.morph_target_influences.clone();
                if let Some(weights) = node_weights
                    .filter(|_| primitive.kind == PrimitiveKind::Mesh && !influences.is_empty())
                {
                    apply_morph_weights(&mut influences, weights);
                }

                let mut geometry = primitive.geometry.clone();
                if let Some(instances) = &instances {
                    // `InstancedMesh.updateMorphTargets()` is a no-op.
                    influences.clear();
                    if !instances.attributes.is_empty() {
                        let geometry = Rc::make_mut(&mut geometry);
                        for (name, attribute) in &instances.attributes {
                            geometry.set_attribute(name, attribute.clone());
                        }
                    }
                }

                GltfPrimitive {
                    node,
                    geometry,
                    material: primitive.material,
                    kind: primitive.kind,
                    // three.js binds no skeleton to an `InstancedMesh`.
                    skin: skin.filter(|_| primitive.skinned && instances.is_none()),
                    instances: instances.clone(),
                    morph_target_influences: Rc::new(RefCell::new(influences)),
                    morph_target_dictionary: match instances {
                        Some(_) => Vec::new(),
                        None => primitive.morph_target_dictionary.clone(),
                    },
                }
            })
            .collect()
    }
}

impl GltfPrimitive {
    /// The object `GLTFParser.loadMesh` or `GLTFMeshGpuInstancing` makes of
    /// an unskinned primitive, and its `type`.
    fn payload(&self, material: MeshBasicNodeMaterial) -> (&'static str, Payload) {
        let geometry = self.geometry.clone();
        let line = |material, is_line_segments| {
            Payload::Line(Line {
                geometry: self.geometry.clone(),
                material: Some(material),
                materials: Vec::new(),
                is_line_segments,
            })
        };
        match self.kind {
            PrimitiveKind::Points => (
                "Points",
                Payload::Points(Points {
                    geometry,
                    material: Some(material),
                    materials: Vec::new(),
                    count: None,
                }),
            ),
            PrimitiveKind::LineSegments => ("LineSegments", line(material, true)),
            PrimitiveKind::Line => ("Line", line(material, false)),
            PrimitiveKind::Mesh => {
                let mut mesh = Mesh::of(geometry, Some(material));
                mesh.morph_target_influences = self.morph_target_influences.borrow().clone();
                mesh.morph_target_dictionary = self.morph_target_dictionary.clone();
                match &self.instances {
                    None => ("Mesh", Payload::Mesh(mesh)),
                    Some(instances) => (
                        "InstancedMesh",
                        Payload::InstancedMesh(instances.mesh(mesh)),
                    ),
                }
            }
        }
    }
}

impl Instances {
    fn mesh(&self, mesh: Mesh) -> InstancedMesh {
        let matrices = self.matrices.iter().flat_map(|m| m.elements);
        let mut mesh = InstancedMesh {
            mesh,
            count: self.matrices.len(),
            instance_matrix: InstancedBufferAttribute::new(
                matrices.map(|e| e as f32).collect(),
                16,
            ),
            instance_color: self
                .color
                .clone()
                .map(|color| InstancedBufferAttribute::new(color, 3)),
            bounding_sphere: None,
        };
        // three.js computes it on the first frustum test; without it the port
        // culls every instance by the geometry's own sphere.
        mesh.compute_bounding_sphere();
        mesh
    }
}

/// `createPrimitiveKey`.
fn primitive_key(primitive: &Value) -> String {
    let field = |def: &Value, name: &str| def.get(name).map_or(String::new(), Value::to_string);
    let mut key = match primitive.pointer("/extensions/KHR_draco_mesh_compression") {
        Some(draco) => format!(
            "draco:{}:{}:{}",
            field(draco, "bufferView"),
            field(draco, "indices"),
            attributes_key(draco.get("attributes")),
        ),
        None => format!(
            "{}:{}:{}",
            field(primitive, "indices"),
            attributes_key(primitive.get("attributes")),
            field(primitive, "mode"),
        ),
    };
    for target in primitive
        .get("targets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        key.push(':');
        key.push_str(&attributes_key(Some(target)));
    }
    key
}

/// `createAttributesKey`.
fn attributes_key(attributes: Option<&Value>) -> String {
    let mut pairs: Vec<String> = attributes
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, accessor)| format!("{name}:{accessor};"))
        .collect();
    pairs.sort();
    pairs.concat()
}

/// Indexes a `LINE_LOOP` as the strip that ends where it began.
fn close_line_loop(geometry: &mut BufferGeometry) {
    let mut indices: Vec<u32> = match (&geometry.index, geometry.get_attribute("position")) {
        (Some(index), _) => (0..index.count()).map(|i| index.get_x(i) as u32).collect(),
        (None, Some(position)) => (0..position.count() as u32).collect(),
        (None, None) => return,
    };
    indices.extend(indices.first().copied());
    geometry.set_index(&indices);
}

/// `Material.prototype.copy.call( to, from )` for the fields `loadMaterial`
/// sets, with the `color` and `map` `assignFinalMaterial` copies after it.
fn flat_color_material(
    mut to: MeshBasicNodeMaterial,
    from: MeshBasicNodeMaterial,
) -> MeshBasicNodeMaterial {
    to.color = from.color;
    to.map = from.map;
    to.opacity = from.opacity;
    to.transparent = from.transparent;
    to.depth_write = from.depth_write;
    to.alpha_test = from.alpha_test;
    to.side = from.side;
    to
}

/// What `_loadNodeShallow` writes on a mesh's `userData` for its node:
/// `gltfExtensions` gains entries, any other key is replaced.
fn overlay_user_data(
    user_data: &mut serde_json::Map<String, Value>,
    node: serde_json::Map<String, Value>,
) {
    for (key, value) in node {
        match (user_data.get_mut(&key), value) {
            (Some(Value::Object(below)), Value::Object(above)) if key == "gltfExtensions" => {
                below.extend(above);
            }
            (_, value) => {
                user_data.insert(key, value);
            }
        }
    }
}

/// A mesh to load onto `target` once names are reserved. `node`, `mesh` and
/// `skin` are glTF indices.
struct MeshAttachment {
    node: usize,
    mesh: usize,
    target: ObjectRef,
    skin: Option<usize>,
}

/// `loadCamera`'s camera, or `None` if its type or a required parameter is
/// missing or unknown.
fn build_camera(camera_def: &Value) -> Option<GltfCamera> {
    let camera_type = camera_def.get("type")?.as_str()?;
    let params = camera_def.get(camera_type)?;
    let required = |key: &str| params.get(key).and_then(Value::as_f64);
    match camera_type {
        "perspective" => Some(GltfCamera::Perspective(PerspectiveCamera::new(
            required("yfov")? * RAD2DEG,
            nonzero_f64(params, "aspectRatio").unwrap_or(DEFAULT_PERSPECTIVE_ASPECT),
            nonzero_f64(params, "znear").unwrap_or(DEFAULT_PERSPECTIVE_ZNEAR),
            nonzero_f64(params, "zfar").unwrap_or(DEFAULT_PERSPECTIVE_ZFAR),
        ))),
        "orthographic" => {
            let (xmag, ymag) = (required("xmag")?, required("ymag")?);
            Some(GltfCamera::Orthographic(OrthographicCamera::new(
                -xmag,
                xmag,
                ymag,
                -ymag,
                required("znear")?,
                required("zfar")?,
            )))
        }
        _ => None,
    }
}

/// Reference counts and clone counters for `_markDefs` / `_getNodeRef`
/// (`GLTFParser.meshCache`, `.cameraCache` and `GLTFLightsExtension.cache`).
#[derive(Default)]
struct NodeRefCache {
    refs: HashMap<usize, usize>,
    uses: HashMap<usize, usize>,
}

impl NodeRefCache {
    fn add_ref(&mut self, index: usize) {
        *self.refs.entry(index).or_insert(0) += 1;
        self.uses.entry(index).or_insert(0);
    }

    fn is_shared(&self, index: usize) -> bool {
        self.refs.get(&index).copied().unwrap_or(0) > 1
    }

    fn next_use(&mut self, index: usize) -> usize {
        let slot = self.uses.entry(index).or_insert(0);
        let current = *slot;
        *slot += 1;
        current
    }
}

/// Reads an optional non-negative glTF array index; rejects negative or
/// non-integer values with the same [`GltfError::MissingIndex`] as an
/// out-of-range index.
fn optional_index(value: Option<&Value>, kind: &'static str) -> Result<Option<usize>, Error> {
    match value {
        None => Ok(None),
        Some(v) => match v.as_u64().and_then(|i| usize::try_from(i).ok()) {
            Some(i) => Ok(Some(i)),
            None => Err(GltfError::MissingIndex {
                kind,
                index: usize::MAX,
            }
            .into()),
        },
    }
}

/// Reads a required non-negative glTF array index and checks it against `len`.
fn checked_index(value: &Value, len: usize, kind: &'static str) -> Result<usize, Error> {
    let index =
        value
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .ok_or(GltfError::MissingIndex {
                kind,
                index: usize::MAX,
            })?;
    if index >= len {
        return Err(GltfError::MissingIndex { kind, index }.into());
    }
    Ok(index)
}

/// Applies glTF `meshDef.weights` or `nodeDef.weights` onto `influences` by index.
fn apply_morph_weights(influences: &mut Vec<f64>, weights: &[f64]) {
    for (i, &w) in weights.iter().enumerate() {
        if i < influences.len() {
            influences[i] = w;
        } else {
            influences.push(w);
        }
    }
}

/// `nodeDef.camera`.
fn node_camera_index(node_def: &Value) -> Result<Option<usize>, Error> {
    optional_index(node_def.get("camera"), "camera")
}

/// `nodeDef.extensions.KHR_lights_punctual.light`.
fn node_light_index(node_def: &Value) -> Result<Option<usize>, Error> {
    optional_index(
        node_def.pointer("/extensions/KHR_lights_punctual/light"),
        "light",
    )
}

/// Reads an optional `f64` matching JS `params[key] || default` (treats
/// missing, `0.0`, and `NaN` as absent).
fn nonzero_f64(value: &Value, key: &str) -> Option<f64> {
    value
        .get(key)
        .and_then(Value::as_f64)
        .filter(|&v| v != 0.0 && !v.is_nan())
}

/// Places a directional or spot light's `target` at `(0, 0, -1)` and adds it
/// as a child of the light node so the light aims along local `-Z`.
fn attach_light_target(light_node: &ObjectRef) {
    let target = light_node
        .borrow()
        .light()
        .and_then(|light| light.target.clone());
    if let Some(target) = target {
        target
            .borrow_mut()
            .position
            .set(0.0, 0.0, LIGHT_TARGET_LOCAL_Z);
        light_node.add(&target);
    }
}

/// Clones a cached [`GltfCamera`] and binds it to `node`.
fn clone_camera_with_node(template: &GltfCamera, node: ObjectRef) -> GltfCamera {
    match template {
        GltfCamera::Perspective(camera) => {
            let mut cloned = camera.clone();
            cloned.node = node;
            GltfCamera::Perspective(cloned)
        }
        GltfCamera::Orthographic(camera) => {
            let mut cloned = camera.clone();
            cloned.node = node;
            GltfCamera::Orthographic(cloned)
        }
    }
}

/// Clones a cached [`GltfCamera`] for `_getNodeRef` with a fresh [`ObjectRef`]
/// rather than aliasing the template's `Rc`.
fn clone_camera_instance(template: &GltfCamera) -> GltfCamera {
    clone_camera_with_node(template, template.node().borrow().clone().into_node())
}

/// Recursively clones a glTF node subtree for reuse in another scene,
/// accumulating `clone_lookup` and `(source, cloned)` `pairs` for
/// [`rebind_cloned_skins`].
fn clone_scene_subtree(
    source: &ObjectRef,
    cameras: &[GltfCamera],
    camera_instances: &mut Vec<GltfCamera>,
    primitives: &[GltfPrimitive],
    primitive_instances: &mut Vec<GltfPrimitive>,
    clone_lookup: &mut HashMap<u32, ObjectRef>,
    pairs: &mut Vec<(ObjectRef, ObjectRef)>,
) -> ObjectRef {
    let source_id = source.borrow().id;
    let cloned = source.borrow().clone().into_node();

    // Give a cloned `SkinnedMesh` its own `morph_target_influences` cell so
    // morph animations on one scene do not mutate the other.
    let skinned_influences = {
        let mut obj = cloned.borrow_mut();
        obj.payload.skinned_mesh_mut().map(|skin| {
            let fresh = Rc::new(RefCell::new(skin.morph_target_influences.borrow().clone()));
            skin.morph_target_influences = fresh.clone();
            fresh
        })
    };

    if source.borrow().is_camera {
        let cloned_camera = cameras
            .iter()
            .chain(camera_instances.iter())
            .find(|cam| ObjectRef::ptr_eq(cam.node(), source))
            .map(|template| clone_camera_with_node(template, cloned.clone()));
        if let Some(cam) = cloned_camera {
            camera_instances.push(cam);
        }
    }

    if let Some(prim) = primitives
        .iter()
        .find(|prim| ObjectRef::ptr_eq(&prim.node, source))
    {
        let morph_target_influences = skinned_influences.unwrap_or_else(|| {
            Rc::new(RefCell::new(prim.morph_target_influences.borrow().clone()))
        });
        primitive_instances.push(GltfPrimitive {
            node: cloned.clone(),
            geometry: prim.geometry.clone(),
            material: prim.material,
            skin: prim.skin,
            kind: prim.kind,
            instances: prim.instances.clone(),
            morph_target_influences,
            morph_target_dictionary: prim.morph_target_dictionary.clone(),
        });
    }

    clone_lookup.insert(source_id, cloned.clone());
    pairs.push((source.clone(), cloned.clone()));

    let source_light_target = source
        .borrow()
        .light()
        .and_then(|light| light.target.clone());

    for child in source.children() {
        let cloned_child = clone_scene_subtree(
            &child,
            cameras,
            camera_instances,
            primitives,
            primitive_instances,
            clone_lookup,
            pairs,
        );
        if source_light_target
            .as_ref()
            .is_some_and(|target| ObjectRef::ptr_eq(target, &child))
        {
            if let Some(light) = cloned.borrow_mut().light_mut() {
                light.target = Some(cloned_child.clone());
            }
        }
        cloned.add(&cloned_child);
    }

    cloned
}

/// Clones a cached light node for `_getNodeRef` when multiple nodes share one
/// `KHR_lights_punctual` light.
///
/// **Divergence from three.js 5f610f5**: three's `DirectionalLight.copy()` /
/// `SpotLight.copy()` clone `children[0]` and then replace `this.target` with
/// an unparented second clone, leaving shared lights aimed at the origin. Here
/// the cloned light's own `target` (cloned at `(0, 0, -1)` by
/// `LightObject::clone`) is added as `children[0]` so every shared light aims
/// along its own `-Z` axis and follows animation.
fn clone_light_instance(template: &ObjectRef) -> ObjectRef {
    let cloned = template.borrow().clone().into_node();
    let target = cloned
        .borrow()
        .light()
        .and_then(|light| light.target.clone());
    if let Some(target) = target {
        cloned.add(&target);
    }
    cloned
}

/// Track-binding node key: `node.name` when non-empty, else its unique
/// `Object3D::id` key (matching three.js' `node.name ? node.name : node.uuid`).
///
/// **Divergence from three.js 5f610f5**: a name in `repeated_names` also takes
/// the id key. three binds every such track to the first node of that name.
fn animation_target_key(node: &ObjectRef, repeated_names: &HashSet<String>) -> String {
    let object = node.borrow();
    if object.name.is_empty() || repeated_names.contains(&object.name) {
        crate::animation::object3d_target::unnamed_node_key(object.id)
    } else {
        object.name.clone()
    }
}

/// `assignExtrasToUserData`: merges a JSON-object `extras` into `user_data`.
fn assign_extras_to_user_data(user_data: &mut serde_json::Map<String, Value>, def: &Value) {
    if let Some(extras) = def.get("extras").and_then(Value::as_object) {
        for (key, value) in extras {
            user_data.insert(key.clone(), value.clone());
        }
    }
}

/// `GLTFExporter` stores `position + pivot` on the container. Returns whether
/// the caller should clear the first child's `-pivot` offset.
///
/// Values without three leading numbers stay in `user_data`. three.js may
/// throw or produce a `NaN` position for them.
fn restore_node_pivot(node: &ObjectRef) -> bool {
    let mut object = node.borrow_mut();
    let Some(pivot) = object.user_data.get("pivot").and_then(json_vector3) else {
        return false;
    };
    object.pivot = Some(pivot);
    object.position.sub(&pivot);
    object.user_data.remove("pivot");
    true
}

/// `new Vector3().fromArray( value )`, if `value` starts with three numbers.
fn json_vector3(value: &Value) -> Option<Vector3> {
    let component = |index: usize| value.get(index)?.as_f64();
    Some(Vector3::new(component(0)?, component(1)?, component(2)?))
}

/// `addUnknownExtensionsToUserData`: records every extension on `def` not known
/// to three.js `GLTFLoader` under `user_data["gltfExtensions"][name]`.
fn add_unknown_extensions_to_user_data(
    user_data: &mut serde_json::Map<String, Value>,
    def: &Value,
) {
    let Some(extensions) = def.get("extensions").and_then(Value::as_object) else {
        return;
    };
    for (name, value) in extensions {
        let key = name.as_str();
        if !SUPPORTED_EXTENSIONS.contains(&key) && !UNPORTED_KNOWN_EXTENSIONS.contains(&key) {
            let entry = user_data
                .entry("gltfExtensions".to_string())
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            if let Some(map) = entry.as_object_mut() {
                map.insert(name.clone(), value.clone());
            }
        }
    }
}

/// `json[ key ]` as a `usize`, for the many optional indices in a glTF.
fn json_usize(value: &Value, key: &str) -> Option<usize> {
    value.get(key).and_then(Value::as_u64).map(|v| v as usize)
}

const EXT_MESHOPT: &str = "EXT_meshopt_compression";
const KHR_MESHOPT: &str = "KHR_meshopt_compression";

/// The meshopt extension of a buffer or bufferView, in the order three.js
/// registers its two `GLTFMeshoptCompression` plugins.
fn meshopt_extension(def: &Value) -> Option<(&'static str, &Value)> {
    let extensions = def.get("extensions")?;
    [EXT_MESHOPT, KHR_MESHOPT]
        .into_iter()
        .find_map(|name| Some((name, extensions.get(name)?)))
}

/// The `extensionsUsed` names this loader reads, as `GLTFLoader.parse`'s
/// `switch` and `GLTFParser`'s `extendMaterialParams` calls between them
/// cover. The geometry-rewriting extensions `KHR_draco_mesh_compression`,
/// `EXT_meshopt_compression`, `KHR_meshopt_compression` and
/// `KHR_mesh_quantization` are all here.
const SUPPORTED_EXTENSIONS: &[&str] = &[
    "EXT_materials_bump",
    "EXT_mesh_gpu_instancing",
    EXT_MESHOPT,
    "EXT_texture_webp",
    "KHR_draco_mesh_compression",
    "KHR_lights_punctual",
    "KHR_materials_anisotropy",
    "KHR_materials_clearcoat",
    "KHR_materials_diffuse_roughness",
    "KHR_materials_dispersion",
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_iridescence",
    "KHR_materials_sheen",
    "KHR_materials_specular",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_materials_volume",
    "KHR_mesh_quantization",
    KHR_MESHOPT,
    "KHR_texture_basisu",
    "KHR_texture_transform",
];

/// Extensions registered as plugins by three.js `GLTFLoader` at `5f610f5` but
/// not yet ported here: omitted from `user_data["gltfExtensions"]` to match
/// three.js, while still refused when named in `extensionsRequired`.
const UNPORTED_KNOWN_EXTENSIONS: &[&str] = &["EXT_texture_avif"];

/// `GLTFLoader.parse`'s `extensionsRequired` check, made fatal.
///
/// three.js `console.warn`s `'THREE.GLTFLoader: Unknown extension'` and carries
/// on, which for `KHR_draco_mesh_compression` means every accessor in the file
/// resolves to a `bufferView`-less accessor and the meshes come out as zeroed
/// attributes — a scene that renders, empty. This commit's message has the case
/// that found this. A required extension the port cannot read is an error.
fn check_required_extensions(json: &Value) -> Result<(), Error> {
    let required = json
        .get("extensionsRequired")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();

    for name in required.iter().filter_map(Value::as_str) {
        if !SUPPORTED_EXTENSIONS.contains(&name) {
            return Err(GltfError::UnsupportedRequiredExtension(name.to_string()).into());
        }
    }

    Ok(())
}
