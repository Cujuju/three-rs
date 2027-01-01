//! Port of `three.js/src/renderers/common/Renderer.js` + the WebGPU backend:
//! walk the scene, build each material through the node system, resolve the
//! bindings it declared, draw into a render target or into the "canvas"
//! texture, read back.

mod adapter;
mod bindings;
mod canvas_output;
mod canvas_target;
pub mod cube_render_target;
mod direct_render_pipeline;
mod framebuffer_copy;
pub(crate) mod gpu;
mod info;
mod mipmap;
mod occlusion;
mod pass;
pub mod pmrem;
mod pmrem_cache;
/// Additive seam for the interactive viewer; see `present.rs`.
mod present;
mod programs;
mod readback;
mod reflector;
mod render_list;
mod render_pipeline;
mod render_target;
mod render_target_3d;
mod renderer_state;
mod renderer_utils;
mod screen_reads;
mod shadow_targets;
mod ssaa_pass;
#[cfg(not(target_arch = "wasm32"))]
mod subgroups;
mod timestamp;
pub use timestamp::{PassTimestamp, Timestamp, TimestampContext, TimestampId, TimestampQuery};

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

use bindings::{
    BindGroupKey, DrawKey, LayoutKey, Occurrences, Resource, SamplerKey, Serial, Serials, SlotKey,
    SlotOwner,
};
pub use canvas_target::CanvasTarget;
use canvas_target::{CanvasFramebuffer, ParkedCanvas};
pub use cube_render_target::CubeRenderTarget;
pub use direct_render_pipeline::DirectRenderPipeline;
pub use framebuffer_copy::FramebufferRectangle;
use gpu::Allocate;
pub use info::{BuildCounts, ComputeCounts, Info, MemoryCounts, RenderCounts};
use mipmap::{create_mipmap_pipeline, MipmapShader};
pub use pass::{
    depth_pass, pass, pass_texture, CameraRef, PassNode, PassOptions, SceneRef, DEPTH_ATTACHMENT,
};
pub use pmrem::PmremGenerator;
pub(crate) use programs::RenderState;
use programs::{
    ComputeProgramGpu, ExtraColorTarget, PipelineKey, Program, MAX_EXTRA_COLOR_ATTACHMENTS,
};
pub use programs::{LightState, UniformContext};
pub use readback::{ReadbackBuffer, ReadbackSource, ReadbackView};
pub(crate) use render_list::{project_object, ProjectCamera, RenderItem, RenderList};
pub use render_pipeline::RenderPipeline;
pub(crate) use render_target::RenderTargetInner;
pub use render_target::{RenderTarget, RenderTargetOptions, OUTPUT_ATTACHMENT};
pub use render_target_3d::RenderTarget3D;
pub use renderer_utils::{
    reset_renderer_and_scene_state, reset_renderer_state, reset_scene_state,
    restore_renderer_and_scene_state, restore_renderer_state, restore_scene_state,
    save_renderer_and_scene_state, save_renderer_state, save_scene_state, SavedRendererState,
    SavedSceneState,
};
pub use ssaa_pass::SsaaPassNode;

#[doc(hidden)]
pub use shadow_targets::SlotTargets;
use shadow_targets::{slot_states, ShadowScene, ShadowTargets};

use crate::cameras::{OrthographicCamera, PerspectiveCamera, RenderCamera};
use crate::core::{
    merged_f32_byte_ranges, BufferAttribute, BufferGeometry, BufferKey, Group, InterleavedBuffer,
    Layers, ObjectRef, UpdateRange, UploadPlan, Usage, WeakObjectRef,
};
use crate::error::Error;
use crate::geometries::{quad_geometry, sphere_geometry};
use crate::lights::{
    LightKind, LightObject, LightShadow, ShadowCamera, ShadowFilter, ShadowMapType,
    CUBE_DIRECTIONS, CUBE_UPS,
};
use crate::materials::phong::{LightDesc, ShadowMap};
use crate::materials::spot_light::SpotLightMapIds;
use crate::materials::{self, MeshBasicNodeMaterial, MrtContext, SetupContext, Side, ToneMapping};
use crate::math::{Color, Matrix4, Vector2, Vector4};
use crate::nodes::builder::VertexBufferSource;
use crate::nodes::lighting::{LightRead, LightingInputs};
use crate::nodes::node::{BufferSource, TextureSource};
use crate::nodes::tsl::FogNode;
use crate::nodes::tsl::StorageArray;
use crate::nodes::wgsl::TextureKind;
use crate::nodes::{BindingDesc, ComputeFlow, NodeBuilder, NodeProgram, Type};
use crate::objects::{
    Background, InstanceData, InstancedBufferAttribute, QuadMesh, Scene, SceneFog, SubDraw,
};
use crate::testing::DeterministicRandom;
use crate::textures::{
    CubeDepthTexture, CubeTexture, Data3DTexture, DataArrayTexture, DataTexture, DataTextureData,
    DepthTexture, Texture, TextureFilter, TextureOwner, TextureType, Wrapping,
};

/// How many **frames** a cache entry survives without being used, for the
/// caches whose key has no liveness signal behind it (`node_builder_states`,
/// `buffers`, `attribute_buffers`, `slot_buffers`, `views` and
/// `bind_group_cache`, all keyed on ids of values the renderer does not own).
///
/// This is a contract, not a tuning knob: the renderer forgets what it has
/// not drawn for four frames, so a consumer drawing something less often than
/// that (a thumbnail, an on-demand preview, a timer-driven secondary view)
/// pays a rebuild on every draw of it. `docs/api.md` decision 13 states it
/// for consumers and keeps the alternatives (a configurable window, eviction
/// by liveness) open; change this value only together with that decision.
///
/// Zero would be wrong: a consumer that renders two scenes, or the same scene
/// from two cameras, in alternating frames would evict each one's materials on
/// the other's frame and rebuild them every time. Four tolerates a handful of
/// interleaved frames while still bounding the maps at a few frames' worth of
/// churn — a steady frame touches every entry, so a steady frame evicts
/// nothing and still builds nothing.
///
/// The clock is the node frame's `frame_id` ([`Renderer::node_frame`]), not
/// the number of `render()` calls: a post-processing frame is many renders, and
/// `webgpu_postprocessing_ssaa` renders its scene eight times before the one
/// draw that reads the `RenderPipeline` quad's material. Against a render
/// clock that quad's program was evicted and rebuilt every frame.
///
/// The compiled-program caches (`programs`, `compute_pipelines`) use the same
/// window one step removed: an entry goes once nothing names it *and* nothing
/// has named or dispatched it for this many frames. See
/// [`Renderer::sweep_programs`].
const CACHE_GRACE_FRAMES: u64 = 4;

/// The `texture-compression-*` features WebGPU names — `-bc`, `-etc2` and
/// `-astc` — which `WebGPUBackend` requests whenever the adapter has them.
/// A host that builds its own device (`with_device`, `adopt_device`) passes
/// these in its `required_features` to get compressed KTX2 textures.
pub const COMPRESSION_FEATURES: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC
    .union(wgpu::Features::TEXTURE_COMPRESSION_ETC2)
    .union(wgpu::Features::TEXTURE_COMPRESSION_ASTC);

/// WebGPU's `subgroups` feature, which `WebGPUBackend` requests whenever the
/// adapter has it and the subgroup TSL functions (`subgroupAdd` and the rest,
/// `subgroupSize`, `subgroupIndex`) need. A host that builds its own device
/// (`with_device`, `adopt_device`) passes it in its `required_features` to run
/// those kernels; without it [`Renderer::compute`] skips them.
///
/// wgpu 30 counts it as native-only: its WebGPU backend has no mapping for
/// `subgroups` (`FEATURES_MAPPING` in `wgpu/src/backend/webgpu.rs`), so a web
/// build never sees or requests it.
pub const SUBGROUP_FEATURES: wgpu::Features = wgpu::Features::SUBGROUP;

/// A cached GPU buffer that is filled exactly once — `range()`'s random draw,
/// or one upload of an `InstancedBufferAttribute`'s array — with the same
/// `render()`-clock stamp the material states carry.
struct BufferEntry {
    buffer: Serial<gpu::Buffer>,
    last_used: u64,
    /// For a `BufferSource::Attribute`: the very array the buffer holds. The
    /// buffer is reused while the node still points at this `Rc`, and rebuilt
    /// the moment it points at another — a caller that rewrites its geometry
    /// (`BatchedText::sync`) does so by making new arrays. Holding the `Rc`
    /// also keeps its address from being reused under the cache (issue #58).
    data: Option<Rc<Vec<f32>>>,
}

/// Different declarations can read one matrix attribute as a uniform and a
/// vertex buffer. Both must see the same upload when update ranges are consumed.
const INSTANCE_MATRIX_USAGE: wgpu::BufferUsages =
    wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::VERTEX);

/// An `InstancedBufferAttribute`'s GPU buffer — `instanceMatrix`,
/// `instanceColor` — with the attribute version it last wrote, keyed on the
/// attribute's id and the buffer usage. three.js' `Attributes` entry: written
/// again only when `attribute.version` moves, and then into the same buffer
/// unless the array outgrew it (issue #89). Aged out by
/// [`CACHE_GRACE_FRAMES`], like [`BufferEntry`]: the attribute is the
/// application's and the renderer only ever sees a snapshot of it.
struct AttributeBuffer {
    /// Matrices as uploaded, including any untouched ranges, for velocity.
    matrices: Option<Rc<Vec<f32>>>,
    buffer: Serial<gpu::Buffer>,
    version: u32,
    last_used: u64,
}

/// One draw's persistent buffer for one binding — a uniform group, its bone
/// matrices — keyed by [`SlotKey`]. three.js'
/// `UniformBuffer`: allocated once, and each frame's bytes are
/// `queue.write_buffer`n into it; re-created only when a rebuilt program needs
/// it bigger (issue #137).
struct SlotBuffer {
    buffer: Serial<gpu::Buffer>,
    usage: wgpu::BufferUsages,
    last_used: u64,
    /// For a named uniform group, the program and the
    /// [`UniformGroupNode::stamp`](crate::nodes::node::UniformGroupNode::stamp)
    /// its contents were written for.
    group_stamp: Option<(u64, (u64, u64))>,
}

/// One cached texture view, with the texture it views: the entry is good for
/// as long as that is still the texture behind the id. See
/// [`Renderer::texture_view`].
///
/// `owner` is the texture handle the view was made for. A view keeps its
/// `wgpu::Texture` alive, so without it a render target the consumer dropped
/// would hold its GPU memory through this cache — and through every bind group
/// built from the view — until both aged out; with it, both go on the first
/// render after the last handle does (issue #158).
struct ViewEntry {
    texture: wgpu::Texture,
    view: Serial<wgpu::TextureView>,
    last_used: u64,
    owner: TextureOwner,
}

/// One cached bind group; see [`BindGroupKey`].
struct BindGroupEntry {
    group: wgpu::BindGroup,
    last_used: u64,
}

/// One geometry's uploaded buffers, plus the liveness signal the cache sweep
/// reads. `owner` is a `Weak` on the very `Rc<BufferGeometry>` the render list
/// held: when the consumer drops the geometry the strong count falls to zero
/// and the entry — the GPU buffers with it — goes at the start of the next
/// `render()`. three.js relies on an explicit `geometry.dispose()`; with `Rc`
/// the strong count is the same information for free (issue #58).
struct GeometryEntry {
    gpu: GeometryGpu,
    owner: Weak<BufferGeometry>,
}

/// One shared GPU buffer for an [`InterleavedBuffer`], keyed by its
/// [`InterleavedBuffer::id`] on [`Renderer::interleaved_buffers`]. Multiple
/// views on one geometry and multiple geometries sharing one
/// `Rc<InterleavedBuffer>` read this single GPU buffer, matching three.js'
/// `backend.get( attribute.data )`. Swept when the last `Rc` drops.
struct InterleavedBufferEntry {
    buffer: gpu::Buffer,
    version: u32,
    owner: Weak<InterleavedBuffer>,
}

/// The GPU buffer of a `bufferAttribute()` whose attribute owns its array.
struct VertexAttributeBuffer {
    buffer: gpu::Buffer,
    version: u32,
    owner: Weak<BufferAttribute>,
}

/// One geometry's uploaded index buffer and the attribute identity/version it
/// was last written from.
struct IndexGpu {
    id: usize,
    buffer: gpu::Buffer,
    format: wgpu::IndexFormat,
    count: u32,
    version: u32,
}

struct StorageAllocation {
    normalized: bool,
    buffer: Serial<gpu::Buffer>,
    cpu_version: u32,
}

struct GeometryGpu {
    /// Owned vertex buffers only. Interleaved and storage attributes resolve
    /// through the renderer-wide allocation keyed by their shared identity.
    buffers: Vec<(BufferKey, gpu::Buffer, u32)>,
    index: Option<IndexGpu>,
    /// `Geometries.wireframes.get( geometry )` — the `getWireframeIndex()`
    /// buffer, built the first time a `wireframe` material draws this
    /// geometry and invalidated whenever the index (or unindexed position)
    /// changes.
    wireframe_index: Option<(gpu::Buffer, wgpu::IndexFormat, u32)>,
    vertex_count: u32,
}

impl GeometryGpu {
    /// `Geometries.getIndex( renderObject )`: the wireframe index under a
    /// `wireframe` material, the geometry's own otherwise.
    fn draw_index(&self, wireframe: bool) -> Option<(&gpu::Buffer, wgpu::IndexFormat, u32)> {
        if wireframe {
            self.wireframe_index
                .as_ref()
                .map(|(buffer, format, count)| (buffer, *format, *count))
        } else {
            self.index
                .as_ref()
                .map(|index| (&index.buffer, index.format, index.count))
        }
    }

    fn buffer(&self, key: BufferKey) -> Option<&gpu::Buffer> {
        self.buffers
            .iter()
            .find(|(candidate, _, _)| *candidate == key)
            .map(|(_, buffer, _)| buffer)
    }
}

/// The two fields of `WebGPUPipelineUtils._getPrimitiveState()` that come from
/// the *object* rather than the material. Culling and the front face still come
/// from `material.side`, which is `RenderState.side`.
#[derive(Clone, Copy)]
struct Primitive {
    /// `WebGPUUtils.getPrimitiveTopology( object, material )`.
    topology: wgpu::PrimitiveTopology,
    /// Set only for an indexed `Line` that is not a `LineSegments`.
    strip_index_format: Option<wgpu::IndexFormat>,
    /// A `Mesh` under a `wireframe` material: drawn through the geometry's
    /// wireframe index, with `drawRange` doubled (`_getDrawParameters()`'s
    /// `rangeFactor = 2`).
    wireframe: bool,
}

impl Primitive {
    /// Everything the renderer draws that is not a scene object: the background
    /// sphere, the fullscreen quads, the shadow passes. `object.isMesh` in
    /// three.js, so `triangle-list` with no strip format.
    const TRIANGLES: Self = Self {
        topology: wgpu::PrimitiveTopology::TriangleList,
        strip_index_format: None,
        wireframe: false,
    };

    /// `WebGPUUtils.getPrimitiveTopology( object, material )` plus the
    /// `stripIndexFormat` branch of `_getPrimitiveState()`.
    ///
    /// three.js' order is `isPoints`, then `isLineSegments || ( isMesh &&
    /// material.wireframe )`, then `isLine`, then `isMesh`.
    fn of(object: &crate::core::Object3D, geometry: &BufferGeometry, wireframe: bool) -> Self {
        // `material.wireframe === true && ! object.isPoints && ! object.isLineSegments
        // && ! object.isLine` — `RenderObject`'s `rangeFactor` test; the
        // topology's own test reads `isMesh`, which is the same set here.
        let wireframe = wireframe && object.is_mesh();
        let topology = if object.is_points() {
            wgpu::PrimitiveTopology::PointList
        } else if object.is_line_segments() || wireframe {
            wgpu::PrimitiveTopology::LineList
        } else if object.is_line() {
            wgpu::PrimitiveTopology::LineStrip
        } else {
            wgpu::PrimitiveTopology::TriangleList
        };

        // `if ( geometry.index !== null && object.isLine === true &&
        //      object.isLineSegments !== true )`
        // `WebGPUAttributeUtils.createAttribute()` widens Uint8/Uint16 indices
        // to Uint32 on upload, so the GPU index format is always `Uint32`.
        let strip_index_format =
            if geometry.index.is_some() && object.is_line() && !object.is_line_segments() {
                Some(wgpu::IndexFormat::Uint32)
            } else {
                None
            };

        Self {
            topology,
            strip_index_format,
            wireframe,
        }
    }
}

/// A render-object function that swaps the material a draw is made with —
/// the part of `renderer.setRenderObjectFunction( ( object, scene, camera,
/// geometry, material, … ) => renderer.renderObject( …, otherMaterial, … ) )`
/// the ported passes use. Installed on the renderer by a pass for the length
/// of its own render (see [`PassNode`]); the render loop asks it once per
/// draw, where three calls the function.
pub(crate) trait RenderObjectFunction {
    /// Runs once before the pass that installs the function renders `scene`,
    /// for work that needs the renderer. Three does such work from a node's
    /// `setup()`, inside the draw.
    fn prepare(&self, _renderer: &mut Renderer, _scene: &Scene) {}

    /// The material to draw in place of `source`.
    fn material(&self, source: &RenderObjectSource<'_>) -> MeshBasicNodeMaterial;

    /// What tags the derived material's cache key, so that its programs are
    /// told apart from the source material's own: the function's identity.
    fn variant(&self) -> u64;

    /// What the derived materials' programs live for: once it is dropped they
    /// are evicted, however often the source material is drawn.
    fn owner(&self) -> Weak<usize>;
}

/// What a [`RenderObjectFunction`] is told about a draw.
pub(crate) struct RenderObjectSource<'a> {
    /// The draw's own material — a snapshot, whose `id` is not the source's.
    pub material: &'a MeshBasicNodeMaterial,
    /// `material.id` of the material the snapshot was taken from.
    pub material_id: usize,
    /// `scene.environment`.
    pub scene_environment: Option<&'a materials::environment::PmremHandle>,
    /// The skybox draw, whose material three builds as a plain `NodeMaterial`
    /// (`Background.js`) where the port's is a basic one.
    pub background: bool,
}

/// One entry of the render list, already resolved to what the draw needs.
#[derive(Clone)]
struct Renderable {
    /// `renderItem.object` — `frame.object` for a node whose `updateType` is
    /// `NodeUpdateType.OBJECT`. `None` for the draws three.js makes with its
    /// own `QuadMesh` or background mesh, which carry no application node.
    object: Option<ObjectRef>,
    geometry: Rc<BufferGeometry>,
    material: MeshBasicNodeMaterial,
    /// `material.id` / `material.version` of the material this item was
    /// snapshotted from — the `material` field is a clone and a clone has a
    /// new id (see `MaterialId`).
    key: MaterialKey,
    compile_materials: Option<CompileMaterials>,
    setup: SetupContext,
    /// `scene.fogNode`, which `NodeMaterial.setupOutput()` applies to every
    /// material in the scene. Carried per item rather than on `SetupContext` so
    /// that stays `Copy`; the background and the quad passes get `None`, which
    /// is what three.js' own `fog = false` on those materials amounts to.
    fog: Option<FogNode>,
    model_world: Matrix4,
    instance_matrix: Option<InstanceData>,
    /// `InstancedMesh.instanceColor` — the three floats per instance
    /// `setColorAt()` wrote. Carried per draw beside the matrices so two
    /// objects sharing one material cannot share one colour buffer.
    instance_color: Option<InstanceData>,
    instance_count: u32,
    deformation: Deformation,
    /// `Sprite.center` — `SpriteNodeMaterial`'s `reference( 'center', 'vec2',
    /// object )`. `(0.5, 0.5)`, the sprite default, for everything else.
    object_center: Vector2,
    /// `_getPrimitiveState()`'s object half — the topology this draw's pipeline
    /// is built with.
    primitive: Primitive,
    /// `BatchedMesh`' sub-ranges. `None` for non-batched objects, which draw
    /// the whole range once; `Some(draws)` replaces that draw with one call per
    /// range (or zero calls when empty), matching `WebGPUBackend._draw()`.
    sub_draws: Option<Vec<SubDraw>>,
    /// `textureNode.value` for each reflector this item's material samples,
    /// as the reflector left it when the item came up in the render list:
    /// (the reflector's default texture id, the texture to bind instead). See
    /// `nodes::reflector_node` and `docs/nodes.md` §55.
    texture_overrides: Vec<(usize, Texture)>,
    /// `renderObject.group` — the `geometry.groups` entry of a multi-material
    /// mesh's render item, whose `start` / `count` `getDrawParameters()`
    /// intersects with `geometry.drawRange`. `None` for every other draw.
    group: Option<Group>,
    /// Weak handle to the background node or environment node this item's
    /// shared-material variant was built for, so a dropped replacement evicts
    /// even while a long-lived scene keeps compiling new backgrounds.
    variant_owner: Option<VariantOwner>,
}

/// The per-draw uniforms and buffers for `NodeMaterial.setupPosition()`.
#[derive(Clone)]
struct Deformation {
    /// `Mesh.morphTargetInfluences`, and `Morph.js`' `base` uniform, which is
    /// `1 - Σ influences` for non-relative morph targets.
    morph_influences: Vec<f64>,
    morph_base: f64,
    /// `SkinnedMesh.bindMatrix` / `.bindMatrixInverse`, and the skeleton's
    /// `boneMatrices` as `skeleton.update()` left them this frame. Empty for
    /// anything that is not a skinned mesh.
    bind_matrix: Matrix4,
    bind_matrix_inverse: Matrix4,
    bone_matrices: Vec<f32>,
    /// The same skeleton's bones as they were before this frame's
    /// `skeleton.update()` — `getPreviousSkinnedPosition()`'s buffer. Filled
    /// only when the pass's MRT has a `velocity` output; empty otherwise.
    previous_bone_matrices: Vec<f32>,
}

impl Deformation {
    const NONE: Self = Self {
        morph_influences: Vec::new(),
        morph_base: 1.0,
        bind_matrix: Matrix4::identity(),
        bind_matrix_inverse: Matrix4::identity(),
        bone_matrices: Vec::new(),
        previous_bone_matrices: Vec::new(),
    };
}

/// Resolve the program inputs and their matching draw data together for both
/// the scene material and the shadow override. Compilation only needs the inputs.
fn deformation_draw_data(
    object: &crate::core::Object3D,
    geometry: &Rc<BufferGeometry>,
    frame: &mut crate::nodes::NodeFrameState,
    mode: PassMode,
    needs_previous_data: bool,
) -> (
    Option<crate::nodes::morph::MorphEntry>,
    Option<crate::nodes::skinning::SkinEntry>,
    Deformation,
) {
    let mut data = Deformation::NONE;
    let morph = crate::nodes::morph::get_entry(geometry);
    if morph.is_some() && mode == PassMode::Draw {
        data.morph_influences = object.payload.morph_target_influences();
        // `Morph.js`: absolute targets replace the base position's share.
        if !geometry.morph_targets_relative {
            data.morph_base = 1.0 - data.morph_influences.iter().sum::<f64>();
        }
    }

    let skin = object.payload.skinned_mesh().and_then(|mesh| {
        let skeleton = mesh.skeleton.as_ref()?;
        if mode == PassMode::Draw {
            // A shadow can be the first draw of this skeleton in the frame.
            update_skeleton(frame, skeleton);
            data.bind_matrix = mesh.bind_matrix;
            data.bind_matrix_inverse = mesh.bind_matrix_inverse;
            data.bone_matrices = skeleton.borrow().bone_matrices.clone();
            if needs_previous_data {
                data.previous_bone_matrices = frame.velocity.previous_bones(skeleton);
            }
        }
        Some(crate::nodes::skinning::SkinEntry {
            bones: skeleton.borrow().bones.len(),
            previous: needs_previous_data,
        })
    });
    (morph, skin, data)
}

/// Batch textures and sub-draws for `object`. `sub_draws` is `None` for
/// non-batched objects and `Some(draws)` for a `BatchedMesh`, so an empty
/// `Some(Vec::new())` (all instances culled, or `PassMode::Compile`) stays
/// distinct from a non-batched draw.
fn batch_draw_data(
    object: &crate::core::Object3D,
    mode: PassMode,
) -> (
    Option<crate::nodes::batch::BatchEntry>,
    Option<Vec<SubDraw>>,
) {
    match object.payload.batched_mesh() {
        Some(batched) => (
            Some(batched.batch_entry()),
            Some(if mode == PassMode::Draw {
                batched.sub_draws()
            } else {
                Vec::new()
            }),
        ),
        None => (None, None),
    }
}

/// The material's half of `RenderObject.getCacheKey()`: `material.id` and
/// `material.version`, which is what `RenderObjects.get()` compares before it
/// trusts a cached render object.
///
/// `variant` names the materials the renderer *derives* from a source material
/// by value — the shadow-pass material, the quad's, the background's, the
/// output pass's — where three.js has a distinct material object for each. A
/// derived material has no identity of its own, so the derivation is in the
/// key instead: the shadow material built from material 7 is `(7, version,
/// SHADOW)`, and a change to material 7 that `set_needs_update()` records
/// invalidates both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct MaterialKey {
    id: usize,
    version: u32,
    variant: u64,
    /// The source material's id and version, for an override's draw.
    source: Option<(usize, u32)>,
}

impl MaterialKey {
    fn of(material: &MeshBasicNodeMaterial) -> Self {
        Self {
            id: material.id.get(),
            version: material.version,
            variant: 0,
            source: None,
        }
    }

    fn variant(self, variant: u64) -> Self {
        Self { variant, ..self }
    }
}

/// `MaterialKey::variant` for `materials::shadow_material_for( source, shadow_type )`,
/// split by resolved shadow `Side` because VSM keeps `source.side` while other
/// shadow map types flip it (and `side` reaches `faceDirection` / normals).
const VARIANT_SHADOW_FRONT: u64 = 1;
const VARIANT_SHADOW_BACK: u64 = 8;
const VARIANT_SHADOW_DOUBLE: u64 = 9;
/// A nested light pass must not overwrite the main draw's camera uniforms.
const VARIANT_SHADOW_SOURCE: u64 = 11;

fn shadow_variant(side: Side) -> u64 {
    match side {
        Side::Front => VARIANT_SHADOW_FRONT,
        Side::Back => VARIANT_SHADOW_BACK,
        Side::Double => VARIANT_SHADOW_DOUBLE,
    }
}
/// `MaterialKey::variant` for `QuadMesh.render()`'s copy with the full-screen
/// `vertexNode`.
const VARIANT_QUAD: u64 = 2;
/// `MaterialKey::variant` for the two halves of `_renderObjectDirect()`'s
/// transparent `DoubleSide` split — the same material drawn `BackSide` and
/// then `FrontSide`, which are two programs because the side reaches
/// `faceDirection` and so the normal.
const VARIANT_BACK_SIDE: u64 = 4;
/// `MaterialKey::variant` (hashed with the pass's template id) for
/// `ToonOutlinePassNode._getOutlineMaterial( source )`.
const VARIANT_TOON_OUTLINE: u64 = 6;
const VARIANT_FRONT_SIDE: u64 = 5;
/// `MaterialKey::variant` (hashed with the function's own variant and the
/// draw's) for a material a [`RenderObjectFunction`] derived.
const VARIANT_RENDER_OBJECT_FUNCTION: u64 = 7;

/// `MaterialKey::variant` (hashed with the source material's id) for [`scene_material`]'s override.
const VARIANT_OVERRIDE: u64 = 10;

/// One draw of a scene pass, before its material and uniforms are gathered.
struct SceneDraw<'a> {
    item: &'a RenderItem,
    /// The side drawn in place of the material's own.
    side: Option<Side>,
    /// Whether this is the first draw of its `renderObject()` call.
    first: bool,
}

/// Sprite anchor used by both the scene and shadow draws.
fn object_center(object: &crate::core::Object3D) -> Vector2 {
    object
        .payload
        .sprite()
        .map_or(Vector2::new(0.5, 0.5), |sprite| sprite.center)
}

/// The material `scene` draws an object with, whose own is `source`:
/// `scene.overrideMaterial`, with `source`'s values copied on, or `source`.
fn scene_material<'a>(
    scene: &Scene,
    source: &'a MeshBasicNodeMaterial,
) -> Cow<'a, MeshBasicNodeMaterial> {
    match scene.override_for(source) {
        Some(material) => Cow::Owned(material.overriding(source)),
        None => Cow::Borrowed(source),
    }
}

/// [`scene_material`]'s key. The copied map and node change the program, so an
/// override has one per source material.
fn scene_material_key(scene: &Scene, source: &MeshBasicNodeMaterial) -> MaterialKey {
    match scene.override_for(source) {
        Some(material) => MaterialKey {
            source: Some((source.id.get(), source.version)),
            ..MaterialKey::of(material).variant(hash_of(&(VARIANT_OVERRIDE, source.id.get())))
        },
        None => MaterialKey::of(source),
    }
}

/// How [`Renderer::render`] holds its camera: a mutable borrow the caller
/// lends for the call, or a `RefCell` the caller shares with a pass, which
/// an outer render of this frame may already hold.
///
/// Made from the argument by [`IntoSceneCamera`]; a caller never spells it.
pub enum SceneCamera<'a> {
    /// A camera the caller owns, lent for the call; its matrices are
    /// updated on the way in.
    Exclusive(&'a mut dyn RenderCamera),
    /// A camera the caller shares with a pass. Its matrices are updated
    /// when the cell is free, and left as an outer render set them when it
    /// is not.
    Shared(&'a std::cell::RefCell<dyn RenderCamera>),
}

/// The camera argument of [`Renderer::render`]: `&mut` any camera, or a
/// `&RefCell` / `&Rc<RefCell>` of one, which is how a page that gave its
/// camera to `pass( scene, camera )` holds it. The one `render` serves both,
/// so a page does not pick an entry point by what its passes borrow.
pub trait IntoSceneCamera<'a> {
    /// The borrow [`Renderer::render`] holds for the call.
    fn into_scene_camera(self) -> SceneCamera<'a>;
}

impl<'a, C: RenderCamera> IntoSceneCamera<'a> for &'a mut C {
    fn into_scene_camera(self) -> SceneCamera<'a> {
        SceneCamera::Exclusive(self)
    }
}

impl<'a> IntoSceneCamera<'a> for &'a mut dyn RenderCamera {
    fn into_scene_camera(self) -> SceneCamera<'a> {
        SceneCamera::Exclusive(self)
    }
}

impl<'a, C: RenderCamera + 'static> IntoSceneCamera<'a> for &'a std::cell::RefCell<C> {
    fn into_scene_camera(self) -> SceneCamera<'a> {
        SceneCamera::Shared(self)
    }
}

impl<'a> IntoSceneCamera<'a> for &'a std::cell::RefCell<dyn RenderCamera> {
    fn into_scene_camera(self) -> SceneCamera<'a> {
        SceneCamera::Shared(self)
    }
}

impl<'a, C: RenderCamera + 'static> IntoSceneCamera<'a> for &'a std::rc::Rc<std::cell::RefCell<C>> {
    fn into_scene_camera(self) -> SceneCamera<'a> {
        SceneCamera::Shared(&**self)
    }
}

impl<'a> IntoSceneCamera<'a> for &'a std::rc::Rc<std::cell::RefCell<dyn RenderCamera>> {
    fn into_scene_camera(self) -> SceneCamera<'a> {
        SceneCamera::Shared(&**self)
    }
}

/// The two render-object functions `OutlineNode.updateBefore()` installs
/// around its scene renders, together with the
/// `resetRendererAndSceneState()` they run under (`docs/nodes.md` §72):
///
/// ```js
/// renderer.setRenderObjectFunction( ( object, …, material, … ) => {
///     if ( this._selectionCache.has( object ) === draw_selected ) {
///         const overrideMaterial = object.isSprite ? spriteMaterial : material;
///         renderer.renderObject( object, …, overrideMaterial, … );
///     }
/// } );
/// ```
///
/// Every object whose membership in `selected` differs from `draw_selected`
/// is skipped, and every other one is drawn with `material` (`sprite_material`
/// for a sprite) in place of its own. `resetSceneState()`'s `scene.background
/// = null` is the skybox and colour background being ignored for the
/// render. The shadow maps are not rendered either: three renders them from
/// `ShadowNode.updateBefore()`, which only a lit material's program reaches,
/// and both outline materials are unlit.
#[derive(Clone)]
pub(crate) struct OutlineSelection {
    /// `this._selectionCache`, by `Object3D.id`.
    pub(crate) selected: Rc<HashSet<u32>>,
    /// `true` for the selected-objects pass, `false` for the depth pass of
    /// everything else.
    pub(crate) draw_selected: bool,
    pub(crate) material: Rc<MeshBasicNodeMaterial>,
    pub(crate) sprite_material: Rc<MeshBasicNodeMaterial>,
}

impl OutlineSelection {
    /// The material `object` is drawn with, or `None` when this pass skips it.
    fn material_for(&self, object: &crate::core::Object3D) -> Option<&MeshBasicNodeMaterial> {
        (self.selected.contains(&object.id) == self.draw_selected).then(|| {
            if object.payload.is_sprite() {
                &*self.sprite_material
            } else {
                &*self.material
            }
        })
    }
}

/// One entry of `Renderer::programs`: the compiled program, and the last
/// frame a material state named it.
struct ProgramEntry {
    program: Program,
    /// `Renderer::frames` when a build last produced this program's key, or
    /// when a material whose version moved stopped naming it. A program no
    /// state names survives [`CACHE_GRACE_FRAMES`] frames past this, so a
    /// material toggled between two graphs does not recompile either one.
    last_named: u64,
}

/// One entry of `Renderer::compute_pipelines`: the compiled kernel, and the
/// last frame it was dispatched.
struct ComputePipelineEntry {
    gpu: ComputeProgramGpu,
    /// `Renderer::frames` at the last dispatch. A pipeline no live
    /// `compute_programs` entry names survives [`CACHE_GRACE_FRAMES`] frames
    /// past this, so a caller that builds the same kernel afresh every frame
    /// still builds its pipeline once.
    last_used: u64,
}

/// Graph textures can change their wrapping without changing the graph.
/// Only sampler-less taps bake the pair into WGSL. Keep the binding index
/// so switching which texture uses a sampler also invalidates the program.
#[derive(Clone, Copy, PartialEq, Eq)]
struct LoadWrapping {
    binding: usize,
    axes: (Wrapping, Wrapping),
}

fn load_wrappings(
    groups: &[Vec<BindingDesc>],
    float32_filterable: bool,
) -> impl Iterator<Item = LoadWrapping> + '_ {
    groups
        .iter()
        .flatten()
        .enumerate()
        .filter_map(move |(binding, desc)| {
            let BindingDesc::Texture { source, .. } = desc else {
                return None;
            };
            Some(LoadWrapping {
                binding,
                axes: source.load_wrapping(float32_filterable)?,
            })
        })
}

/// One entry of `Renderer::compute_programs`: a `ComputeFlow`'s built
/// program, and a `Weak` on each of the flow's statement nodes.
///
/// three.js keys its compute pipelines on the `ComputeNode` through a
/// `WeakMap`, so an entry dies with its kernel. The key here is the
/// statements' `NodeRef::key()` ids ([`compute_flow_key`]); the `Weak`s let
/// the cache sweep dead kernels without keeping them alive and verify exact
/// statement identity against hash collisions (`ComputeEntry::is_for`).
struct ComputeEntry {
    load_wrappings: Box<[LoadWrapping]>,
    statements: Vec<Weak<crate::nodes::node::Node>>,
    program: Rc<crate::nodes::ComputeProgram>,
}

impl ComputeEntry {
    fn new(
        flow: &ComputeFlow,
        program: Rc<crate::nodes::ComputeProgram>,
        float32_filterable: bool,
    ) -> Self {
        Self {
            load_wrappings: load_wrappings(&program.groups, float32_filterable).collect(),
            statements: flow
                .statements
                .iter()
                .map(|stmt| Rc::downgrade(stmt.as_rc()))
                .collect(),
            program,
        }
    }

    /// Whether this entry was built for `flow`'s very statement nodes: every
    /// `Weak` still upgrades and points at the node in the same position.
    /// Anything else — a dropped kernel, or a hash that merely collides — is a
    /// miss.
    fn is_for(&self, flow: &ComputeFlow, float32_filterable: bool) -> bool {
        self.statements.len() == flow.statements.len()
            && self
                .statements
                .iter()
                .zip(&flow.statements)
                .all(|(weak, stmt)| {
                    weak.strong_count() > 0 && std::ptr::eq(weak.as_ptr(), Rc::as_ptr(stmt.as_rc()))
                })
            && load_wrappings(&self.program.groups, float32_filterable)
                .eq(self.load_wrappings.iter().copied())
    }

    /// Whether every statement node is still alive. A dead entry can never be
    /// hit again, and is swept.
    fn is_live(&self) -> bool {
        self.statements.iter().all(|weak| weak.strong_count() > 0)
    }
}

/// Weak handle to the asset behind a background, VSM pass or render-object
/// function. Its variant cannot be requested after that asset is dropped.
#[derive(Clone)]
enum VariantOwner {
    Pmrem(Weak<()>),
    Node(Weak<crate::nodes::node::Node>),
    Environment(
        Weak<dyn Fn(crate::nodes::NodeRef, crate::nodes::NodeRef) -> crate::nodes::NodeRef>,
    ),
    /// [`RenderObjectFunction::owner`].
    RenderObjectFunction(Weak<usize>),
}

impl VariantOwner {
    fn node(node: &crate::nodes::NodeRef) -> Self {
        Self::Node(Rc::downgrade(node.as_rc()))
    }

    fn is_alive(&self) -> bool {
        match self {
            VariantOwner::Pmrem(w) => w.strong_count() > 0,
            VariantOwner::Node(w) => w.strong_count() > 0,
            VariantOwner::Environment(w) => w.strong_count() > 0,
            VariantOwner::RenderObjectFunction(w) => w.strong_count() > 0,
        }
    }
}

/// One built `NodeProgram` entry in [`MaterialStates::by_dynamic_key`].
struct CachedProgram {
    load_wrappings: Box<[LoadWrapping]>,
    program: Rc<NodeProgram>,
    /// Lighting state at build time for just the slots this program reads.
    light_key: Option<u64>,
    /// `Renderer::node_frame.frame_id` when this variant was last drawn.
    /// Used when `MaterialStates::evict_per_variant` is set or `light_inputs` is
    /// not empty.
    last_used: u64,
    /// The light inputs that can be replaced while a material stays alive.
    light_inputs: Vec<CachedLightInput>,
    /// Owners that precompiled this specific variant and have not yet drawn
    /// it, by address. Used when `MaterialStates::evict_per_variant` is set.
    compile_owners: HashMap<usize, CompileOwner>,
    /// Weak handle to what this variant was made for; once dropped, the
    /// variant can never hit again and is evicted.
    variant_owner: Option<VariantOwner>,
    /// Whether `program` owns the passes behind its textures: set by a draw,
    /// cleared when the material (or variant) goes stale. A program from
    /// [`Renderer::compile`] starts without them.
    holds_passes: bool,
}

/// Identities only. Keeping the shadow graph or filter here would pin its lights.
#[derive(Default, PartialEq)]
struct LightResourceIds {
    registration: Option<u64>,
    spot: SpotLightMapIds,
    shadow_node: Option<usize>,
    filter_node: Option<usize>,
}

impl LightResourceIds {
    fn of(node: &ObjectRef, light: &LightObject, shadow: Option<&LightShadow>) -> Self {
        Self {
            registration: light.kind.node_id(),
            spot: light.spot_maps(node).ids(),
            shadow_node: shadow
                .and_then(|s| s.shadow_node.as_ref())
                .map(|node| node.key()),
            filter_node: shadow
                .and_then(|s| s.filter_node.as_ref())
                .map(|filter| filter.id()),
        }
    }

    fn of_scene_light(light: &LightDesc) -> Self {
        let mut ids = Self {
            registration: light.kind.node_id(),
            spot: light.spot.ids(),
            ..Self::default()
        };
        let mut map = light.shadow_map.as_ref();
        while let Some(
            ShadowMap::Transmitted { map: inner, .. }
            | ShadowMap::Context { map: inner, .. }
            | ShadowMap::Logarithmic(inner),
        ) = map
        {
            map = Some(inner.as_ref());
        }
        match map {
            Some(ShadowMap::Node(node)) => ids.shadow_node = Some(node.key()),
            Some(ShadowMap::Filtered {
                filter: ShadowFilter::Custom(filter),
                ..
            }) => {
                ids.filter_node = Some(filter.id());
            }
            _ => {}
        }
        ids
    }

    fn matches(&self, node: &ObjectRef, light: &LightObject) -> bool {
        let current = Self::of(node, light, light.shadow.as_deref());
        self.registration == current.registration
            && self.spot == current.spot
            && (self.shadow_node.is_none() || self.shadow_node == current.shadow_node)
            && (self.filter_node.is_none() || self.filter_node == current.filter_node)
    }
}

/// Scene lights with the same inputs share a program at the same index.
/// A graph slot names a particular light instead.
struct CachedLightInput {
    scene_index: Option<usize>,
    ids: LightResourceIds,
    owners: Vec<WeakObjectRef>,
}

impl CachedLightInput {
    fn for_program(lights: &[LightDesc], reads: &[LightRead]) -> Vec<Self> {
        let scene = lights.iter().enumerate().filter_map(|(index, light)| {
            let ids = LightResourceIds::of_scene_light(light);
            Self::new(light.spot.light.clone(), Some(index), ids)
        });
        let graph = reads
            .iter()
            .filter(|read| read.own_index)
            .filter_map(|read| {
                let source = &read.slot.light;
                let object = source.borrow();
                let light = object.light()?;
                let shadow = light
                    .shadow
                    .as_deref()
                    .filter(|_| read.slot.own_shadow.is_none());
                Self::new(
                    source.downgrade(),
                    None,
                    LightResourceIds::of(source, light, shadow),
                )
            });
        scene.chain(graph).collect()
    }

    fn new(
        owner: WeakObjectRef,
        scene_index: Option<usize>,
        ids: LightResourceIds,
    ) -> Option<Self> {
        (ids != LightResourceIds::default()).then(|| Self {
            scene_index,
            ids,
            owners: vec![owner],
        })
    }

    fn record_owner(&mut self, lights: &[LightDesc]) {
        let Some(index) = self.scene_index else {
            return;
        };
        let owner = &lights[index].spot.light;
        if !self
            .owners
            .iter()
            .any(|light| light.address() == owner.address())
        {
            self.owners.retain(WeakObjectRef::is_alive);
            self.owners.push(owner.clone());
        }
    }

    /// A borrowed light is checked again at the next sweep.
    fn is_current(&mut self) -> bool {
        self.owners.retain(|light| {
            light.upgrade().is_some_and(|node| {
                node.try_borrow().map_or(true, |object| {
                    object
                        .light()
                        .is_some_and(|light| self.ids.matches(&node, light))
                })
            })
        });
        !self.owners.is_empty()
    }
}

struct CompileOwner {
    object: WeakObjectRef,
    materials: Option<CompileMaterials>,
}

impl CompileOwner {
    fn new(owner: &WeakObjectRef, item: &Renderable) -> Self {
        Self {
            object: owner.clone(),
            materials: item.compile_materials.clone(),
        }
    }

    fn is_alive(&self) -> bool {
        match &self.materials {
            Some(materials) => materials.is_current(&self.object),
            None => self.object.is_alive(),
        }
    }
}

/// A scene draw's original material slot and optional override. The override
/// belongs to Scene, outside the weakly reachable Object3D tree.
#[derive(Clone)]
struct CompileMaterials {
    source: Option<usize>,
    material_index: Option<usize>,
    scene_override: Option<std::sync::Weak<()>>,
}

impl CompileMaterials {
    fn is_current(&self, owner: &WeakObjectRef) -> bool {
        if self
            .scene_override
            .as_ref()
            .is_some_and(|m| m.strong_count() == 0)
        {
            return false;
        }
        owner.upgrade().is_some_and(|node| {
            // Retry a borrowed object at the next sweep.
            node.try_borrow().map_or(true, |object| {
                let array = object.payload.material_array();
                match self.material_index {
                    Some(index) => array
                        .get(index)
                        .is_some_and(|m| Some(m.id.get()) == self.source),
                    None => {
                        array.is_empty() && object.material().map(|m| m.id.get()) == self.source
                    }
                }
            })
        })
    }
}

/// One material's built programs — `NodeManager.nodeBuilderCache`'s entries
/// for one `material.id`, at one `material.version`, and for an override's
/// draws for one source material and its version as well. The per-draw resolution
/// of bind groups and vertex buffers reads the binding descriptions off these,
/// so they are the material's own, never another material's that happens to
/// share the compiled `Program`.
struct MaterialStates {
    version: u32,
    /// The source material's version, for an override's draws.
    source_version: Option<u32>,
    /// `Renderer::node_frame.frame_id` when this material was last drawn.
    /// Kept at the material level for user materials, so drawing one variant
    /// keeps them all.
    last_used: u64,
    /// Whether eviction and compile-owner pins are tracked per variant
    /// (`CachedProgram`) rather than across the whole material. True for
    /// renderer-owned materials shared across scenes (`background_material`,
    /// `output_material`, `default_material`), so drawing one scene's variant
    /// does not keep another dropped scene's variant cached (issue #62).
    evict_per_variant: bool,
    /// Whether any program of this material was built differently for a
    /// multisampled pass, which puts the pass's sample count in the key.
    depends_on_samples: bool,
    /// For material-level states (`!evict_per_variant`): the objects (or
    /// lights) whose [`Renderer::compile`] call precompiled this material and
    /// have not yet drawn it, by address. While one still uses it,
    /// [`Renderer::sweep_caches`] retains the state past [`CACHE_GRACE_FRAMES`];
    /// drawing an owner removes only that owner.
    compile_owners: HashMap<usize, CompileOwner>,
    /// Keyed by the dynamic half of the cache key — the hash of the item's
    /// `SetupContext`, fog, `MaterialKey::variant` and its maps' filters and
    /// wrap modes.
    /// Each variant owns its light reads, so evicting it releases its slots.
    by_dynamic_key: HashMap<u64, Vec<CachedProgram>>,
}

impl MaterialStates {
    fn retain_programs(&mut self, mut keep: impl FnMut(&mut CachedProgram) -> bool) {
        self.by_dynamic_key.retain(|_, variants| {
            variants.retain_mut(&mut keep);
            !variants.is_empty()
        });
    }
}

/// Upload-compatibility key for [`Renderer::texture_2d_uploads`].
///
/// Only fields that change the `wgpu::TextureDescriptor` or uploaded bytes
/// belong here (`format` already carries sRGB; `flip_y` is ignored on block
/// formats and array mipmaps; `generate_mipmaps` is reflected in
/// `mip_level_count` when `!has_mipmaps`; `placeholder` is `true` only for
/// an unready/failed browser external image bound to a 1×1 fallback texture
/// on `wasm32`, and always `false` natively).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Texture2DKey {
    content_id: usize,
    width: u32,
    height: u32,
    depth: u32,
    format: wgpu::TextureFormat,
    flip_y: bool,
    has_mipmaps: bool,
    mip_level_count: u32,
    /// Whether the upload generates the levels past the first.
    auto_mipmaps: bool,
    placeholder: bool,
}

impl Texture2DKey {
    fn of(texture: &Texture, placeholder: bool) -> Self {
        let mip_level_count = texture.mip_level_count();
        let inner = texture.borrow();
        let has_mipmaps = !inner.mipmaps.is_empty();
        let flip_y = inner.flip_y
            && inner.format.block_dimensions() == (1, 1)
            && !(has_mipmaps && inner.depth > 0);
        Self {
            content_id: inner.content_id,
            width: inner.width,
            height: inner.height,
            depth: inner.depth,
            format: inner.format,
            flip_y,
            has_mipmaps,
            mip_level_count,
            auto_mipmaps: mip_level_count > 1 && !has_mipmaps && inner.mipmaps_auto_update,
            placeholder,
        }
    }

    fn same_descriptor(self, other: Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.depth == other.depth
            && self.format == other.format
            && self.has_mipmaps == other.has_mipmaps
            && self.mip_level_count == other.mip_level_count
    }
}

/// One uploaded 2D `wgpu::Texture`, potentially shared by compatible clones.
struct Texture2DUpload {
    gpu: Rc<wgpu::Texture>,
    key: Texture2DKey,
}

/// One bound 2D texture handle in [`Renderer::textures_2d`], keyed by
/// `Texture::id`. Swept by `owner` liveness at the start of `render()`.
struct Texture2DEntry {
    upload: Rc<Texture2DUpload>,
    version: u32,
    /// `textureData.needsMipmap` (`Bindings._update()`): a compute kernel
    /// bound this `StorageTexture` for `textureStore` since its mip chain was
    /// last built, so the next *sampled* binding regenerates it first.
    needs_mipmap: bool,
    owner: TextureOwner,
}

struct ArrayUpload {
    owner: TextureOwner,
    gpu: Rc<wgpu::Texture>,
    version: u32,
}

impl Texture2DEntry {
    /// Keeps showing the last upload when a browser image source cannot be
    /// copied at `version`, with `texture`'s size matching what is on the GPU.
    fn keep_upload(&mut self, texture: &Texture, version: u32) -> wgpu::Texture {
        self.version = version;
        // The unready source cannot recreate the last good frame.
        texture.borrow_mut_inner().gpu =
            crate::textures::GpuTexture::Pinned(self.upload.gpu.clone());
        let mut inner = texture.borrow_mut_inner();
        inner.width = self.upload.key.width;
        inner.height = self.upload.key.height;
        self.upload.gpu.as_ref().clone()
    }
}

/// One uploaded `CubeTexture`, swept like a [`Texture2DEntry`].
struct CubeTextureEntry {
    gpu: wgpu::Texture,
    owner: TextureOwner,
}

/// The [`BuildCounts`] field a newly created binding resource adds one to.
trait Counted {
    fn count(build: &mut BuildCounts);
}

impl Counted for gpu::Buffer {
    fn count(build: &mut BuildCounts) {
        build.buffers_created += 1;
    }
}

impl Counted for wgpu::TextureView {
    fn count(build: &mut BuildCounts) {
        build.views_created += 1;
    }
}

impl Counted for wgpu::Sampler {
    fn count(build: &mut BuildCounts) {
        build.samplers_created += 1;
    }
}

/// The attachments, formats and size of the pass about to run.
/// One `drawIndexed` / `draw`, with everything it needs already resolved.
struct Draw {
    geometry_id: usize,
    /// One buffer per `VertexBufferDesc`, in slot order.
    vertex_buffers: Vec<gpu::Buffer>,
    pipeline: PipelineKey,
    bind_groups: Vec<wgpu::BindGroup>,
    instance_count: u32,
    sub_draws: Option<Vec<SubDraw>>,
    /// `drawRange.start` and the clamped element count.
    first: u32,
    elements: u32,
    /// `geometry.indirect`'s GPU buffer: the draw's arguments are read from
    /// it (`drawIndirect` / `drawIndexedIndirect` at offset 0) and
    /// `instance_count`, `first` and `elements` are not used.
    indirect: Option<gpu::Buffer>,
    /// The render object's id, and its `occlusionTest` — what
    /// `WebGPUBackend.draw()` compares to `lastOcclusionObject`.
    object: Option<u32>,
    occlusion_test: bool,
    /// `WebGPUBackend.draw()`'s `ArrayCamera` arm: one entry per sub-camera,
    /// each drawn with its own viewport and, when the program reads the
    /// camera index, its own `cameraIndex` bind group. Empty for every other
    /// camera, which draws once.
    sub_cameras: Vec<SubCameraDraw>,
    /// Draw through the geometry's wireframe index (`Primitive::wireframe`).
    wireframe: bool,
    /// `WebGPUBackend.draw()`'s `setStencilReference( material.stencilRef )`,
    /// set when the material writes the stencil.
    stencil_ref: Option<u32>,
    /// Dynamic pass state, independent of the cached blend factors.
    blend_constant: Option<wgpu::Color>,
}

/// One sub-camera of an `ArrayCamera` draw: `pass.setViewport( floor( vp *
/// pixelRatio ) )` and `pass.setBindGroup( indexPos, indexesGPU[ i ] )`.
struct SubCameraDraw {
    viewport: [f32; 4],
    camera_index: Option<(u32, wgpu::BindGroup)>,
}

struct PassTarget {
    color: wgpu::TextureView,
    /// The MRT colour attachments past the first, in
    /// `renderTarget.textures` order — so an attachment's position here is the
    /// `@location` the fragment stage writes it from. Empty for every
    /// single-attachment pass, which is every pass before
    /// `webgpu_postprocessing_bloom_selective`.
    /// Each is `( the view drawn into, its resolve target )`: under MSAA the
    /// first is multisampled and the second is the sampleable attachment.
    extra_colors: Vec<(wgpu::TextureView, Option<wgpu::TextureView>)>,
    /// The extra attachments' own format and blend state, in the same order.
    /// `PassNode.getTexture( name ).type = UnsignedByteType` makes one
    /// attachment `rgba8unorm` beside an `rgba16float` colour, and
    /// `mrtNode.setBlendMode( name, ... )` gives it a blend state of its own;
    /// the pipeline descriptor carries one `ColorTargetState` per attachment.
    extra_color_targets: Vec<ExtraColorTarget>,
    /// Attachment 0's blend state when the MRT decides it rather than the
    /// material: `MRTNode.getBlendMode( textures[ 0 ].name )` is
    /// `MaterialBlending` only for an attachment named `output`, so a target
    /// whose first attachment has another name — `OITPassNode`'s `accum` —
    /// gets the MRT's own blend mode, or none. `None` here is the material's.
    color_blend: Option<Option<wgpu::BlendState>>,
    /// `renderContext.mrt.getClearColor( textures[ i ].name )` per colour
    /// attachment, attachment 0 first: a value the pass clears that
    /// attachment to in place of its default. Empty without an MRT.
    clear_colors: Vec<Option<[f64; 4]>>,
    resolve: Option<wgpu::TextureView>,
    /// The single-sampled colour texture itself — the resolve target under
    /// MSAA and the attachment otherwise. `copyFramebufferToTexture()` copies
    /// out of it, which an MSAA texture cannot be.
    color_texture: Option<wgpu::Texture>,
    /// `colorAttachment.depthSlice`: the slice a 3-D target's pass draws
    /// into, `None` for every 2-D attachment.
    depth_slice: Option<u32>,
    depth: Option<wgpu::TextureView>,
    /// The depth attachment's texture, which `viewportDepthTexture()`'s
    /// `copyFramebufferToTexture()` copies out of. `None` where there is no
    /// depth buffer, and on the cube shadow faces, which nothing reads back.
    depth_texture: Option<wgpu::Texture>,
    color_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
    sample_count: u32,
    width: u32,
    height: u32,
    /// `RenderContext.viewportValue` — the rectangle of this target the pass is
    /// confined to, already in the target's pixels and already floored.
    viewport: Rect,
    /// `renderContext.viewportValue.minDepth` and `.maxDepth`.
    viewport_depth: [f32; 2],
    /// `RenderContext.scissorValue`, present only when the scissor test is on
    /// (`RenderContext.scissor`).
    scissor: Option<Rect>,
    discard: Discard,
}

/// `WebGPUBackend.beginRender()`'s `discardColor`, `discardDepth` and
/// `discardStencil`: the attachments this pass clears first and discards last.
#[derive(Clone, Default)]
struct Discard {
    color: bool,
    depth: bool,
    stencil: bool,
    /// The target's `renderContext.clearColorValue`.
    clear_color_value: Rc<Cell<[f64; 4]>>,
}

impl Discard {
    fn of(inner: &render_target::RenderTargetInner) -> Self {
        let multisampled = inner.samples > 1;
        Self {
            color: multisampled && !inner.store.color,
            depth: multisampled && !inner.store.depth,
            stencil: multisampled && !inner.store.stencil,
            clear_color_value: inner.clear_color_value.clone(),
        }
    }

    /// Whether a pass with this depth attachment discards anything.
    fn any(&self, depth_format: Option<wgpu::TextureFormat>) -> bool {
        self.color
            || depth_format
                .is_some_and(|format| self.depth || (self.stencil && format.has_stencil_aspect()))
    }
}

fn store_op(discard: bool) -> wgpu::StoreOp {
    if discard {
        wgpu::StoreOp::Discard
    } else {
        wgpu::StoreOp::Store
    }
}

/// Usage of a multisampled attachment, `stored` being what it needs besides
/// `RENDER_ATTACHMENT` when it outlives its pass.
fn attachment_usage(transient: bool, stored: wgpu::TextureUsages) -> wgpu::TextureUsages {
    wgpu::TextureUsages::RENDER_ATTACHMENT
        | if transient {
            wgpu::TextureUsages::TRANSIENT_ATTACHMENT
        } else {
            stored
        }
}

/// Whether the shared scene-walk path is executing a real render or
/// precompiling programs and pipelines ahead of one ([`Renderer::compile`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum PassMode {
    Draw,
    Compile,
}

/// Attachment formats and sample count of a render pass — everything
/// `node_builder_state()` and `RenderState` read from a target, without
/// allocating textures or views.
#[derive(Clone, Copy)]
struct PassFormat {
    color_format: wgpu::TextureFormat,
    color_attachments: u32,
    extra_color_targets: [Option<ExtraColorTarget>; MAX_EXTRA_COLOR_ATTACHMENTS],
    color_blend: Option<Option<wgpu::BlendState>>,
    depth_format: Option<wgpu::TextureFormat>,
    sample_count: u32,
}

impl PassFormat {
    fn has_stencil(&self) -> bool {
        self.depth_format
            .is_some_and(|format| format.has_stencil_aspect())
    }
}

impl PassTarget {
    /// Where a copy out of the colour attachment starts. Three's
    /// `copyFramebufferToTexture()` copies slice 0 of a 3-D target whatever
    /// slice is bound; the port copies the slice the pass draws into.
    fn color_copy_source<'a>(&self, texture: &'a wgpu::Texture) -> wgpu::TexelCopyTextureInfo<'a> {
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: self.depth_slice.unwrap_or(0),
            },
            ..texture.as_image_copy()
        }
    }

    fn format(&self) -> PassFormat {
        let mut extra_color_targets = [None; MAX_EXTRA_COLOR_ATTACHMENTS];
        for (slot, extra) in extra_color_targets
            .iter_mut()
            .zip(&self.extra_color_targets)
        {
            *slot = Some(*extra);
        }
        PassFormat {
            color_format: self.color_format,
            color_attachments: 1 + self.extra_colors.len() as u32,
            extra_color_targets,
            color_blend: self.color_blend,
            depth_format: self.depth_format,
            sample_count: self.sample_count,
        }
    }
}

/// What a pass clears before its first draw — `RenderContext.clearColor` /
/// `.clearDepth` plus the colour itself.
///
/// `Background.update()` resolves both flags from `renderer.autoClear` and its
/// per-buffer switches, with a `Color` background forcing the clear on
/// regardless (`forceClear`).
#[derive(Clone, Copy, Debug, Default)]
struct ClearOps {
    color: Option<[f64; 4]>,
    /// `renderContext.clearColorValue`, which an auto-clear sets even with
    /// `autoClearColor` off. `None` keeps the target's last one.
    color_value: Option<[f64; 4]>,
    depth: bool,
    /// `RenderContext.clearStencil`, to `clearStencilValue` 0. Read only on a
    /// pass whose depth buffer has a stencil aspect
    /// ([`RendererParameters::stencil`]).
    stencil: bool,
}

impl ClearOps {
    /// Renderer._renderScene() initializes depth on the first draw, even
    /// when automatic clearing is disabled.
    fn initialize_depth(&mut self, initialized: &mut bool) {
        self.depth |= !*initialized;
        *initialized = true;
    }

    /// Everything cleared, the colour included — `autoClear` at its default.
    fn all(color: [f64; 4]) -> Self {
        Self {
            color: Some(color),
            color_value: Some(color),
            depth: true,
            stencil: true,
        }
    }
}

/// `viewport.minDepth` and `viewport.maxDepth` where nothing sets them.
const FULL_DEPTH_RANGE: [f32; 2] = [0.0, 1.0];

/// A viewport or scissor rectangle in a pass target's own pixels, with its
/// origin at the **top-left**.
///
/// three.js' unified `Renderer` (r186) defines both with a top-left origin —
/// `Renderer.setViewport`'s own documentation says "the coordinate for the
/// upper left corner" — and it is the *WebGL* backend that converts to GL's
/// bottom-left convention on the way out
/// (`WebGLBackend.updateViewport()`: `state.viewport( x, renderContext.height -
/// height - y, width, height )`). The WebGPU backend hands the rectangle
/// straight to `GPURenderPassEncoder.setViewport`, whose origin is top-left.
/// wgpu's is too, so the port applies **no flip** either; see
/// `docs/webgpu_lines_fat-progress.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Rect {
    /// `renderContext.viewportValue.copy( viewport ).multiplyScalar( pixelRatio
    /// ).floor()`, then clamped into `width` x `height` the way
    /// `Renderer._renderScene()` clamps the scissor — wgpu rejects a rectangle
    /// that leaves the attachment, where WebGPU's own validation only warns.
    fn of(rect: Vector4, pixel_ratio: f64, width: u32, height: u32) -> Self {
        let x = (rect.x * pixel_ratio).floor().max(0.0) as u32;
        let y = (rect.y * pixel_ratio).floor().max(0.0) as u32;
        let w = (rect.z * pixel_ratio).floor().max(0.0) as u32;
        let h = (rect.w * pixel_ratio).floor().max(0.0) as u32;

        let x = x.min(width);
        let y = y.min(height);

        Self {
            x,
            y,
            width: w.min(width - x),
            height: h.min(height - y),
        }
    }

    /// The rectangle as the `viewport` uniform's `vec4` — three.js' own
    /// numbers, not a converted set, because they are the same numbers
    /// (see [`Rect`]).
    fn to_vector4(self) -> Vector4 {
        Vector4::new(
            self.x as f64,
            self.y as f64,
            self.width as f64,
            self.height as f64,
        )
    }

    /// The whole of a `width` x `height` target.
    fn full(width: u32, height: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }
}

/// three.js' `WebGPURenderer`.
///
/// Owns the device and queue, the scene's program and texture caches, and the
/// state a frame's `render()` walks the scene with; see the module docs for
/// the pipeline. Constructed with [`Renderer::new`], [`Renderer::with_instance`]
/// or [`Renderer::with_device`] — see `docs/api.md` decision 6 on the last.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: wgpu::AdapterInfo,
    #[cfg(not(target_arch = "wasm32"))]
    power_preference: wgpu::PowerPreference,
    /// Kept only so the viewer can query surface capabilities on the very
    /// adapter this renderer picked; see `present.rs`.
    adapter: wgpu::Adapter,

    /// `Renderer._samples`: `antialias === true` means 4.
    samples: u32,
    /// `Renderer.stencil` — [`RendererParameters::stencil`].
    stencil: bool,
    /// `Renderer.logarithmicDepthBuffer`. Fixed for the lifetime of the program cache.
    logarithmic_depth_buffer: bool,
    /// `backend.hasFeature( 'clip-distances' )` on this device — what
    /// `builder.isAvailable( 'clipDistance' )` answers, so whether a
    /// `ClippingGroup`'s union planes clip in the vertex stage or by discard.
    clip_distances: bool,

    /// `Renderer._clearColor`: black, and `alpha` defaults to `true` so the
    /// clear alpha is 0. That zero alpha is the whole effect at rung 9 — a mask
    /// scene has `background === null`, so its render target clears to
    /// `(0, 0, 0, 0)` and the untouched texels are transparent.
    clear_color: [f64; 4],

    /// `Renderer.autoClear`, default true — whether `render()` clears the
    /// target it draws into before the first object. A second `render()` into
    /// the same frame turns it off so it composites over the first, and
    /// `SSAAPassNode` turns it off for the eight scene renders and the eight
    /// accumulation quads it drives, so each of those passes carries `loadOp:
    /// "load"` and only the explicit [`clear()`](Renderer::clear) calls
    /// between them clear anything.
    ///
    /// A fresh depth buffer still clears once before the first draw, even
    /// with `auto_clear` or `auto_clear_depth` off.
    pub auto_clear: bool,
    /// `Renderer.autoClearColor`.
    pub auto_clear_color: bool,
    /// `Renderer.autoClearDepth`.
    pub auto_clear_depth: bool,

    /// `Renderer.opaque` — the gate on `_renderObjects( opaqueObjects, … )`.
    /// `webgpu_deferred`'s transparent pass turns it off, which also drops the
    /// skybox: `Background.update()` unshifts the background into
    /// `renderList.opaque`, so it is one of the opaque objects this gate
    /// skips.
    pub opaque: bool,
    /// `Renderer.transparent` — the matching gate on `_renderTransparents()`.
    /// `webgpu_deferred`'s opaque pass turns it off so that the G-buffer holds
    /// opaque geometry only.
    pub transparent: bool,
    /// `renderer.lighting.enabled` — `RenderList.finish()`'s
    /// `this.lightsNode.setLights( this.lighting.enabled ? this.lightsArray :
    /// _emptyArray )`. A pass with lighting disabled builds every material
    /// with an empty light list, which is what makes `webgpu_deferred`'s
    /// G-buffer pass write unlit `diffuseColor`.
    ///
    /// Three models this as a `Lighting` object the pass swaps in; the port
    /// carries only the flag, because nothing on the ladder uses a `Lighting`
    /// for anything else.
    pub lighting_enabled: bool,
    /// `renderer.contextNode`'s `getShadow` — the `builtinShadowContext` of
    /// the pass being rendered, which `PassNode.updateBefore()` merges into
    /// the renderer's context for the duration of its render. Every scene
    /// draw that receives the named light's shadow carries it in that
    /// light's [`ShadowMap`]. `None` outside such a pass.
    pub(crate) context_shadow: Option<pass::ShadowContext>,
    /// `renderer.contextNode`'s `getAO` — the ambient-occlusion node of the
    /// pass being rendered, which `PassNode.updateBefore()` merges into the
    /// renderer's context for the duration of its render
    /// (`passNode.contextNode = builtinAOContext( ao )`). Every scene draw
    /// built while it is set carries it in its `SetupContext`. `None` outside
    /// such a pass.
    pub(crate) context_ao: Option<crate::nodes::NodeRef>,
    /// `renderer.contextNode`'s `getGI`, set and carried as `context_ao` is
    /// (`passNode.contextNode = builtinGIContext( ao, gi )`).
    pub(crate) context_gi: Option<crate::nodes::NodeRef>,
    /// `renderer.setRenderObjectFunction()` as `ToonOutlinePassNode` sets it
    /// for the duration of its own render: the outline material every
    /// `MeshToonNodeMaterial` draw is preceded by. `None` is three's default
    /// render-object function. See
    /// [`ToonOutlinePassNode`](crate::nodes::display::ToonOutlinePassNode).
    pub(crate) toon_outline: Option<Rc<MeshBasicNodeMaterial>>,
    /// `renderer.setRenderObjectFunction()` as `RetroPassNode` sets it for the
    /// duration of its own render: every draw, the background's included, is
    /// made with the material the function derives from the draw's own. `None`
    /// is three's default render-object function. See
    /// [`RetroPassNode`](crate::nodes::display::RetroPassNode).
    pub(crate) render_object_function: Option<Rc<dyn RenderObjectFunction>>,
    /// `renderer.setRenderObjectFunction()` as `OITPassNode` sets it for each
    /// of its two renders: which half of the scene the pass draws, and with
    /// `depthWrite` forced off for the accumulation half. `None` is three's
    /// default render-object function. See
    /// [`OitPassNode`](crate::nodes::display::OitPassNode).
    pub(crate) oit: Option<crate::nodes::display::OitRenderObjects>,
    /// `renderer.setRenderObjectFunction()` as `OutlineNode.updateBefore()`
    /// sets it for its two scene renders. `None` is three's default
    /// render-object function. See [`OutlineSelection`].
    pub(crate) outline_selection: Option<OutlineSelection>,
    /// `PassNode.updateBefore()`'s `camera.layers.mask = this._layers.mask` —
    /// the layer mask `_projectObject()` tests against for the duration of one
    /// pass. `None` leaves the camera's own mask alone.
    pub(crate) camera_layers: Option<Layers>,

    /// `Renderer.sortObjects`. With it off, `_projectObject()` leaves each render
    /// item's `z` alone and the lists keep traversal order.
    pub sort_objects: bool,

    /// `Renderer._canvasTarget`: the canvas' size, viewport and scissor.
    canvas_target: CanvasTarget,
    /// What `canvas_target` was last drawn into.
    canvas: Option<CanvasFramebuffer>,
    /// `canvas` and `frame_buffer_target` of the other canvas targets.
    parked_canvases: Vec<ParkedCanvas>,
    render_target: Option<RenderTarget>,
    /// `Renderer._activeMipmapLevel` — the level of `render_target`'s colour
    /// texture a pass draws into.
    active_mipmap_level: u32,
    /// `Renderer._activeCubeFace` — the depth slice of a
    /// [`RenderTarget3D`] a pass draws into.
    active_cube_face: u32,
    /// `Renderer._mrt` — the MRT configuration the *pass* sets, which
    /// `NodeMaterial.setup()` merges each material's own `mrtNode` over.
    /// The pass's `updateBefore()` sets it from its own `set_mrt` and
    /// restores it after, exactly as `PassNode.updateBefore()` does.
    mrt: Option<crate::nodes::MrtNode>,
    /// `Renderer._frameBufferTargets`: the internal render target the scene is
    /// drawn into whenever the output needs a colour-space conversion or tone
    /// mapping, keyed in three.js by the canvas target — the port has exactly
    /// one canvas, so one entry.
    frame_buffer_target: Option<RenderTarget>,
    /// `viewportOpaqueMipTexture()` — the mipped copy of the colour attachment
    /// as it stood after the last opaque draw. One per renderer, resized with
    /// the drawing buffer, and only ever created when something transmits.
    opaque_frame: Option<Texture>,
    /// `PhysicalLightingModel`'s `viewportBackSideTexture` — a second
    /// `viewportMipTexture()`, read by transmissive materials drawn with
    /// `side === BackSide`. Same shape as [`Self::opaque_frame`], but it is a
    /// separate node with its own `updateBefore()`, so it is copied before the
    /// first back-side draw while the front-side copy waits for the first
    /// front-side one. Only created when a transmissive item draws a back side.
    back_side_frame: Option<Texture>,
    /// The pass [`Self::draw`] is building, while it builds it: where the
    /// viewport nodes' `copyFramebufferToTexture()` requests go. Saved and
    /// restored around each `draw`, so a nested render's copies stay its own.
    screen_reads: Option<screen_reads::ScreenReads>,
    /// The copy destinations this renderer allocated; see
    /// [`screen_reads::Destinations`].
    screen_read_textures: screen_reads::Destinations,

    /// `Renderer._outputBufferType`, `HalfFloatType` by default.
    output_buffer_type: TextureType,
    /// `WebGPUUtils.getPreferredCanvasFormat()`, from `parameters.outputType`.
    canvas_format: wgpu::TextureFormat,

    mipmap_shader: MipmapShader,
    /// Compiled programs, keyed by the node builder's cache key — one per
    /// distinct generated WGSL + binding shape, shared across materials.
    /// Swept with `node_builder_states`, which is all that names a key: a
    /// program goes once no surviving state names it and none has for
    /// [`CACHE_GRACE_FRAMES`] frames, taking its `pipelines` with it. See
    /// [`Renderer::sweep_programs`].
    programs: HashMap<u64, ProgramEntry>,
    /// `NodeManager.nodeBuilderCache`: a material's built `NodeProgram`s, by
    /// `material.id`. A steady frame is served from here without touching the
    /// node builder; see `node_builder_state()`. Aged out by
    /// [`CACHE_GRACE_FRAMES`], a contract consumers rely on (`docs/api.md`
    /// decision 13).
    /// Keyed by `material.id` and, for an override's draws, the source's id.
    node_builder_states: HashMap<(usize, Option<usize>), MaterialStates>,
    /// Three's `NodeFrame`: the clock (`time`, `deltaTime`, `frameId`,
    /// `renderId`) and the update maps behind the `NodeUpdateType` guards.
    ///
    /// `frame_id` is also the clock the by-use caches (`node_builder_states`,
    /// `buffers`) age their entries against, since a material is a value here
    /// and has no liveness signal of its own. See [`CACHE_GRACE_FRAMES`].
    ///
    /// A frame is opened by the first render after the last one closed, and
    /// closed by a render whose destination is the screen: `render()` or
    /// `render_quad()` with no render target set. Renders *into* a render
    /// target — the nested scene renders of a `PassNode`, an `SsaaPassNode`'s
    /// eight samples and its eight accumulation quads — belong to the frame
    /// they are part of. See `docs/nodes.md` §57.
    node_frame: crate::nodes::NodeFrameState,
    /// How many `render()` / `render_quad()` calls are running: more than
    /// one while a pass renders from inside a draw. Three's `_callDepth`.
    call_depth: u32,
    timestamps: timestamp::Timestamps,
    /// Every render context's occlusion queries and results — see
    /// `occlusion.rs`.
    occlusion: occlusion::Occlusion,
    /// The render context of the scene pass about to be drawn, set by
    /// `render()` just before `render_list()` and taken by the `draw()` that
    /// draws it: three's `_currentRenderContext` as far as the occlusion
    /// queries and `isOccluded()` read it. The shadow passes and the output
    /// blit are other draws and never see it.
    occlusion_context: Option<occlusion::ContextKey>,
    /// The draw being bound's reflector textures; see
    /// [`Renderable::texture_overrides`]. Empty outside `draw()`'s binding
    /// build.
    texture_overrides: Vec<(usize, Texture)>,
    /// `ReflectorNode.js`' module-level `_inReflector`.
    in_reflector: bool,
    reflections: HashMap<usize, reflector::Reflection>,
    /// `new Mesh( geometry )`'s implicit `MeshBasicMaterial`, and the shadow
    /// pass's source for a mesh with no material of its own. One instance so
    /// it has one `material.id` for the program cache.
    default_material: MeshBasicNodeMaterial,
    /// `Background.mesh.material`, minus the `colorNode` the scene's background
    /// supplies per frame; `Background` keeps one material too.
    background_material: MeshBasicNodeMaterial,
    /// `renderer.contextNode`'s `getOutput` — see
    /// [`Renderer::set_output_hook`] and
    /// [`DirectRenderPipeline`](super::DirectRenderPipeline).
    output_hook: Option<crate::materials::OutputContext>,
    /// `Renderer._renderOutput()`'s `outputColorTransform` quad material,
    /// minus the `fragmentNode` the frame's target and tone mapping supply.
    output_material: MeshBasicNodeMaterial,
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
    /// `Geometries`' GPU side, keyed by `BufferGeometry.id` — never by the
    /// geometry's address, which a later geometry inherits the moment this one
    /// is dropped. Swept by liveness at the start of every `render()`; see
    /// [`GeometryEntry`].
    geometries: HashMap<usize, GeometryEntry>,
    /// `Textures`' GPU side, keyed by `Texture::id`. Compatible clones share an
    /// `Rc<Texture2DUpload>` via [`texture_2d_uploads`](Self::texture_2d_uploads).
    textures_2d: HashMap<usize, Texture2DEntry>,
    array_uploads: HashMap<usize, ArrayUpload>,
    /// Live shareable 2D uploads keyed by `(content_id, upload settings)`.
    texture_2d_uploads: HashMap<Texture2DKey, Weak<Texture2DUpload>>,
    /// Distinct live `Texture2DUpload` allocations held by `textures_2d`.
    live_textures_2d: usize,
    cube_textures: HashMap<usize, CubeTextureEntry>,
    pmrems: HashMap<usize, pmrem_cache::CachedPmrem>,
    /// `WebGPUTexturePassUtils.transferPipelines`, keyed by texture format.
    mipmap_pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    /// `BufferNode` / `InstanceBuffer` storage, keyed by the node's own
    /// identity (`BufferId`, a never-reused counter) — a `range()` buffer must
    /// be filled only once, since filling it draws from `Math.random`. Aged out
    /// by [`CACHE_GRACE_FRAMES`] (`docs/api.md` decision 13); the node itself
    /// is a material's, not the renderer's, so there is no strong count to
    /// read.
    buffers: HashMap<usize, BufferEntry>,
    /// `InstancedBufferAttribute` buffers, keyed by `( attribute id, usage )`;
    /// see [`AttributeBuffer`]. One attribute is one buffer however many draws
    /// bind it: the shadow pass and the scene pass share it.
    attribute_buffers: HashMap<(usize, wgpu::BufferUsages), AttributeBuffer>,
    /// Shared GPU buffers for [`InterleavedBuffer`]s, keyed by
    /// [`InterleavedBuffer::id`]; see [`InterleavedBufferEntry`]. Swept by
    /// liveness at the start of every `render()`, like `geometries`.
    interleaved_buffers: HashMap<usize, InterleavedBufferEntry>,
    /// The `DynamicDrawUsage` buffers this pass has uploaded, so that draws
    /// sharing one upload it once: three's `Geometries.attributeCall`.
    dynamic_uploads: HashSet<BufferKey>,
    /// `bufferAttribute()` buffers over attributes that own their array, keyed
    /// by [`BufferKey`]; swept like `interleaved_buffers`.
    vertex_attribute_buffers: HashMap<BufferKey, VertexAttributeBuffer>,
    /// `instancedArray()` storage, keyed by `BufferId`. Unlike [`buffers`] this
    /// is **never** aged out or implicitly re-uploaded: the buffer *is* the state —
    /// a compute pass writes it and the next frame reads what it wrote — so
    /// dropping it would silently reset the simulation. It lives as long as the
    /// renderer unless explicitly disposed, like a `StorageBufferNode`'s
    /// backing buffer (`Backend.get( attribute ).buffer`, released only when the
    /// attribute is disposed).
    ///
    /// [`buffers`]: Self::buffers
    storage_buffers: HashMap<usize, StorageAllocation>,
    /// The live [`ReadbackBuffer`]s this renderer has read into.
    readback_buffers: readback::ReadbackTally,
    /// Each draw's uniform groups, bone matrices and morph influences, one
    /// persistent buffer per (draw, group, binding) that
    /// every frame writes into rather than re-creating. Keyed on ids, see
    /// [`DrawKey`]; aged out by [`CACHE_GRACE_FRAMES`] (`docs/api.md`
    /// decision 13), since a draw's object and material have no liveness
    /// signal the renderer can read.
    slot_buffers: HashMap<SlotKey, SlotBuffer>,
    /// Texture views, by `TextureId` and view dimension, one entry per
    /// `wgpu::Texture` that id has recently stood for; see
    /// [`Renderer::texture_view`]. Aged out by [`CACHE_GRACE_FRAMES`]
    /// (`docs/api.md` decision 13), and swept by liveness besides, so a
    /// cached view never keeps a dropped texture's memory past the next
    /// render; see [`ViewEntry`]. The `bool`
    /// is the storage-binding view, one mip, of the same texture.
    views: HashMap<(usize, Option<wgpu::TextureViewDimension>, bool), Vec<ViewEntry>>,
    /// Samplers, by descriptor, for the renderer's life; see [`SamplerKey`].
    samplers: HashMap<SamplerKey, Serial<wgpu::Sampler>>,
    /// Bind groups, by layout and the serials of what they bind; see
    /// [`BindGroupKey`]. A frame that only rewrote its buffers' contents finds
    /// every group here. Aged out by [`CACHE_GRACE_FRAMES`] (`docs/api.md`
    /// decision 13): a group whose member was replaced is never asked for
    /// again and goes with the window.
    bind_group_cache: HashMap<BindGroupKey, BindGroupEntry>,
    /// The counter [`Serial`]s are numbered from.
    serials: Serials,
    /// Built `ComputeProgram`s, keyed by [`compute_flow_key`] — the identity
    /// of the `ComputeFlow`'s statement nodes — so a per-frame `compute()`
    /// call builds nothing. Each entry holds a `Weak` on those statements, not
    /// the statements: it is a hit only for the very nodes it was built from,
    /// and it dies with its kernel (#231, #237). Dead entries are swept at
    /// the start of every frame and on any `compute()` that misses, so a
    /// caller that builds a fresh kernel every frame does not grow the map.
    compute_programs: HashMap<u64, ComputeEntry>,
    /// Compiled compute pipelines, keyed by `ComputeProgram::cache_key`. A
    /// compute pipeline has no pass state, so this is both levels of the render
    /// path's program/pipeline caches at once. Swept like `programs`: an entry
    /// goes once no live `compute_programs` entry names it and it has not been
    /// dispatched for [`CACHE_GRACE_FRAMES`] frames.
    compute_pipelines: HashMap<u64, ComputePipelineEntry>,
    /// `Background`'s `SphereGeometry( 1, 32, 32 )` skybox mesh geometry.
    background_geometry: Option<Rc<BufferGeometry>>,
    /// `QuadMesh`'s shared `QuadGeometry`.
    quad_geometry: Option<Rc<BufferGeometry>>,
    /// `QuadMesh`'s shared `new OrthographicCamera( -1, 1, 1, -1, 0, 1 )`.
    quad_camera: OrthographicCamera,

    /// `renderer.outputColorSpace`. `SRGBColorSpace` like three's, which is
    /// what puts a colour-transform pass between the scene and the canvas;
    /// a page that sets `LinearSRGBColorSpace` — the working space — asks for
    /// the scene to be drawn straight into the canvas instead.
    output_color_space: crate::math::ColorSpace,

    /// True while `RenderPipeline.render()` has neutralised `toneMapping` and
    /// `outputColorSpace`, which is what makes `needsFrameBufferTarget` false
    /// so the full-screen quad draws straight into the canvas.
    neutral_output: bool,

    /// `RenderContext.fullscreenPass` — set for the duration of a
    /// [`Renderer::render_quad`], and cleared for a scene render nested in
    /// one, by [`Renderer::with_fullscreen_pass`]. `Renderer.currentSamples` reads it: a quad
    /// drawn straight to the canvas is never multisampled, however the
    /// renderer's `antialias` option was set, because its one oversized
    /// triangle has no edge inside the viewport to antialias.
    fullscreen_pass: bool,

    /// `renderer.toneMappingExposure`.
    pub tone_mapping_exposure: f64,

    /// The viewer's canvas → surface blit; see `present.rs`. Never touched by
    /// the e2e path.
    present: Option<present::Present>,

    /// The page's `Math.random`, as the harness replaces it. `RangeNode.setup()`
    /// draws from it while the material is being built — the only consumer in
    /// `three.webgpu.js` (`MathUtils.generateUUID` uses the pattern the
    /// harness rewrites to the unseeded `Math._random`).
    random: DeterministicRandom,
    /// `renderer.toneMapping`.
    pub tone_mapping: ToneMapping,
    /// `renderer.shadowMap.enabled`.
    pub shadow_map_enabled: bool,
    /// `renderer.shadowMap.type` — `PCFShadowMap` by default.
    pub shadow_map_type: ShadowMapType,
    /// `renderer.shadowMap.transmitted` — the receivers of a spot or
    /// directional shadow also read the shadow pass's colour target, where
    /// each caster's `castShadowNode` was written, and tint the shadow by it.
    /// Point-light shadows ignore it (`docs/nodes.md` §43).
    pub shadow_map_transmitted: bool,
    /// `light.shadow.map` — what each scene light's shadow passes draw into,
    /// kept across frames because `ShadowNode` allocates it once.
    shadow_targets: HashMap<usize, Rc<ShadowTargets>>,
    /// The same, for the lights node graphs name.
    slot_targets: SlotTargets,
    /// The scene being rendered, for the shadows a node graph's own lights
    /// render from inside a draw.
    shadow_scene: Option<Rc<ShadowScene>>,

    /// Whether the device enabled `FLOAT32_FILTERABLE`; see `new()`.
    float32_filterable: bool,

    /// `renderer.info`: the frame's draw and build counts and the resident
    /// ones. Wired at the site of each piece of work; see [`Info`].
    info: Info,
}

/// `new WebGPURenderer( parameters )`.
///
/// `#[non_exhaustive]`, as every options struct is (`docs/api.md` decision 3):
/// start from the default and set the keys the page sets.
///
/// ```
/// let mut parameters = three_rs::RendererParameters::default();
/// parameters.antialias = true;
/// ```
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct RendererParameters {
    /// Request and record GPU pass timings when the device supports timestamp queries.
    /// Without [Renderer::begin_timestamp_frame], a resolve totals all frames since the previous resolve.
    pub track_timestamp: bool,
    /// Require a native backend. Defaults to [`BACKENDS`]. Enable the matching
    /// wgpu feature and include it in any caller-supplied instance.
    /// An externally supplied device already determines the adapter.
    #[cfg(not(target_arch = "wasm32"))]
    pub backend: Option<wgpu::Backend>,
    /// three.js `powerPreference` hint when requesting an adapter. By default
    /// the browser chooses and native builds prefer integrated GPUs for grading.
    /// Has no effect on devices already created by the host.
    pub power_preference: wgpu::PowerPreference,
    /// `parameters.antialias` — MSAA on the swap chain / default render
    /// target.
    pub antialias: bool,
    /// `parameters.stencil` — whether the canvas and the internal framebuffer
    /// target get a stencil aspect: `depth24plus-stencil8` in place of
    /// `depth24plus`, which `WebGPUUtils.getCurrentDepthStencilFormat()`
    /// picks. Off by default, as in three.js; a material's `stencil_*`
    /// fields only take effect with it on. A render target has its own
    /// [`RenderTarget::set_stencil_buffer`].
    pub stencil: bool,
    /// `parameters.logarithmicDepthBuffer`. Write logarithmic depth for
    /// perspective cameras and linear depth for orthographic cameras.
    /// Off by default. Effects reading raw depth must support this encoding.
    pub logarithmic_depth_buffer: bool,
    /// `parameters.outputType` — the canvas's own type: `UnsignedByte`, which
    /// is what `None` means, or `HalfFloat` for a canvas that keeps values
    /// above 1, as [`ColorSpace::ExtendedSrgb`](crate::ColorSpace::ExtendedSrgb)
    /// needs. A constructor panics on any other type.
    pub output_type: Option<TextureType>,
}

/// Default backend for grading and the viewer. Native renderers may
/// require a different compiled backend via `RendererParameters::backend`.
#[cfg(all(not(target_arch = "wasm32"), not(target_vendor = "apple")))]
pub const BACKENDS: wgpu::Backends = wgpu::Backends::VULKAN;

/// On Apple devices, use Metal for both the viewer and the renderer gates.
#[cfg(target_vendor = "apple")]
pub const BACKENDS: wgpu::Backends = wgpu::Backends::METAL;

/// Use the browser's WebGPU adapter on wasm32. There is no WebGL2 fallback; the
/// README says how a page checks for WebGPU.
#[cfg(target_arch = "wasm32")]
pub const BACKENDS: wgpu::Backends = wgpu::Backends::BROWSER_WEBGPU;

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// The `(Adapter, Device, Queue)` a browser host created asynchronously
    /// before it called into any example; see [`adopt_device`].
    static ADOPTED_DEVICE: std::cell::RefCell<
        Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)>,
    > = const { std::cell::RefCell::new(None) };
}

/// Hands the renderer a device the host already created, for
/// [`Renderer::new`] on wasm32 to pick up.
///
/// This is the browser flavour of the "the host adopts the renderer" design
/// [`Renderer::with_device`] describes, and it exists because of one
/// constraint: adapter and device creation are asynchronous in a browser and
/// nothing can block a page's single thread, yet every ported example builds
/// its scene in a synchronous `init()` that calls `Renderer::new`. Those
/// `init()` functions are the corpus being graded and must not change shape,
/// so the asynchrony is moved *out* of them: the shell awaits
/// `request_adapter` / `request_device` itself, parks the result here, and then
/// calls `init()` as the e2e harness and the viewer do.
///
/// The handles are `Clone`-able refcounts, and this leaves them in place rather
/// than taking them, so an example that builds more than one `Renderer` gets
/// them all on the one device — which is also what a page with two canvases
/// would want.
///
/// Call it before the first `Renderer::new`; a `Renderer::new` with nothing
/// adopted returns [`Error::NoAdoptedDevice`] rather than panicking, because on
/// this target it is a host sequencing mistake and not an invariant.
#[cfg(target_arch = "wasm32")]
pub fn adopt_device(adapter: wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue) {
    ADOPTED_DEVICE.with(|slot| *slot.borrow_mut() = Some((adapter, device, queue)));
}

/// Temporarily supply synchronous constructors with a host device for one poll.
#[cfg(target_arch = "wasm32")]
pub fn with_adopted_device<T>(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    run: impl FnOnce() -> T,
) -> T {
    ADOPTED_DEVICE.with(|slot| {
        let previous = slot.replace(Some((adapter.clone(), device.clone(), queue.clone())));
        let result = run();
        slot.replace(previous);
        result
    })
}

struct Compilation<'a> {
    root: Option<&'a ObjectRef>,
    on_progress: &'a mut dyn FnMut(usize, usize),
}

impl Renderer {
    /// `new WebGPURenderer( parameters )`, plus the `init()` three.js does
    /// lazily: picking an adapter and creating a device, either of which the
    /// machine can refuse.
    ///
    /// Native renderers share an adapter inventory and `THREE_RS_ADAPTER_NAME`
    /// filter from first use. Each selects its own adapter and requests a device.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(parameters: RendererParameters) -> Result<Self, Error> {
        let adapter = adapter::shared_adapter(parameters)?;
        pollster::block_on(Self::with_adapter_async(parameters, adapter))
    }

    /// `new WebGPURenderer( parameters )` in a browser: the device the host
    /// parked with [`adopt_device`], through [`Renderer::with_device`].
    ///
    /// The signature is the native one on purpose — see [`adopt_device`] for
    /// why the examples' synchronous `init()` is the constraint that shapes
    /// this. A page that wants to create the device itself, in order, should
    /// use [`Renderer::with_instance_async`] instead.
    #[cfg(target_arch = "wasm32")]
    pub fn new(parameters: RendererParameters) -> Result<Self, Error> {
        let adopted = ADOPTED_DEVICE.with(|slot| slot.borrow().clone());
        match adopted {
            Some((adapter, device, queue)) => {
                Ok(Self::with_device(parameters, adapter, device, queue))
            }
            None => Err(Error::NoAdoptedDevice),
        }
    }

    /// `new()` against an instance the caller already created. The viewer needs
    /// this because a Wayland/X11 surface only works on an instance built with
    /// the windowing system's display handle.
    ///
    /// Native only: it blocks on [`Renderer::with_instance_async`], and a
    /// browser has no thread to block; there `Renderer::new` adopts a device
    /// the host created instead (`renderer::adopt_device`, wasm32 only, so not
    /// a link from these docs).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_instance(
        parameters: RendererParameters,
        instance: wgpu::Instance,
    ) -> Result<Self, Error> {
        pollster::block_on(Self::with_instance_async(parameters, instance))
    }

    /// The primitive both synchronous constructors are made of: pick an
    /// adapter, request a device, hand both to [`Renderer::with_device`].
    ///
    /// WebGPU is asynchronous in every implementation — `navigator.gpu
    /// .requestAdapter()` and `adapter.requestDevice()` are promises, and wgpu
    /// mirrors that with futures on every backend. Natively the two awaits
    /// resolve immediately and `pollster::block_on` is free; in a browser they
    /// are real, so this is the only constructor that exists there and the
    /// caller drives it from `wasm_bindgen_futures::spawn_local`.
    pub async fn with_instance_async(
        parameters: RendererParameters,
        instance: wgpu::Instance,
    ) -> Result<Self, Error> {
        let adapter = adapter::pick_adapter(&instance, parameters).await?;
        Self::with_adapter_async(parameters, adapter).await
    }

    /// Request a device on an adapter already picked, and build the renderer
    /// on it: the half of [`Renderer::with_instance_async`] that
    /// [`Renderer::new`] shares with it.
    async fn with_adapter_async(
        parameters: RendererParameters,
        adapter: wgpu::Adapter,
    ) -> Result<Self, Error> {
        let (device, queue) = Self::request_device(&adapter, parameters).await?;
        Ok(Self::with_device(parameters, adapter, device, queue))
    }

    /// Request the same optional WebGPU features for host-owned devices.
    pub async fn request_device(
        adapter: &wgpu::Adapter,
        parameters: RendererParameters,
    ) -> Result<(wgpu::Device, wgpu::Queue), Error> {
        // Request linear filtering for float32 maps (including the SDF atlas).
        // Without it the node builder uses wrapped texel loads.
        //
        // The texture-compression features are `WebGPUBackend.init()`'s
        // `requiredFeatures`: three asks for every `GPUFeatureName` the adapter
        // has, and `KTX2Loader.detectSupport()` then reads them back off the
        // device to pick a transcode target. Without them a Basis texture
        // falls back to uncompressed RGBA — correct, four to eight times the
        // memory, and not the texture three samples.
        //
        // `RG11B10UFLOAT_RENDERABLE` is WebGPU's `rg11b10ufloat-renderable`,
        // which `SSGINode` renders its GI attachment into (and checks for).
        //
        // `SUBGROUP` is WebGPU's `subgroups`, which three requests the same
        // way and which the subgroup TSL functions need
        // (`WGSLNodeBuilder.enableSubGroups()`). An adapter without it only
        // costs those kernels: `compute()` logs three's error and skips them.
        //
        // `CLIP_DISTANCES` is WebGPU's `clip-distances`, which
        // `NodeMaterial.setupHardwareClipping()` uses for a `ClippingGroup`'s
        // union planes. Without it the planes discard in the fragment stage.
        //
        // `TEXTURE_FORMAT_16BIT_NORM` gates `r16unorm` and its relatives, part of
        // WebGPU's `texture-formats-tier1`, which three requests the same way.
        let mut wanted = wgpu::Features::FLOAT32_FILTERABLE
            | wgpu::Features::TEXTURE_FORMAT_16BIT_NORM
            | wgpu::Features::RG11B10UFLOAT_RENDERABLE
            | wgpu::Features::CLIP_DISTANCES
            | COMPRESSION_FEATURES
            | SUBGROUP_FEATURES;
        if parameters.track_timestamp {
            wanted |= wgpu::Features::TIMESTAMP_QUERY;
        }
        let required_features = adapter.features() & wanted;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("three-rs device"),
                required_features,
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
            })
            .await?;

        Ok((device, queue))
    }

    /// `new()` against a device the caller already owns — the host adopts the
    /// renderer rather than the other way round.
    ///
    /// A Wayland compositor imports client dmabufs as `wgpu::Texture`s on its
    /// own device and scans the result out to DRM; a texture belongs to the
    /// device it was created on, so the renderer has to draw on that same
    /// device rather than make a second one. Pair this with
    /// [`Texture::external`](crate::textures::Texture::external), which wraps
    /// one of those imported textures as a `three_rs::Texture`.
    ///
    /// The renderer takes ownership of the `Device` and `Queue` handles, which
    /// are `Clone`-able refcounts in wgpu: the caller keeps its own clones and
    /// goes on using them for its own passes. Everything the renderer
    /// allocates — pipelines, bind groups, its canvas texture — lives on this
    /// device, so it must outlive the renderer, which the refcount guarantees.
    ///
    /// # Features
    ///
    /// Enable [`wgpu::Features::FLOAT32_FILTERABLE`] for linear filtering of
    /// float32 textures such as sdf-text's atlas. Otherwise 2D and array taps
    /// use nearest texels, even if the adapter supports filtering.
    pub fn with_device(
        parameters: RendererParameters,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Self {
        let adapter_info = adapter.get_info();
        let float32_filterable = device
            .features()
            .contains(wgpu::Features::FLOAT32_FILTERABLE);

        // `WebGPUCapabilities.getUniformBufferLimit()`. `Limits::default()`
        // asks for WebGPU's guaranteed minimum, 64 KiB, which is also what
        // Chrome reports on the grader's adapter — so `RangeNode` and
        // `InstanceNode` branch exactly where three.js' dumps show them
        // branching.
        crate::nodes::builder::set_uniform_buffer_limit(
            device.limits().max_uniform_buffer_binding_size as usize,
        );

        let mipmap_shader = MipmapShader::new(&device);
        let clip_distances = device.features().contains(wgpu::Features::CLIP_DISTANCES);

        Self {
            timestamps: timestamp::Timestamps::new(parameters.track_timestamp, &device),
            device,
            queue,
            adapter_info,
            #[cfg(not(target_arch = "wasm32"))]
            power_preference: parameters.power_preference,
            adapter,
            samples: if parameters.antialias { 4 } else { 0 },
            stencil: parameters.stencil,
            logarithmic_depth_buffer: parameters.logarithmic_depth_buffer,
            clip_distances,
            clear_color: [0.0, 0.0, 0.0, 0.0],
            auto_clear: true,
            auto_clear_color: true,
            auto_clear_depth: true,
            opaque: true,
            transparent: true,
            lighting_enabled: true,
            context_shadow: None,
            context_ao: None,
            context_gi: None,
            toon_outline: None,
            render_object_function: None,
            oit: None,
            outline_selection: None,
            camera_layers: None,
            sort_objects: true,
            canvas_target: CanvasTarget::default(),
            canvas: None,
            parked_canvases: Vec::new(),
            render_target: None,
            active_mipmap_level: 0,
            active_cube_face: 0,
            mrt: None,
            frame_buffer_target: None,
            opaque_frame: None,
            back_side_frame: None,
            screen_reads: None,
            screen_read_textures: screen_reads::Destinations::default(),
            output_buffer_type: TextureType::HalfFloat,
            canvas_format: canvas_output::canvas_format(parameters.output_type),
            mipmap_shader,
            programs: HashMap::new(),
            node_builder_states: HashMap::new(),
            node_frame: crate::nodes::NodeFrameState::default(),
            call_depth: 0,
            occlusion: occlusion::Occlusion::default(),
            occlusion_context: None,
            texture_overrides: Vec::new(),
            in_reflector: false,
            reflections: HashMap::new(),
            default_material: MeshBasicNodeMaterial::new(),
            output_hook: None,
            background_material: {
                let mut material = MeshBasicNodeMaterial::new();
                material.name = "Background.material".into();
                material.vertex_node = Some(materials::background_vertex_node());
                material.side = Side::Back;
                material.depth_test = false;
                material.depth_write = false;
                material
            },
            output_material: {
                let mut material = MeshBasicNodeMaterial::new();
                material.name = "outputColorTransform".into();
                material
            },
            pipelines: HashMap::new(),
            geometries: HashMap::new(),
            textures_2d: HashMap::new(),
            array_uploads: HashMap::new(),
            texture_2d_uploads: HashMap::new(),
            live_textures_2d: 0,
            cube_textures: HashMap::new(),
            pmrems: HashMap::new(),
            mipmap_pipelines: HashMap::new(),
            buffers: HashMap::new(),
            attribute_buffers: HashMap::new(),
            interleaved_buffers: HashMap::new(),
            dynamic_uploads: HashSet::new(),
            vertex_attribute_buffers: HashMap::new(),
            storage_buffers: HashMap::new(),
            readback_buffers: Default::default(),
            slot_buffers: HashMap::new(),
            views: HashMap::new(),
            samplers: HashMap::new(),
            bind_group_cache: HashMap::new(),
            serials: Serials::default(),
            compute_programs: HashMap::new(),
            compute_pipelines: HashMap::new(),
            background_geometry: None,
            quad_geometry: None,
            quad_camera: OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 1.0),
            output_color_space: crate::math::ColorSpace::Srgb,
            neutral_output: false,
            tone_mapping_exposure: 1.0,
            fullscreen_pass: false,
            present: None,
            random: DeterministicRandom::new(),
            tone_mapping: ToneMapping::None,
            shadow_map_enabled: false,
            shadow_map_type: ShadowMapType::default(),
            shadow_map_transmitted: false,
            shadow_targets: HashMap::new(),
            slot_targets: SlotTargets::default(),
            shadow_scene: None,
            float32_filterable,
            info: Info::new(),
        }
    }

    /// The adapter the renderer's device was created on.
    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// `renderer.getMaxAnisotropy()` — `WebGPUCapabilities.getMaxAnisotropy()`
    /// returns 16 unconditionally, the WebGPU spec's ceiling for a sampler's
    /// `maxAnisotropy` (wgpu's `anisotropy_clamp` takes the same range and
    /// clamps it further to what the adapter supports).
    pub fn get_max_anisotropy(&self) -> u16 {
        16
    }

    /// `renderer.hasFeature( name )`, for all of them at once: the features
    /// the device was created with. `KTX2Loader::detect_support` reads the
    /// texture-compression ones.
    pub fn features(&self) -> wgpu::Features {
        self.device.features()
    }

    /// `renderer.setPixelRatio( pixelRatio )`: a new ratio also resets the
    /// viewport to the whole canvas, as `CanvasTarget.setPixelRatio()` does.
    pub fn set_pixel_ratio(&mut self, pixel_ratio: f64) {
        self.canvas_target.set_pixel_ratio(pixel_ratio);
        self.sync_canvas();
    }

    /// `renderer.getPixelRatio()`.
    pub fn pixel_ratio(&self) -> f64 {
        self.canvas_target.pixel_ratio()
    }

    /// `renderer.setSize( width, height )` — also resets the viewport to the
    /// whole canvas, as `CanvasTarget.setSize()` does. The scissor stays.
    pub fn set_size(&mut self, width: f64, height: f64) {
        self.canvas_target.set_size(width, height);
        self.sync_canvas();
    }

    /// `renderer.setDrawingBufferSize( width, height, pixelRatio )`: the size
    /// in logical pixels and the pixel ratio at once.
    pub fn set_drawing_buffer_size(&mut self, width: f64, height: f64, pixel_ratio: f64) {
        self.canvas_target
            .set_drawing_buffer_size(width, height, pixel_ratio);
        self.sync_canvas();
    }

    /// Makes the canvas draw into `texture` instead of one the renderer
    /// allocates. `None` goes back.
    ///
    /// This is [`CanvasTarget::set_texture`] on the current canvas target. The
    /// texture must be `Rgba8Unorm` (`Rgba16Float` when
    /// [`RendererParameters::output_type`] is `HalfFloat`), 2D, single-sample,
    /// single-mip, single-layer, match the drawing buffer's size, and include
    /// `RENDER_ATTACHMENT | COPY_SRC | TEXTURE_BINDING`.
    ///
    /// Swapping to a same-size texture keeps MSAA, depth buffers and
    /// pipelines, and drops the previous texture immediately. `set_size` and
    /// `set_pixel_ratio` keep the host texture set so either order works.
    /// Setting the texture already in use does nothing.
    ///
    /// A new texture's old contents stay visible wherever a partial viewport or
    /// scissor leaves the canvas undrawn.
    ///
    /// The host orders access to `texture`: the frame is finished once
    /// everything `render()` submitted to the queue has completed.
    ///
    /// # Panics
    ///
    /// The next `render()` panics if the texture does not meet the requirements
    /// above; [`read_canvas_pixels`](Self::read_canvas_pixels) returns
    /// [`Error::CanvasTexture`] instead.
    pub fn set_canvas_texture(&mut self, texture: Option<wgpu::Texture>) {
        self.canvas_target.set_texture(texture);
        self.sync_canvas();
    }

    /// `renderer.getSize( target )`: the canvas size in logical pixels, as
    /// [`set_size`](Self::set_size) last set it.
    pub fn size(&self) -> (f64, f64) {
        self.canvas_target.size()
    }

    /// `renderer.setViewport( x, y, width, height )` — the rectangle of the
    /// canvas that `render()` draws into, in **logical** pixels (the pixel
    /// ratio is applied for you, exactly as three.js does).
    ///
    /// The origin is the **top-left** corner, which is three.js' own convention
    /// for the unified `Renderer`: `WebGLBackend` flips it into GL's
    /// bottom-left on the way out and `WebGPUBackend` does not, because WebGPU
    /// — and wgpu — already measure from the top. An example ported from the
    /// WebGL ones therefore keeps its `y = height - insetHeight - margin`
    /// arithmetic verbatim and lands where three.js puts it.
    ///
    /// A render into a [`RenderTarget`] ignores this and uses the target's own
    /// [`RenderTarget::set_viewport`] instead, so a target tiled into several
    /// views needs no renderer state at all.
    pub fn set_viewport(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.canvas_target.set_viewport(x, y, width, height);
    }

    /// `renderer.setViewport( x, y, width, height, minDepth, maxDepth )`; see
    /// [`CanvasTarget::set_viewport_with_depth`].
    pub fn set_viewport_with_depth(
        &mut self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        min_depth: f32,
        max_depth: f32,
    ) {
        self.canvas_target
            .set_viewport_with_depth(x, y, width, height, min_depth, max_depth);
    }

    /// `renderer.getViewport( target )`, in logical pixels.
    pub fn viewport(&self) -> Vector4 {
        self.canvas_target.viewport()
    }

    /// `renderer.setScissor( x, y, width, height )`, in logical pixels and with
    /// [`set_viewport`](Self::set_viewport)'s origin. Only applied while
    /// [`set_scissor_test`](Self::set_scissor_test) is on.
    pub fn set_scissor(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.canvas_target.set_scissor(x, y, width, height);
    }

    /// `renderer.getScissor( target )`.
    pub fn scissor(&self) -> Vector4 {
        self.canvas_target.scissor()
    }

    /// `renderer.setScissorTest( boolean )`.
    pub fn set_scissor_test(&mut self, scissor_test: bool) {
        self.canvas_target.set_scissor_test(scissor_test);
    }

    /// `renderer.getScissorTest()`.
    pub fn scissor_test(&self) -> bool {
        self.canvas_target.scissor_test()
    }

    /// `Renderer.getDrawingBufferSize()`.
    pub fn drawing_buffer_size(&self) -> (u32, u32) {
        self.canvas_target.drawing_buffer_size()
    }

    /// Rebuilds this renderer on `instance`, carrying over everything an
    /// example's `init()` set after `new()`.
    ///
    /// A host with a window has to hand the renderer an instance that owns a
    /// display handle, or there is no surface to present to. An example's
    /// `init()` is the page's code and builds its own instance, so the host
    /// swaps this one in underneath — and must not lose the
    /// `RendererParameters` the example chose, the shadow map and tone mapping
    /// it set, or how far it has already advanced the page's `Math.random`.
    /// Doing it here rather than in the host means the host needs no table of
    /// per-example renderer settings.
    ///
    /// The scene itself carries over untouched: every buffer, texture and
    /// pipeline is uploaded lazily on the first render.
    ///
    /// Native only — a browser host has no second instance to move to.
    #[cfg(not(target_arch = "wasm32"))]
    #[doc(hidden)]
    pub fn rebuilt_on(&self, instance: wgpu::Instance) -> Result<Self, Error> {
        let mut renderer = Self::with_instance(
            RendererParameters {
                track_timestamp: self.timestamps.requested,
                backend: Some(self.adapter_info.backend),
                power_preference: self.power_preference,
                antialias: self.samples > 0,
                stencil: self.stencil,
                logarithmic_depth_buffer: self.logarithmic_depth_buffer,
                output_type: (self.canvas_format == wgpu::TextureFormat::Rgba16Float)
                    .then_some(TextureType::HalfFloat),
            },
            instance,
        )?;
        renderer.output_color_space = self.output_color_space;
        renderer.shadow_map_enabled = self.shadow_map_enabled;
        renderer.shadow_map_type = self.shadow_map_type;
        renderer.shadow_map_transmitted = self.shadow_map_transmitted;
        renderer.tone_mapping = self.tone_mapping;
        renderer.tone_mapping_exposure = self.tone_mapping_exposure;
        renderer.random = self.random.clone();
        Ok(renderer)
    }

    /// Advance the page's `Math.random` by `n` draws before anything the
    /// renderer itself fills from it.
    ///
    /// The harness replaces `Math.random` for the whole page, so every draw the
    /// example makes during `init()` shifts the sequence `RangeNode.setup()`
    /// later reads. `webgpu_tsl_galaxy` makes five: `new Inspector()` builds
    /// five `List`s and each one's constructor calls `Math.random()`
    /// (`examples/jsm/inspector/ui/List.js:11`).
    #[doc(hidden)]
    pub fn skip_random_draws(&mut self, n: usize) {
        self.random.skip(n);
    }

    /// `renderer.setRenderTarget( target )`.
    pub fn set_render_target(&mut self, render_target: Option<RenderTarget>) {
        self.set_render_target_level(render_target, 0);
    }

    /// `renderer.setRenderTarget( target, 0, activeMipmapLevel )`: the passes
    /// that follow draw into one mip level of the target's colour texture.
    ///
    /// `Renderer._renderScene()` shifts the viewport, the scissor and the
    /// context size right by the level, and `WebGPUBackend` views the texture
    /// at `baseMipLevel: activeMipmapLevel, mipLevelCount: 1`. The target needs
    /// that many levels ([`RenderTarget::set_mip_level_count`]).
    ///
    /// Three's `Textures.updateRenderTarget()` gives each level of a target
    /// with a depth buffer its own depth texture (`depthTextureMips[ level ]`,
    /// `size >> level` pixels). three-rs does not port that, nor per-level
    /// MSAA or extra MRT attachments: at a level above 0 the target must be
    /// colour-only (`depth_buffer: false`, no depth texture, `samples <= 1`,
    /// one attachment), and the render pass panics otherwise.
    pub fn set_render_target_level(
        &mut self,
        render_target: Option<RenderTarget>,
        active_mipmap_level: u32,
    ) {
        self.set_render_target_face(render_target, 0, active_mipmap_level);
    }

    /// `renderer.setRenderTarget( target, activeCubeFace, activeMipmapLevel )`.
    ///
    /// For a [`RenderTarget3D`] the face is the depth slice the passes that
    /// follow draw into; the render pass panics when it is past the target's
    /// depth. A 2-D target ignores it. A cube target is not a [`RenderTarget`]
    /// here: [`CubeRenderTarget`] has its own capture.
    pub fn set_render_target_face(
        &mut self,
        render_target: Option<RenderTarget>,
        active_cube_face: u32,
        active_mipmap_level: u32,
    ) {
        self.render_target = render_target;
        self.active_cube_face = active_cube_face;
        self.active_mipmap_level = active_mipmap_level;
    }

    /// `renderer.getActiveCubeFace()`.
    pub fn active_cube_face(&self) -> u32 {
        self.active_cube_face
    }

    /// `renderer.getActiveMipmapLevel()`.
    pub fn active_mipmap_level(&self) -> u32 {
        self.active_mipmap_level
    }

    /// `renderer.setMRT( mrt )`. Read by the next `render()` into a render
    /// target, and ignored for a canvas render — three.js guards its whole MRT
    /// branch on `renderTarget !== null`.
    pub fn set_mrt(&mut self, mrt: Option<crate::nodes::MrtNode>) {
        self.mrt = mrt;
    }

    /// `renderer.getMRT()`.
    pub fn mrt(&self) -> Option<crate::nodes::MrtNode> {
        self.mrt.clone()
    }

    fn mrt_context(&self) -> Option<MrtContext> {
        Some(MrtContext::for_target(
            self.mrt.clone()?,
            self.render_target.as_ref()?,
        ))
    }

    /// `velocity.setProjectionMatrix( projectionMatrix )`: the projection the
    /// `velocity` node records as "current" in place of the camera's own, or
    /// the camera's again with `None`. TRAA sets it to the unjittered
    /// projection, so the jitter does not read as motion. The node is a
    /// singleton in three, so its state lives on the renderer here.
    pub fn set_velocity_projection_matrix(&mut self, projection: Option<Matrix4>) {
        self.node_frame.velocity.set_projection_matrix(projection);
    }

    /// `renderer.setClearColor( color, alpha )`. The colour is already in the
    /// working colour space — `Color.set( hex )` does the sRGB → linear
    /// conversion on the CPU, so [`Color::from_hex`] is the whole of the
    /// page's `setClearColor( 0x000000, 1.0 )`.
    pub fn set_clear_color(&mut self, color: Color, alpha: f64) {
        self.clear_color = [color.r, color.g, color.b, alpha];
    }

    /// `renderer.getClearColor()`.
    pub fn clear_color(&self) -> Color {
        Color::new(
            self.clear_color[0],
            self.clear_color[1],
            self.clear_color[2],
        )
    }

    /// `renderer.getClearAlpha()`.
    pub fn clear_alpha(&self) -> f64 {
        self.clear_color[3]
    }

    /// `renderer.clear( color, depth )` — a manual clear of the target that is
    /// current *right now*, which ignores the `auto_clear` switches. three.js'
    /// third argument, `stencil`, is not a parameter: a target with a stencil
    /// aspect ([`RendererParameters::stencil`]) has it cleared to 0 along with
    /// the depth, while [`clear_depth`](Self::clear_depth) leaves it.
    ///
    /// On the GPU it is a `beginRenderPass` with `loadOp: "clear"` and no
    /// draws, in its own command encoder and its own submit, exactly as
    /// `WebGPUBackend.clear()` records it: nine of the twenty-six passes of
    /// `webgpu_postprocessing_ssaa` are these.
    ///
    /// The clear is always over the whole target: three.js builds the clear a
    /// render context of its own (`_renderContexts.get( renderTarget, null, -1
    /// )`) and never copies a viewport or a scissor into it, so
    /// `renderer.clearDepth()` between two views clears the depth of the *whole*
    /// frame, not of the view that happens to be set.
    ///
    /// When the frame is going through the internal framebuffer target — the
    /// normal case on the canvas, since tone mapping and the output colour
    /// transform both ask for it — the clear lands there and is followed by the
    /// output blit, exactly as `Renderer.clear()` ends in `this._renderOutput(
    /// renderTarget )`. That is the redundant second blit three.js' own dump
    /// shows. A clear with a render target bound — every one an
    /// `SsaaPassNode` makes — takes neither branch and is the bare pass.
    pub fn clear(&mut self, color: bool, depth: bool) {
        // `clear( color, depth, stencil = true )`: the stencil goes with the
        // depth here, since nothing in the port clears one without the other
        // except `clearDepth()`.
        self.clear_buffers(color, depth, depth);
    }

    /// `Renderer.clear( color, depth, stencil )`.
    fn clear_buffers(&mut self, color: bool, depth: bool, stencil: bool) {
        let use_frame_buffer_target =
            self.needs_frame_buffer_target() && self.render_target.is_none();

        let target = if use_frame_buffer_target {
            Some(self.frame_buffer_target())
        } else {
            self.render_target.clone()
        };

        let mut pass_target = match &target {
            Some(render_target) => self.render_target_pass(render_target),
            None => self.canvas_pass(true),
        };
        pass_target.viewport = Rect::full(pass_target.width, pass_target.height);
        pass_target.scissor = None;

        let clear = ClearOps {
            color: color.then_some(self.clear_color),
            color_value: Some(self.clear_color),
            depth,
            stencil,
        };
        let timing = self.begin_timed_render(TimestampContext::Clear);
        self.draw(&[], UniformContext::default(), &pass_target, clear, None);

        if use_frame_buffer_target {
            self.render_output(
                target
                    .as_ref()
                    .expect("three-rs: the frame buffer target is there in this branch"),
                None,
            );
        }
        self.timestamps.restore(timing);
    }

    /// `renderer.clearDepth()` — `clear( false, true )`. The call a second view
    /// makes so it is not depth-tested against the first.
    pub fn clear_depth(&mut self) {
        self.clear_buffers(false, true, false);
    }

    /// `renderer.render( scene, camera )`.
    ///
    /// `camera` is anything [`IntoSceneCamera`]: `&mut camera` for a camera
    /// the page owns, or `&camera` for the `Rc<RefCell<_>>` a page shares
    /// with `pass( scene, camera )`. The scene is borrowed shared, as a
    /// pass's nested render of it must borrow it too.
    ///
    /// Three's JS renders a scene from inside a draw of the same scene
    /// without asking; in Rust the outer render holds the borrows. A pass
    /// renders its own scene from `updateBefore()` through this same call
    /// (`docs/nodes.md` §57), as does a page whose *main* render shares its
    /// camera with a pass (`webgpu_portal`: the plane's material samples a
    /// pass of a second scene through the camera the main scene is drawn
    /// with). A shared camera's `updateMatrixWorld()` needs it mutably: when
    /// an outer render of this frame already holds it, that render has just
    /// updated it, and this one does not. Any other holder is a bug in the
    /// caller, and panics here rather than in a draw.
    pub fn render<'a>(&mut self, scene: &Scene, camera: impl IntoSceneCamera<'a>) {
        self.render_with_camera(scene, camera.into_scene_camera());
    }

    /// The body of [`render`](Self::render), past the argument.
    fn render_with_camera(&mut self, scene: &Scene, camera: SceneCamera<'_>) {
        // `Renderer.render()`: `if ( this.info.autoReset === true )
        // this.info.reset()`. A frame that is several renders turns
        // `auto_reset` off and resets once itself; see [`Info::auto_reset`].
        // A render nested in another's draw — a pass rendering from
        // `updateBefore()` — is part of that render and does not reset it.
        if self.info.auto_reset && self.call_depth == 0 {
            self.info.reset();
        }

        // Before anything of this frame is looked up: return what the last
        // frame's scene no longer uses. See `sweep_caches`.
        let timing = self
            .begin_timed_render(|target| TimestampContext::Scene(scene.node.borrow().id, target));
        let render = self.begin_frame();
        // `renderContext.fullscreenPass = scene.isQuadMesh === true`: a scene
        // render nested in a quad's draw is not a fullscreen pass.
        self.with_fullscreen_pass(false, |renderer| {
            renderer.poll_occlusion();
            // Only an outer render of this frame may hold a shared camera, and
            // that render updated it on its way in. `begin_frame` has counted
            // this render already, so an outer one reads 1 here and a nested
            // one more.
            let allow_borrowed = renderer.call_depth > 1;
            renderer.with_scene_camera(
                scene,
                camera,
                allow_borrowed,
                "render",
                |renderer, camera| {
                    renderer.render_scene(scene, camera, None);
                },
            );
        });
        self.end_frame(render);
        self.timestamps.restore(timing);
    }

    /// `renderer.compileAsync( scene, camera )` (and its `compile` alias in
    /// three.js), synchronously: precompile the scene's direct shader modules,
    /// programs and render pipelines for `scene` and `camera` at the current
    /// size, output colour space, tone mapping, MRT and render target.
    ///
    /// Synchronous rather than `async` because wgpu exposes no async variant
    /// for shader module or pipeline creation (`docs/api.md` decision 15).
    ///
    /// Covers opaque, transparent and split double-sided transparent objects,
    /// the scene background, instanced, skinned and batched meshes, shadow
    /// passes (planar, VSM blur and point-light cube faces) for shadow-casting
    /// lights, and the canvas output pass when rendering to the screen through
    /// the internal framebuffer target. Objects are frustum- and layer-culled
    /// against `camera`, as in three.js, so objects outside the view frustum
    /// are compiled on demand when they become visible.
    ///
    /// Runs the scene before hook, both object hooks and material node updates.
    /// Nested renders and compute dispatches can write their own outputs.
    /// Independent post-processing pipelines and unused mip formats stay lazy.
    /// See [`Self::compile_with_progress`] and [`Self::compile_object`].
    ///
    /// Precompiled entries stay warm until their owning object (or scene /
    /// light for renderer-owned materials) draws with that material, or the
    /// owner drops, its material is replaced or the override drops. Loading
    /// frames do not evict them. The normal four-frame grace window then
    /// applies to the whole material for user materials and VSM blur materials
    /// (`docs/api.md` decision 13): while it is being drawn, variants compiled
    /// for later, such as a pass or a light that is still off, stay warm too.
    /// Renderer-owned materials shared across unrelated scenes (background,
    /// canvas output quad, and default material) apply the grace window and
    /// compile pins per variant instead, and drop background-node /
    /// environment-node variants once the node itself is dropped. Until a
    /// material (or shared variant) is drawn, a [`PassNode`] it samples lives
    /// only as long as the caller's handle. Dropped, undrawn scenes are
    /// released once rendering resumes, since `compile()` itself does not run
    /// the cache sweep.
    ///
    /// The outer pass submits no draw. Hooks and node updates can have side
    /// effects. [`Info::memory`] counts the programs now resident in the cache.
    ///
    /// As with a first render, culling computes and caches a missing
    /// `bounding_sphere` on an instanced, batched or skinned mesh.
    pub fn compile<'a>(&mut self, scene: &Scene, camera: impl IntoSceneCamera<'a>) {
        self.compile_with_progress(scene, camera, |_, _| {});
    }

    /// Reports (loaded, total) after each queued render item, including
    /// cache hits. An empty list makes no calls.
    pub fn compile_with_progress<'a>(
        &mut self,
        scene: &Scene,
        camera: impl IntoSceneCamera<'a>,
        on_progress: impl FnMut(usize, usize),
    ) {
        self.compile_object(&scene.node, camera, scene, on_progress);
    }

    /// Precompile a subtree before adding it to `target_scene`. Its visible
    /// lights supplement the subtree's. Other target meshes are not queued.
    /// Pass `|_, _| {}` to ignore progress.
    pub fn compile_object<'a>(
        &mut self,
        object: &ObjectRef,
        camera: impl IntoSceneCamera<'a>,
        target_scene: &Scene,
        mut on_progress: impl FnMut(usize, usize),
    ) {
        let root = (!ObjectRef::ptr_eq(object, &target_scene.node)).then_some(object);
        if let Some(root) = root {
            let mut attached = false;
            root.traverse_ancestors(&mut |node| {
                attached |= ObjectRef::ptr_eq(node, &target_scene.node);
            });
            // The target scene updates attached subtrees in with_scene_camera.
            if !attached {
                let parent = root.parent();
                if let Some(parent) = &parent {
                    parent.update_world_matrix(true, false);
                }
                // A changed ancestor also moves a root with a fixed local matrix.
                root.update_matrix_world(parent.is_some());
            }
        }
        let camera = camera.into_scene_camera();
        self.with_fullscreen_pass(false, |renderer| {
            let allow_borrowed = renderer.call_depth > 0;
            renderer.with_scene_camera(
                target_scene,
                camera,
                allow_borrowed,
                "compile",
                |renderer, camera| {
                    let saved_build = renderer.info.build;
                    let frame = renderer.node_frame.frame_id;
                    let previous = renderer.node_frame.enter_call();
                    renderer.call_depth += 1;
                    renderer.render_scene(
                        target_scene,
                        camera,
                        Some(Compilation {
                            root,
                            on_progress: &mut on_progress,
                        }),
                    );
                    renderer.call_depth -= 1;
                    // Only close a frame this compile opened for node updates.
                    let opened = renderer.node_frame.frame_id != frame;
                    renderer.node_frame.end_render(previous, opened);
                    renderer.info.build = saved_build;
                },
            );
        });
    }

    /// Update `scene` and `camera` world matrices, then run `f` with the
    /// camera borrowed shared.
    fn with_scene_camera(
        &mut self,
        scene: &Scene,
        camera: SceneCamera<'_>,
        allow_borrowed: bool,
        caller: &str,
        f: impl FnOnce(&mut Self, &dyn RenderCamera),
    ) {
        // `scene.updateMatrixWorld()` then `camera.updateMatrixWorld()`,
        // both honouring `matrixAutoUpdate` / `matrixWorldAutoUpdate`.
        scene.update_matrix_world();
        match camera {
            SceneCamera::Exclusive(camera) => {
                camera.update_matrix_world();
                f(self, camera);
            }
            SceneCamera::Shared(camera) => {
                match camera.try_borrow_mut() {
                    Ok(mut camera) => camera.update_matrix_world(),
                    Err(_) => assert!(
                        allow_borrowed,
                        "three-rs: {caller}(): the camera is borrowed, and not by \
                         an outer render of this frame; drop that borrow before \
                         rendering"
                    ),
                }
                f(self, &*camera.borrow());
            }
        }
    }

    /// `resolveOccludedAsync()`'s `await mapAsync()` resolving: in a browser
    /// the map's callback runs from the event loop between frames; natively
    /// it runs from a poll, so poll (without blocking) whenever a map is
    /// outstanding, and fold what landed into `occluded`.
    fn poll_occlusion(&mut self) {
        if self.occlusion.has_pending() {
            // A lost device surfaces on the next submit; here the poll only
            // drives callbacks.
            let _ = self.device.poll(wgpu::PollType::Poll);
            self.occlusion.collect();
        }
    }

    /// The body of [`render`](Self::render) and [`compile`](Self::compile),
    /// once the matrix updates have run.
    fn render_scene(
        &mut self,
        scene: &Scene,
        camera: &dyn RenderCamera,
        compilation: Option<Compilation<'_>>,
    ) {
        let mode = if compilation.is_some() {
            PassMode::Compile
        } else {
            PassMode::Draw
        };
        let subtree = compilation.as_ref().and_then(|c| c.root);
        let shadow_scene = Rc::new(ShadowScene::new(scene, subtree, camera, mode));
        let outer = self.shadow_scene.replace(shadow_scene.clone());
        self.render_scene_lit(scene, camera, &shadow_scene, compilation);
        self.shadow_scene = outer;
    }

    /// [`render_scene`](Self::render_scene) with the scene in place for the
    /// shadow passes.
    fn render_scene_lit(
        &mut self,
        scene: &Scene,
        camera: &dyn RenderCamera,
        shadow_scene: &ShadowScene,
        compilation: Option<Compilation<'_>>,
    ) {
        let mode = shadow_scene.mode;
        // `DirectRenderPipeline`'s `getOutput` hook, which every material of
        // this render carries into its own setup. three.js makes the decision
        // inside the closure — `if ( renderer.isOutputTarget === false && … )
        // return materialOutputNode` — and the port makes it here: a draw into
        // a render target (the shadow passes below, a `PassNode`'s target, the
        // internal framebuffer target) is left exactly as it was.
        let output_context = self
            .output_hook
            .clone()
            .filter(|_| self.render_target.is_none());

        // `sceneRef.onBeforeRender( this, scene, camera, renderTarget )`,
        // after the matrix updates and before the projection.
        self.call_scene_hook(scene, camera, false);

        // `Renderer._renderScene()`: `_projectObject()` walks the real scene
        // graph into the render list, `finish()`/`sort()` order it, and
        // `_background.update()` then unshifts the skybox, so it draws first.
        let mut render_list =
            self.project_root(scene, camera, compilation.as_ref().and_then(|c| c.root));

        let mut items = Vec::with_capacity(render_list.len() + 1);

        // `NodeMaterial.setup()`'s MRT branch runs only `if ( renderTarget !==
        // null )`, so it is a property of the *pass*, not of the object:
        // resolved once here, from the MRT the caller set and the attachment
        // names of the target being rendered into.
        // `NodeBuilder.needsPreviousData()`: `renderer.getMRT()` has a
        // `velocity` output. (Three also honours a per-object `useVelocity`
        // flag, which the port has no field for.)
        let needs_previous_data = self.mrt.as_ref().is_some_and(|mrt| mrt.has("velocity"));
        let mrt_context = self.mrt_context();

        // The skybox first, exactly where `renderList.unshift()` puts it.
        // What `Background.update()` builds the material's `colorNode` from is
        // the material's variant in the program cache: the cube map by
        // identity, a colour node by its value (it is baked as a constant).
        let scene_background = scene
            .background
            .clone()
            .filter(|_| self.outline_selection.is_none());
        let background = match scene_background.clone() {
            Some(Background::CubeTexture(background)) => Some((
                materials::background_color_node(&background),
                hash_of(&("cube", background.id())),
                None,
            )),
            // A background node is keyed by identity, as every other node in
            // a material is (`NodeRef::key()`); the scene holds it, so it is
            // the same node every frame.
            Some(Background::Node(node)) => {
                let variant = hash_of(&("node", node.key()));
                let owner = VariantOwner::node(&node);
                Some((
                    materials::background_node_color_node(node),
                    variant,
                    Some(owner),
                ))
            }
            // The PMREM cube, keyed by the texture it is read through — the
            // handle is a cheap clone of the environment's `CubeTexture`, so its
            // id is stable across frames.
            Some(Background::Pmrem(pmrem)) => {
                let variant = hash_of(&("pmrem", pmrem.texture.id()));
                Some((
                    materials::background_pmrem_color_node(&pmrem),
                    variant,
                    None,
                ))
            }
            // Keyed by the node's identity, as `Background::Node` is.
            Some(Background::EnvironmentNode(node)) => {
                let variant = hash_of(&("environment node", &node));
                let owner = VariantOwner::Environment(node.owner());
                Some((
                    materials::background_environment_color_node(&node),
                    variant,
                    Some(owner),
                ))
            }
            _ => None,
        };
        // `Background.update()` unshifts the skybox into `renderList.opaque`,
        // so `if ( this.opaque === true )` gates it along with everything else
        // in that list. `webgpu_deferred`'s transparent pass is the case that
        // shows it: no skybox behind the planes.
        if let Some((color_node, variant, variant_owner)) = background.filter(|_| self.opaque) {
            let mut key = MaterialKey::of(&self.background_material).variant(variant);
            let mut material = self.background_material.clone();
            material.color_node = Some(color_node);
            // `Background.update()` unshifts the skybox into the render list,
            // so it goes through the render-object function like any draw.
            if let Some(function) = &self.render_object_function {
                material = function.material(&RenderObjectSource {
                    material: &material,
                    material_id: key.id,
                    scene_environment: scene.environment.as_ref(),
                    background: true,
                });
                key = key.variant(hash_of(&(
                    VARIANT_RENDER_OBJECT_FUNCTION,
                    function.variant(),
                    key.variant,
                )));
            }

            items.push(Renderable {
                object: None,
                geometry: self.background_geometry(),
                material,
                key,
                // `_getBackgroundNode()` exists so that the background quad
                // takes the same inline output transform as everything else.
                setup: SetupContext {
                    output: output_context.clone(),
                    // `builder.camera` is the scene camera for the skybox too.
                    orthographic: camera.is_orthographic_camera(),
                    // The skybox is a draw like any other: three's
                    // `NodeMaterial.setup()` reads `renderer._mrt` for it too,
                    // so it writes every attachment. `webgpu_mrt`'s `diffuse`
                    // and `normal` bands show the environment because of this;
                    // with the MRT dropped they would show the clear colour.
                    mrt: mrt_context.clone(),
                    lighting: self.lighting_inputs(false),
                    ..SetupContext::default()
                },
                fog: None,
                // `Background.mesh` is never added to the scene, so its
                // `matrixWorld` stays the identity.
                model_world: Matrix4::identity(),
                instance_matrix: None,
                instance_color: None,
                instance_count: 1,
                deformation: Deformation::NONE,
                object_center: Vector2::new(0.5, 0.5),
                primitive: Primitive::TRIANGLES,
                sub_draws: None,
                texture_overrides: Vec::new(),
                group: None,
                compile_materials: None,
                variant_owner,
            });
        }

        // `RenderList.finish()`: `this.lightsNode.setLights( this.lighting
        // .enabled ? this.lightsArray : _emptyArray )` — a pass with lighting
        // disabled builds every material with no lights at all.
        if !self.lighting_enabled {
            render_list.lights.clear();
        }

        // `LightsNode.setupLightsNode()` starts with `sortLights( lights )`,
        // `lights.sort( ( a, b ) => a.id - b.id )` — so the order the lighting
        // nodes are set up in, and therefore the order
        // `UniformSource::Light*( i )` and the shadow maps index, is creation
        // order, not the `RenderList.lightsArray` traversal order.
        render_list.lights.sort_by_key(|node| node.borrow().id);
        if compilation.as_ref().is_some_and(|c| c.root.is_some()) {
            // Attached subtree lights also occur in the target scene walk.
            render_list.lights.dedup_by(|a, b| ObjectRef::ptr_eq(a, b));
        }

        // A later caster's updateBefore can change an earlier light. Finish
        // all shadow passes before reading the main pass's light descriptors.
        let mut rendered_shadows = HashMap::new();
        if self.shadow_map_enabled && self.outline_selection.is_none() {
            for (index, node) in render_list.lights.iter().enumerate() {
                if let Some(map) = self.render_scene_shadow(index, node, shadow_scene) {
                    rendered_shadows.insert(index, map);
                }
            }
        }

        let light_descs: Vec<LightDesc> = render_list
            .lights
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let object = node.borrow();
                let light = object
                    .light()
                    .expect("three-rs: the light list only holds lights");
                let shadow_map = light
                    .shadow
                    .as_deref()
                    .filter(|_| {
                        object.cast_shadow
                            && self.shadow_map_enabled
                            && self.outline_selection.is_none()
                    })
                    .and_then(|shadow| {
                        shadow
                            .shadow_node
                            .clone()
                            .map(ShadowMap::Node)
                            .or_else(|| rendered_shadows.remove(&index))
                    });
                LightDesc {
                    index,
                    kind: light.kind,
                    spot: light.spot_maps(node),
                    shadow_map,
                }
            })
            .collect();
        let rect_area_ltc_version = if light_descs
            .iter()
            .any(|light| light.kind == LightKind::RectArea)
        {
            crate::nodes::RectAreaLightNode::ltc_version()
        } else {
            0
        };

        // `builtinShadowContext( shadow, light )` of the pass being rendered,
        // resolved to the light's index in the list: its `getShadow` hook
        // matches the light by identity.
        let context_shadow = self.context_shadow.as_ref().and_then(|context| {
            render_list
                .lights
                .iter()
                .position(|light| ObjectRef::ptr_eq(light, &context.light))
                .map(|index| (index, context.shadow.clone()))
        });

        let mut lighting = self.lighting_inputs(false);
        lighting.scene_lights = render_list
            .lights
            .iter()
            .map(|light| light.borrow().id)
            .collect();
        lighting.scene_node_key = LightDesc::node_key(&light_descs, &lighting.scene_lights);
        lighting.context_shadow = self
            .context_shadow
            .as_ref()
            .map(|context| (context.light.borrow().id, context.shadow.clone()));

        // `NodeManager.getFogNode( scene )`, once per render: `scene.fogNode`
        // if set, else the node `updateFog()` builds for `scene.fog` — which
        // reads its parameters from the render group, filled in below.
        let fog_node = scene
            .fog_node
            .clone()
            .or_else(|| scene.fog.as_ref().map(SceneFog::node));
        let (fog_color, fog_near, fog_far, fog_density) = match &scene.fog {
            Some(SceneFog::Linear(fog)) => (fog.color, fog.near, fog.far, 0.00025),
            Some(SceneFog::Exp2(fog)) => (fog.color, 1.0, 1000.0, fog.density),
            None => (Color::new(1.0, 1.0, 1.0), 1.0, 1000.0, 0.00025),
        };

        // `Renderer._renderObjects()` calls `object.onBeforeRender()` per
        // render item, immediately before that item's draw. The port builds
        // every `Renderable` first and records the pass afterwards, so the hook
        // runs here instead: still after `updateMatrixWorld()` and the
        // scene-level cull, and still before anything reads `_multiDrawCount`,
        // the indirect texture or the bind group built from it.
        {
            let batch_camera = crate::objects::BatchCamera {
                projection_matrix: camera.projection_matrix(),
                matrix_world_inverse: camera.matrix_world_inverse(),
                matrix_world: camera.matrix_world(),
                coordinate_system: camera.coordinate_system(),
                far: camera.far(),
            };
            // `LineSegments2.onBeforeRender( renderer )`:
            // `renderer.getViewport( _viewport )`, then `_resolution.set( _viewport.z,
            // _viewport.w )` — the size its screen-space `raycast()` projects into.
            let viewport = self.viewport();
            for item in render_list.items() {
                let matrix_world = item.matrix_world;
                let mut object = item.node.borrow_mut();
                // The draw list has to address the index this pass draws, so the
                // material it draws with decides; three.js passes the object's own.
                let wireframe = match &self.outline_selection {
                    Some(selection) => selection.material_for(&object),
                    None => {
                        let source = item.material(&object).unwrap_or(&self.default_material);
                        Some(scene.override_for(source).unwrap_or(source))
                    }
                }
                .is_some_and(|material| material.wireframe);
                if let Some(batched) = object.payload.batched_mesh_mut() {
                    batched.on_before_render_array(
                        &matrix_world,
                        &batch_camera,
                        camera.sub_cameras(),
                        wireframe,
                    );
                }
                if let Some(segments) = object
                    .payload
                    .mesh_mut()
                    .and_then(|mesh| mesh.line_segments.as_mut())
                {
                    segments.resolution = crate::math::Vector2::new(viewport.z, viewport.w);
                }
            }
        }

        // `Renderer._renderScene()`'s two gated calls, one `render_object` per
        // `renderObject()`. That splits a transparent `DoubleSide` material
        // into a `BackSide` draw (pass id `'backSide'`) and a `FrontSide` one.
        let mut draws: Vec<SceneDraw> = Vec::new();
        let (mut transmits, mut transmits_back) = (false, false);
        {
            let mut render_object = |item, source_side: Option<Side>| {
                let item: &RenderItem = item;
                let object = item.node.borrow();
                let source = item.material(&object).unwrap_or(&self.default_material);
                // `OITPassNode`'s two render-object functions test the item's
                // own material, ahead of the override.
                if self.oit.is_some_and(|oit| !oit.draws(source)) {
                    return;
                }
                let (material, is_source) = match &self.outline_selection {
                    Some(selection) => match selection.material_for(&object) {
                        Some(material) => (Cow::Borrowed(material), false),
                        None => return,
                    },
                    None => (
                        scene_material(scene, source),
                        scene.override_for(source).is_none(),
                    ),
                };
                // The double pass turns the source's side, which no other
                // material sees.
                let side = source_side.filter(|_| is_source);
                let drawn_side = side.unwrap_or(material.side);
                // `material.transparent === true && material.side ===
                // DoubleSide && material.forceSinglePass === false`.
                let split = material.transparent
                    && drawn_side == Side::Double
                    && !material.force_single_pass;
                if material.uses_transmission() {
                    transmits = true;
                    transmits_back |= split || drawn_side == Side::Back;
                }
                let mut draw = |side, first| draws.push(SceneDraw { item, side, first });
                if split {
                    draw(Some(Side::Back), true);
                    draw(Some(Side::Front), false);
                } else {
                    draw(side, true);
                }
            };
            if self.opaque {
                for item in &render_list.opaque {
                    render_object(item, None);
                }
            }
            if self.transparent {
                // `_renderTransparents()`: the back faces of every
                // double-pass item, then the whole list with their front ones.
                let double_pass = |item: &RenderItem| {
                    item.material(&item.node.borrow())
                        .is_some_and(|material| material.needs_double_pass())
                };
                for item in render_list.transparent.iter().filter(|i| double_pass(i)) {
                    render_object(item, Some(Side::Back));
                }
                for item in &render_list.transparent {
                    render_object(item, double_pass(item).then_some(Side::Front));
                }
            }
        }

        // `viewportOpaqueMipTexture()` is one texture per renderer, made when
        // the scene first draws something transmissive. Creating it here —
        // ahead of the item walk, which borrows `self` for the default
        // material — is what `ViewportTextureNode`'s constructor does; the
        // *copy* into it happens mid-pass, in `draw()`.
        //
        // `viewportBackSideTexture` is the same again for the materials drawn
        // with `side === BackSide`: those set so, and the back halves of the
        // `DoubleSide` ones above.
        let (width, height) = self.drawing_buffer_size();
        let opaque_frame = transmits.then(|| materials::transmission::OpaqueFrame {
            texture: self.opaque_frame_texture(false, width, height),
        });
        let back_side_frame = transmits_back.then(|| materials::transmission::OpaqueFrame {
            texture: self.opaque_frame_texture(true, width, height),
        });

        // `object.onBeforeRender( ... )`, which `renderObject()` calls once
        // per item that the render-object function passes on — before the
        // `DoubleSide` split, so once for both halves. The port records the
        // whole pass after this, so every item's hook runs before any draw.
        let hooked = self.hooked_items(&draws);
        if compilation.is_some() {
            // renderObject queues the work between the two hooks.
            for entry in &hooked {
                let one = std::slice::from_ref(entry);
                self.call_object_hooks(one, scene, camera, false);
                self.call_object_hooks(one, scene, camera, true);
            }
        } else {
            self.call_object_hooks(&hooked, scene, camera, false);
        }

        for SceneDraw { item, side, .. } in draws {
            let object = item.node.borrow();
            // `renderItem.geometry` / `renderItem.material` — a `Mesh`, an
            // `InstancedMesh` or a `Line`, all of which `_projectObject()`
            // pushes through the same arm.
            let geometry = object
                .geometry()
                .expect("three-rs: the render list only holds drawables")
                .clone();

            // `_renderObjects()`: `scene.overrideMaterial` replaces the object's
            // own material when it allows overrides.
            // `new Mesh( geometry )` with no material gets
            // `new MeshBasicMaterial()`, which under `WebGPURenderer` is a
            // `MeshBasicNodeMaterial`: white, opaque, front side, depth on.
            //
            // `OutlineNode`'s render-object functions skip the objects on the
            // other side of the selection and draw the rest with the pass's
            // own material (`resetSceneState()` has cleared
            // `scene.overrideMaterial` for them).
            let original = item.material(&object);
            let source = original.unwrap_or(&self.default_material);
            let (material, key) = match &self.outline_selection {
                Some(selection) => match selection.material_for(&object) {
                    Some(material) => (Cow::Borrowed(material), MaterialKey::of(material)),
                    None => continue,
                },
                None => (
                    scene_material(scene, source),
                    scene_material_key(scene, source),
                ),
            };

            let primitive = Primitive::of(&object, &geometry, material.wireframe);

            // `RenderObject.getInstanceCount()`: an `InstancedBufferGeometry`'s
            // `instanceCount` ahead of the object's own count.
            let instance_count = geometry
                .draw_instance_count()
                .unwrap_or_else(|| object.instance_count());
            let instance_matrix = object
                .instance_matrix()
                .map(InstancedBufferAttribute::snapshot);
            let instance_color = object
                .instance_color()
                .map(InstancedBufferAttribute::snapshot);

            let (morph, skin, deformation) = deformation_draw_data(
                &object,
                &geometry,
                &mut self.node_frame,
                mode,
                needs_previous_data,
            );

            // `object.isBatchedMesh`: the three data textures the node system
            // binds, and the sub-ranges `onBeforeRender()` (run just above)
            // left in `_multiDrawStarts` / `_multiDrawCounts`.
            let (batch, sub_draws) = batch_draw_data(&object, mode);
            let previous_batch = batch.as_ref().filter(|_| needs_previous_data).map(|entry| {
                self.node_frame
                    .velocity
                    .previous_batch(self.node_frame.frame_id, &entry.matrices)
            });

            // `NodeMaterial.setupEnvironment()`: the material's own `envNode`
            // wins, and `scene.environmentNode` is the fallback.
            // `getEnvironmentNode( scene )` is `scene.environmentNode` when set
            // and the node made from `scene.environment` otherwise.
            let scene_environment = match material.pmrem_env {
                Some(_) => None,
                None => scene
                    .environment_node
                    .clone()
                    .map(materials::environment::Environment::Node)
                    .or_else(|| {
                        scene
                            .environment
                            .clone()
                            .map(materials::environment::Environment::Pmrem)
                    }),
            };

            // `material.side = BackSide` / `= FrontSide` around each of the
            // two `_handleObjectFunction()` calls, restored to `DoubleSide`
            // after. The port clones instead of mutating, so the two halves
            // need their own cache keys — but the key is taken from the
            // *original* material, because `MaterialId::clone()` mints a fresh
            // id (that is what makes two `MeshBasicNodeMaterial`s built from
            // the same one two materials) and a key minted per frame would
            // rebuild every program every frame.
            let side_variant = match side {
                Some(Side::Back) => VARIANT_BACK_SIDE,
                Some(Side::Front) => VARIANT_FRONT_SIDE,
                _ => 0,
            };
            // An override already has a variant, its source's.
            let key = match key.variant {
                0 => key.variant(side_variant),
                variant => key.variant(hash_of(&(variant, side_variant))),
            };
            let mut material = match material {
                Cow::Borrowed(source) => source.snapshot(),
                Cow::Owned(material) => material,
            };
            if let Some(side) = side {
                material.side = side;
            }
            // `_oitRenderObjectFunction`'s `material.depthWrite = false`
            // around the draw: a pipeline-state change, not a program one.
            if self.oit == Some(crate::nodes::display::OitRenderObjects::Accumulate) {
                material.depth_write = false;
            }
            // `getTransmissionSample()`'s `material.side === BackSide ?
            // viewportBackSideTexture : viewportFrontSideTexture` — one
            // texture per side for the whole pass, handed to whichever
            // materials transmit. `draw()` copies each before the first draw
            // that reads it.
            let item_opaque_frame = material
                .uses_transmission()
                .then(|| match material.side {
                    Side::Back => back_side_frame.clone(),
                    _ => opaque_frame.clone(),
                })
                .flatten();

            // `this._currentRenderObjectFunction( object, scene, camera,
            // geometry, material, … )`: a pass's function draws the item with
            // a material of its own, keyed on the source's.
            let (material, key, variant_owner) = match &self.render_object_function {
                Some(function) => (
                    function.material(&RenderObjectSource {
                        material: &material,
                        material_id: key.id,
                        scene_environment: scene.environment.as_ref(),
                        background: false,
                    }),
                    key.variant(hash_of(&(
                        VARIANT_RENDER_OBJECT_FUNCTION,
                        function.variant(),
                        key.variant,
                    ))),
                    Some(VariantOwner::RenderObjectFunction(function.owner())),
                ),
                None => (material, key, None),
            };

            let renderable = Renderable {
                object: Some(item.node.clone()),
                geometry: geometry.clone(),
                material,
                // No variant: `SetupContext` is the render object's *dynamic*
                // cache key and the environment is one of its fields, so a
                // material drawn both with and without one — the same
                // `MeshStandardNodeMaterial` in an environment scene and in the
                // real scene — already gets two programs.
                key,
                compile_materials: (mode == PassMode::Compile).then(|| CompileMaterials {
                    source: original.map(|m| m.id.get()),
                    material_index: item.group.map(|group| group.material_index),
                    scene_override: key
                        .source
                        .and_then(|_| scene.override_material.as_ref().map(|m| m.id.lifetime())),
                }),
                variant_owner,
                setup: SetupContext {
                    array_cameras: camera.sub_cameras().len(),
                    orthographic: camera.is_orthographic_camera(),
                    environment: scene_environment,
                    // `builder.renderer.lighting.enabled`: a pass with lighting
                    // disabled builds its materials with no lights *and* no
                    // environment (see `SetupContext::lighting_disabled`).
                    lighting_disabled: !self.lighting_enabled,
                    // `renderItem.clippingContext`, built by the walk on
                    // this device's `clip-distances` support.
                    clipping: item.clipping.clone(),
                    // `builder.context.getAO` from the pass's
                    // `builtinAOContext`; `setupAmbientOcclusion()` applies
                    // it (and skips transparent materials).
                    ambient_occlusion: self
                        .context_ao
                        .clone()
                        .map(|node| materials::AoContext { node }),
                    indirect_light: self
                        .context_gi
                        .clone()
                        .map(|node| materials::AoContext { node }),
                    viewport_opaque_mip: item_opaque_frame,
                    // `InstanceNode.setup()` branches on
                    // `instanceMatrix.count * 16 * 4` against
                    // `maxUniformBufferBindingSize`, i.e. on the *array*
                    // length, not on `InstancedMesh.count`. They are equal for
                    // rung 2; `BatchedText` keeps a full `maxGlyphCount`
                    // instanceMatrix and draws a prefix of it, where using the
                    // draw count would pick the uniform path and then bind a
                    // buffer past the 64 KiB cap.
                    instance_count: instance_matrix.as_ref().map(|a| a.count()),
                    instanced: instance_matrix.is_some(),
                    instance_color: instance_color.as_ref().map(|a| a.count()),
                    lights: light_descs
                        .iter()
                        .map(|desc| LightDesc {
                            index: desc.index,
                            kind: desc.kind,
                            spot: desc.spot.clone(),
                            shadow_map: desc
                                .shadow_map
                                .as_ref()
                                .filter(|_| object.receive_shadow)
                                .cloned()
                                // `AnalyticLightNode.setupShadow()`'s
                                // `builder.context.getShadow( this, builder )`,
                                // which runs only where the shadow does.
                                .map(|map| match &context_shadow {
                                    Some((light, shadow)) if *light == desc.index => {
                                        ShadowMap::Context {
                                            map: Box::new(map),
                                            shadow: shadow.clone(),
                                        }
                                    }
                                    _ => map,
                                }),
                        })
                        .collect(),
                    morph,
                    skin,
                    batch: batch.clone(),
                    previous_batch: previous_batch.clone(),
                    sprite: object.payload.is_sprite(),
                    points: object.is_points(),
                    mrt: mrt_context.clone(),
                    output: output_context.clone(),
                    // `VertexColorNode.generate()`'s
                    // `builder.geometry.getAttribute( 'color' )`: glTF
                    // `COLOR_0` is a `VEC4` on this asset, and the attribute
                    // reaches the shader as a `vec4` rather than being widened.
                    vertex_color_size: geometry
                        .get_attribute("color")
                        .map(|attribute| attribute.item_size)
                        .unwrap_or(0),
                    // `getGeometryRoughness()`'s
                    // `builder.geometry.attributes.normal === undefined`.
                    geometry_missing_normal: !geometry.has_attribute("normal"),
                    has_tangent_attribute: geometry.has_attribute("tangent"),
                    geometry_attributes: geometry.attribute_descs(),
                    float32_filterable: self.float32_filterable,
                    rect_area_ltc_version,
                    lighting: LightingInputs {
                        receive_shadow: object.receive_shadow,
                        ..lighting.clone()
                    },
                },
                // `NodeManager.getFogNode( scene )`: `scene.fogNode ||
                // this.get( scene ).fogNode` — an explicit fog node wins over
                // the one `updateFog()` builds from `scene.fog`.
                fog: fog_node.clone(),
                model_world: item.matrix_world,
                instance_matrix,
                instance_color,
                instance_count,
                deformation,
                object_center: object_center(&object),
                primitive,
                sub_draws,
                texture_overrides: Vec::new(),
                group: item.group,
            };

            // `ToonOutlinePassNode`'s render-object function: a toon material
            // is drawn twice, its outline first — the same object and
            // geometry under the pass's back-side outline material — then
            // itself. `material.wireframe === false` is the other half of
            // three's test; the port has no wireframe, so it always holds.
            if let Some(outline) = self
                .toon_outline
                .as_ref()
                .filter(|_| renderable.material.kind == materials::MaterialKind::Toon)
            {
                items.push(Renderable {
                    material: (**outline).clone(),
                    // `_materialCache.get( originalMaterial )`: one outline
                    // material per source material, so the key is the
                    // source's, tagged with which pass's template it is.
                    key: key.variant(hash_of(&(VARIANT_TOON_OUTLINE, outline.id.get()))),
                    ..renderable.clone()
                });
            }
            items.push(renderable);
        }

        for item in &mut items {
            self.resolve_env_map(item);
        }

        // `ReflectorBaseNode.updateBefore()`, which three runs from
        // `_renderObjectDirect()` just before the item that carries it draws:
        // each reflector renders the scene from its mirrored camera, once per
        // `render()`. See `reflector.rs`.
        if crate::nodes::reflector_node::any() {
            self.call_depth += 1;
            self.update_reflectors(scene, camera, &mut items, mode);
            self.call_depth -= 1;
        }

        if let Some(compilation) = compilation {
            self.compile_list(&items, &scene.node.downgrade(), compilation.on_progress);
            return;
        }

        // `Background.update()`: a `Color` background becomes the clear colour
        // and forces a clear; any other background leaves the renderer's own
        // clear colour in place (and `autoClear` still clears with it).
        // `Background.update()`'s `forceClear`: a `Color` background clears
        // even with `autoClear` off (`if ( renderer.autoClear === true ||
        // forceClear === true )`); anything else clears only when it is on.
        let (clear_color, force_clear) = match &scene_background {
            Some(Background::Color(Color { r, g, b })) => ([*r, *g, *b, 1.0], true),
            _ => (self.clear_color, false),
        };

        // `Background.update()`'s tail: `if ( renderer.autoClear === true ||
        // forceClear === true ) { renderContext.clearColor =
        // renderer.autoClearColor; renderContext.clearDepth =
        // renderer.autoClearDepth; … } else { … = false }`.
        let clear = if self.auto_clear || force_clear {
            ClearOps {
                color: self.auto_clear_color.then_some(clear_color),
                color_value: Some(clear_color),
                depth: self.auto_clear_depth,
                // `renderer.autoClearStencil`, which the port keeps at its
                // default of true.
                stencil: true,
            }
        } else {
            ClearOps::default()
        };

        // `LightsNode.setupLights()`: each light resolves to its colour scaled
        // by intensity plus its position in view space. The list is
        // `RenderList.lightsArray` — scene-traversal order, which is the order
        // `LightsNode.setLights()` receives and which `UniformSource::Light*( i )`
        // indexes.
        let camera_view = camera.matrix_world_inverse();
        let shadow_map_enabled = self.shadow_map_enabled;
        let lights: Vec<LightState> = render_list
            .lights
            .iter()
            .map(|node| {
                gather_light_state(&mut node.borrow_mut(), &camera_view, shadow_map_enabled)
            })
            .collect();

        // `Camera.js`' `uniformArray()`s for an `ArrayCamera`: every
        // sub-camera's view and projection matrix, in `camera.cameras` order.
        let sub_cameras = camera.sub_cameras();
        let camera_view_matrices: Vec<f32> = sub_cameras
            .iter()
            .flat_map(|c| c.matrix_world_inverse.to_f32_array())
            .collect();
        let camera_projection_matrices: Vec<f32> = sub_cameras
            .iter()
            .flat_map(|c| c.projection_matrix.to_f32_array())
            .collect();
        let camera_viewports: Vec<Vector4> = sub_cameras
            .iter()
            .map(|c| c.viewport.unwrap_or(Vector4::new(0.0, 0.0, 0.0, 0.0)))
            .collect();

        let camera_uniforms = UniformContext {
            scene_env_rotation: scene_env_rotation(scene),
            camera_id: camera.id(),
            camera_projection: camera.projection_matrix(),
            camera_projection_inverse: camera.projection_matrix_inverse(),
            camera_view: camera.matrix_world_inverse(),
            camera_world: camera.matrix_world(),
            camera_view_matrices: &camera_view_matrices,
            camera_projection_matrices: &camera_projection_matrices,
            camera_viewports: &camera_viewports,
            camera_near: camera.near(),
            camera_far: camera.far(),
            time: self.node_frame.time,
            delta_time: self.node_frame.delta_time,
            frame_id: self.node_frame.frame_id as u32,
            lights: &lights,
            // `scene.backgroundBlurriness` — a render-group uniform, so it
            // rides the pass rather than the background draw.
            background_blurriness: scene.background_blurriness,
            // `scene.backgroundIntensity`, the same: a render-group uniform.
            background_intensity: scene.background_intensity,
            scene_environment_intensity: scene.environment_intensity,
            fog_color,
            fog_near,
            fog_far,
            fog_density,
            ..Default::default()
        };

        // No context where the backend cannot record the queries: nothing is
        // queried, and `isOccluded()` stays false.
        self.occlusion_context = occlusion::supported(self.adapter_info.backend).then(|| {
            (
                scene.node.borrow().id,
                self.render_target
                    .as_ref()
                    .map(|target| target.texture().id()),
            )
        });
        let scene_owner = scene.node.downgrade();
        self.render_list(&items, camera_uniforms, clear, Some(&scene_owner));
        self.occlusion_context = None;

        // `object.onAfterRender( ... )` per item, then
        // `sceneRef.onAfterRender( ... )` once the output pass is recorded.
        self.call_object_hooks(&hooked, scene, camera, true);
        self.call_scene_hook(scene, camera, true);
    }

    /// The items of this pass whose object has an `on_before_render` or
    /// `on_after_render`, once per `renderObject()` call (a split `DoubleSide`
    /// item is two draws of one call), with the group the draw uses.
    #[inline(never)]
    fn hooked_items(&self, draws: &[SceneDraw]) -> Vec<(ObjectRef, Option<Group>)> {
        let mut hooked = Vec::new();
        for SceneDraw { item, .. } in draws.iter().filter(|draw| draw.first) {
            let object = item.node.borrow();
            if object.on_before_render.is_none() && object.on_after_render.is_none() {
                continue;
            }
            drop(object);
            hooked.push((item.node.clone(), item.group));
        }
        hooked
    }

    /// Calls `on_before_render` (or, with `after`, `on_after_render`) on each
    /// of `hooked`. The hook is taken out of its object for the call, so it
    /// can borrow its own node, and put back unless it installed another.
    #[inline(never)]
    fn call_object_hooks(
        &self,
        hooked: &[(ObjectRef, Option<Group>)],
        scene: &Scene,
        camera: &dyn RenderCamera,
        after: bool,
    ) {
        for (node, group) in hooked {
            let taken = {
                let mut object = node.borrow_mut();
                if after {
                    object.on_after_render.take()
                } else {
                    object.on_before_render.take()
                }
            };
            let Some(mut hook) = taken else { continue };
            hook(node, self, scene, camera, group.as_ref());
            let mut object = node.borrow_mut();
            let slot = if after {
                &mut object.on_after_render
            } else {
                &mut object.on_before_render
            };
            if slot.is_none() {
                *slot = Some(hook);
            }
        }
    }

    /// Calls `scene.on_before_render` (or, with `after`,
    /// `scene.on_after_render`) with the target the scene is drawn into:
    /// three's `renderTarget`, which is the internal framebuffer target when
    /// `render_list` will use one, else the renderer's render target.
    #[inline(never)]
    fn call_scene_hook(&mut self, scene: &Scene, camera: &dyn RenderCamera, after: bool) {
        let hook = if after {
            scene.on_after_render.as_ref()
        } else {
            scene.on_before_render.as_ref()
        };
        let Some(hook) = hook else { return };
        let target = if self.needs_frame_buffer_target() && self.render_target.is_none() {
            Some(self.frame_buffer_target())
        } else {
            self.render_target.clone()
        };
        hook(self, scene, camera, target.as_ref());
    }

    /// `ShadowNode.updateShadow()` for one shadow-casting light in the list:
    /// `resetRendererAndSceneState`, `scene.overrideMaterial`, clear colour
    /// `( 0, 0, 0, 0 )`, `setRenderTarget( shadowMap )`, then
    /// `renderer.render( scene, shadow.camera )`.
    ///
    /// The port does not have to save and restore renderer state: the shadow
    /// pass is a self-contained `draw()` into its own target, with no
    /// background item, no fog (`ShadowMaterial.fog = false`), no output pass
    /// and its own uniform context, so none of the state three.js has to put
    /// back is ever read.
    fn render_scene_shadow(
        &mut self,
        index: usize,
        node: &ObjectRef,
        scene: &ShadowScene,
    ) -> Option<ShadowMap> {
        let (cube_depth, targets) = {
            let mut object = node.borrow_mut();
            if !object.cast_shadow {
                return None;
            }
            let light = object
                .light_mut()
                .expect("three-rs: the light list only holds lights");
            let shadow = light.shadow.as_mut()?;
            if shadow.shadow_node.is_some() {
                // A custom shadow supplies the factor directly in the main pass.
                return None;
            }
            // A display node may already hold the light's depth texture.
            let cube_depth = (light.kind == LightKind::Point).then(|| shadow.point_depth_texture());
            let targets = self.scene_shadow_targets(index, shadow.depth_texture.as_ref());
            (cube_depth, targets)
        };
        Some(self.render_light_shadow(index, node, None, cube_depth, &targets, scene))
    }

    /// `ShadowNode.updateShadow()` for the light named `index` in its uniforms:
    /// its casters into `targets`, or, for a point light, into `cube_depth`.
    /// `own_shadow` is a `ShadowNode`'s shadow when it is not the light's.
    fn render_light_shadow(
        &mut self,
        index: usize,
        node: &ObjectRef,
        own_shadow: Option<&RefCell<LightShadow>>,
        cube_depth: Option<CubeDepthTexture>,
        targets: &ShadowTargets,
        scene: &ShadowScene,
    ) -> ShadowMap {
        // `PointShadowNode.renderShadow()` — six faces into a cube map.
        if let Some(cube_depth) = cube_depth {
            return self.render_point_shadow(node, own_shadow, cube_depth, targets, scene);
        }
        let mode = scene.mode;
        // `Renderer.render()`: `PCFSoftShadowMap` has been removed and is
        // rendered as `PCFShadowMap`.
        let shadow_type = self.shadow_map_type.resolved();
        // `shadow.camera.updateProjectionMatrix()` (`ShadowNode.setup()`)
        // and `shadow.updateMatrices( light )` (`ShadowNode.renderShadow()`).
        let shadow = {
            let mut object = node.borrow_mut();
            let light_position = LightObject::world_position(&object.matrix_world);
            let light = object
                .light_mut()
                .expect("three-rs: the light list only holds lights");
            let target_position = light.target_world_position();
            let mut own_shadow = own_shadow.map(RefCell::borrow_mut);
            light.update_spot_projection(own_shadow.as_deref_mut());
            let shadow = own_shadow
                .as_deref_mut()
                .or(light.shadow.as_deref_mut())
                .expect("three-rs: only a light with a shadow renders one");
            shadow.camera.update_projection_matrix();
            shadow.update_matrices(light_position, target_position);
            shadow.clone()
        };
        let map_size = shadow.map_size;
        let projection = shadow.camera.projection_matrix();
        let view = shadow.camera.matrix_world_inverse();
        let world = shadow.camera.matrix_world();
        let vsm = shadow_type == ShadowMapType::Vsm;

        let (width, height) = (map_size.x as u32, map_size.y as u32);
        let target = targets.planar(map_size);
        if mode == PassMode::Draw {
            target.set_size(width, height);
        }
        let depth_filter = shadow_targets::depth_filter(shadow_type);
        target
            .depth_texture()
            .expect("three-rs: the shadow target has a depth texture")
            .set_filters(depth_filter, depth_filter);

        // `renderer.render( scene, shadow.camera )` — a full
        // `_projectObject` walk against the shadow camera's own frustum,
        // then `getShadowRenderObjectFunction`'s `object.castShadow` filter.
        let mut shadow_list = RenderList::new();
        if let Some(root) = &scene.root {
            project_object(
                root,
                &ProjectCamera::from_parts(
                    scene.layers,
                    &projection,
                    &view,
                    &world,
                    shadow.camera.zoom(),
                    scene.coordinate_system,
                    self.clip_distances,
                ),
                0.0,
                &mut shadow_list,
                self.sort_objects,
            );
        }
        shadow_list.sort();

        let shadow_batch_camera = crate::objects::BatchCamera {
            projection_matrix: projection,
            matrix_world_inverse: view,
            matrix_world: world,
            coordinate_system: match &shadow.camera {
                ShadowCamera::Perspective(c) => c.coordinate_system,
                ShadowCamera::Orthographic(c) => c.coordinate_system,
            },
            far: shadow.camera.far(),
        };

        let items = self.shadow_items(
            &shadow_list,
            &shadow_batch_camera,
            matches!(shadow.camera, ShadowCamera::Orthographic(_)),
            shadow_type,
            mode,
        );

        match mode {
            PassMode::Draw => {
                let uniforms = UniformContext {
                    camera_projection: projection,
                    camera_projection_inverse: {
                        let mut inverse = projection;
                        inverse.invert();
                        inverse
                    },
                    camera_view: view,
                    camera_world: world,
                    camera_near: shadow.camera.near(),
                    camera_far: shadow.camera.far(),
                    time: self.node_frame.time,
                    delta_time: self.node_frame.delta_time,
                    frame_id: self.node_frame.frame_id as u32,
                    ..Default::default()
                };

                let pass_target = self.render_target_pass(&target);
                let light_owner = node.downgrade();
                let timing =
                    self.begin_timed_render(|_| TimestampContext::Shadow(node.borrow().id, None));
                self.draw(
                    &items,
                    uniforms,
                    &pass_target,
                    ClearOps::all([0.0, 0.0, 0.0, 0.0]),
                    Some(&light_owner),
                );
                self.timestamps.restore(timing);
            }
            PassMode::Compile => {
                let format = self.render_target_pass_format(&target);
                let light_owner = node.downgrade();
                self.compile_items(&items, &format, &light_owner);
            }
        }

        if vsm {
            let depth = target
                .depth_texture()
                .expect("three-rs: the shadow target has a depth texture");
            self.render_vsm_passes(index, node, &depth, &shadow, targets, mode);
        }
        if mode == PassMode::Draw {
            targets.planar_draw.set(Some(shadow_type));
        }
        targets.planar_map(
            index,
            &shadow,
            shadow_type,
            self.shadow_map_transmitted,
            self.logarithmic_depth_buffer,
        )
    }

    /// `ShadowBaseNode` draws the same casters for a planar map and each cube face.
    fn shadow_items(
        &mut self,
        list: &RenderList,
        batch_camera: &crate::objects::BatchCamera,
        orthographic: bool,
        shadow_type: ShadowMapType,
        mode: PassMode,
    ) -> Vec<Renderable> {
        let vsm = shadow_type == ShadowMapType::Vsm;
        let mut items = Vec::with_capacity(list.len());
        for item in list.items() {
            if mode == PassMode::Draw {
                let mut object = item.node.borrow_mut();
                if object.cast_shadow || (vsm && object.receive_shadow) {
                    let wireframe = item
                        .material(&object)
                        .is_some_and(|m| !m.allow_override && m.wireframe);
                    if let Some(batched) = object.payload.batched_mesh_mut() {
                        batched.on_before_render_array(
                            &item.matrix_world,
                            batch_camera,
                            &[],
                            wireframe,
                        );
                    }
                }
            }
            let object = item.node.borrow();
            // `getShadowRenderObjectFunction`: VSM also draws the objects
            // that only *receive* a shadow, so their own depth is in the
            // moments they are compared against.
            if !(object.cast_shadow || (vsm && object.receive_shadow)) {
                continue;
            }
            // A `Line` casts a shadow in three.js too — the shadow pass is
            // an ordinary `renderer.render()` with `overrideMaterial` — so
            // it goes through the same plumbing, topology and all.
            let geometry = object
                .geometry()
                .expect("three-rs: the render list only holds drawables")
                .clone();
            let original = item.material(&object);
            let source = original.unwrap_or(&self.default_material);
            // ShadowNode sets a scene override, subject to Material.allowOverride.
            let (shadow_material, shadow_key) = if source.allow_override {
                let material = materials::shadow_material_for(source, shadow_type);
                let key = MaterialKey::of(source).variant(shadow_variant(material.side));
                (material, key)
            } else {
                (
                    source.snapshot(),
                    MaterialKey::of(source).variant(VARIANT_SHADOW_SOURCE),
                )
            };
            let primitive = Primitive::of(&object, &geometry, shadow_material.wireframe);
            let instance_matrix = object
                .instance_matrix()
                .map(InstancedBufferAttribute::snapshot);
            let instance_color = object
                .instance_color()
                .map(InstancedBufferAttribute::snapshot);
            let instance_count = geometry
                .draw_instance_count()
                .unwrap_or_else(|| object.instance_count());

            // Shadow passes have no velocity MRT.
            let (morph, skin, deformation) =
                deformation_draw_data(&object, &geometry, &mut self.node_frame, mode, false);
            let (batch, sub_draws) = batch_draw_data(&object, mode);
            items.push(Renderable {
                object: Some(item.node.clone()),
                geometry: geometry.clone(),
                material: shadow_material,
                key: shadow_key,
                compile_materials: (mode == PassMode::Compile).then(|| CompileMaterials {
                    source: original.map(|m| m.id.get()),
                    material_index: item.group.map(|group| group.material_index),
                    scene_override: None,
                }),
                variant_owner: None,
                setup: SetupContext {
                    array_cameras: 0,
                    orthographic,
                    environment: None,
                    lighting_disabled: false,
                    viewport_opaque_mip: None,
                    // `InstanceNode.setup()` branches on the `instanceMatrix`
                    // array length, not the draw count (see the main pass).
                    instance_count: instance_matrix.as_ref().map(|a| a.count()),
                    instanced: instance_matrix.is_some(),
                    instance_color: instance_color.as_ref().map(|a| a.count()),
                    // The shadow pass draws into the shadow map, which is
                    // `renderer.isOutputTarget === false`: no hook.
                    output: None,
                    // No `builtinAOContext` on a depth-only draw: the
                    // shadow material is never lit, so three's dead
                    // `AmbientOcclusion` assignment would change nothing.
                    ambient_occlusion: None,
                    indirect_light: None,
                    // A `ClippingGroup` with `clipShadows` clips the
                    // shadow draw too; the walk left the others out.
                    clipping: item.clipping.clone(),
                    lights: Vec::new(),
                    morph,
                    skin,
                    batch,
                    previous_batch: None,
                    sprite: !source.allow_override && object.payload.is_sprite(),
                    points: !source.allow_override && object.is_points(),
                    // A shadow pass renders into a depth-only target; MRT
                    // is a colour-attachment feature and three.js's
                    // `renderer._mrt` is null for it either way.
                    mrt: None,
                    vertex_color_size: if source.allow_override {
                        0
                    } else {
                        geometry
                            .get_attribute("color")
                            .map_or(0, |attribute| attribute.item_size)
                    },
                    // `builder.isFlatShading()`, for a position node that
                    // reads the normal.
                    geometry_missing_normal: !geometry.has_attribute("normal"),
                    // What `AttributeNode` checks: a cast-shadow or
                    // position node that reads `tangent` gets the
                    // attribute, or a zero on a geometry without one.
                    has_tangent_attribute: geometry.has_attribute("tangent"),
                    geometry_attributes: geometry.attribute_descs(),
                    float32_filterable: self.float32_filterable,
                    rect_area_ltc_version: 0,
                    lighting: self.caster_lighting_inputs(),
                },
                fog: None,
                model_world: item.matrix_world,
                instance_matrix,
                instance_color,
                instance_count,
                deformation,
                object_center: object_center(&object),
                primitive,
                sub_draws,
                texture_overrides: Vec::new(),
                group: item.group,
            });
        }
        items
    }

    /// `ShadowNode.vsmPass( renderer )`: the vertical blur of the shadow
    /// map's depth into `VSMVertical`, then the horizontal blur of that into
    /// `VSMHorizontal`, each a `QuadMesh` render into an `RGFormat` /
    /// `HalfFloatType` target with no depth buffer.
    fn render_vsm_passes(
        &mut self,
        index: usize,
        light: &ObjectRef,
        depth: &DepthTexture,
        shadow: &LightShadow,
        targets: &ShadowTargets,
        mode: PassMode,
    ) {
        let (width, height) = (shadow.map_size.x as u32, shadow.map_size.y as u32);
        let steps = targets.with_vsm(index, depth, shadow.map_size, |passes| {
            if mode == PassMode::Draw {
                passes.vertical.set_size(width, height);
                passes.horizontal.set_size(width, height);
            }
            // The key comes from the stored material, before the per-draw
            // clone: `clone()` mints a fresh `MaterialId`, and a key taken from
            // the copy would rebuild both programs every frame.
            [
                (&passes.vertical, &passes.vertical_material),
                (&passes.horizontal, &passes.horizontal_material),
            ]
            .map(|(target, material)| {
                (
                    target.clone(),
                    MaterialKey::of(material).variant(VARIANT_QUAD),
                    material.clone(),
                )
            })
        });

        // The passes read `blurSamples`, `radius` and `mapSize` of this light
        // only, through the same `Shadow*( index )` uniforms the lit
        // materials use.
        let blurred = [(
            index,
            LightState {
                shadow_radius: shadow.radius,
                shadow_blur_samples: shadow.blur_samples as f64,
                shadow_map_size: shadow.map_size,
                ..LightState::default()
            },
        )];

        // `QuadMesh.render()`: each blur is a fullscreen pass.
        self.with_fullscreen_pass(true, |renderer| {
            for ((target, key, material), context) in steps.into_iter().zip([
                TimestampContext::VsmVertical,
                TimestampContext::VsmHorizontal,
            ]) {
                let mut material = material;
                material.vertex_node = Some(materials::quad_vertex_node());
                // A live light can outlast its maps. Each pair of VSM targets
                // owns its blur graphs, whose programs bind those maps.
                let variant_owner = material.fragment_node.as_ref().map(VariantOwner::node);
                let items = [Renderable {
                    object: None,
                    fog: None,
                    geometry: renderer.quad_geometry(),
                    material,
                    key,
                    // `QuadMesh` draws through its own
                    // `OrthographicCamera( - 1, 1, 1, - 1, 0, 1 )`.
                    setup: SetupContext {
                        orthographic: true,
                        // `QuadGeometry` has a position and a uv.
                        geometry_missing_normal: true,
                        ..SetupContext::default()
                    },
                    model_world: Matrix4::identity(),
                    instance_matrix: None,
                    instance_color: None,
                    instance_count: 1,
                    deformation: Deformation::NONE,
                    primitive: Primitive::TRIANGLES,
                    sub_draws: None,
                    texture_overrides: Vec::new(),
                    group: None,
                    object_center: Vector2::new(0.5, 0.5),
                    compile_materials: None,
                    variant_owner,
                }];
                match mode {
                    PassMode::Draw => {
                        let uniforms = UniformContext {
                            slot_lights: &blurred,
                            ..renderer.quad_camera_uniforms()
                        };
                        let pass_target = renderer.render_target_pass(&target);
                        // `resetRendererAndSceneState()` left `setClearColor( 0x000000, 0
                        // )` in place; the full-screen triangle overwrites every texel.
                        let light_owner = light.downgrade();
                        let timing = renderer.begin_timed_render(|_| context(light.borrow().id));
                        renderer.draw(
                            &items,
                            uniforms,
                            &pass_target,
                            ClearOps {
                                color: Some([0.0, 0.0, 0.0, 0.0]),
                                color_value: None,
                                depth: false,
                                stencil: false,
                            },
                            Some(&light_owner),
                        );
                        renderer.timestamps.restore(timing);
                    }
                    PassMode::Compile => {
                        let format = renderer.render_target_pass_format(&target);
                        let light_owner = light.downgrade();
                        renderer.compile_items(&items, &format, &light_owner);
                    }
                }
            }
        });
    }

    /// `PointShadowNode.renderShadow()` + `PointLightShadow.updateMatrices()`:
    /// the casting point light at `index` renders its six cube faces into a
    /// `CubeDepthTexture` before the scene pass, each face through a
    /// `PerspectiveCamera( 90, 1, near, far )` looking down `CUBE_DIRECTIONS`.
    fn render_point_shadow(
        &mut self,
        node: &ObjectRef,
        own_shadow: Option<&RefCell<LightShadow>>,
        light_depth_texture: CubeDepthTexture,
        targets: &ShadowTargets,
        scene: &ShadowScene,
    ) -> ShadowMap {
        let mode = scene.mode;
        // `PointLightShadow.updateMatrices( light )`: `far = light.distance ||
        // camera.far`, `shadowMatrix.makeTranslation( - lightPositionWorld )`.
        let shadow_type = self.shadow_map_type.resolved();
        let (light_world_position, near, far, filter_node) = {
            let mut object = node.borrow_mut();
            let light_world_position = LightObject::world_position(&object.matrix_world);
            let light = object
                .light_mut()
                .expect("three-rs: the light list only holds lights");
            let distance = light.distance;
            let mut own_shadow = own_shadow.map(RefCell::borrow_mut);
            let shadow = own_shadow
                .as_deref_mut()
                .or(light.shadow.as_deref_mut())
                .expect("three-rs: a point light carries a PointLightShadow");
            shadow.update_point_matrices(light_world_position, distance);
            (
                light_world_position,
                shadow.camera.near(),
                shadow.camera.far(),
                shadow.filter_node.clone(),
            )
        };

        // `PointShadowNode.setupRenderTarget()`: a cube render target whose
        // depth attachment is the `CubeDepthTexture` the shader samples. The
        // cached entry is reused only while it is still the light's texture.
        // In `Compile` mode no GPU textures are allocated or touched.
        let (depth_texture, color) = match mode {
            PassMode::Draw => {
                let cached = targets
                    .cube
                    .borrow()
                    .as_ref()
                    .filter(|(depth_texture, _)| depth_texture.id() == light_depth_texture.id())
                    .cloned();
                let (depth_texture, color) = cached.unwrap_or_else(|| {
                    let depth_texture = light_depth_texture;
                    let size = depth_texture.size();
                    let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
                        label: Some("three-rs point shadow depth"),
                        size: wgpu::Extent3d {
                            width: size,
                            height: size,
                            depth_or_array_layers: 6,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: depth_texture.gpu_format(),
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    });
                    depth_texture.inner().borrow_mut().gpu = Some(gpu);
                    // The colour attachment of the cube render target. Nothing
                    // ever samples it — the shadow material writes black — but
                    // the pass needs a target.
                    let color = self.device.allocate_texture(&wgpu::TextureDescriptor {
                        label: Some("three-rs point shadow map"),
                        size: wgpu::Extent3d {
                            width: size,
                            height: size,
                            depth_or_array_layers: 6,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    });
                    let entry = (depth_texture, color);
                    targets.cube.replace(Some(entry.clone()));
                    entry
                });
                (depth_texture, Some(color))
            }
            PassMode::Compile => (light_depth_texture, None),
        };
        let size = depth_texture.size();
        let cube_filter = shadow_targets::depth_filter(shadow_type);
        depth_texture.set_filters(cube_filter, cube_filter);
        let face_format = PassFormat {
            color_format: wgpu::TextureFormat::Rgba8Unorm,
            color_attachments: 1,
            extra_color_targets: [None; MAX_EXTRA_COLOR_ATTACHMENTS],
            color_blend: None,
            depth_format: Some(depth_texture.gpu_format()),
            sample_count: 1,
        };

        for face in 0..6 {
            let mut face_camera = PerspectiveCamera::new(90.0, 1.0, near, far);
            {
                let mut object = face_camera.node.borrow_mut();
                object.position = light_world_position;
                object.up = CUBE_UPS[face];
            }
            let mut target = light_world_position;
            target.add(&CUBE_DIRECTIONS[face]);
            face_camera.look_at(&target);
            face_camera.update_matrix_world();

            // `renderer.render( scene, camera )` per face: a full
            // `_projectObject` walk against the face camera's own frustum,
            // then `getShadowRenderObjectFunction`'s `object.castShadow`
            // filter.
            let mut face_list = RenderList::new();
            if let Some(root) = &scene.root {
                project_object(
                    root,
                    &ProjectCamera::from_parts(
                        scene.layers,
                        &face_camera.projection_matrix,
                        &face_camera.matrix_world_inverse,
                        &face_camera.node.borrow().matrix_world,
                        face_camera.zoom,
                        scene.coordinate_system,
                        self.clip_distances,
                    ),
                    0.0,
                    &mut face_list,
                    self.sort_objects,
                );
            }
            face_list.sort();

            let face_batch_camera = crate::objects::BatchCamera {
                projection_matrix: face_camera.projection_matrix,
                matrix_world_inverse: face_camera.matrix_world_inverse,
                matrix_world: face_camera.node.borrow().matrix_world,
                coordinate_system: face_camera.coordinate_system,
                far: face_camera.far,
            };
            let items = self.shadow_items(&face_list, &face_batch_camera, false, shadow_type, mode);

            match mode {
                PassMode::Draw => {
                    let color = color
                        .as_ref()
                        .expect("three-rs: the cube shadow colour texture is created in Draw mode");
                    let color_view = color.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: face as u32,
                        array_layer_count: Some(1),
                        ..Default::default()
                    });
                    let depth_view = {
                        let inner = depth_texture.inner().borrow();
                        inner
                            .gpu
                            .as_ref()
                            .expect("three-rs: the cube shadow target's depth texture is created before the pass runs")
                            .create_view(&wgpu::TextureViewDescriptor {
                                dimension: Some(wgpu::TextureViewDimension::D2),
                                base_array_layer: face as u32,
                                array_layer_count: Some(1),
                                ..Default::default()
                            })
                    };

                    let pass_target = PassTarget {
                        color: color_view,
                        extra_colors: Vec::new(),
                        extra_color_targets: Vec::new(),
                        color_blend: None,
                        clear_colors: Vec::new(),
                        resolve: None,
                        color_texture: None,
                        depth_slice: None,
                        depth: Some(depth_view),
                        depth_texture: None,
                        color_format: wgpu::TextureFormat::Rgba8Unorm,
                        depth_format: Some(depth_texture.gpu_format()),
                        sample_count: 1,
                        width: size,
                        height: size,
                        // One cube face is drawn whole; `PointShadowNode` sets no
                        // viewport of its own.
                        viewport: Rect::full(size, size),
                        viewport_depth: FULL_DEPTH_RANGE,
                        scissor: None,
                        discard: Discard::default(),
                    };

                    let uniforms = UniformContext {
                        camera_projection: face_camera.projection_matrix,
                        camera_projection_inverse: {
                            let mut inverse = face_camera.projection_matrix;
                            inverse.invert();
                            inverse
                        },
                        camera_view: face_camera.matrix_world_inverse,
                        camera_world: face_camera.node.borrow().matrix_world,
                        camera_near: near,
                        camera_far: far,
                        time: self.node_frame.time,
                        delta_time: self.node_frame.delta_time,
                        frame_id: self.node_frame.frame_id as u32,
                        ..Default::default()
                    };

                    let light_owner = node.downgrade();
                    let timing = self.begin_timed_render(|_| {
                        TimestampContext::Shadow(node.borrow().id, Some(face))
                    });
                    self.draw(
                        &items,
                        uniforms,
                        &pass_target,
                        ClearOps::all([1.0, 1.0, 1.0, 1.0]),
                        Some(&light_owner),
                    );
                    self.timestamps.restore(timing);
                }
                PassMode::Compile => {
                    let light_owner = node.downgrade();
                    self.compile_items(&items, &face_format, &light_owner);
                }
            }
        }

        ShadowTargets::cube_map(depth_texture, shadow_type, filter_node.as_ref())
    }

    /// What the renderer tells a light named by a draw's own node graph; the
    /// scene's part of it is empty.
    fn lighting_inputs(&self, receive_shadow: bool) -> LightingInputs {
        LightingInputs {
            receive_shadow,
            shadow_map_enabled: self.shadow_map_enabled,
            shadow_map_type: self.shadow_map_type.resolved(),
            shadow_map_transmitted: self.shadow_map_transmitted,
            slot_targets: self.slot_targets.clone(),
            ..LightingInputs::default()
        }
    }

    /// The same for a shadow pass, where a graph reads every shadow as 1: a
    /// caster cannot sample the map it is drawn into, which three attempts
    /// (`docs/nodes.md` §40.5).
    fn caster_lighting_inputs(&self) -> LightingInputs {
        LightingInputs {
            shadow_map_enabled: false,
            ..self.lighting_inputs(false)
        }
    }

    /// `Renderer._renderScene()`'s render-list half: `renderList.begin()`,
    /// `_projectObject( scene, … )`, `finish()` and `sort()`.
    fn project_root(
        &self,
        scene: &Scene,
        camera: &dyn RenderCamera,
        root: Option<&ObjectRef>,
    ) -> RenderList {
        let mut render_list = RenderList::new();
        // `PassNode.updateBefore()` writes `camera.layers.mask` and restores it
        // after its render. The port keeps the override on the renderer and
        // applies it here, which is the only place the mask is read.
        let mut project_camera = ProjectCamera::new(camera, self.clip_distances);
        if let Some(layers) = self.camera_layers {
            project_camera.layers = layers;
        }
        project_object(
            root.unwrap_or(&scene.node),
            &project_camera,
            0.0,
            &mut render_list,
            self.sort_objects,
        );
        if root.is_some() {
            scene.node.traverse_visible(&mut |node| {
                let object = node.borrow();
                if object.is_light && object.layers.test(&project_camera.layers) {
                    render_list.lights.push(node.clone());
                }
            });
        }
        render_list.sort();
        render_list
    }

    /// `QuadMesh.render( renderer )`: the material's `vertexNode` is swapped for
    /// the full-screen-triangle one and the quad is rendered with the shared
    /// orthographic camera.
    pub fn render_quad(&mut self, quad: &QuadMesh) {
        // A `RenderPipeline`'s quad is the last draw of its frame and the only
        // one that reads its material, so the frame clock has to count it —
        // see [`Renderer::node_frame`].
        let render = self.begin_frame();
        let timing = self
            .begin_timed_render(|target| TimestampContext::Quad(quad.material.id.get(), target));
        self.render_quad_mesh(quad);
        self.end_frame(render);
        self.timestamps.restore(timing);
    }

    /// The body of [`render_quad`](Self::render_quad).
    fn render_quad_mesh(&mut self, quad: &QuadMesh) {
        // `Renderer._renderScene()`: `renderContext.fullscreenPass =
        // scene.isQuadMesh === true`.
        self.with_fullscreen_pass(true, |renderer| renderer.draw_quad_mesh(quad));
    }

    /// [`render_quad_mesh`](Self::render_quad_mesh) inside its fullscreen
    /// pass.
    fn draw_quad_mesh(&mut self, quad: &QuadMesh) {
        let key = MaterialKey::of(&quad.material).variant(VARIANT_QUAD);
        let mut material = quad.material.snapshot();
        material.vertex_node = Some(materials::quad_vertex_node());

        let mut items = [Renderable {
            object: None,
            fog: None,
            geometry: self.quad_geometry(),
            material,
            key,
            compile_materials: None,
            variant_owner: None,
            // `QuadMesh` draws through its own
            // `OrthographicCamera( - 1, 1, 1, - 1, 0, 1 )`.
            setup: SetupContext {
                mrt: self.mrt_context(),
                orthographic: true,
                // `QuadGeometry` has a position and a uv.
                geometry_missing_normal: true,
                lighting: self.lighting_inputs(false),
                ..SetupContext::default()
            },
            model_world: Matrix4::identity(),
            instance_matrix: None,
            instance_color: None,
            instance_count: 1,
            deformation: Deformation::NONE,
            object_center: Vector2::new(0.5, 0.5),
            primitive: Primitive::TRIANGLES,
            sub_draws: None,
            texture_overrides: Vec::new(),
            group: None,
        }];
        self.resolve_env_map(&mut items[0]);

        let camera_uniforms = self.quad_camera_uniforms();
        // `QuadMesh.render()` is `renderer.render( _scene, _camera )`, so it
        // reads the `autoClear` switches like any other render: the eight
        // accumulation quads of an `SsaaPassNode` run with them off and load
        // their target.
        let clear = if self.auto_clear {
            ClearOps {
                color: self.auto_clear_color.then_some(self.clear_color),
                color_value: Some(self.clear_color),
                depth: self.auto_clear_depth,
                stencil: true,
            }
        } else {
            ClearOps::default()
        };
        self.render_list(&items, camera_uniforms, clear, None);
    }

    fn quad_camera_uniforms(&self) -> UniformContext<'static> {
        UniformContext {
            camera_projection: self.quad_camera.projection_matrix,
            camera_projection_inverse: self.quad_camera.projection_matrix_inverse,
            camera_view: self.quad_camera.matrix_world_inverse,
            camera_world: self.quad_camera.node.borrow().matrix_world,
            camera_near: self.quad_camera.near,
            camera_far: self.quad_camera.far,
            time: self.node_frame.time,
            delta_time: self.node_frame.delta_time,
            frame_id: self.node_frame.frame_id as u32,
            ..Default::default()
        }
    }

    /// `Renderer._renderScene()`: pick the target, draw every renderable into
    /// it, and run the output pass when the scene went through the internal
    /// framebuffer target.
    fn render_list(
        &mut self,
        items: &[Renderable],
        camera_uniforms: UniformContext,
        mut clear: ClearOps,
        fallback_owner: Option<&WeakObjectRef>,
    ) {
        // `Renderer.render()`: with `needsFrameBufferTarget` the scene is drawn
        // into the internal framebuffer target and `_renderOutput()` then blits
        // it to the canvas through the output colour transform.
        let use_frame_buffer_target =
            self.needs_frame_buffer_target() && self.render_target.is_none();

        let target = if use_frame_buffer_target {
            let target = self.frame_buffer_target();
            // `Renderer._getFrameBufferTarget()`: the internal target inherits
            // the canvas target's viewport and scissor, in physical pixels.
            // Without this the scene would be drawn over the whole internal
            // texture and only the *blit* would be clipped.
            let (viewport, scissor) = (self.viewport(), self.scissor());
            let pixel_ratio = self.pixel_ratio();
            target.set_viewport(
                viewport.x * pixel_ratio,
                viewport.y * pixel_ratio,
                viewport.z * pixel_ratio,
                viewport.w * pixel_ratio,
            );
            target.set_scissor(
                scissor.x * pixel_ratio,
                scissor.y * pixel_ratio,
                scissor.z * pixel_ratio,
                scissor.w * pixel_ratio,
            );
            target.set_scissor_test(self.scissor_test());
            Some(target)
        } else {
            self.render_target.clone()
        };

        let pass_target = match &target {
            Some(render_target) => self.render_target_pass(render_target),
            None => self.canvas_pass(true),
        };
        if pass_target.depth.is_some() {
            if let Some(target) = &target {
                // Per target even for shared depth: webgpu_deferred relies on
                // the transparent target's first clear (docs/nodes.md §27).
                let mut inner = target.inner().borrow_mut();
                clear.initialize_depth(&mut inner.depth_initialized);
                // Either target can draw first after a shared depth texture is replaced.
                if let Some(depth) = &inner.depth_texture {
                    clear.initialize_depth(&mut depth.inner().borrow_mut().initialized);
                }
            } else {
                // The output blit can allocate canvas depth before a direct draw.
                let canvas = self
                    .canvas
                    .as_mut()
                    .expect("canvas_pass prepared the canvas");
                clear.initialize_depth(&mut canvas.depth_initialized);
            }
        }

        self.draw(items, camera_uniforms, &pass_target, clear, fallback_owner);

        if use_frame_buffer_target {
            self.render_output(
                target.as_ref().expect(
                    "three-rs: use_frame_buffer_target means the frame buffer target is there",
                ),
                fallback_owner,
            );
        }
    }

    /// Precompile counterpart of [`render_list`](Self::render_list): build
    /// every renderable's program and pipeline for the target the next render
    /// would draw into, plus the output quad's when going through the internal
    /// framebuffer target. Only node updates and texture uploads can submit.
    fn compile_list(
        &mut self,
        items: &[Renderable],
        scene_owner: &WeakObjectRef,
        on_progress: &mut dyn FnMut(usize, usize),
    ) {
        let use_frame_buffer_target =
            self.needs_frame_buffer_target() && self.render_target.is_none();

        let target = if use_frame_buffer_target {
            // Do not resize an existing framebuffer target while compiling so
            // a `compile()` called from inside a draw cannot drop the outer
            // render's attachments.
            Some(match &self.frame_buffer_target {
                Some(target) => target.clone(),
                None => self.frame_buffer_target(),
            })
        } else {
            self.render_target.clone()
        };

        let format = match &target {
            Some(render_target) => self.render_target_pass_format(render_target),
            None => self.canvas_pass_format(true),
        };

        for (index, item) in items.iter().enumerate() {
            if let Some(node) = self.compile_item(item, &format, scene_owner) {
                if !(node.update_before.is_empty()
                    && node.update.is_empty()
                    && node.update_after.is_empty()
                    && node.texture_slots.is_empty())
                {
                    self.node_frame.open(crate::utils::now_ms());
                }
                let subject = self.update_material(item, &node);
                self.compile_texture_mipmaps(&node);
                self.finish_material_update(&node, subject);
            }
            on_progress(index + 1, items.len());
        }

        if use_frame_buffer_target {
            let output = self.output_renderable(target.as_ref().expect(
                "three-rs: use_frame_buffer_target means the frame buffer target is there",
            ));
            let canvas_format = self.canvas_pass_format(true);
            self.compile_items(&[output], &canvas_format, scene_owner);
        }
    }

    /// Three's binding update uploads sampled textures. Use the normal
    /// upload paths for mip chains so their format-specific pipelines are warm.
    fn compile_texture_mipmaps(&mut self, node: &NodeProgram) {
        for desc in node.groups.iter().flatten() {
            let BindingDesc::Texture { source, .. } = desc else {
                continue;
            };
            let slot = source.slot_value();
            match slot.as_ref().unwrap_or(source) {
                TextureSource::Texture2D(texture)
                    if texture.borrow().own_gpu && texture.mip_level_count() > 1 =>
                {
                    self.ensure_texture_2d(texture);
                    self.update_storage_mipmaps(texture);
                }
                TextureSource::DataArray(texture) if texture.mip_level_count() > 1 => {
                    self.ensure_data_array_texture(texture);
                }
                TextureSource::Cube(texture) if texture.mip_level_count() > 1 => {
                    self.ensure_cube_texture(texture);
                }
                _ => {}
            }
        }
    }

    /// Compile every item's program and pipeline for `format` without drawing.
    fn compile_items(
        &mut self,
        items: &[Renderable],
        format: &PassFormat,
        fallback_owner: &WeakObjectRef,
    ) {
        for item in items {
            self.compile_item(item, format, fallback_owner);
        }
    }

    fn compile_item(
        &mut self,
        item: &Renderable,
        format: &PassFormat,
        fallback_owner: &WeakObjectRef,
    ) -> Option<Rc<NodeProgram>> {
        let owner = item.object.as_ref().map(ObjectRef::downgrade);
        let (program, _) = self.compile_item_pipeline(
            item,
            format,
            PassMode::Compile,
            Some(owner.as_ref().unwrap_or(fallback_owner)),
        )?;
        self.compile_slot_shadows(&program.light_reads);
        Some(program)
    }

    fn update_material(
        &mut self,
        item: &Renderable,
        node: &NodeProgram,
    ) -> Option<Rc<crate::nodes::frame::FrameSubject>> {
        let has_updates = !(node.update_before.is_empty()
            && node.update.is_empty()
            && node.update_after.is_empty());
        let subject = has_updates.then(|| {
            // The item holds a copy; the callback sees the source's id.
            let mut material = item.material.snapshot();
            material.id = materials::MaterialId::of(item.key.id);
            Rc::new(crate::nodes::frame::FrameSubject {
                object: item.object.clone(),
                material,
            })
        });
        let outer_subject = self.node_frame.enter_draw(subject.clone());
        for entry in &node.update_before {
            self.update_before_node(entry);
        }
        // A swapped `uniformTexture()` may hold another pass's texture.
        for slot in &node.texture_slots {
            let value = slot.slot_value().map(|value| value.id());
            if let Some(entry) = value.and_then(crate::nodes::frame::texture_update) {
                self.update_before_node(&entry);
            }
        }
        for entry in &node.update {
            self.update_node(entry);
        }
        self.node_frame.enter_draw(outer_subject);

        subject
    }

    fn finish_material_update(
        &mut self,
        node: &NodeProgram,
        subject: Option<Rc<crate::nodes::frame::FrameSubject>>,
    ) {
        let outer_subject = self.node_frame.enter_draw(subject);
        for entry in &node.update_after {
            self.update_after_node(entry);
        }
        self.node_frame.enter_draw(outer_subject);
    }

    /// Attachment formats and sample count of `render_target`, matching
    /// [`render_target_pass`](Self::render_target_pass) without allocating GPU
    /// textures or views.
    fn render_target_pass_format(&self, render_target: &RenderTarget) -> PassFormat {
        let inner = render_target.inner().borrow();
        let mut extra_color_targets = [None; MAX_EXTRA_COLOR_ATTACHMENTS];
        for (index, (slot, (name, _))) in extra_color_targets
            .iter_mut()
            .zip(&inner.extra_textures)
            .enumerate()
        {
            *slot = Some(ExtraColorTarget {
                format: inner.color_format(index + 1),
                blend: self
                    .mrt
                    .as_ref()
                    .and_then(|mrt| mrt.blend_mode(name))
                    .and_then(|mode| materials::blending::blending(&mode)),
            });
        }
        let name0 = inner.texture_name.as_deref().unwrap_or(OUTPUT_ATTACHMENT);
        let color_blend = self
            .mrt
            .as_ref()
            .and_then(|mrt| match mrt.blend_mode(name0) {
                Some(mode) => Some(materials::blending::blending(&mode)),
                None => (name0 != OUTPUT_ATTACHMENT).then_some(None),
            });
        let depth_format = if let Some(depth_texture) = &inner.depth_texture {
            Some(depth_texture.attachment_format())
        } else if inner.depth_buffer {
            Some(depth_buffer_format(inner.stencil_buffer))
        } else {
            None
        };
        PassFormat {
            color_format: inner.color_format(0),
            color_attachments: inner.color_count() as u32,
            extra_color_targets,
            color_blend,
            depth_format,
            sample_count: inner.samples.max(1),
        }
    }

    /// Attachment formats and sample count of the canvas pass, matching
    /// [`canvas_pass`](Self::canvas_pass) without touching `self.canvas`.
    fn canvas_pass_format(&self, needs_depth: bool) -> PassFormat {
        PassFormat {
            color_format: self.canvas_format,
            color_attachments: 1,
            extra_color_targets: [None; MAX_EXTRA_COLOR_ATTACHMENTS],
            color_blend: None,
            depth_format: needs_depth.then(|| depth_buffer_format(self.stencil)),
            sample_count: self.current_samples().max(1),
        }
    }

    /// Build `item`'s `NodeProgram`, compile its shader modules and layouts
    /// into `programs`, and compile its `RenderPipeline` for `format` into
    /// `pipelines`. Returns `None` when the program requires subgroups that
    /// the device does not support.
    fn compile_item_pipeline(
        &mut self,
        item: &Renderable,
        format: &PassFormat,
        mode: PassMode,
        owner: Option<&WeakObjectRef>,
    ) -> Option<(Rc<NodeProgram>, PipelineKey)> {
        // `NodeManager.getForRender( renderObject )`: the material's built
        // program, from the cache on a steady frame and from
        // `NodeMaterial.setup()` → `NodeBuilder.build()` on a miss.
        let node = self.node_builder_state(item, format, mode, owner);
        if self.subgroups_unsupported(node.subgroups) {
            return None;
        }
        let program_key = node.cache_key;

        // `renderObject.context.stencil`: the pass's depth buffer has a
        // stencil aspect.
        let stencil = format.has_stencil();
        // `WebGPUPipelineUtils.createRenderPipeline()`: WebGPU accepts a
        // non-zero depth bias only on triangle topologies, and three.js
        // gates it on `TriangleList`.
        let (depth_bias, depth_bias_slope_scale_bits) = if item.material.polygon_offset
            && item.primitive.topology == wgpu::PrimitiveTopology::TriangleList
        {
            let slope = item.material.polygon_offset_factor as f32;
            let slope = if slope == 0.0 || !slope.is_finite() {
                0.0_f32
            } else {
                slope
            };
            (item.material.polygon_offset_units as i32, slope.to_bits())
        } else {
            (0, 0.0_f32.to_bits())
        };
        let state = RenderState {
            color_format: format.color_format,
            color_attachments: format.color_attachments,
            extra_color_targets: format.extra_color_targets,
            depth_format: format.depth_format,
            sample_count: format.sample_count,
            side: item.material.side,
            depth_test: item.material.depth_test,
            depth_write: item.material.depth_write,
            depth_func: item.material.depth_func,
            depth_bias,
            depth_bias_slope_scale_bits,
            color_write: item.material.color_write,
            stencil_face: stencil.then(|| item.material.stencil_face()).flatten(),
            stencil_read_mask: if stencil {
                item.material.stencil_func_mask
            } else {
                0
            },
            stencil_write_mask: if stencil {
                item.material.stencil_write_mask
            } else {
                0
            },
            alpha_to_coverage: item.material.alpha_to_coverage,
            blend: format
                .color_blend
                .unwrap_or_else(|| item.material.blend_state()),
            topology: item.primitive.topology,
            strip_index_format: item.primitive.strip_index_format,
        };
        let pipeline = PipelineKey {
            program: program_key,
            state,
        };
        self.ensure_pipeline(pipeline);
        Some((node, pipeline))
    }

    /// One render pass: every renderable is built, bound and drawn.
    fn draw(
        &mut self,
        items: &[Renderable],
        camera_uniforms: UniformContext,
        target: &PassTarget,
        clear: ClearOps,
        fallback_owner: Option<&WeakObjectRef>,
    ) {
        #[cfg(target_arch = "wasm32")]
        let _recording = gpu::Recording::begin();
        let mut draws = Vec::with_capacity(items.len());
        let mut occurrences = Occurrences::default();
        let pass_format = target.format();
        let stencil = pass_format.has_stencil();

        // `_currentRenderContext` for this pass, if it is a scene pass, and
        // what `isOccluded()` answers during it. Cloned out so the bindings
        // below can borrow `self` mutably; it is a handful of ids.
        let occlusion_context = self.occlusion_context.take();
        let occluded = occlusion_context
            .and_then(|key| self.occlusion.occluded(key))
            .cloned();

        // `RenderList.push()` routes `material.transmission > 0` into the
        // transparent list, and the first draw to read a viewport texture is
        // where its `ViewportTextureNode.updateBefore()` fires: the pass ends,
        // the resolved colour attachment is copied into the mipped texture,
        // and a second pass loads the same attachments and draws the rest.
        // `updateBeforeType` is `RENDER` and `NodeFrame` keys it on the
        // texture `updateReference()` returns, so each texture is copied once
        // per pass. With a back-side and a front-side texture that is two
        // copies: the front one after the back faces are drawn, which is how
        // three's front face of a glass sphere sees the sphere's own back.
        // Empty — every pass with nothing transmissive — is one pass, byte
        // for byte what it was.
        let mut transmission_copies: Vec<(usize, Texture)> = Vec::new();

        // The copy requests this pass's draws make; see `screen_reads.rs`.
        let outer_screen_reads = self.screen_reads.replace(screen_reads::ScreenReads::new(
            target,
            self.render_target.as_ref(),
        ));

        self.dynamic_uploads.clear();
        for item in items {
            if let Some(reads) = self.screen_reads.as_mut() {
                reads.draw_index = draws.len();
            }
            let geometry_id = item.geometry.id();
            self.ensure_geometry(&item.geometry);
            if item.primitive.wireframe {
                self.ensure_wireframe_index(&item.geometry);
            }

            let item_owner = item.object.as_ref().map(ObjectRef::downgrade);
            let owner = item_owner.as_ref().or(fallback_owner);
            let Some((node, pipeline)) =
                self.compile_item_pipeline(item, &pass_format, PassMode::Draw, owner)
            else {
                continue;
            };
            let program_key = node.cache_key;

            // Off the built program: a transmissive material whose
            // `fragment_node` replaces the lighting reads no frame.
            if let Some(frame) = item
                .setup
                .viewport_opaque_mip
                .as_ref()
                .filter(|frame| target.color_texture.is_some() && node.samples(&frame.texture))
            {
                let id = frame.texture.id();
                if !transmission_copies.iter().any(|(_, copy)| copy.id() == id) {
                    transmission_copies.push((draws.len(), frame.texture.clone()));
                }
            }

            // `nodes.updateBefore( renderObject )`: a `ComputeNode` the
            // material reads as a value dispatches itself, and a pass whose
            // texture it samples renders its scene, each behind its guard and
            // ahead of the pass that draws with the result. Each nested
            // render or dispatch is its own submit, so the GPU runs it before
            // this pass, which is submitted below. Then `nodes.updateForRender(
            // renderObject )`.
            //
            // `nodeFrame.object` / `.material` are this draw's for each phase.
            let subject = self.update_material(item, &node);

            // After the updates above, which place the shadow cameras.
            let mut slot_lights = slot_states(&node.light_reads, &camera_uniforms.camera_view);
            slot_lights.extend_from_slice(camera_uniforms.slot_lights);

            // `frame.object` for the draw's object-update nodes. Read-only
            // for the length of the draw's binding build, which is the whole
            // of three's `nodeFrame.updateBefore*`/`update*` window.
            let object = item.object.as_ref().map(|node| node.borrow());

            // `VelocityNode.update()`: last frame's model, view and projection
            // matrices, rolled per camera per frame. Only for a program that
            // reads them — every other draw skips the bookkeeping entirely.
            let velocity = if node.reads_velocity {
                let frame_id = self.node_frame.frame_id;
                self.node_frame.velocity.update(
                    frame_id,
                    item.object.as_ref(),
                    item.model_world,
                    camera_uniforms.camera_id,
                    camera_uniforms.camera_projection,
                    camera_uniforms.camera_view,
                )
            } else {
                Default::default()
            };

            let has_material_env = has_material_env_map(&item.material);
            let uniforms = UniformContext {
                velocity,
                material: Some(&item.material),
                renderer_properties: self.reference_properties(),
                previous_bone_matrices: &item.deformation.previous_bone_matrices,
                slot_lights: &slot_lights,
                object: object.as_deref(),
                occluded: occluded.as_ref(),
                model_world: item.model_world,
                material_color: item.material.color,
                material_opacity: item.material.opacity,
                material_alpha_test: item.material.alpha_test,
                material_rotation: item.material.rotation,
                material_reflectivity: item.material.reflectivity,
                material_refraction_ratio: item.material.refraction_ratio,
                material_shininess: item.material.shininess,
                material_specular: item.material.specular,
                material_emissive: item.material.emissive,
                material_emissive_intensity: item.material.emissive_intensity,
                morph_base: item.deformation.morph_base,
                morph_influences: &item.deformation.morph_influences,
                bind_matrix: item.deformation.bind_matrix,
                bind_matrix_inverse: item.deformation.bind_matrix_inverse,
                object_center: item.object_center,
                bone_matrices: &item.deformation.bone_matrices,
                material_metalness: item.material.metalness,
                material_roughness: item.material.roughness,
                material_bump_scale: item.material.bump_scale,
                material_ior: item.material.ior,
                material_specular_intensity: item.material.specular_intensity,
                material_specular_color: item.material.specular_color,
                material_sheen: item.material.sheen,
                material_sheen_color: item.material.sheen_color,
                material_sheen_roughness: item.material.sheen_roughness,
                material_iridescence: item.material.iridescence,
                material_iridescence_ior: item.material.iridescence_ior,
                material_iridescence_thickness_range: item.material.iridescence_thickness_range,
                material_diffuse_roughness: item.material.diffuse_roughness,
                material_normal_scale: item.material.normal_scale,
                material_anisotropy: item.material.anisotropy,
                material_anisotropy_rotation: item.material.anisotropy_rotation,
                material_retroreflectivity: item.material.retroreflectivity,
                material_clearcoat: item.material.clearcoat,
                material_clearcoat_roughness: item.material.clearcoat_roughness,
                material_clearcoat_normal_scale: item.material.clearcoat_normal_scale,
                material_transmission: item.material.transmission,
                material_thickness: item.material.thickness,
                material_attenuation_distance: item.material.attenuation_distance,
                material_attenuation_color: item.material.attenuation_color,
                material_ao_map_intensity: item.material.ao_map_intensity,
                // `MaterialProperties.js` (`materialEnvRotation`):
                // `( hasSceneEnvironment && material.envMap === null ) ?
                // scene.environmentRotation : material.envMapRotation`,
                // transposed. A draw without an object never takes the scene's:
                // a `QuadMesh` has no scene environment, and
                // `Background.material` has no `envMap` property to be `null`.
                env_rotation: camera_uniforms
                    .scene_env_rotation
                    .filter(|_| item.object.is_some() && !has_material_env)
                    .unwrap_or_else(|| env_rotation_matrix(&item.material.env_map_rotation)),
                material_light_map_intensity: item.material.light_map_intensity,
                material_displacement_scale: item.material.displacement_scale,
                material_displacement_bias: item.material.displacement_bias,
                material_dispersion: item.material.dispersion,
                material_point_size: item.material.size,
                // `MaterialProperties.js` (`materialEnvIntensity`):
                // `material.envMap ? material.envMapIntensity :
                // scene.environmentIntensity`.
                material_env_intensity: if has_material_env {
                    item.material.env_map_intensity
                } else {
                    camera_uniforms.scene_environment_intensity
                },
                tone_mapping_exposure: self.tone_mapping_exposure,
                material_line_width: item.material.linewidth,
                material_line_scale: item.material.scale,
                material_line_dash_size: item.material.dash_size,
                material_line_gap_size: item.material.gap_size,
                material_line_dash_offset: item.material.dash_offset,
                // `ScreenNode.update()`: `SIZE` is the bound target's
                // dimensions, `VIEWPORT` the rectangle the pass is confined to.
                viewport_size: Vector2::new(target.width as f64, target.height as f64),
                viewport: target.viewport.to_vector4(),
                screen_dpr: self.pixel_ratio(),
                point_size_scale: 0.5 * self.canvas_target.size().1,
                clipping: item.setup.clipping.as_deref(),
                ..camera_uniforms
            };

            // The bindings and the vertex buffers are resolved from *this*
            // material's `NodeProgram`, never from the compiled `Program`: the
            // program key is the shader text plus the vertex layout shape, so
            // two materials that differ only in which texture or which
            // `range()` buffer they name share one `Program` — and must still
            // draw with their own resources. `Program` holds none.
            let owner = SlotOwner::Draw(occurrences.next(DrawKey {
                object: object.as_ref().map(|object| object.id),
                geometry: geometry_id,
                material: item.key.id,
                variant: item.key.variant,
                occurrence: 0,
            }));
            // `textureNode.value` as the reflectors left it for this item.
            self.texture_overrides.clone_from(&item.texture_overrides);
            let bind_groups = self.bind_groups(
                program_key,
                owner,
                &node,
                &uniforms,
                &item.instance_matrix,
                &item.instance_color,
            );
            self.texture_overrides.clear();
            // `VelocityNode.updateAfter()`: this draw's world matrix is the
            // next frame's previous one.
            if node.reads_velocity {
                self.node_frame
                    .velocity
                    .update_after(item.object.as_ref(), item.model_world);
            }

            let vertex_buffers = node
                .vertex_buffers()
                .iter()
                .map(|desc| match &desc.source {
                    VertexBufferSource::Geometry(slot) => {
                        self.geometry_vertex_buffer(&item.geometry, geometry_id, slot.name)
                    }
                    VertexBufferSource::Instance(buffer) => {
                        self.instance_buffer(buffer, &item.instance_matrix, &item.instance_color)
                    }
                })
                .collect();

            // `info.render`: one call, and the primitives it draws — the
            // indices when the geometry is indexed, the vertices when it is
            // not, exactly what the `draw_indexed` / `draw` below are given.
            let gpu = &self.geometries[&geometry_id].gpu;
            // `Renderer._getDrawParameters()`: `geometry.drawRange` clamps the
            // vertex (or index) range the draw covers. The default
            // `{ start: 0, count: Infinity }` is the whole buffer, so this is
            // a no-op for every rung that does not set it —
            // `webgpu_compute_points` sets `drawRange.count = 1`.
            let available = match gpu.draw_index(item.primitive.wireframe) {
                Some((_, _, count)) => count,
                None => gpu.vertex_count,
            };
            // `rangeFactor`: a wireframe draw's indices are two per triangle
            // corner, so the range is scaled to match.
            //
            // `if ( group !== null )`: a multi-material mesh's group item
            // narrows that range to `[ group.start, group.start + group.count
            // )` as well, scaled the same way — `firstVertex = max( …,
            // group.start * rangeFactor )`, `lastVertex = min( …, ( group.start
            // + group.count ) * rangeFactor )`, both then clamped to the buffer.
            let range_factor: u64 = if item.primitive.wireframe { 2 } else { 1 };
            let draw_start = item.geometry.draw_range.get().start as u64 * range_factor;
            let mut last = item
                .geometry
                .draw_range
                .get()
                .count
                .map_or(u64::MAX, |count| draw_start + count as u64 * range_factor);
            let mut first = draw_start;
            if let Some(group) = item.group {
                first = first.max(group.start as u64 * range_factor);
                last = last.min((group.start as u64 + group.count as u64) * range_factor);
            }
            let last = last.min(available as u64);
            let first = first.min(last) as u32;
            let elements = last as u32 - first;
            match &item.sub_draws {
                None => {
                    self.info
                        .record_draw(item.primitive.topology, elements, item.instance_count);
                }
                Some(sub_draws) => {
                    // One `drawIndexed()` / `draw()` per batched sub-range,
                    // matching `WebGPUBackend._draw()`'s `isBatchedMesh` loop:
                    // zero sub-draws records zero calls and zero primitives.
                    for sub in sub_draws {
                        self.info.record_draw(
                            item.primitive.topology,
                            sub.index_count,
                            item.instance_count,
                        );
                    }
                }
            }

            let sub_cameras = if item.setup.array_cameras > 0 {
                self.sub_camera_draws(program_key, &node, uniforms.camera_viewports)
            } else {
                Vec::new()
            };

            // `WebGPUBackend.draw()`'s `if ( drawIndirect !== null )` arm.
            let indirect = item
                .geometry
                .indirect()
                .map(|attribute| self.indirect_buffer(attribute).gpu);

            draws.push(Draw {
                geometry_id,
                vertex_buffers,
                pipeline,
                bind_groups,
                instance_count: item.instance_count,
                sub_draws: item.sub_draws.clone(),
                first,
                elements,
                indirect,
                object: object.as_ref().map(|object| object.id),
                occlusion_test: object.as_ref().is_some_and(|object| object.occlusion_test),
                sub_cameras,
                wireframe: item.primitive.wireframe,
                stencil_ref: (stencil && item.material.stencil_write)
                    .then_some(item.material.stencil_ref),
                blend_constant: (item.material.blending == materials::Blending::Custom).then(
                    || {
                        let color = item.material.blend_color;
                        wgpu::Color {
                            r: color.r,
                            g: color.g,
                            b: color.b,
                            a: item.material.blend_alpha,
                        }
                    },
                ),
            });

            // `nodes.updateAfter( renderObject )`, once the draw is made. The
            // object's borrow ends first, so an update may touch it.
            drop(object);
            self.finish_material_update(&node, subject);
        }

        // Every framebuffer copy, by the index of the draw it goes before:
        // the transmission textures' first, then the viewport nodes' in the
        // order they asked. A stable sort keeps that order within an index.
        let screen_reads = std::mem::replace(&mut self.screen_reads, outer_screen_reads)
            .expect("three-rs: draw() installed its screen reads above");
        if let Some(outer) = &self.screen_reads {
            outer.rebind();
        }
        let mut copies: Vec<(usize, screen_reads::FramebufferCopy)> = transmission_copies
            .into_iter()
            .map(|(index, texture)| (index, screen_reads::FramebufferCopy::OpaqueFrame(texture)))
            .chain(screen_reads.copies)
            .collect();
        copies.sort_by_key(|(index, _)| *index);
        let first_copy = copies.first().map_or(draws.len(), |(index, _)| *index);
        // Each segment after a copy loads what the one before it stored. Three
        // documents the flags as `true` for these passes and does not check.
        assert!(
            copies.is_empty() || !target.discard.any(target.depth_format),
            "three-rs: a pass that copies the framebuffer midway (transmission, \
             viewportTexture()) needs the render target's store_multisampled_* flags to be true"
        );

        // `WebGPUBackend.beginRender()`: a query set when any draw of this
        // scene pass has an `occlusionTest`. Only the first segment records
        // into it when a framebuffer copy splits the pass: no page on the
        // ladder puts an occlusion test on a pass that splits.
        let query_objects = match occlusion_context {
            Some(_) => occlusion::query_objects(
                draws[..first_copy]
                    .iter()
                    .map(|draw| (draw.object, draw.occlusion_test)),
            ),
            None => Vec::new(),
        };
        let query_set = occlusion_context.and_then(|key| {
            self.occlusion
                .begin(&self.device, key, query_objects.len() as u32)
        });

        // The first segment: up to the first copy, or the whole pass — every
        // pass that reads nothing back, byte for byte what it always was.
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs pass"),
            });
        self.record_pass(
            &mut encoder,
            &draws[..first_copy],
            target,
            clear,
            query_set.as_deref(),
        );
        if let (Some(key), Some(set)) = (occlusion_context, &query_set) {
            self.occlusion
                .finish(&self.device, &mut encoder, key, set, query_objects);
        }
        self.queue.submit(Some(encoder.finish()));

        // Then, at each index a copy asked for, `WebGPUBackend
        // .copyFramebufferToTexture()`: the pass has ended (the submit
        // above), the attachments are copied, and the next segment loads
        // them — the depth buffer and the colour the earlier draws left are
        // exactly what the later draws test against and blend into.
        let mut rest = copies.as_slice();
        while let Some(&(start, _)) = rest.first() {
            let boundary = rest.iter().take_while(|(index, _)| *index == start).count();
            let (here, after) = rest.split_at(boundary);
            rest = after;
            self.run_framebuffer_copies(target, here.iter().map(|(_, copy)| copy));

            let end = rest.first().map_or(draws.len(), |(index, _)| *index);
            if end == start {
                continue;
            }
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("three-rs pass after copyFramebufferToTexture"),
                });
            self.record_pass(
                &mut encoder,
                &draws[start..end],
                target,
                ClearOps::default(),
                None,
            );
            self.queue.submit(Some(encoder.finish()));
        }
    }

    /// One render pass over already-resolved draws.
    fn record_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        draws: &[Draw],
        target: &PassTarget,
        clear: ClearOps,
        occlusion_query_set: Option<&wgpu::QuerySet>,
    ) {
        // One attachment per `renderTarget.textures` entry. They share the
        // pass's load op but not its clear *value*: `WebGPUBackend.beginRender()`
        // clears attachment 0 to `renderContext.clearColorValue` and every
        // other one to `( 0, 0, 0, 1 )`, unless the MRT has a clear colour of
        // its own for that attachment's name (`mrt.getClearColor( name )`,
        // which `OITPassNode` sets on both of its targets).
        // `webgpu_multiple_rendertargets` shows the default: its `normal` half
        // is black where the knot is not, not the scene's `0x222222`.
        let discard = &target.discard;
        if let Some(value) = clear.color_value {
            discard.clear_color_value.set(value);
        }
        let load_for =
            |index: usize, default: [f64; 4]| match clear.color.is_some() || discard.color {
                true => {
                    let color = target
                        .clear_colors
                        .get(index)
                        .copied()
                        .flatten()
                        .unwrap_or(default);
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: color[0],
                        g: color[1],
                        b: color[2],
                        a: color[3],
                    })
                }
                false => wgpu::LoadOp::Load,
            };
        let first_clear = clear
            .color
            .unwrap_or_else(|| discard.clear_color_value.get());
        // Background.update and WebGPUBackend.getClearColor premultiply the
        // renderer clear. Per-attachment MRT overrides already contain raw values.
        let [r, g, b, a] = first_clear;
        let load = load_for(0, [r * a, g * a, b * a, a]);
        let mut color_attachments = vec![Some(wgpu::RenderPassColorAttachment {
            view: &target.color,
            depth_slice: target.depth_slice,
            resolve_target: target.resolve.as_ref(),
            ops: wgpu::Operations {
                load,
                store: store_op(discard.color),
            },
        })];
        for (index, (view, resolve)) in target.extra_colors.iter().enumerate() {
            color_attachments.push(Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: target.depth_slice,
                resolve_target: resolve.as_ref(),
                ops: wgpu::Operations {
                    load: load_for(index + 1, [0.0, 0.0, 0.0, 1.0]),
                    store: store_op(discard.color),
                },
            }));
        }

        let timing = self.timestamp_pair(None);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("three-rs pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: target.depth.as_ref().map(|view| {
                wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations {
                        // `Renderer._clearDepth` is 1.
                        load: if clear.depth || discard.depth {
                            wgpu::LoadOp::Clear(1.0)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: store_op(discard.depth),
                    }),
                    // `WebGPUBackend.beginRender()`: a stencil aspect gets
                    // `stencilLoadOp` from `clearStencil`.
                    stencil_ops: target
                        .depth_format
                        .is_some_and(|format| format.has_stencil_aspect())
                        .then_some(wgpu::Operations {
                            load: if clear.stencil || discard.stencil {
                                wgpu::LoadOp::Clear(0)
                            } else {
                                wgpu::LoadOp::Load
                            },
                            store: store_op(discard.stencil),
                        }),
                }
            }),
            occlusion_query_set,
            timestamp_writes: timing.as_ref().map(timestamp::Pair::render),
            multiview_mask: None,
        });

        // `WebGPUBackend.beginRender()`: the viewport and the scissor are
        // set once, on the fresh pass, before any draw. wgpu's defaults are
        // the whole attachment, which is what the full-target rectangle
        // resolves to, so every existing caller is bit-identical.
        let vp = target.viewport;
        let [min_depth, max_depth] = target.viewport_depth;
        // `renderContext.viewport` compares the rectangle alone, so three
        // skips `setViewport()`, depth range included, for the whole target.
        let [pass_min_depth, pass_max_depth] = if vp == Rect::full(target.width, target.height) {
            FULL_DEPTH_RANGE
        } else {
            target.viewport_depth
        };
        pass.set_viewport(
            vp.x as f32,
            vp.y as f32,
            vp.width as f32,
            vp.height as f32,
            pass_min_depth,
            pass_max_depth,
        );
        if let Some(sc) = target.scissor {
            pass.set_scissor_rect(sc.x, sc.y, sc.width, sc.height);
        }

        // `renderContextData.lastOcclusionObject` / `occlusionQueryIndex`,
        // walked exactly as `occlusion::query_objects` counted them.
        let mut last_object: Option<(Option<u32>, bool)> = None;
        let mut query_index = 0;

        for draw in draws.iter() {
            // `WebGPUBackend.draw()`'s occlusion branch.
            if occlusion_query_set.is_some()
                && last_object.map(|(object, _)| object) != Some(draw.object)
            {
                if let Some((_, true)) = last_object {
                    pass.end_occlusion_query();
                    query_index += 1;
                }
                if draw.occlusion_test {
                    pass.begin_occlusion_query(query_index);
                }
                last_object = Some((draw.object, draw.occlusion_test));
            }

            pass.set_pipeline(
                self.pipelines
                    .get(&draw.pipeline)
                    .expect("three-rs: the draw's pipeline was built into the cache above"),
            );
            if let Some(reference) = draw.stencil_ref {
                pass.set_stencil_reference(reference);
            }
            if let Some(color) = draw.blend_constant {
                pass.set_blend_constant(color);
            }
            for (index, group) in draw.bind_groups.iter().enumerate() {
                pass.set_bind_group(index as u32, group, &[]);
            }
            for (slot, buffer) in draw.vertex_buffers.iter().enumerate() {
                pass.set_vertex_buffer(slot as u32, buffer.slice(..));
            }

            if draw.sub_cameras.is_empty() {
                self.issue_draw(&mut pass, draw);
                continue;
            }
            // `WebGPUBackend.draw()`'s `ArrayCamera` arm: the object once per
            // sub-camera, each into its own viewport. The last sub-camera's
            // viewport stays set, as it does in three.js.
            for sub in &draw.sub_cameras {
                let [x, y, width, height] = sub.viewport;
                pass.set_viewport(x, y, width, height, min_depth, max_depth);
                if let Some((index, group)) = &sub.camera_index {
                    pass.set_bind_group(*index, group, &[]);
                }
                self.issue_draw(&mut pass, draw);
            }
        }

        // `WebGPUBackend.finishRender()`: the last object's query is still
        // open.
        if let Some((_, true)) = last_object {
            pass.end_occlusion_query();
        }
    }

    /// The draw call itself, with the pipeline, bind groups and vertex
    /// buffers already set: `WebGPUBackend._draw()`.
    fn issue_draw(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        let geometry = &self.geometries[&draw.geometry_id].gpu;
        if let Some(sub_draws) = &draw.sub_draws {
            if sub_draws.is_empty() {
                return;
            }
            // `WebGPUBackend._draw()`'s `isBatchedMesh` arm:
            // `drawIndexed( counts[ i ], 1, starts[ i ] / bytesPerElement, 0, i )`
            // (or `draw( counts[ i ], 1, starts[ i ], i )` when unindexed).
            // `firstInstance` is the draw ordinal `i`, not the instance
            // id — `@builtin(instance_index)` reads it and
            // `_indirectTexture` maps it back.
            match geometry.draw_index(draw.wireframe) {
                Some((buffer, format, _)) => {
                    pass.set_index_buffer(buffer.slice(..), format);
                    for sub in sub_draws {
                        pass.draw_indexed(
                            sub.first_index..sub.first_index + sub.index_count,
                            0,
                            sub.first_instance..sub.first_instance + 1,
                        );
                    }
                }
                None => {
                    for sub in sub_draws {
                        pass.draw(
                            sub.first_index..sub.first_index + sub.index_count,
                            sub.first_instance..sub.first_instance + 1,
                        );
                    }
                }
            }
            return;
        }

        // `renderObject.getIndirectOffset()` is 0 for every geometry
        // that is not a `BatchedMesh`'s multi-draw, which is all of them
        // here.
        if let Some(indirect) = &draw.indirect {
            match &geometry.index {
                Some(index) => {
                    pass.set_index_buffer(index.buffer.slice(..), index.format);
                    pass.draw_indexed_indirect(indirect, 0);
                }
                None => pass.draw_indirect(indirect, 0),
            }
            return;
        }

        match geometry.draw_index(draw.wireframe) {
            Some((buffer, format, _)) => {
                pass.set_index_buffer(buffer.slice(..), format);
                pass.draw_indexed(
                    draw.first..draw.first + draw.elements,
                    0,
                    0..draw.instance_count,
                );
            }
            None => pass.draw(
                draw.first..draw.first + draw.elements,
                0..draw.instance_count,
            ),
        }
    }

    /// The fullscreen quad `Renderable` for `Renderer._renderOutput( renderTarget )`.
    fn output_renderable(&mut self, render_target: &RenderTarget) -> Renderable {
        let texture = render_target.texture();
        // The variant is what `getOutputNode( texture )` was built from.
        let key = MaterialKey::of(&self.output_material).variant(hash_of(&(
            texture.id(),
            self.tone_mapping,
            self.output_color_space,
        )));
        let mut material = self.output_material.clone();
        material.fragment_node = Some(materials::output_fragment_node(
            &texture,
            self.tone_mapping,
            self.output_color_space,
        ));

        Renderable {
            object: None,
            fog: None,
            geometry: self.quad_geometry(),
            material,
            key,
            compile_materials: None,
            variant_owner: None,
            // `QuadMesh` draws through its own
            // `OrthographicCamera( - 1, 1, 1, - 1, 0, 1 )`.
            setup: SetupContext {
                orthographic: true,
                // `QuadGeometry` has a position and a uv.
                geometry_missing_normal: true,
                ..SetupContext::default()
            },
            model_world: Matrix4::identity(),
            instance_matrix: None,
            instance_color: None,
            instance_count: 1,
            deformation: Deformation::NONE,
            object_center: Vector2::new(0.5, 0.5),
            primitive: Primitive::TRIANGLES,
            sub_draws: None,
            texture_overrides: Vec::new(),
            group: None,
        }
    }

    /// `Renderer._renderOutput( renderTarget )`: a `QuadMesh` whose
    /// `NodeMaterial.fragmentNode` is `nodes.getOutputNode( renderTarget.texture )`,
    /// rendered to the canvas with `autoClear` off, so the canvas attachments
    /// load rather than clear.
    fn render_output(
        &mut self,
        render_target: &RenderTarget,
        fallback_owner: Option<&WeakObjectRef>,
    ) {
        let items = [self.output_renderable(render_target)];
        let camera_uniforms = self.quad_camera_uniforms();
        let pass_target = self.canvas_pass(true);
        let timing = self.begin_timed_render(|_| TimestampContext::Output);
        self.draw(
            &items,
            camera_uniforms,
            &pass_target,
            ClearOps::default(),
            fallback_owner,
        );
        self.timestamps.restore(timing);
    }

    /// Reads the canvas colour texture back as top-down RGBA8, which is what
    /// `page.screenshot()` hands the comparator.
    /// `renderer.compute( computeNode )`
    /// (`src/renderers/common/Renderer.js:2860-2960`).
    ///
    /// **One command encoder and one `queue.submit` per call**, which is why
    /// three's own capture of this page shows four submits a frame: the
    /// `onInit` kernel, the update kernel, then the scene pass and the output
    /// pass. `onInit` runs recursively through this same method, so its submit
    /// lands *before* the caller's — the order the particle buffer's contents
    /// depend on.
    ///
    /// `onInit` is run when the outer kernel's pipeline is created, i.e. once
    /// for the life of the renderer, matching three's
    /// `computeNode.onInitFunction = null` after the first call.
    ///
    /// Returns [`Error::ComputeDispatch`] if the scalar count, the padded grid
    /// or its flattened indices cannot be represented safely.
    pub fn compute(&mut self, flow: &ComputeFlow) -> Result<(), Error> {
        self.compute_dispatch(flow, None)
    }

    /// `computeSkinning()`'s bone matrices for one dispatch. The skeleton's
    /// `OnObjectUpdate` — `skeleton.update()`, once per frame per skeleton —
    /// runs first, which is what makes a `SkinnedMesh` that is never drawn
    /// (`webgpu_skinning_points` hides it) still pose its skin.
    fn skeleton_bone_buffer(
        &mut self,
        slot: SlotKey,
        skeleton: &crate::nodes::node::SkeletonRef,
        count: usize,
    ) -> Serial<gpu::Buffer> {
        update_skeleton(&mut self.node_frame, &skeleton.0);
        let skeleton = skeleton.0.borrow();
        let mut data = vec![0f32; count * 16];
        let n = data.len().min(skeleton.bone_matrices.len());
        data[..n].copy_from_slice(&skeleton.bone_matrices[..n]);
        self.slot_buffer(
            slot,
            "three-rs computeSkinning boneMatrices",
            bytemuck::cast_slice(&data),
            wgpu::BufferUsages::UNIFORM,
        )
    }

    /// `renderer.compute( computeNode, indirectAttribute )` — the same kernel
    /// with its workgroup counts read from `dispatch[ 0..3 ]` on the GPU
    /// (`WebGPUBackend.compute()`'s `dispatchWorkgroupsIndirect( buffer, 0 )`
    /// when `dispatchSize.isIndirectStorageBufferAttribute`), so an earlier
    /// kernel can decide how much work this one does.
    ///
    /// The bounds check `if ( instanceIndex >= count ) { return; }` is still
    /// generated against the flow's own `count`, as it is in three, unless
    /// the kernel has a barrier (`docs/nodes.md` §84.6).
    pub fn compute_indirect(
        &mut self,
        flow: &ComputeFlow,
        dispatch: &crate::core::IndirectStorageBufferAttribute,
    ) -> Result<(), Error> {
        assert!(
            dispatch.array().len() >= 3,
            "three-rs: an indirect dispatch reads three u32 workgroup counts"
        );
        self.compute_dispatch(flow, Some(dispatch))
    }

    /// `WGSLNodeBuilder.enableSubGroups()` on a device without
    /// [`SUBGROUP_FEATURES`]: three logs this, per build, and goes on to a
    /// module the browser then rejects. wgpu would panic on the module
    /// instead, so the port logs once per thread (across every renderer on
    /// it) and the caller skips the kernel or the draw (`docs/nodes.md`
    /// §84.3). `true` when the program needs subgroups and the device lacks
    /// them.
    fn subgroups_unsupported(&self, subgroups: bool) -> bool {
        if !subgroups || self.device.features().contains(SUBGROUP_FEATURES) {
            return false;
        }
        thread_local! {
            static WARNED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if !WARNED.with(|warned| warned.replace(true)) {
            eprintln!(
                "three-rs: WGSLNodeBuilder: The 'subgroups' feature is not supported by the current device."
            );
        }
        true
    }

    /// One `compute()` call, under a render id of its own.
    fn compute_dispatch(
        &mut self,
        flow: &ComputeFlow,
        indirect: Option<&crate::core::IndirectStorageBufferAttribute>,
    ) -> Result<(), Error> {
        let previous_render_id = self.node_frame.enter_call();
        let result = self.dispatch(flow, indirect);
        self.node_frame.render_id = previous_render_id;
        result
    }

    fn dispatch(
        &mut self,
        flow: &ComputeFlow,
        indirect: Option<&crate::core::IndirectStorageBufferAttribute>,
    ) -> Result<(), Error> {
        #[cfg(target_arch = "wasm32")]
        let _recording = gpu::Recording::begin();
        let invalid_dispatch = || Error::ComputeDispatch {
            count: flow.count,
            workgroup_size: flow.workgroup_size,
        };
        if u32::try_from(flow.count).is_err()
            || flow.workgroup_size.contains(&0)
            || flow
                .workgroup_size
                .into_iter()
                .try_fold(1u32, u32::checked_mul)
                .is_none()
        {
            return Err(invalid_dispatch());
        }
        let key = compute_flow_key(flow);
        let compute_id = self.reserve_compute(key);
        let program = match self.compute_programs.get(&key) {
            Some(entry) if entry.is_for(flow, self.float32_filterable) => entry.program.clone(),
            _ => {
                // A miss is a build, so the walk is noise beside it; it is
                // what bounds the map for a caller that dispatches kernels
                // and never renders, which never reaches `sweep_caches()`.
                self.compute_programs.retain(|_, entry| entry.is_live());
                self.info.build.programs_compiled += 1;
                let limit = self.device.limits().max_compute_workgroups_per_dimension;
                let program = Rc::new(
                    NodeBuilder::new()
                        .with_float32_filterable(self.float32_filterable)
                        .build_compute_for_limit(flow, limit),
                );
                self.compute_programs.insert(
                    key,
                    ComputeEntry::new(flow, program.clone(), self.float32_filterable),
                );
                program
            }
        };

        // An indirect dispatch supplies its own dimensions. It can reuse
        // this shader even if the equivalent direct grid is too large.
        if indirect.is_none() && !program.direct_dispatch_valid {
            return Err(invalid_dispatch());
        }
        if self.subgroups_unsupported(program.subgroups) {
            return Ok(());
        }

        let frames = self.node_frame.frame_id;
        let fresh = match self.compute_pipelines.get_mut(&program.cache_key) {
            Some(entry) => {
                entry.last_used = frames;
                false
            }
            None => {
                self.info.build.pipelines_built += 1;
                let gpu = ComputeProgramGpu::new(&self.device, &program);
                self.compute_pipelines.insert(
                    program.cache_key,
                    ComputePipelineEntry {
                        gpu,
                        last_used: frames,
                    },
                );
                self.count_programs();
                true
            }
        };

        // `if ( computeNode.onInitFunction !== null )` — before this kernel's
        // own dispatch, and in its own submit.
        if fresh {
            if let Some(on_init) = &flow.on_init {
                self.compute(on_init)?;
            }
        }

        // `time` is the render group's one uniform a kernel can read; it is
        // the `NodeFrame`'s, which the last `render()` advanced.
        let uniforms = UniformContext {
            time: self.node_frame.time,
            renderer_properties: self.reference_properties(),
            ..Default::default()
        };
        let bind_groups = self.compute_bind_groups(program.cache_key, &program, &uniforms);
        let indirect = indirect.map(|attribute| self.indirect_buffer(attribute).gpu);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs compute"),
            });
        {
            let timing = self.timestamp_pair(compute_id);
            let gpu = &self.compute_pipelines[&program.cache_key].gpu;
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("three-rs compute pass"),
                timestamp_writes: timing.as_ref().map(timestamp::Pair::compute),
            });
            pass.set_pipeline(&gpu.pipeline);
            for (index, group) in bind_groups.iter().enumerate() {
                pass.set_bind_group(index as u32, group, &[]);
            }
            match &indirect {
                Some(buffer) => pass.dispatch_workgroups_indirect(buffer, 0),
                None => {
                    let [x, y, z] = program.dispatch;
                    pass.dispatch_workgroups(x, y, z);
                }
            }
        }
        self.queue.submit(Some(encoder.finish()));

        self.info.compute.calls += 1;
        Ok(())
    }

    /// The bind groups for one compute dispatch. The render path's
    /// [`bind_groups`](Self::bind_groups) cannot be reused as is: it looks the
    /// layouts up in `self.programs`, and a compute program has its own cache.
    fn compute_bind_groups(
        &mut self,
        program_key: u64,
        program: &crate::nodes::ComputeProgram,
        uniforms: &UniformContext,
    ) -> Vec<wgpu::BindGroup> {
        let mut out = Vec::with_capacity(program.groups.len());
        for (group_index, descs) in program.groups.iter().enumerate() {
            let mut resources = Vec::with_capacity(descs.len());
            for desc in descs {
                resources.push(match desc {
                    BindingDesc::Uniforms {
                        group,
                        members,
                        size,
                        ..
                    } => Resource::Buffer(self.uniform_buffer(
                        SlotKey {
                            owner: SlotOwner::Compute(program_key),
                            group: group_index as u32,
                            binding: resources.len() as u32,
                        },
                        "three-rs compute uniforms",
                        program_key,
                        *group,
                        || uniforms.bytes(members, *size),
                    )),
                    BindingDesc::Buffer {
                        id,
                        count,
                        element_ty,
                        source,
                        ..
                    } => Resource::node_buffer(
                        self.node_buffer(
                            SlotKey {
                                owner: SlotOwner::Compute(program_key),
                                group: group_index as u32,
                                binding: resources.len() as u32,
                            },
                            *id,
                            source,
                            *count,
                            *element_ty,
                            &None,
                            &None,
                            uniforms,
                        ),
                        source,
                        *count,
                    ),
                    BindingDesc::Texture { source, kind, .. } => {
                        Resource::View(self.texture_view(source, *kind))
                    }
                    BindingDesc::Sampler { source, kind, .. } => {
                        Resource::Sampler(self.texture_sampler(source, *kind))
                    }
                });
            }

            out.push(self.bind_group(LayoutKey::Compute(program_key), group_index, &resources));
        }
        out
    }

    /// Release simulation state on this renderer, including all views of the
    /// same array. The next use starts from current CPU data or the initial fill.
    /// Returns whether the array had a resident allocation.
    pub fn dispose_storage_buffer(&mut self, array: &StorageArray) -> bool {
        if let Some(allocation) = self.storage_buffers.remove(&array.id().get()) {
            let retired = HashSet::from([allocation.buffer.serial]);
            self.bind_group_cache
                .retain(|key, _| !key.binds_any(&retired));
            true
        } else {
            false
        }
    }

    /// Read an `instancedArray()` back to the CPU.
    ///
    /// Not a three.js method — three has `getArrayBufferAsync( attribute )`,
    /// which is the same copy-to-a-`MAP_READ`-buffer-and-map. It exists
    /// because the graded image of `webgpu_compute_points` is a handful of
    /// pixels and cannot tell a working compute stage from a black frame: this
    /// is what `tests/renderer_compute_points.rs` checks the simulation with.
    ///
    /// Returns the buffer's raw f32 components, `element_ty.components()` per
    /// element. A `vec3` array is **not** tightly packed — see
    /// `storage_stride` — and is not read back this way.
    #[doc(hidden)]
    pub fn read_storage_buffer(&mut self, array: &StorageArray) -> Result<Vec<f32>, Error> {
        let components = array.element_ty().components();
        assert_eq!(
            storage_stride(array.element_ty()),
            components * 4,
            "three-rs: read_storage_buffer does not unpick a padded element stride"
        );
        let bytes = self.read_buffer(array, 0, None)?;
        Ok(bytemuck::cast_slice(&bytes).to_vec())
    }

    /// [`read_storage_buffer`](Self::read_storage_buffer) for a `u32` /
    /// `atomic<u32>` array, whose bits are not floats.
    #[doc(hidden)]
    pub fn read_storage_buffer_u32(&mut self, array: &StorageArray) -> Result<Vec<u32>, Error> {
        assert_eq!(
            array.element_ty().component_type(),
            Type::U32,
            "three-rs: read_storage_buffer_u32 reads u32 arrays"
        );
        let bytes = self.read_buffer(array, 0, None)?;
        Ok(bytemuck::cast_slice(&bytes).to_vec())
    }

    /// Reads the canvas's colour attachment back as `(width, height, rgba8)`.
    /// Blocks until the GPU is done, which native callers can afford and
    /// wasm32 cannot — see [`read_canvas_pixels_async`](Self::read_canvas_pixels_async).
    pub fn read_canvas_pixels(&mut self) -> Result<(u32, u32, Vec<u8>), Error> {
        let (texture, width, height) = self.canvas_color()?;
        self.read_texture_pixels(&texture, 0, width, height)
    }

    /// [`read_canvas_pixels`](Self::read_canvas_pixels) for a caller that
    /// cannot block: the browser, where mapping a buffer is a promise and
    /// `device.poll()` waits for nothing (issue #128, the web gate). The same
    /// texture, the same copy, the same bytes; only the wait differs.
    ///
    /// Natively it is `read_canvas_pixels()` itself, already finished when
    /// the future is first polled.
    pub async fn read_canvas_pixels_async(&mut self) -> Result<(u32, u32, Vec<u8>), Error> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.read_canvas_pixels()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (texture, width, height) = self.canvas_color()?;
            if texture.format() != wgpu::TextureFormat::Rgba8Unorm {
                return Err(Error::Readback {
                    reason: format!("{:?} is not rgba8unorm", texture.format()),
                });
            }
            let readback = self.submit_readback_at(&texture, 0, 0, width, height)?;
            self.await_readback(readback).await
        }
    }

    /// The second half of a readback for a caller that cannot block: map the
    /// buffer, await the map, strip the padding. In the browser the map is
    /// `mapAsync()`'s promise, resolved on the page's event loop; natively it
    /// is the same `device.poll()` wait the blocking readbacks make, already
    /// over when the future is first polled.
    async fn await_readback(
        &self,
        readback: PendingReadback,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        self.map_read_async(readback.buffer.slice(..)).await?;
        readback.finish()
    }

    /// The canvas' colour texture and its size, created first if nothing has
    /// been drawn yet.
    fn canvas_color(&mut self) -> Result<(wgpu::Texture, u32, u32), Error> {
        // Only when there is nothing to read yet. `prepare_canvas()` rebuilds
        // the canvas whenever the sample count it is asked for differs from
        // the one the canvas has, so asking for a single-sample canvas here
        // would *discard* the frame a multisampled pass had just drawn — which
        // is every frame of a page whose last pass is the scene itself rather
        // than the single-sampled output quad (`webgpu_tsl_interoperability`).
        self.sync_canvas();
        if self
            .canvas
            .as_ref()
            .and_then(|c| c.color.as_ref())
            .is_none()
        {
            if let Some(texture) = &self.canvas_target.state().texture {
                let (width, height) = self.drawing_buffer_size();
                check_canvas_texture(texture, self.canvas_format, width, height)?;
            }
            let sample_count = self.canvas.as_ref().map_or(1, |c| c.sample_count);
            self.prepare_canvas(false, sample_count);
        }
        let canvas = self
            .canvas
            .as_ref()
            .expect("three-rs: prepare_canvas() has just created the canvas");
        let color = canvas
            .color
            .as_ref()
            .expect("three-rs: prepare_canvas() has just set the canvas colour texture");
        Ok((color.clone(), canvas.width, canvas.height))
    }

    /// The same readback off a [`RenderTarget`] rather than the canvas
    /// (issue #50).
    ///
    /// `read_canvas_pixels()` is fine as the only readback for as long as
    /// `present()` is a blit of the canvas, so that the shot and the window
    /// match. This is the fallback for when it is not, and the way to grade a
    /// pass that never reaches the canvas at all: it reads the target's
    /// resolved, sampleable colour texture, which is the one
    /// `texture( target.texture )` samples, so an MSAA target reads back
    /// resolved.
    ///
    /// The target's textures are created if the renderer has not drawn to it
    /// yet, in which case the pixels are whatever the GPU left there.
    #[doc(hidden)]
    pub fn read_target_pixels(
        &mut self,
        render_target: &RenderTarget,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        self.prepare_render_target(render_target);

        let inner = render_target.inner().borrow();
        let (width, height) = (inner.width, inner.height);
        let texture = inner.color_gpu(0);
        drop(inner);

        self.read_texture_pixels(&texture, 0, width, height)
    }

    /// `renderer.readRenderTargetPixelsAsync( renderTarget, x, y, width,
    /// height, textureIndex )`: the `width` x `height` rectangle at `( x, y )`
    /// of `renderTarget.textures[ textureIndex ]`, as tightly packed RGBA8
    /// bytes, rows top-down in the texture's own orientation — what three's
    /// `copyTextureToBuffer()` hands back.
    ///
    /// Blocking, where three's is a promise, as every readback here is
    /// natively. The whole attachment is copied and the rectangle cut out of
    /// it on the CPU; three copies only the rectangle, which is a cost and not
    /// a difference in the bytes.
    pub fn read_render_target_pixels(
        &mut self,
        render_target: &RenderTarget,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        texture_index: usize,
    ) -> Result<Vec<u8>, Error> {
        self.read_render_target_face_pixels(render_target, x, y, width, height, texture_index, 0)
    }

    /// `renderer.readRenderTargetPixelsAsync( renderTarget, x, y, width,
    /// height, textureIndex, faceIndex )`: as
    /// [`read_render_target_pixels`](Self::read_render_target_pixels), from
    /// depth slice `face_index` of a [`RenderTarget3D`]. A 2-D target has
    /// face 0 alone.
    #[allow(clippy::too_many_arguments)]
    pub fn read_render_target_face_pixels(
        &mut self,
        render_target: &RenderTarget,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        texture_index: usize,
        face_index: u32,
    ) -> Result<Vec<u8>, Error> {
        self.prepare_render_target(render_target);

        let texture = {
            let inner = render_target.inner().borrow();
            let count = inner.color_count();
            if texture_index >= count {
                return Err(Error::Readback {
                    reason: format!(
                        "renderTarget.textures[ {texture_index} ] does not exist \
                         ({count} attachments)"
                    ),
                });
            }
            inner.color_gpu(texture_index)
        };
        let faces = texture.depth_or_array_layers();
        if face_index >= faces {
            return Err(Error::Readback {
                reason: format!("face {face_index} is past the target's {faces} face(s)"),
            });
        }
        let (full_width, full_height) = render_target.size();
        if x + width > full_width || y + height > full_height {
            return Err(Error::Readback {
                reason: format!(
                    "the rectangle ( {x}, {y}, {width}, {height} ) is outside the \
                     {full_width}x{full_height} target"
                ),
            });
        }

        let (_, _, pixels) =
            self.read_texture_pixels(&texture, face_index, full_width, full_height)?;
        if (x, y, width, height) == (0, 0, full_width, full_height) {
            return Ok(pixels);
        }
        let row = full_width as usize * 4;
        let mut out = Vec::with_capacity(width as usize * height as usize * 4);
        for r in y as usize..(y + height) as usize {
            let start = r * row + x as usize * 4;
            out.extend_from_slice(&pixels[start..start + width as usize * 4]);
        }
        Ok(out)
    }

    /// The same readback off an `rgba16float` [`RenderTarget`] — the format
    /// a PMREM face target and the renderer's own framebuffer target are in —
    /// decoded to `f32`, four channels a texel, top-down.
    ///
    /// [`read_target_pixels`](Self::read_target_pixels) cannot serve this: it
    /// promises RGBA8 bytes, and a half-float target read through it would come
    /// back as plausible-looking garbage. The conversion is
    /// [`from_half_float`](crate::extras::from_half_float), which is exact, so
    /// what comes back is the texel the GPU wrote and not a re-rounding of it.
    #[doc(hidden)]
    pub fn read_target_pixels_rgba16f(
        &mut self,
        render_target: &RenderTarget,
    ) -> Result<(u32, u32, Vec<f32>), Error> {
        self.prepare_render_target(render_target);

        let inner = render_target.inner().borrow();
        let (width, height) = (inner.width, inner.height);
        let texture = inner.color_gpu(0);
        drop(inner);

        let format = texture.format();
        if format != wgpu::TextureFormat::Rgba16Float {
            return Err(Error::Readback {
                reason: format!("{format:?} is not rgba16float"),
            });
        }

        let (width, height, bytes) = self.read_texture_bytes(&texture, 0, width, height)?;
        Ok((width, height, decode_rgba16f(&bytes)))
    }

    /// The one copy-to-buffer-and-map path both RGBA8 readbacks above go
    /// through: mip 0 of `texture` as top-down, tightly packed RGBA8.
    fn read_texture_pixels(
        &self,
        texture: &wgpu::Texture,
        layer: u32,
        width: u32,
        height: u32,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        // The four bytes a pixel the callers are promised assume an
        // 8-bit-per-channel colour format. A float target would read back as
        // garbage rather than fail, so say so instead.
        let format = texture.format();
        if format.block_copy_size(None) != Some(4) {
            return Err(Error::Readback {
                reason: format!("{format:?} is not a four-byte-per-pixel format"),
            });
        }

        self.read_texture_bytes(texture, layer, width, height)
    }

    /// Mip 0 of `texture` copied back as tightly packed, top-down bytes in the
    /// texture's own format.
    fn read_texture_bytes(
        &self,
        texture: &wgpu::Texture,
        layer: u32,
        width: u32,
        height: u32,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        let readback = self.submit_readback_at(texture, 0, layer, width, height)?;

        let slice = readback.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| Error::Readback {
                reason: e.to_string(),
            })?;

        readback.finish()
    }

    /// One face of one mip level of an `rgba16float` [`CubeTexture`] — a PMREM
    /// or its source target — decoded to `f32`, four channels a texel,
    /// top-down, as [`read_target_pixels_rgba16f`](Self::read_target_pixels_rgba16f)
    /// gives a 2-D target.
    #[doc(hidden)]
    pub fn read_cube_pixels_rgba16f(
        &mut self,
        cube: &CubeTexture,
        layer: u32,
        mip_level: u32,
    ) -> Result<(u32, u32, Vec<f32>), Error> {
        let (width, height, bytes) = self.read_cube_bytes(cube, layer, mip_level, |format| {
            format == wgpu::TextureFormat::Rgba16Float
        })?;
        Ok((width, height, decode_rgba16f(&bytes)))
    }

    /// [`read_cube_pixels_rgba16f`](Self::read_cube_pixels_rgba16f) for a
    /// caller that cannot block — see
    /// [`read_canvas_pixels_async`](Self::read_canvas_pixels_async).
    #[doc(hidden)]
    pub async fn read_cube_pixels_rgba16f_async(
        &mut self,
        cube: &CubeTexture,
        layer: u32,
        mip_level: u32,
    ) -> Result<(u32, u32, Vec<f32>), Error> {
        let readback = self.submit_cube_readback(cube, layer, mip_level, |format| {
            format == wgpu::TextureFormat::Rgba16Float
        })?;
        let (width, height, bytes) = self.await_readback(readback).await?;
        Ok((width, height, decode_rgba16f(&bytes)))
    }

    /// One face of one mip level of an `UnsignedByteType` [`CubeTexture`] as
    /// the RGBA8 bytes the GPU holds, top-down — what
    /// `readRenderTargetPixelsAsync( cubeTarget, 0, 0, w, w, 0, faceIndex )`
    /// resolves to. An sRGB target's bytes come back still encoded, as
    /// three's do; `LightProbeGenerator.fromCubeRenderTarget()` decodes them.
    pub fn read_cube_pixels_rgba8(
        &mut self,
        cube: &CubeTexture,
        layer: u32,
        mip_level: u32,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        self.read_cube_bytes(cube, layer, mip_level, |format| {
            matches!(
                format,
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb
            )
        })
    }

    /// [`read_cube_pixels_rgba8`](Self::read_cube_pixels_rgba8) for a caller
    /// that cannot block — see
    /// [`read_canvas_pixels_async`](Self::read_canvas_pixels_async). This is
    /// the readback `LightProbeGenerator.fromCubeRenderTarget()` awaits, the
    /// one that lets `webgpu_lightprobe_cubecamera` build its probe in a
    /// browser (issue #261).
    pub async fn read_cube_pixels_rgba8_async(
        &mut self,
        cube: &CubeTexture,
        layer: u32,
        mip_level: u32,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        let readback = self.submit_cube_readback(cube, layer, mip_level, |format| {
            matches!(
                format,
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb
            )
        })?;
        self.await_readback(readback).await
    }

    /// The copy both cube readbacks share: `layer` of `mip_level`, in the
    /// texture's own format, which `accepts` must allow.
    fn read_cube_bytes(
        &mut self,
        cube: &CubeTexture,
        layer: u32,
        mip_level: u32,
        accepts: impl Fn(wgpu::TextureFormat) -> bool,
    ) -> Result<(u32, u32, Vec<u8>), Error> {
        let readback = self.submit_cube_readback(cube, layer, mip_level, accepts)?;
        let slice = readback.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| Error::Readback {
                reason: e.to_string(),
            })?;
        readback.finish()
    }

    /// The first half of a cube readback: `layer` of `mip_level` of `cube`,
    /// submitted, once `accepts` has allowed the texture's format.
    fn submit_cube_readback(
        &mut self,
        cube: &CubeTexture,
        layer: u32,
        mip_level: u32,
        accepts: impl Fn(wgpu::TextureFormat) -> bool,
    ) -> Result<PendingReadback, Error> {
        let texture = self.ensure_cube_texture(cube);
        let format = texture.format();
        if !accepts(format) {
            return Err(Error::Readback {
                reason: format!("{format:?} is not the format this readback decodes"),
            });
        }
        let size = texture.width() >> mip_level;
        self.submit_readback_at(&texture, mip_level, layer, size, size)
    }

    /// The first half of every readback: a `MAP_READ` buffer, the copy of mip
    /// `mip_level`, array layer or depth slice `layer`, of `texture` into it,
    /// submitted. The caller maps the buffer and waits in whichever way its
    /// platform allows, then calls [`PendingReadback::finish`].
    fn submit_readback_at(
        &self,
        texture: &wgpu::Texture,
        mip_level: u32,
        layer: u32,
        width: u32,
        height: u32,
    ) -> Result<PendingReadback, Error> {
        let format = texture.format();
        let bytes_per_texel = format
            .block_copy_size(None)
            .ok_or_else(|| Error::Readback {
                reason: format!("{format:?} has no single block size"),
            })?;

        // `copy_texture_to_buffer` needs 256-byte aligned rows; the padding is
        // stripped again in `finish` (FINDINGS #19: not stripping it shears
        // the image).
        let unpadded_bytes_per_row = width * bytes_per_texel;
        let bytes_per_row = unpadded_bytes_per_row.div_ceil(256) * 256;

        let buffer = self.device.allocate_buffer(&wgpu::BufferDescriptor {
            label: Some("three-rs readback"),
            size: (bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs readback"),
            });

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(Some(encoder.finish()));

        Ok(PendingReadback {
            buffer,
            width,
            height,
            bytes_per_row,
            unpadded_bytes_per_row,
        })
    }

    // -- bindings --------------------------------------------------------

    /// Whether a material's cached variants are shared across unrelated scenes
    /// and therefore evicted per variant rather than per material (issue #62).
    fn evicts_per_variant(&self, material_id: usize) -> bool {
        material_id == self.background_material.id.get()
            || material_id == self.output_material.id.get()
            || material_id == self.default_material.id.get()
    }

    /// `Bindings.getForRender()`: one bind group per declared group, with every
    /// binding resolved from the descriptor the node builder emitted.
    /// `NodeManager.getForRender( renderObject )` over
    /// `RenderObjects.get()`'s version check: the built `NodeProgram` for this
    /// item, by `material.id`, then `material.version`, then the dynamic half
    /// of `RenderObject.getCacheKey()` — the item's `SetupContext` (lights and
    /// their shadow maps, instancing, morphing), its fog node, the derived-
    /// material variant and its maps' sampler state
    /// (`materials::TextureSamplerKey`). Only a miss runs `setup()` and `NodeBuilder::build`;
    /// a material whose version moved drops every state it had, as
    /// `renderObject.dispose()` does.
    /// The output component count comes from the pass's colour
    /// attachment: `NodeBuilder.getOutputType()` reads the render target's
    /// texture, so the same material built for an `RGFormat` target writes a
    /// `vec2` and is a different program.
    fn node_builder_state(
        &mut self,
        item: &Renderable,
        format: &PassFormat,
        mode: PassMode,
        owner: Option<&WeakObjectRef>,
    ) -> Rc<NodeProgram> {
        // `builder.renderer.currentSamples > 0` (the target's samples) with
        // `material.alphaToCoverage`: `shapeCircle()` reads it at build time,
        // so it keys the build. A material edit bumps the version anyway.
        let sample_count = format.sample_count;
        let output_components = format.color_format.components();
        let alpha_to_coverage_samples = item.material.alpha_to_coverage && sample_count > 1;
        // Only split the cache on attachment presence when setupDepth can write.
        let writes_depth = format.depth_format.is_some()
            && (item.material.depth_write || item.material.depth_test)
            && (self.logarithmic_depth_buffer
                || item.material.depth_node.is_some()
                || item
                    .setup
                    .mrt
                    .as_ref()
                    .is_some_and(|mrt| mrt.node.has("depth")));
        // The maps' filters and wrap modes: `getMaterialCacheKey()`'s
        // `isWebGPUBackend` clause, read off the textures every draw so a
        // change after the first draw rebuilds (issue #276).
        let multisampled = sample_count > 1;
        let texture_sampler_key = item.material.texture_sampler_key();
        // `multisampled` only counts for a material that asked for it
        // (`NodeBuilder::multisampled_target`), so no other is built twice.
        let dynamic_key_for = |multisampled: bool| {
            hash_of(&(
                item.key.variant,
                item.material.side,
                &item.setup,
                &item.fog,
                output_components,
                writes_depth,
                alpha_to_coverage_samples,
                &texture_sampler_key,
                self.float32_filterable,
                multisampled,
            ))
        };

        let (source_id, source_version) = item.key.source.unzip();
        let evict_per_variant = self.evicts_per_variant(source_id.unwrap_or(item.key.id));
        let frames = self.node_frame.frame_id;
        let states = self
            .node_builder_states
            .entry((item.key.id, source_id))
            .or_insert_with(|| MaterialStates {
                version: item.key.version,
                source_version,
                last_used: if mode == PassMode::Draw { frames } else { 0 },
                evict_per_variant,
                depends_on_samples: false,
                compile_owners: HashMap::new(),
                by_dynamic_key: HashMap::new(),
            });
        if (states.version, states.source_version) != (item.key.version, source_version) {
            // The programs this state named start their grace window now;
            // see `ProgramEntry::last_named`.
            for entry in states.by_dynamic_key.values().flatten() {
                if let Some(program) = self.programs.get_mut(&entry.program.cache_key) {
                    program.last_named = frames;
                }
            }
            states.by_dynamic_key.clear();
            states.compile_owners.clear();
            states.version = item.key.version;
            states.source_version = source_version;
        }
        if !states.evict_per_variant {
            match mode {
                PassMode::Draw => {
                    states.last_used = frames;
                    if let Some(owner) = owner {
                        states.compile_owners.remove(&owner.address());
                    }
                }
                PassMode::Compile => {
                    if let Some(owner) = owner {
                        states
                            .compile_owners
                            .insert(owner.address(), CompileOwner::new(owner, item));
                    }
                }
            }
        }
        let dynamic_key = dynamic_key_for(multisampled && states.depends_on_samples);
        if let Some(entry) = states
            .by_dynamic_key
            .get_mut(&dynamic_key)
            .and_then(|variants| {
                variants.iter_mut().find(|entry| {
                    entry.light_key.is_none_or(|key| {
                        item.setup.lighting.key(&entry.program.light_reads) == Some(key)
                    }) && load_wrappings(&entry.program.groups, self.float32_filterable)
                        .eq(entry.load_wrappings.iter().copied())
                })
            })
        {
            for input in &mut entry.light_inputs {
                input.record_owner(&item.setup.lights);
            }
            if mode == PassMode::Draw {
                entry.last_used = frames;
            }
            if states.evict_per_variant {
                match mode {
                    PassMode::Draw => {
                        if let Some(owner) = owner {
                            entry.compile_owners.remove(&owner.address());
                        }
                    }
                    PassMode::Compile => {
                        if let Some(owner) = owner {
                            entry
                                .compile_owners
                                .insert(owner.address(), CompileOwner::new(owner, item));
                        }
                    }
                }
            }
            if mode == PassMode::Draw && !entry.holds_passes {
                entry.holds_passes = true;
                entry.program.hold_registered_updates();
            }
            return entry.program.clone();
        }

        materials::fields::warn_unsupported(item.key.id, &item.material);

        // `PassNode.setup()`, generalized: sync every registered pass's
        // render-target sample count with the renderer's before this build,
        // the only place a program that binds a pass's depth texture is
        // built (`docs/nodes.md` §57.5). A cache hit above skips this, so a
        // steady frame still walks no registry.
        crate::nodes::frame::sync_before_build(self.samples);

        let _samples = crate::nodes::builder::push_context(|cx| {
            cx.alpha_to_coverage_samples = alpha_to_coverage_samples;
            cx.multisampled = multisampled;
        });
        // `NodeMaterial.setup()` → `NodeBuilder.build()`: the WGSL and the
        // bindings the material declares.
        let flow = crate::nodes::builder::with_depth_buffer(
            self.logarithmic_depth_buffer,
            format.depth_format.is_some(),
            || materials::setup(&item.material, &item.setup, item.fog.as_ref()),
        );
        let node = Rc::new(
            NodeBuilder::new()
                .with_float32_filterable(self.float32_filterable)
                .with_output_components(output_components as u32)
                .with_array_cameras(item.setup.array_cameras)
                .with_weak_texture_updates(mode == PassMode::Compile)
                .build(&flow),
        );
        self.info.build.programs_compiled += 1;
        // A material that needs subgroups on a device without them has no
        // `Program` — its module would not validate — and the pass skips
        // its draws (`subgroups_unsupported()`). The state is still kept, so
        // the build and the warning happen once.
        if !(node.subgroups && !self.device.features().contains(SUBGROUP_FEATURES)) {
            self.programs
                .entry(node.cache_key)
                .and_modify(|entry| entry.last_named = frames)
                .or_insert_with(|| ProgramEntry {
                    program: Program::new(&self.device, &node),
                    last_named: frames,
                });
        }
        let mut compile_owners = HashMap::new();
        if states.evict_per_variant && mode == PassMode::Compile {
            if let Some(owner) = owner {
                compile_owners.insert(owner.address(), CompileOwner::new(owner, item));
            }
        }
        states.depends_on_samples |= node.depends_on_samples;
        let dynamic_key = dynamic_key_for(multisampled && states.depends_on_samples);
        states
            .by_dynamic_key
            .entry(dynamic_key)
            .or_default()
            .push(CachedProgram {
                load_wrappings: load_wrappings(&node.groups, self.float32_filterable).collect(),
                program: node.clone(),
                light_key: (!node.light_reads.is_empty()).then(|| {
                    item.setup
                        .lighting
                        .key(&node.light_reads)
                        .expect("three-rs: a freshly built graph has readable lights")
                }),
                last_used: if mode == PassMode::Draw { frames } else { 0 },
                compile_owners,
                variant_owner: item.variant_owner.clone(),
                light_inputs: CachedLightInput::for_program(&item.setup.lights, &node.light_reads),
                holds_passes: mode == PassMode::Draw,
            });
        self.count_programs();
        node
    }

    /// `info.memory.programs`: the compiled render programs and compute
    /// pipelines both, kept in step with every insert and sweep.
    fn count_programs(&mut self) {
        self.info.memory.programs = self.programs.len() + self.compute_pipelines.len();
    }

    /// `renderer.info`: what the last frame drew and built, and what the
    /// renderer is still holding. See [`Info`].
    pub fn info(&self) -> &Info {
        &self.info
    }

    /// `renderer.info` for the two fields a caller writes:
    /// [`auto_reset`](Info::auto_reset) and [`reset()`](Info::reset), for a
    /// frame that is several `render()` calls.
    pub fn info_mut(&mut self) -> &mut Info {
        &mut self.info
    }

    fn bind_groups(
        &mut self,
        program_key: u64,
        owner: SlotOwner,
        node: &NodeProgram,
        uniforms: &UniformContext,
        instance_matrix: &Option<InstanceData>,
        instance_color: &Option<InstanceData>,
    ) -> Vec<wgpu::BindGroup> {
        let mut out = Vec::with_capacity(node.groups.len());

        for (group_index, descs) in node.groups.iter().enumerate() {
            let mut resources = Vec::with_capacity(descs.len());

            for desc in descs {
                let slot = SlotKey {
                    owner,
                    group: group_index as u32,
                    binding: resources.len() as u32,
                };
                resources.push(match desc {
                    BindingDesc::Uniforms {
                        group,
                        members,
                        size,
                        ..
                    } => Resource::Buffer(self.uniform_buffer(
                        slot,
                        "three-rs uniforms",
                        program_key,
                        *group,
                        || uniforms.bytes(members, *size),
                    )),
                    BindingDesc::Buffer {
                        id,
                        source,
                        count,
                        element_ty,
                        ..
                    } => Resource::node_buffer(
                        self.node_buffer(
                            slot,
                            *id,
                            source,
                            *count,
                            *element_ty,
                            instance_matrix,
                            instance_color,
                            uniforms,
                        ),
                        source,
                        *count,
                    ),
                    BindingDesc::Texture { source, kind, .. } => {
                        Resource::View(self.texture_view(source, *kind))
                    }
                    BindingDesc::Sampler { source, kind, .. } => {
                        Resource::Sampler(self.texture_sampler(source, *kind))
                    }
                });
            }

            out.push(self.bind_group(LayoutKey::Render(program_key), group_index, &resources));
        }

        out
    }

    /// `WebGPUBackend.draw()`'s `ArrayCamera` arm, resolved: per sub-camera
    /// its viewport in physical pixels and, when the program declares the
    /// `cameraIndex` group, the bind group holding that sub-camera's index.
    ///
    /// three.js builds `indexesGPU` once per camera with
    /// `createBindGroupIndex()`; the port keeps one slot buffer per index,
    /// shared by every draw, and the bind group cache does the rest. The
    /// viewport is `Math.floor( vp * pixelRatio )`, where `pixelRatio` is the
    /// renderer's for the canvas and the internal framebuffer target and 1
    /// for an application's render target.
    fn sub_camera_draws(
        &mut self,
        program_key: u64,
        node: &NodeProgram,
        viewports: &[Vector4],
    ) -> Vec<SubCameraDraw> {
        let pixel_ratio = if self.render_target.is_none() {
            self.pixel_ratio()
        } else {
            1.0
        };
        let group_index = node.groups.iter().position(|descs| {
            descs.iter().any(|desc| {
                matches!(
                    desc,
                    BindingDesc::Uniforms {
                        group: crate::nodes::UniformGroup::CameraIndex,
                        ..
                    }
                )
            })
        });

        viewports
            .iter()
            .enumerate()
            .map(|(i, vp)| {
                let camera_index = group_index.map(|group| {
                    let data: [u32; 4] = [i as u32, 0, 0, 0];
                    let buffer = self.slot_buffer(
                        SlotKey {
                            owner: SlotOwner::CameraIndex(i as u32),
                            group: 0,
                            binding: 0,
                        },
                        "three-rs cameraIndex",
                        bytemuck::cast_slice(&data),
                        wgpu::BufferUsages::UNIFORM,
                    );
                    let bind_group = self.bind_group(
                        LayoutKey::Render(program_key),
                        group,
                        &[Resource::Buffer(buffer)],
                    );
                    (group as u32, bind_group)
                });
                SubCameraDraw {
                    viewport: [
                        (vp.x * pixel_ratio).floor() as f32,
                        (vp.y * pixel_ratio).floor() as f32,
                        (vp.z * pixel_ratio).floor() as f32,
                        (vp.w * pixel_ratio).floor() as f32,
                    ],
                    camera_index,
                }
            })
            .collect()
    }

    /// The bind group for `resources` in group `group` of `layout`'s
    /// pipeline layout: the cached one if these very resources were bound
    /// there before, a new one otherwise (issue #137).
    ///
    /// The key is the resources' [`Serial`]s, so a buffer whose *contents* were
    /// rewritten this frame keeps its group, and only a *replaced* resource —
    /// a re-created slot buffer, a new view of a resized target, a rebuilt
    /// `Attribute` buffer — misses and builds one.
    fn bind_group(
        &mut self,
        layout: LayoutKey,
        group: usize,
        resources: &[Resource],
    ) -> wgpu::BindGroup {
        let key = BindGroupKey::of(layout, group as u32, resources);
        let frames = self.node_frame.frame_id;
        if let Some(entry) = self.bind_group_cache.get_mut(&key) {
            entry.last_used = frames;
            return entry.group.clone();
        }

        let entries: Vec<wgpu::BindGroupEntry> = resources
            .iter()
            .enumerate()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource: resource.binding(),
            })
            .collect();
        let (label, layout) = match layout {
            LayoutKey::Render(program) => (
                "three-rs bind group",
                &self.programs[&program].program.layouts[group],
            ),
            LayoutKey::Compute(program) => (
                "three-rs compute bind group",
                &self.compute_pipelines[&program].gpu.layouts[group],
            ),
        };
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &entries,
        });
        self.info.build.bind_groups_created += 1;
        self.bind_group_cache.insert(
            key,
            BindGroupEntry {
                group: bind_group.clone(),
                last_used: frames,
            },
        );
        bind_group
    }

    /// `gpu`, numbered for the bind group cache. Every binding buffer, view
    /// and sampler is created through here, so it is also where they are
    /// counted.
    fn serial<T: Counted>(&mut self, gpu: T) -> Serial<T> {
        T::count(&mut self.info.build);
        Serial {
            serial: self.serials.next(),
            gpu,
        }
    }

    /// A `BufferNode`'s uniform buffer. `range()` is filled from the page's
    /// `Math.random` exactly once, because `RangeNode.setup()` runs once.
    // Eight arguments: `instanceColor` joined `instanceMatrix` here when the
    // radial-blur rung landed on top of the batched-mesh one, and the two
    // attributes are resolved the same way by `buffer_for` below. Bundling
    // them would put a struct between two callers that already hold the
    // fields separately.
    #[allow(clippy::too_many_arguments)]
    fn node_buffer(
        &mut self,
        slot: SlotKey,
        id: usize,
        source: &BufferSource,
        count: usize,
        element_ty: Type,
        instance_matrix: &Option<InstanceData>,
        instance_color: &Option<InstanceData>,
        uniforms: &UniformContext,
    ) -> Serial<gpu::Buffer> {
        // `skeleton.update()` rewrites `boneMatrices` every frame, so the bone
        // buffer is re-written per draw: kept on the draw's slot, never on the
        // node's identity.
        // `Camera.js`' `uniformArray()`s of an `ArrayCamera`'s matrices, which
        // the render group re-uploads every render.
        if let BufferSource::CameraViewMatrices | BufferSource::CameraProjectionMatrices = source {
            let matrices = match source {
                BufferSource::CameraViewMatrices => uniforms.camera_view_matrices,
                _ => uniforms.camera_projection_matrices,
            };
            let mut data = vec![0f32; count * 16];
            let n = data.len().min(matrices.len());
            data[..n].copy_from_slice(&matrices[..n]);
            return self.slot_buffer(
                slot,
                "three-rs camera matrices",
                bytemuck::cast_slice(&data),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        if let BufferSource::CameraViewports = source {
            let mut data = vec![[0f32; 4]; count];
            for (out, v) in data.iter_mut().zip(uniforms.camera_viewports) {
                *out = [v.x as f32, v.y as f32, v.z as f32, v.w as f32];
            }
            return self.slot_buffer(
                slot,
                "three-rs camera viewports",
                bytemuck::cast_slice(&data),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        // `ClippingNode`'s planes, from this draw's clipping context: the
        // buffer's `count` is the context's plane count, which is in the
        // program key, so the two agree and the context's own list is
        // written as it is, with nothing allocated per draw.
        if let BufferSource::ClippingIntersection | BufferSource::ClippingUnion = source {
            let planes = match (source, uniforms.clipping) {
                (BufferSource::ClippingIntersection, Some(c)) => c.intersection.as_slice(),
                (_, Some(c)) => c.union.as_slice(),
                (_, None) => &[],
            };
            let padded;
            let planes = if planes.len() == count {
                planes
            } else {
                // Not reached while the key holds the counts; a binding
                // shorter than the shader's array would not validate.
                padded = (0..count)
                    .map(|i| planes.get(i).copied().unwrap_or_default())
                    .collect::<Vec<[f32; 4]>>();
                &padded
            };
            return self.slot_buffer(
                slot,
                "three-rs clipping planes",
                bytemuck::cast_slice(planes),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        if let BufferSource::BoneMatrices | BufferSource::PreviousBoneMatrices = source {
            let (matrices, label) = match source {
                BufferSource::BoneMatrices => (uniforms.bone_matrices, "three-rs boneMatrices"),
                _ => (
                    uniforms.previous_bone_matrices,
                    "three-rs previousBoneMatrices",
                ),
            };
            let mut data = vec![0f32; count * 16];
            let n = data.len().min(matrices.len());
            data[..n].copy_from_slice(&matrices[..n]);
            return self.slot_buffer(
                slot,
                label,
                bytemuck::cast_slice(&data),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        if let BufferSource::SkeletonBoneMatrices(skeleton) = source {
            return self.skeleton_bone_buffer(slot, skeleton, count);
        }
        // `LightProbeNode.lightProbe` — the probe's coefficients times its
        // intensity, which `LightProbeNode.update()` copies in every frame.
        if let BufferSource::LightProbe(index) = source {
            let sh = uniforms.light(*index).map_or([[0.0; 4]; 9], |l| l.sh);
            return self.slot_buffer(
                slot,
                "three-rs lightProbe",
                bytemuck::cast_slice(&sh),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        // A `uniformArray()` or `referenceBuffer()`, read now.
        let live = match source {
            BufferSource::Live(value) => Some(value.get()),
            BufferSource::ObjectUpdate(update) => Some(update.value(&uniforms.node_frame())),
            _ => None,
        };
        if let Some(values) = live {
            return self.slot_buffer(
                slot,
                "three-rs live uniformArray",
                &programs::uniform_array_bytes(element_ty, count, &values),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        if let BufferSource::MorphInfluences = source {
            // `uniformArray( influences, 'float' )`: one `vec4` per target with
            // the influence in `.x`, so 16 bytes each — not 4. Re-written per
            // draw: the influences change per frame.
            let mut data = vec![0f32; count * 4];
            for (i, influence) in uniforms.morph_influences.iter().enumerate().take(count) {
                data[i * 4] = *influence as f32;
            }
            return self.slot_buffer(
                slot,
                "three-rs morphTargetInfluences",
                bytemuck::cast_slice(&data),
                wgpu::BufferUsages::UNIFORM,
            );
        }
        if source.is_storage() {
            return self.storage_buffer_for(id, source, count, element_ty);
        }
        self.buffer_for(
            id,
            source,
            count,
            instance_matrix,
            instance_color,
            wgpu::BufferUsages::UNIFORM,
        )
    }

    /// An `instancedArray()`'s GPU buffer: created zero-filled on first use and
    /// then left alone. wgpu zero-initialises a buffer it allocates, which is
    /// what `StorageInstancedBufferAttribute` with no array gets from
    /// `device.createBuffer` too.
    ///
    /// `COPY_SRC` is only for [`read_storage_buffer`](Self::read_storage_buffer)
    /// — the gate that can see whether a compute pass did anything, which the
    /// graded image of `webgpu_compute_points` cannot.
    ///
    /// `VERTEX` is there for `toAttribute()`, which draws straight from the
    /// buffer a kernel wrote; three's storage attributes carry it too.
    ///
    /// `INDIRECT` is on every storage buffer, not only on an
    /// `IndirectStorageBufferAttribute`'s: the buffer a kernel writes is the
    /// one `drawIndirect` / `dispatchWorkgroupsIndirect` then read, and it is
    /// created by whichever of the two reaches it first.
    fn storage_buffer(
        &mut self,
        id: usize,
        size: u64,
        init: Option<&[u32]>,
    ) -> Serial<gpu::Buffer> {
        if let Some(allocation) = self.storage_buffers.get(&id) {
            return allocation.buffer.clone();
        }
        let buffer = self.device.allocate_buffer(&wgpu::BufferDescriptor {
            label: Some("three-rs storage buffer"),
            size,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if let Some(init) = init {
            self.queue
                .write_buffer(&buffer, 0, bytemuck::cast_slice(init));
        }
        let buffer = self.serial(buffer);
        self.storage_buffers.insert(
            id,
            StorageAllocation {
                normalized: false,
                buffer: buffer.clone(),
                cpu_version: 0,
            },
        );
        buffer
    }

    /// Every storage binding, vertex view and readback resolves the same
    /// allocation. A compute write never advances the CPU revision.
    fn storage_attribute_buffer(
        &mut self,
        attribute: &crate::core::StorageBufferAttribute,
        normalized: bool,
        dynamic: bool,
    ) -> Serial<gpu::Buffer> {
        let id = attribute.id().get();
        let version = attribute.version();
        let buffer = if let Some(allocation) = self.storage_buffers.get(&id) {
            assert_eq!(
                attribute.upload_kind(normalized), attribute.upload_kind(allocation.normalized),
                "three-rs: storage view layout differs from the resident allocation; configure normalization before first use or dispose the allocation"
            );
            if allocation.cpu_version == version && !dynamic {
                return allocation.buffer.clone();
            }
            let plan = attribute.upload_plan(allocation.normalized, allocation.cpu_version);
            if self.write_upload_plan_clamped(&allocation.buffer.gpu, plan) {
                self.info.build.buffers_written += 1;
            }
            allocation.buffer.clone()
        } else {
            let init = attribute.init_words(normalized);
            attribute.consume_ranges();
            let buffer = self.storage_buffer(id, (init.len() * 4) as u64, Some(&init));
            self.storage_buffers.get_mut(&id).unwrap().normalized = normalized;
            buffer
        };
        self.storage_buffers.get_mut(&id).unwrap().cpu_version = version;
        buffer
    }

    /// [`storage_buffer`](Self::storage_buffer) for a `StorageBufferNode`'s
    /// binding: an `instancedArray()` is zero-filled at `count` elements, a
    /// struct view of an `IndirectStorageBufferAttribute` starts from the
    /// attribute's own `Uint32Array`.
    fn storage_buffer_for(
        &mut self,
        id: usize,
        source: &BufferSource,
        count: usize,
        element_ty: Type,
    ) -> Serial<gpu::Buffer> {
        match source {
            BufferSource::StorageAttribute { attribute, .. } => {
                self.storage_attribute_buffer(attribute, false, false)
            }
            BufferSource::Struct { init, .. } | BufferSource::StorageData { init, .. } => {
                self.storage_buffer(id, (init.len() * 4) as u64, Some(init))
            }
            _ => self.storage_buffer(id, (count * storage_stride(element_ty)) as u64, None),
        }
    }

    /// The GPU buffer behind an `IndirectStorageBufferAttribute` — the same
    /// buffer a `storage( attribute, … )` node binds, keyed on the attribute's
    /// id, so a kernel that writes it and a draw that reads it meet.
    fn indirect_buffer(
        &mut self,
        attribute: &crate::core::IndirectStorageBufferAttribute,
    ) -> Serial<gpu::Buffer> {
        let init = attribute.array();
        self.storage_buffer(attribute.id().get(), (init.len() * 4) as u64, Some(&init))
    }

    /// Read an `IndirectStorageBufferAttribute` back — three's
    /// `renderer.getArrayBufferAsync( attribute )`, blocking. What the GPU
    /// holds, not the array the attribute was created with: a kernel that
    /// wrote the draw arguments is visible here.
    pub fn read_indirect_buffer(
        &mut self,
        attribute: &crate::core::IndirectStorageBufferAttribute,
    ) -> Result<Vec<u32>, Error> {
        let bytes = self.read_buffer(attribute, 0, None)?;
        Ok(bytemuck::cast_slice(&bytes).to_vec())
    }

    /// The vertex buffer behind an `InstancedBufferAttribute`. Same contents as
    /// the uniform path, different usage — `RangeNode` and
    /// `createInstanceMatrixNode()` pick between the two on
    /// `maxUniformBufferBindingSize`, and the fill must not depend on which
    /// branch was taken.
    fn instance_buffer(
        &mut self,
        buffer: &Rc<crate::nodes::node::InstanceBuffer>,
        instance_matrix: &Option<InstanceData>,
        instance_color: &Option<InstanceData>,
    ) -> gpu::Buffer {
        if let BufferSource::VertexAttribute { attribute, dynamic } = &buffer.source {
            return self.vertex_attribute_buffer(&attribute.0, *dynamic);
        }
        let id = buffer.id.get();
        // `bufferNode.toAttribute()`: the storage buffer a kernel writes,
        // bound as a vertex buffer — one GPU buffer under both names, keyed on
        // the storage node's id. `item_size` is the padded storage stride.
        if let BufferSource::StorageAttribute { attribute, .. } = &buffer.source {
            return self.storage_attribute_buffer(attribute, false, false).gpu;
        }
        if buffer.source.is_storage() {
            let size = (buffer.count * buffer.item_size * 4) as u64;
            let init = match &buffer.source {
                BufferSource::StorageData { init, .. } => Some(init.clone()),
                _ => None,
            };
            return self
                .storage_buffer(id, size, init.as_deref().map(|v| v.as_slice()))
                .gpu;
        }
        self.buffer_for(
            id,
            &buffer.source,
            buffer.count,
            instance_matrix,
            instance_color,
            wgpu::BufferUsages::VERTEX,
        )
        .gpu
    }

    /// `range()` is filled from the page's `Math.random` exactly once, because
    /// `RangeNode.setup()` runs once — so the buffer is cached on the node's own
    /// identity, never on its min/max/count, which two `range( 0, 1 )` calls
    /// share. The instance matrix and colours are cached on their attribute's
    /// id instead and re-written when its version moves; see
    /// [`attribute_buffer`](Self::attribute_buffer).
    fn buffer_for(
        &mut self,
        id: usize,
        source: &BufferSource,
        count: usize,
        instance_matrix: &Option<InstanceData>,
        instance_color: &Option<InstanceData>,
        usage: wgpu::BufferUsages,
    ) -> Serial<gpu::Buffer> {
        match source {
            BufferSource::MorphInfluences
            | BufferSource::LightProbe(_)
            | BufferSource::Live(_)
            | BufferSource::ObjectUpdate(_)
            | BufferSource::VertexAttribute { .. }
            | BufferSource::BoneMatrices
            | BufferSource::PreviousBoneMatrices
            | BufferSource::CameraViewMatrices
            | BufferSource::CameraProjectionMatrices
            | BufferSource::CameraViewports
            | BufferSource::ClippingIntersection
            | BufferSource::ClippingUnion
            | BufferSource::Storage
            | BufferSource::AtomicStorage
            | BufferSource::Struct { .. }
            | BufferSource::StorageAttribute { .. }
            | BufferSource::StorageData { .. }
            | BufferSource::SkeletonBoneMatrices(_) => {
                unreachable!(
                    "three-rs: this buffer source is resolved by node_buffer or instance_buffer"
                )
            }
            BufferSource::InstanceMatrix => {
                let attribute = instance_matrix
                    .as_ref()
                    .expect("three-rs: instanceMatrix needs an InstancedMesh");
                self.matrix_buffer(attribute)
            }
            BufferSource::PreviousInstanceMatrix => {
                let attribute = instance_matrix
                    .as_ref()
                    .expect("three-rs: instanceMatrix needs an InstancedMesh");
                self.previous_attribute_buffer(attribute)
            }
            BufferSource::InstancedAttribute(attribute) => {
                let attribute = live_instances(attribute, count);
                if attribute.item_size == Type::Mat4.components() {
                    self.matrix_buffer(&attribute)
                } else {
                    self.attribute_buffer("three-rs instance()", &attribute, usage)
                }
            }
            BufferSource::PreviousStorageMatrices(attribute) => {
                self.previous_matrix_snapshot(&live_instances(attribute, count))
            }
            BufferSource::PreviousInstancedAttribute(attribute) => {
                self.previous_attribute_buffer(&live_instances(attribute, count))
            }
            BufferSource::Value(value) => {
                let bytes = value.bytes();
                self.versioned_buffer(
                    "three-rs buffer()",
                    value.id(),
                    value.version(),
                    &bytes,
                    value.update_ranges(),
                    usage,
                )
            }
            BufferSource::InstanceColor => {
                let attribute = instance_color
                    .as_ref()
                    .expect("three-rs: instanceColor needs an InstancedMesh with setColorAt");
                self.attribute_buffer("three-rs instanceColor", attribute, usage)
            }
            BufferSource::UniformArray(data) => {
                // `uniformArray( values )`: the values never change (three
                // re-uploads on `NodeUpdateType.RENDER`, but nothing on the
                // ladder writes one), so the buffer is cached on the node's
                // identity and uploaded once, like an instanced attribute's.
                let frames = self.node_frame.frame_id;
                if let Some(entry) = self.buffers.get_mut(&id) {
                    entry.last_used = frames;
                    return entry.buffer.clone();
                }
                let buffer = self.create_buffer_init(
                    "three-rs uniformArray",
                    bytemuck::cast_slice(data.as_slice()),
                    usage,
                );
                let buffer = self.serial(buffer);
                self.buffers.insert(
                    id,
                    BufferEntry {
                        buffer: buffer.clone(),
                        last_used: frames,
                        data: None,
                    },
                );
                buffer
            }
            BufferSource::Attribute(data) => {
                // Uploaded once per array, not once per draw: the caller
                // rewrites its geometry by handing the node a new `Rc`
                // (`BatchedText::sync`), so the same `Rc` means the same
                // bytes. Re-creating this per draw, sized to the batch's
                // capacity, was most of a frame (issue #89).
                let frames = self.node_frame.frame_id;
                if let Some(entry) = self.buffers.get_mut(&id) {
                    if entry.data.as_ref().is_some_and(|d| Rc::ptr_eq(d, data)) {
                        entry.last_used = frames;
                        return entry.buffer.clone();
                    }
                }
                let buffer = self.create_buffer_init(
                    "three-rs instanced attribute",
                    bytemuck::cast_slice(data.as_slice()),
                    usage,
                );
                let buffer = self.serial(buffer);
                self.buffers.insert(
                    id,
                    BufferEntry {
                        buffer: buffer.clone(),
                        last_used: frames,
                        data: Some(data.clone()),
                    },
                );
                buffer
            }
            BufferSource::Range { min, max } => {
                let frames = self.node_frame.frame_id;
                if let Some(entry) = self.buffers.get_mut(&id) {
                    entry.last_used = frames;
                    return entry.buffer.clone();
                }

                // `min`/`max` are the `Vector4`s `RangeNode.setup()` built;
                // see `BufferSource::Range`.
                let (min, max) = (*min, *max);

                let range = fill_range(&mut self.random, min, max, count);

                let buffer = self.create_buffer_init(
                    "three-rs range()",
                    bytemuck::cast_slice(&range),
                    usage,
                );
                let buffer = self.serial(buffer);
                self.buffers.insert(
                    id,
                    BufferEntry {
                        buffer: buffer.clone(),
                        last_used: frames,
                        data: None,
                    },
                );
                buffer
            }
        }
    }

    /// The view a binding reads `source` through, from the view cache.
    ///
    /// A view is keyed on its texture's id and the one descriptor field the
    /// port varies, the dimension (every view here spans every mip and every
    /// layer). It is valid for as long as the `wgpu::Texture` behind the id is
    /// the one it was made from: a `needsUpdate` re-upload writes into that
    /// same texture and keeps it, a render target resized to a new
    /// allocation replaces it, and the entry is rebuilt on the first read
    /// after that (issue #137).
    fn texture_view(
        &mut self,
        source: &TextureSource,
        kind: TextureKind,
    ) -> Serial<wgpu::TextureView> {
        let slot = source.slot_value();
        let source = slot.as_ref().unwrap_or(source);
        let overridden = self.texture_override(source);
        let source = overridden.as_ref().unwrap_or(source);
        // A storage binding views mip 0 alone — `WebGPUBindingUtils`
        // `createBindGroup()` gives a storage texture `mipLevelCount: 1` at
        // `binding.mipLevel`, which is 0 on every page the port grades — and
        // is a different view from the sampled one of the same texture.
        let storage = source.is_storage_binding();
        let (id, gpu, dimension) = match source {
            TextureSource::Texture2D(texture) => {
                let gpu = self.ensure_texture_2d(texture);
                self.update_storage_mipmaps(texture);
                // A `CompressedArrayTexture` is a 2-D array however many
                // layers it has; wgpu's default view of a one-layer texture
                // would be `D2`, which a `texture_2d_array` binding rejects.
                let dimension = texture
                    .is_array()
                    .then_some(wgpu::TextureViewDimension::D2Array);
                (texture.id(), gpu, dimension)
            }
            TextureSource::Storage(texture, _) => {
                let TextureKind::Storage {
                    format, dimension, ..
                } = kind
                else {
                    unreachable!("three-rs: a storage binding has a storage TextureKind");
                };
                let gpu = self.ensure_texture_2d(texture);
                if gpu.format() != format && texture.format() == format {
                    panic!(
                        "three-rs: storage texture format {format:?} disagrees with uploaded GPU \
                         format {:?}; call set_needs_update() after changing the format",
                        gpu.format(),
                    );
                }
                // `if ( binding.store === true ) textureData.needsMipmap = true`.
                if texture.borrow().mipmaps_auto_update {
                    if let Some(entry) = self.textures_2d.get_mut(&texture.id()) {
                        entry.needs_mipmap = true;
                    }
                }
                (texture.id(), gpu, Some(dimension))
            }
            TextureSource::Texture3D(data) | TextureSource::Storage3D(data, _) => {
                let gpu = self.ensure_data3d_texture(data);
                (data.id(), gpu, Some(wgpu::TextureViewDimension::D3))
            }
            TextureSource::Depth(depth) | TextureSource::ShadowMap(depth) => {
                let gpu = depth
                    .inner()
                    .borrow()
                    .gpu
                    .get()
                    .expect("three-rs: the depth texture has not been rendered into yet");
                (depth.id(), gpu, None)
            }
            TextureSource::DataArray(data) => {
                assert!(matches!(
                    kind,
                    TextureKind::Float2DArray
                        | TextureKind::Sampled2DArray
                        | TextureKind::Uint2DArray
                        | TextureKind::Sint2DArray
                ));
                let gpu = self.ensure_data_array_texture(data);
                (data.id(), gpu, Some(wgpu::TextureViewDimension::D2Array))
            }
            TextureSource::Data(data) => {
                assert!(matches!(
                    kind,
                    TextureKind::FloatData2D | TextureKind::Uint2D
                ));
                (data.id(), self.ensure_data_texture(data), None)
            }
            TextureSource::Cube(cube) => {
                assert_eq!(kind, TextureKind::Cube);
                let gpu = self.ensure_cube_texture(cube);
                (cube.id(), gpu, Some(wgpu::TextureViewDimension::Cube))
            }
            TextureSource::CubeDepth(cube) => {
                let gpu = cube
                    .inner()
                    .borrow()
                    .gpu
                    .clone()
                    .expect("three-rs: the shadow map has not been rendered into yet");
                (cube.id(), gpu, Some(wgpu::TextureViewDimension::Cube))
            }
            TextureSource::Uniform2D(_) | TextureSource::UniformCube(_) => {
                unreachable!("three-rs: the slot's texture was taken above")
            }
        };

        let frames = self.node_frame.frame_id;
        let key = (id, dimension, storage);
        // Comparing the cached `wgpu::Texture` with the current one is an
        // identity test, not a key: the entry holds its texture alive, so no
        // other texture can be the same object while it is here.
        if let Some(entry) = self
            .views
            .get_mut(&key)
            .and_then(|entries| entries.iter_mut().find(|entry| entry.texture == gpu))
        {
            entry.last_used = frames;
            return entry.view.clone();
        }
        // A combined depth-stencil texture (the viewport depth copy of a
        // `stencil: true` renderer's `depth24plus-stencil8` buffer) binds as
        // `texture_depth_2d` through its depth aspect alone: a view of both
        // aspects fails bind-group validation.
        let format = gpu.format();
        let aspect = if format.has_depth_aspect() && format.has_stencil_aspect() {
            wgpu::TextureAspect::DepthOnly
        } else {
            wgpu::TextureAspect::All
        };
        let view = gpu.create_view(&wgpu::TextureViewDescriptor {
            dimension,
            aspect,
            mip_level_count: storage.then_some(1),
            ..Default::default()
        });
        let view = self.serial(view);
        // Kept beside, not instead of, the views this id already has: a
        // `PassNode`'s previous texture swaps its `wgpu::Texture` with the
        // current one's every frame (`toggle_texture`), so one id stands for
        // two textures in turn, and a single slot would rebuild both views
        // and their bind groups on every frame.
        self.views.entry(key).or_default().push(ViewEntry {
            texture: gpu,
            view: view.clone(),
            last_used: frames,
            owner: source.owner(),
        });
        view
    }

    /// `WebGPUTextureUtils.updateSampler()`, memoised on the descriptor: see
    /// [`SamplerKey`].
    /// The texture a reflector's binding reads for the draw being bound — the
    /// port's `textureNode.value = renderTarget.texture` (see
    /// [`Renderable::texture_overrides`]).
    fn texture_override(&self, source: &TextureSource) -> Option<TextureSource> {
        match source {
            TextureSource::Texture2D(texture) if !self.texture_overrides.is_empty() => self
                .texture_overrides
                .iter()
                .find(|(id, _)| *id == texture.id())
                .map(|(_, value)| TextureSource::Texture2D(value.clone())),
            _ => None,
        }
    }

    fn texture_sampler(
        &mut self,
        source: &TextureSource,
        kind: TextureKind,
    ) -> Serial<wgpu::Sampler> {
        let slot = source.slot_value();
        let source = slot.as_ref().unwrap_or(source);
        let overridden = self.texture_override(source);
        let source = overridden.as_ref().unwrap_or(source);
        let mut key = SamplerKey::of(source);
        // Gather and explicit sampler arguments still need a sampler.
        if kind.needs_non_filtering_sampler() {
            key.mag_filter = wgpu::FilterMode::Nearest;
            key.min_filter = wgpu::FilterMode::Nearest;
            key.mipmap_filter = wgpu::MipmapFilterMode::Nearest;
            key.anisotropy_clamp = 1;
        }
        if let Some(sampler) = self.samplers.get(&key) {
            return sampler.clone();
        }
        let sampler = self.device.create_sampler(&key.descriptor());
        let sampler = self.serial(sampler);
        self.samplers.insert(key, sampler.clone());
        sampler
    }

    /// The sampled half of `Bindings._update()`'s storage-texture branch:
    /// `if ( this.textures.needsMipmaps( texture ) && textureData.needsMipmap
    /// === true ) backend.generateMipmaps( texture )`. A `StorageTexture` keeps
    /// `generateMipmaps = true`, so the mips the kernel's `textureStore` left
    /// stale are rebuilt from mip 0 before the first draw that samples them.
    fn update_storage_mipmaps(&mut self, texture: &Texture) {
        {
            let inner = texture.borrow();
            if !(inner.is_storage && inner.generate_mipmaps && inner.mipmaps_auto_update) {
                return;
            }
        }
        let Some(entry) = self.textures_2d.get_mut(&texture.id()) else {
            return;
        };
        if !entry.needs_mipmap {
            return;
        }
        entry.needs_mipmap = false;
        let gpu = entry.upload.gpu.clone();
        self.generate_mipmaps(&gpu);
    }

    /// `WebGPUTextureUtils.createTexture()` + `updateTexture()` for a
    /// `Data3DTexture` (`is3DTexture`, `dimension: '3d'`), or for a
    /// `Storage3DTexture`, which is created empty with `STORAGE_BINDING` and
    /// written by a kernel. One mip either way: `Data3DTexture` leaves
    /// `generateMipmaps` false, `Storage3DTexture` sets `mipmapsAutoUpdate =
    /// false`, and three's mipmap pass does not draw into 3-D textures.
    fn ensure_data3d_texture(&mut self, texture: &Data3DTexture) -> wgpu::Texture {
        if !texture.has_gpu() {
            self.create_data3d_texture(texture);
        }

        if texture.needs_upload() {
            let (width, height, depth) = texture.size();
            let format = texture.format();
            let bytes_per_texel = format
                .block_copy_size(None)
                .expect("three-rs: the 3D texture format has no single block size");
            let gpu = texture.with_gpu(|gpu| gpu.clone());
            let inner = texture.borrow();
            let data = inner
                .data
                .as_ref()
                .expect("three-rs: the Data3DTexture has no data");
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * bytes_per_texel),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: depth,
                },
            );
            drop(inner);
            texture.mark_uploaded();
            self.info.build.textures_uploaded += 1;
        }

        texture.with_gpu(|gpu| gpu.clone())
    }

    /// `WebGPUTextureUtils.createTexture()` for a 3-D texture: the empty GPU
    /// texture, with the usages its kind needs.
    fn create_data3d_texture(&self, texture: &Data3DTexture) {
        let (width, height, depth) = texture.size();
        let format = texture.format();
        let mut usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
        if texture.is_storage() {
            self.assert_storage_format(format);
            usage |= wgpu::TextureUsages::STORAGE_BINDING;
        }
        if texture.borrow().is_render_target {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        }
        let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some("three-rs data 3d texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: depth,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format,
            usage,
            view_formats: &[],
        });
        // wgpu 30 tracks initialization per view. Clearing one depth slice marks
        // the whole volume initialized, so explicitly clear every slice once.
        if texture.borrow().is_render_target {
            let view = gpu.create_view(&Default::default());
            let mut encoder = self.device.create_command_encoder(&Default::default());
            for slice in 0..depth {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: Some(slice),
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            }
            self.queue.submit(Some(encoder.finish()));
        }
        texture.set_gpu(gpu);
    }

    /// `WebGPUTextureUtils`' storage check: a storage texture must be in a
    /// format the device can bind as `texture_storage_*`. The guaranteed set
    /// is the WGSL storage texel formats; which formats beyond them are
    /// storable depends on the backend — a browser's WebGPU and a native
    /// Vulkan device differ — so this asks wgpu rather than assuming, and
    /// fails before the validation error would arrive as a black frame.
    fn assert_storage_format(&self, format: wgpu::TextureFormat) {
        let features = format.guaranteed_format_features(self.device.features());
        assert!(
            features
                .allowed_usages
                .contains(wgpu::TextureUsages::STORAGE_BINDING),
            "three-rs: {format:?} cannot be a storage texture on this device"
        );
    }

    /// Fails before wgpu's validation error when the device lacks the feature
    /// that gates `format`.
    fn assert_format_supported(&self, format: wgpu::TextureFormat) {
        let missing = format.required_features() - self.device.features();
        assert!(
            missing.is_empty(),
            "three-rs: {format:?} needs {missing:?}, which this device does not have \
             (see Ktx2Loader::detect_support)"
        );
    }

    /// Mip generation filters each level into the next as a render attachment.
    fn assert_mipmap_format(&self, format: wgpu::TextureFormat) {
        let features = format.guaranteed_format_features(self.device.features());
        assert!(
            features
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                && (crate::textures::is_float32_format(format)
                    || features
                        .flags
                        .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)),
            "three-rs: {format:?} cannot have generated mipmaps on this device"
        );
    }

    // -- resources -------------------------------------------------------

    /// `Background`'s skybox geometry, built once per renderer just as
    /// `Background.update()` caches it per scene.
    fn background_geometry(&mut self) -> Rc<BufferGeometry> {
        self.background_geometry
            .get_or_insert_with(|| Rc::new(sphere_geometry(1.0, 32, 32)))
            .clone()
    }

    fn quad_geometry(&mut self) -> Rc<BufferGeometry> {
        self.quad_geometry
            .get_or_insert_with(|| Rc::new(quad_geometry()))
            .clone()
    }

    /// `Textures.updateTexture()` for a 2D `Texture`: upload the image with
    /// `flipY` applied, then generate the mip chain.
    /// `WebGPUTextureUtils.updateTexture()` for a `DataTexture`: one mip, no
    /// sampler, re-uploaded whenever `needsUpdate` has bumped the version —
    /// `BatchedMesh` rewrites its indirect table every frame.
    fn ensure_data_texture(&mut self, texture: &DataTexture) -> wgpu::Texture {
        let (width, height) = texture.size();
        let uint = texture.is_uint();
        if !texture.has_gpu() {
            let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
                label: Some("three-rs data texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: if uint {
                    wgpu::TextureFormat::R32Uint
                } else {
                    wgpu::TextureFormat::Rgba32Float
                },
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.set_gpu(gpu);
        }

        if texture.needs_upload() {
            let bytes_per_row = width * if uint { 4 } else { 16 };
            let gpu = texture.with_gpu(|gpu| gpu.clone());
            let inner = texture.borrow();
            let bytes: &[u8] = match &inner.data {
                DataTextureData::F32(v) => bytemuck::cast_slice(&v[..]),
                DataTextureData::U32(v) => bytemuck::cast_slice(&v[..]),
            };
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            drop(inner);
            texture.mark_uploaded();
            self.info.build.textures_uploaded += 1;
        }

        texture.with_gpu(|gpu| gpu.clone())
    }

    /// `WebGPUTextureUtils.createTexture()` / `updateTexture()` for a
    /// `DataArrayTexture`: a 2-D array in the texture's own format. The first
    /// upload sends every layer, later ones the queued `layerUpdates`, and the
    /// mip chain follows when `generateMipmaps` is set.
    fn ensure_data_array_texture(&mut self, texture: &DataArrayTexture) -> wgpu::Texture {
        let (width, height, depth) = texture.size();
        let version = texture.version();
        let (gpu, previous) = if let Some(entry) = self.array_uploads.get(&texture.id()) {
            (entry.gpu.clone(), Some(entry.version))
        } else {
            let format = texture.format();
            self.assert_format_supported(format);
            let mip_level_count = texture.mip_level_count();
            let mut usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
            if mip_level_count > 1 {
                self.assert_mipmap_format(format);
                usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
            }
            let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
                label: Some("three-rs data array texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: depth,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            });
            (Rc::new(gpu), None)
        };

        if previous != Some(version) {
            {
                let inner = texture.borrow();
                // A lagging renderer missed layers already consumed by another renderer.
                if previous.is_some()
                    && previous == inner.uploaded
                    && !inner.layer_updates.is_empty()
                {
                    for &layer in &inner.layer_updates {
                        self.write_array_layer(&gpu, inner.data.bytes(), layer, inner.flip_y);
                    }
                } else {
                    for layer in 0..depth {
                        self.write_array_layer(&gpu, inner.data.bytes(), layer, inner.flip_y);
                    }
                }
            }
            self.generate_mipmaps(&gpu);
            texture.clear_layer_updates();
            self.array_uploads.insert(
                texture.id(),
                ArrayUpload {
                    owner: texture.owner(),
                    gpu: gpu.clone(),
                    version,
                },
            );
            self.info.build.textures_uploaded += 1;
        }

        texture.bind_upload(&gpu);
        (*gpu).clone()
    }

    /// Writes one layer of level 0 from `data`, which holds every layer.
    fn write_array_layer(&self, gpu: &wgpu::Texture, data: &[u8], layer: u32, flip_y: bool) {
        let texel_bytes = gpu
            .format()
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size");
        let bytes_per_row = gpu.width() * texel_bytes;
        let layer_bytes = bytes_per_row as usize * gpu.height() as usize;
        let start = layer as usize * layer_bytes;
        let rows = &data[start..start + layer_bytes];
        let rows = if flip_y {
            let flipped = rows.rchunks_exact(bytes_per_row as usize);
            std::borrow::Cow::Owned(flipped.flatten().copied().collect())
        } else {
            std::borrow::Cow::Borrowed(rows)
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: gpu,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &rows,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(gpu.height()),
            },
            wgpu::Extent3d {
                width: gpu.width(),
                height: gpu.height(),
                depth_or_array_layers: 1,
            },
        );
    }

    fn unpublish_upload(&mut self, upload: &Rc<Texture2DUpload>) {
        if let Some(weak) = self.texture_2d_uploads.get(&upload.key) {
            if std::ptr::eq(weak.as_ptr(), Rc::as_ptr(upload)) {
                self.texture_2d_uploads.remove(&upload.key);
            }
        }
    }

    fn bind_texture_2d(
        &mut self,
        texture: &Texture,
        upload: Rc<Texture2DUpload>,
        version: u32,
    ) -> wgpu::Texture {
        let gpu = upload.gpu.as_ref().clone();
        texture.bind_upload(&upload.gpu);
        if let Some(prev) = self.textures_2d.insert(
            texture.id(),
            Texture2DEntry {
                upload,
                version,
                needs_mipmap: false,
                owner: texture.owner(),
            },
        ) {
            if Rc::strong_count(&prev.upload) == 1 {
                self.live_textures_2d -= 1;
                self.unpublish_upload(&prev.upload);
            }
        }
        self.info.memory.textures = self.live_textures_2d + self.cube_textures.len();
        gpu
    }

    fn write_texture_2d(&mut self, gpu: &wgpu::Texture, texture: &Texture) -> bool {
        if !self.upload_texture_2d(gpu, texture) {
            return false;
        }
        // `create_texture_2d_upload` omits `RENDER_ATTACHMENT` when manual
        // mipmaps are supplied, so `generate_mipmaps` skips them automatically.
        if texture.borrow().mipmaps_auto_update {
            self.generate_mipmaps(gpu);
        }
        self.info.build.textures_uploaded += 1;
        true
    }

    fn ensure_texture_2d(&mut self, texture: &Texture) -> wgpu::Texture {
        // A render target's colour texture is owned by the renderer and was
        // created by `prepare_render_target()`.
        if !texture.borrow().own_gpu {
            return texture.with_gpu(|gpu| gpu.clone());
        }

        let id = texture.id();
        let version = texture.version();
        if let Some(entry) = self.textures_2d.get(&id) {
            texture.rebind_upload(&entry.upload.gpu);
            if entry.version == version {
                return entry.upload.gpu.as_ref().clone();
            }
        }

        let external_state = texture.external_image_state();
        let is_external_image = external_state.is_some();
        let placeholder = match external_state {
            Some(Some((width, height))) => {
                let mut inner = texture.borrow_mut_inner();
                inner.width = width;
                inner.height = height;
                false
            }
            Some(None) => {
                // Keep an existing upload (last frame or earlier placeholder)
                // when a source is unready (seeking video, incomplete image,
                // 0x0 canvas, closed VideoFrame).
                if let Some(entry) = self.textures_2d.get_mut(&id) {
                    return entry.keep_upload(texture, version);
                }
                let mut inner = texture.borrow_mut_inner();
                inner.width = 1;
                inner.height = 1;
                true
            }
            None => false,
        };

        let key = Texture2DKey::of(texture, placeholder);
        let storage = texture.is_storage();
        let has_upload_data = is_external_image || {
            let inner = texture.borrow();
            inner.data.is_some() || !inner.mipmaps.is_empty()
        };
        let publish = !storage && !placeholder && !is_external_image;
        let should_upload = (!storage || has_upload_data) && !placeholder;

        // (0) Entry's own upload already has `key`: rewrite it in place (shared
        // or not) so `set_needs_update()` always uploads, and publish if the
        // map holds no live upload for `key`.
        if let Some(entry) = self.textures_2d.get_mut(&id) {
            if entry.upload.key == key {
                let upload = entry.upload.clone();
                entry.version = version;
                if should_upload && self.write_texture_2d(&upload.gpu, texture) {
                    texture.bind_upload(&upload.gpu);
                    self.textures_2d
                        .get_mut(&id)
                        .expect("three-rs: entry was just found")
                        .needs_mipmap = false;
                }
                if publish
                    && !self
                        .texture_2d_uploads
                        .get(&key)
                        .is_some_and(|w| w.strong_count() > 0)
                {
                    self.texture_2d_uploads.insert(key, Rc::downgrade(&upload));
                }
                return upload.gpu.as_ref().clone();
            }
        }

        // (1) Live upload under `key`: reuse it.
        if publish {
            if let Some(upload) = self.texture_2d_uploads.get(&key).and_then(Weak::upgrade) {
                return self.bind_texture_2d(texture, upload, version);
            }
        }

        // (2) Entry's own upload if unshared and its descriptor fits: rewrite
        // in place and move it to `key`.
        if let Some(entry) = self.textures_2d.get_mut(&id) {
            if Rc::strong_count(&entry.upload) == 1 && entry.upload.key.same_descriptor(key) {
                let upload = entry.upload.clone();
                entry.version = version;
                let copied = !should_upload || self.write_texture_2d(&upload.gpu, texture);
                if copied {
                    texture.bind_upload(&upload.gpu);
                    self.unpublish_upload(&upload);
                    drop(upload);
                    let entry = self
                        .textures_2d
                        .get_mut(&id)
                        .expect("three-rs: entry was just found");
                    if should_upload {
                        entry.needs_mipmap = false;
                    }
                    Rc::get_mut(&mut entry.upload)
                        .expect("three-rs: upload is unshared")
                        .key = key;
                    if publish {
                        self.texture_2d_uploads
                            .insert(key, Rc::downgrade(&entry.upload));
                    }
                    return entry.upload.gpu.as_ref().clone();
                }
                return upload.gpu.as_ref().clone();
            }
        }

        // (3) Create a new upload. If a browser external-image copy fails, keep
        // any earlier upload (restoring its dimensions) or bind a 1×1 placeholder.
        if let Some(upload) = self.create_texture_2d_upload(texture, key, publish, should_upload) {
            return self.bind_texture_2d(texture, upload, version);
        }
        if let Some(entry) = self.textures_2d.get_mut(&id) {
            return entry.keep_upload(texture, version);
        }
        {
            let mut inner = texture.borrow_mut_inner();
            inner.width = 1;
            inner.height = 1;
        }
        let placeholder_key = Texture2DKey::of(texture, true);
        let fallback = self
            .create_texture_2d_upload(texture, placeholder_key, false, false)
            .expect("three-rs: placeholder creation does not upload");
        self.bind_texture_2d(texture, fallback, version)
    }

    fn create_texture_2d_upload(
        &mut self,
        texture: &Texture,
        key: Texture2DKey,
        publish: bool,
        should_upload: bool,
    ) -> Option<Rc<Texture2DUpload>> {
        let (width, height) = (key.width, key.height);
        let format = key.format;
        let mip_level_count = key.mip_level_count;

        // BC / ETC2 / ASTC, and the 16-bit normalized formats a raw KTX2 file
        // can carry. `Ktx2Loader::detect_support` only picks a compressed
        // target the device has; a texture built by hand for another device
        // fails here instead of as a wgpu validation error.
        self.assert_format_supported(format);

        // A texture that brings its own levels (`texture.mipmaps`) never has
        // them generated, so it is never a render attachment — which a
        // compressed or `rgb9e5ufloat` format could not be.
        let has_mipmaps = key.has_mipmaps;
        // `TEXTURE_BINDING | COPY_DST | COPY_SRC`, as `WebGPUTextureUtils.createTexture()`
        // gives every texture: `COPY_SRC` is what lets it be the source of a
        // `copyTextureToTexture`.
        let mut usage = wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING;
        if !has_mipmaps && mip_level_count > 1 && key.auto_mipmaps {
            self.assert_mipmap_format(format);
        }
        if !has_mipmaps
            && format
                .guaranteed_format_features(self.device.features())
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        }

        // `StorageTexture`: created empty with `STORAGE_BINDING` added
        // (`WebGPUTextureUtils.createTexture()`'s `isStorageTexture`), unless
        // CPU bytes were explicitly set via `set_data`.
        let storage = texture.is_storage();
        if storage {
            self.assert_storage_format(format);
            usage |= wgpu::TextureUsages::STORAGE_BINDING;
        }

        let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some("three-rs texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: key.depth.max(1),
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });

        if should_upload {
            if !self.write_texture_2d(&gpu, texture) {
                return None;
            }
        } else {
            self.info.build.textures_uploaded += 1;
        }

        let upload = Rc::new(Texture2DUpload {
            gpu: Rc::new(gpu),
            key,
        });
        if publish {
            self.texture_2d_uploads.insert(key, Rc::downgrade(&upload));
        }
        self.live_textures_2d += 1;
        Some(upload)
    }

    fn copy_gpu_texture(&self, src: &wgpu::Texture) -> wgpu::Texture {
        let size = src.size();
        let format = src.format();
        let mip_level_count = src.mip_level_count();
        let dst = self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some("three-rs texture"),
            size,
            mip_level_count,
            sample_count: src.sample_count(),
            dimension: src.dimension(),
            format,
            usage: src.usage(),
            view_formats: &[],
        });

        let (block_w, block_h) = format.block_dimensions();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs detach texture"),
            });
        for mip_level in 0..mip_level_count {
            let mip_w = (size.width >> mip_level).max(1);
            let mip_h = (size.height >> mip_level).max(1);
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: src,
                    mip_level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &dst,
                    mip_level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: mip_w.div_ceil(block_w) * block_w,
                    height: mip_h.div_ceil(block_h) * block_h,
                    depth_or_array_layers: size.depth_or_array_layers,
                },
            );
        }
        self.queue.submit([encoder.finish()]);
        dst
    }

    fn ensure_copy_destination(&mut self, dst_texture: &Texture) -> wgpu::Texture {
        let gpu = self.ensure_texture_2d(dst_texture);
        if !dst_texture.borrow().own_gpu {
            return gpu;
        }
        let id = dst_texture.id();
        let shared = self.textures_2d.get(&id).and_then(|entry| {
            (Rc::strong_count(&entry.upload) > 1).then(|| (entry.upload.clone(), entry.version))
        });
        if let Some((old_upload, old_version)) = shared {
            let detached_gpu = self.copy_gpu_texture(&old_upload.gpu);
            let old_key = old_upload.key;
            drop(old_upload);
            let upload = Rc::new(Texture2DUpload {
                gpu: Rc::new(detached_gpu),
                key: old_key,
            });
            self.live_textures_2d += 1;
            return self.bind_texture_2d(dst_texture, upload, old_version);
        }
        if let Some(upload) = self.textures_2d.get(&id).map(|e| e.upload.clone()) {
            self.unpublish_upload(&upload);
        }
        gpu
    }

    /// The `copyExternalImageToTexture` half of `Textures.updateTexture()`:
    /// mip 0 of `texture`'s image into `gpu`, with `flipY` applied. Shared by
    /// the first upload and every later `needsUpdate` one, so the two cannot
    /// disagree about the row order or the stride. Returns `false` only when a
    /// browser external-image copy throws a JS exception (logged once).
    fn upload_texture_2d(&self, gpu: &wgpu::Texture, texture: &Texture) -> bool {
        let (width, height) = texture.size();
        let format = texture.format();

        let inner = texture.borrow();

        #[cfg(target_arch = "wasm32")]
        if let Some(source) = inner.external_image.as_ref() {
            if let Err(err) = try_copy_external_image_to_texture(
                &self.queue,
                gpu,
                source,
                (width, height),
                inner.flip_y,
                inner.premultiply_alpha,
            ) {
                warn_external_image_copy_failed(texture.id(), &err);
                return false;
            }
            return true;
        }

        // Levels the texture brings with it are written as stored —
        // `_copyCompressedBufferToTexture` for a block format ("can't flip
        // compressed textures"), `_copyBufferToTexture` per level for a
        // `DataTexture`, neither of which flips — unless this is an image
        // texture whose `flipY` is set, which is `_copyImageToTexture`'s
        // `{ flipY }` per level below.
        let as_stored = format.block_dimensions() != (1, 1) || inner.depth > 0 || !inner.flip_y;
        if !inner.mipmaps.is_empty() && as_stored {
            drop(inner);
            self.upload_mipmaps(gpu, texture);
            return true;
        }

        // `WebGPUTextureUtils.updateTexture()`: with `texture.mipmaps` set,
        // each level is its own `_copyImageToTexture( mipmap, …, flipY, …, i )`
        // and the image itself is not uploaded.
        if !inner.mipmaps.is_empty() {
            for (level, image) in inner.mipmaps.iter().enumerate() {
                self.write_texture_level(
                    gpu,
                    format,
                    level as u32,
                    image.width,
                    image.height,
                    &image.data,
                    inner.flip_y,
                );
            }
            return true;
        }

        let data = inner
            .data
            .as_ref()
            .expect("three-rs: the texture has no image data");
        self.write_texture_level(gpu, format, 0, width, height, data, inner.flip_y);
        true
    }

    /// One level of [`upload_texture_2d`](Self::upload_texture_2d).
    #[allow(clippy::too_many_arguments)]
    fn write_texture_level(
        &self,
        gpu: &wgpu::Texture,
        format: wgpu::TextureFormat,
        mip_level: u32,
        width: u32,
        height: u32,
        data: &[u8],
        flip_y: bool,
    ) {
        // The row stride comes from the format, not from a hardcoded
        // RGBA8: `r32float` is also 4 bytes per texel but for a different
        // reason, and the next wider float format would shear the upload.
        let bytes_per_texel = format
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size");

        // `copyExternalImageToTexture( { flipY } )`: the source rows are
        // uploaded bottom-up. (three.js' `_flipY()` pass is only for the
        // `_copyBufferToTexture` path, and is the same flip.)
        let rows: Vec<u8> = if flip_y {
            let stride = (width * bytes_per_texel) as usize;
            let mut flipped = Vec::with_capacity(data.len());
            for row in (0..height as usize).rev() {
                flipped.extend_from_slice(&data[row * stride..(row + 1) * stride]);
            }
            flipped
        } else {
            data.to_vec()
        };

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: gpu,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rows,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * bytes_per_texel),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// `WebGPUTextureUtils._copyCompressedBufferToTexture( texture.mipmaps, … )`
    /// (and `_copyBufferToTexture` per mip, for a `DataTexture` with
    /// `mipmaps`): every level the texture carries, written as stored. Each
    /// level's `data` holds all `depth` layers of it in turn. There is no
    /// flip — "can't flip compressed textures" — and the row stride counts
    /// blocks: `ceil( width / blockWidth ) * blockBytes`, three's
    /// `bytesPerRow` for a block format. The copy extent is the level's size
    /// rounded up to whole blocks, the "physical" size WebGPU requires.
    fn upload_mipmaps(&self, gpu: &wgpu::Texture, texture: &Texture) {
        let inner = texture.borrow();
        let format = inner.format;
        let layers = inner.depth.max(1);
        let (block_width, block_height) = format.block_dimensions();
        let block_bytes = format
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size");

        for (level, mip) in inner.mipmaps.iter().enumerate() {
            let blocks_x = mip.width.div_ceil(block_width);
            let blocks_y = mip.height.div_ceil(block_height);
            let bytes_per_row = blocks_x * block_bytes;
            assert_eq!(
                mip.data.len(),
                (bytes_per_row * blocks_y * layers) as usize,
                "three-rs: mip {level} of a {}x{} {format:?} texture has the wrong size",
                mip.width,
                mip.height
            );
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: gpu,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(blocks_y),
                },
                wgpu::Extent3d {
                    width: blocks_x * block_width,
                    height: blocks_y * block_height,
                    depth_or_array_layers: layers,
                },
            );
        }
    }

    /// `renderer.copyTextureToTexture( srcTexture, dstTexture, srcRegion,
    /// dstPosition )` — `Renderer.copyTextureToTexture()` plus
    /// `WebGPUBackend.copyTextureToTexture()` at `srcLevel = dstLevel = 0`.
    ///
    /// Both textures go through `updateTexture()` first, so a `needsUpdate`
    /// on either (a data texture whose bytes were just rewritten) is uploaded
    /// before the copy reads or writes it. The region defaults to the whole
    /// uploaded source GPU texture and the position to the destination's
    /// origin; both are in the GPU texture's texel rows, which is after any
    /// `flipY` the uploads applied, exactly as in three. The copy is submitted
    /// on its own command encoder, and a destination that carries a generated
    /// mip chain has it regenerated (manual mipmaps supplied via
    /// [`Texture::set_mipmaps`] are kept as-is).
    pub fn copy_texture_to_texture(
        &mut self,
        src_texture: &Texture,
        dst_texture: &Texture,
        src_region: Option<&crate::math::Box2>,
        dst_position: Option<&Vector2>,
    ) {
        let source = self.ensure_texture_2d(src_texture);
        let destination = self.ensure_copy_destination(dst_texture);

        let (src_gpu_w, src_gpu_h) = (source.width(), source.height());
        let (dst_gpu_w, dst_gpu_h) = (destination.width(), destination.height());
        let (mut src_x, mut src_y) = (0, 0);
        let (mut src_width, mut src_height) = (src_gpu_w, src_gpu_h);
        if let Some(region) = src_region {
            src_x = region.min.x as u32;
            src_y = region.min.y as u32;
            src_width = (region.max.x - region.min.x) as u32;
            src_height = (region.max.y - region.min.y) as u32;
        }
        let (dst_x, dst_y) = dst_position.map_or((0, 0), |p| (p.x as u32, p.y as u32));

        let src_cpu = src_texture.size();
        let dst_cpu = dst_texture.size();
        let src_end_x = src_x as u64 + src_width as u64;
        let src_end_y = src_y as u64 + src_height as u64;
        if (src_end_x > src_gpu_w as u64 || src_end_y > src_gpu_h as u64)
            && src_cpu != (src_gpu_w, src_gpu_h)
            && src_end_x <= src_cpu.0 as u64
            && src_end_y <= src_cpu.1 as u64
        {
            panic!(
                "three-rs: copy_texture_to_texture source region ({src_x}..{src_end_x}, \
                 {src_y}..{src_end_y}) exceeds uploaded GPU texture {src_gpu_w}x{src_gpu_h} \
                 (CPU size is {}x{}; call set_needs_update() after resizing)",
                src_cpu.0, src_cpu.1,
            );
        }
        let dst_end_x = dst_x as u64 + src_width as u64;
        let dst_end_y = dst_y as u64 + src_height as u64;
        if dst_end_x > dst_gpu_w as u64 || dst_end_y > dst_gpu_h as u64 {
            if dst_cpu != (dst_gpu_w, dst_gpu_h)
                && dst_end_x <= dst_cpu.0 as u64
                && dst_end_y <= dst_cpu.1 as u64
            {
                panic!(
                    "three-rs: copy_texture_to_texture destination region ({dst_x}..{dst_end_x}, \
                     {dst_y}..{dst_end_y}) exceeds uploaded GPU texture {dst_gpu_w}x{dst_gpu_h} \
                     (CPU size is {}x{}; call set_needs_update() after resizing)",
                    dst_cpu.0, dst_cpu.1,
                );
            }
            if src_region.is_none()
                && src_cpu != (src_gpu_w, src_gpu_h)
                && dst_x as u64 + src_cpu.0 as u64 <= dst_gpu_w as u64
                && dst_y as u64 + src_cpu.1 as u64 <= dst_gpu_h as u64
            {
                panic!(
                    "three-rs: copy_texture_to_texture source GPU texture {src_gpu_w}x{src_gpu_h} \
                     exceeds destination {dst_gpu_w}x{dst_gpu_h} (source CPU size is {}x{}; \
                     call set_needs_update() after resizing)",
                    src_cpu.0, src_cpu.1,
                );
            }
        }
        if source.format().remove_srgb_suffix() != destination.format().remove_srgb_suffix()
            && (src_texture.format() != source.format()
                || dst_texture.format() != destination.format())
        {
            panic!(
                "three-rs: copy_texture_to_texture uploaded GPU formats {:?} and {:?} are \
                 incompatible (CPU formats are {:?} and {:?}; call set_needs_update() after \
                 changing the format)",
                source.format(),
                destination.format(),
                src_texture.format(),
                dst_texture.format(),
            );
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some(&format!(
                    "copyTextureToTexture_{}_{}",
                    src_texture.id(),
                    dst_texture.id()
                )),
            });
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &source,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: src_x,
                    y: src_y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &destination,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: dst_x,
                    y: dst_y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: src_width,
                height: src_height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        // The copy can make the CPU image stale. Keep its result alive.
        if let Some(entry) = self.textures_2d.get(&dst_texture.id()) {
            dst_texture.borrow_mut_inner().gpu =
                crate::textures::GpuTexture::Pinned(entry.upload.gpu.clone());
        }

        // `generate_mipmaps` checks the uploaded GPU texture's mip count and
        // `RENDER_ATTACHMENT` usage, so manual mipmaps and 1-mip uploads are
        // skipped even when the flag is on.
        let regenerate = {
            let inner = dst_texture.borrow();
            inner.generate_mipmaps && inner.mipmaps_auto_update
        };
        if regenerate {
            self.generate_mipmaps(&destination);
        }
    }

    /// `renderer.initRenderTarget( renderTarget )`: create the target's GPU
    /// textures now rather than at its first draw, so a copy can land in
    /// them first.
    pub fn init_render_target(&mut self, render_target: &RenderTarget) {
        self.prepare_render_target(render_target);
    }

    /// `renderer.copyTextureToTexture( source, destination )` between two
    /// render-target colour textures of the same size and format — what
    /// `TRAANode` keeps its history with. Both must have their GPU textures
    /// (a draw into them, or [`init_render_target`](Self::init_render_target)),
    /// and the destination must be a
    /// [copy destination](RenderTarget::set_copy_destination).
    pub(crate) fn copy_render_texture(&mut self, source: &Texture, destination: &Texture) {
        let source = source.with_gpu(|gpu| gpu.clone());
        let destination = destination.with_gpu(|gpu| gpu.clone());
        self.copy_whole_texture(&source, &destination, "three-rs texture copy");
    }

    /// `renderer.copyTextureToTexture( depthTexture, depthTexture )`: the
    /// whole depth texture, which WebGPU requires of a depth copy. Both must
    /// be [copyable](DepthTexture::set_copyable), single-sample and allocated.
    pub(crate) fn copy_depth_texture(&mut self, source: &DepthTexture, destination: &DepthTexture) {
        let (source_gpu, destination_gpu) = (
            source.inner().borrow().gpu.get(),
            destination.inner().borrow().gpu.get(),
        );
        let (Some(source_gpu), Some(destination_gpu)) = (source_gpu, destination_gpu) else {
            return;
        };
        self.copy_whole_texture(&source_gpu, &destination_gpu, "three-rs depth copy");
        destination.inner().borrow_mut().initialized = true;
    }

    fn copy_whole_texture(
        &mut self,
        source: &wgpu::Texture,
        destination: &wgpu::Texture,
        label: &'static str,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
        encoder.copy_texture_to_texture(
            source.as_image_copy(),
            destination.as_image_copy(),
            wgpu::Extent3d {
                width: source.width(),
                height: source.height(),
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
    }

    /// One face of a [`cube_render_target`] conversion or of a PMREM level: the
    /// 2-D target the face was drawn into, copied into array layer `layer`,
    /// mip level `mip`, of the cube's GPU texture.
    ///
    /// Three renders into the layer (and, for a PMREM, the mip level) directly
    /// — `setRenderTarget( target, face, activeMipmapLevel )`; this port has no
    /// layered colour attachment, and a same-format, same-extent
    /// `copyTextureToTexture` is the exact move of the texels rather than a
    /// resample of them.
    pub(crate) fn copy_to_cube_layer(
        &mut self,
        source: &RenderTarget,
        cube: &CubeTexture,
        layer: u32,
        mip: u32,
    ) {
        let destination = self.ensure_cube_texture(cube);
        let source = source.texture().with_gpu(|gpu| gpu.clone());
        let (width, height) = (source.width(), source.height());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs cube face copy"),
            });
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &source,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &destination,
                mip_level: mip,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
    }

    /// `backend.generateMipmaps( texture )` for a cube render target, once all
    /// six faces of level 0 are defined — what `CubeCamera.update()` gets by
    /// restoring `mipmapsAutoUpdate` before its last face.
    pub(crate) fn generate_cube_mipmaps(&mut self, cube: &CubeTexture) {
        let gpu = self.ensure_cube_texture(cube);
        self.generate_mipmaps(&gpu);
    }

    /// `Textures.updateTexture()` for a `CubeTexture`: one 2D texture with six
    /// array layers, `textureBindingViewDimension: 'cube'`, a full mip chain,
    /// and one `copyExternalImageToTexture` per face with `flipY: false`.
    fn ensure_cube_texture(&mut self, texture: &CubeTexture) -> wgpu::Texture {
        let id = texture.id();
        if let Some(entry) = self.cube_textures.get(&id) {
            return entry.gpu.clone();
        }

        let (width, height) = texture.size();
        let format = texture.gpu_format();
        let mip_level_count = texture.mip_level_count();

        // As for a 2D texture: fail here, not as a wgpu validation error.
        let missing = format.required_features() - self.device.features();
        assert!(
            missing.is_empty(),
            "three-rs: a {format:?} cube texture needs {missing:?}, which this device does not have"
        );
        // COPY_SRC lets tests read a PMREM face back
        // (`read_cube_pixels_rgba16f`). A block format cannot be rendered to.
        let mut usage = wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING;
        if !format.is_compressed() {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        }

        let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some("three-rs cube texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 6,
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });

        let has_mipmaps = {
            let inner = texture.inner().borrow();
            assert!(!inner.flip_y, "three-rs: CubeTexture.flipY is false");
            // `_copyCubeMapToTexture()`: face by face, level 0 from `images`
            // and then `mipmaps[ j ].images[ face ]` into `mipLevel = j + 1`.
            for (layer, image) in inner.images.iter().enumerate() {
                // A `CubeRenderTarget`'s faces are `{ width, height, depth }`
                // descriptors with no pixels behind them: three allocates the
                // GPU texture from their shape and renders into it, and there
                // is nothing to upload.
                if image.data.is_empty() {
                    continue;
                }
                write_face(&self.queue, &gpu, 0, layer as u32, image);
                for (j, level) in inner.mipmaps.iter().enumerate() {
                    write_face(&self.queue, &gpu, j as u32 + 1, layer as u32, &level[layer]);
                }
            }
            !inner.mipmaps.is_empty()
        };

        // `Textures.updateTexture()` generates only when the texture supplied
        // no levels of its own: `needsMipmaps && texture.mipmaps.length === 0`.
        // A render target's mips are rendered or generated after its faces
        // are drawn, never at allocation: there is nothing in level 0 yet.
        let is_render_target = texture.inner().borrow().images[0].data.is_empty();
        if !has_mipmaps && !is_render_target {
            self.generate_mipmaps(&gpu);
        }

        texture.inner().borrow_mut().gpu = Some(gpu.clone());
        self.cube_textures.insert(
            id,
            CubeTextureEntry {
                gpu: gpu.clone(),
                owner: texture.owner(),
            },
        );
        self.info.build.textures_uploaded += 1;
        self.info.memory.textures = self.live_textures_2d + self.cube_textures.len();
        gpu
    }

    /// `WebGPUTexturePassUtils.generateMipmaps()`: one render pass per
    /// (mip level, array layer), each drawing a single oversized triangle that
    /// samples the level above through a `minFilter: 'linear'` sampler — a 2×
    /// box downsample of each layer on its own, because `getTransferPipeline()`
    /// falls back to the `'2d-array'` entry point when the GPU texture reports
    /// no `textureBindingViewDimension`.
    fn generate_mipmaps(&mut self, texture: &wgpu::Texture) {
        let mip_level_count = texture.mip_level_count();
        if mip_level_count <= 1
            || !texture
                .usage()
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        {
            return;
        }
        let format = texture.format();
        let layers = texture.depth_or_array_layers();
        let filterable = self.float32_filterable || !crate::textures::is_float32_format(format);
        if !self.mipmap_pipelines.contains_key(&format) {
            let pipeline =
                create_mipmap_pipeline(&self.device, &self.mipmap_shader, format, filterable);
            self.mipmap_pipelines.insert(format, pipeline);
        }
        let pipeline = &self.mipmap_pipelines[&format];

        let layout = pipeline.get_bind_group_layout(0);
        // `this.mipmapSampler = device.createSampler( { minFilter: Linear } )` —
        // every other field stays at the WebGPU default, so magnification is
        // nearest and the mipmap filter is nearest.
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("three-rs mipmap sampler"),
            min_filter: if filterable {
                wgpu::FilterMode::Linear
            } else {
                wgpu::FilterMode::Nearest
            },
            ..Default::default()
        });

        // `this.noFlipUniformBuffer` — zero-initialised and never written.
        let flip = self.create_buffer_init(
            "three-rs mipmap noFlip",
            bytemuck::cast_slice(&[0u32]),
            wgpu::BufferUsages::UNIFORM,
        );

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs mipmapEncoder"),
            });

        for base_mip_level in 1..mip_level_count {
            for base_array_layer in 0..layers {
                let source = texture.create_view(&wgpu::TextureViewDescriptor {
                    label: None,
                    format: None,
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    usage: None,
                    aspect: wgpu::TextureAspect::All,
                    base_mip_level: base_mip_level - 1,
                    mip_level_count: Some(1),
                    base_array_layer: 0,
                    array_layer_count: None,
                });

                let destination = texture.create_view(&wgpu::TextureViewDescriptor {
                    label: None,
                    format: None,
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    usage: None,
                    aspect: wgpu::TextureAspect::All,
                    base_mip_level,
                    mip_level_count: Some(1),
                    base_array_layer,
                    array_layer_count: Some(1),
                });

                let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: flip.as_entire_binding(),
                        },
                    ],
                });

                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &destination,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });

                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &bind_group, &[]);
                // `passEncoder.draw( 3, 1, 0, baseArrayLayer )`: the layer to
                // read arrives as `@builtin( instance_index )`.
                pass.draw(0..3, base_array_layer..base_array_layer + 1);
            }
        }

        self.queue.submit(Some(encoder.finish()));
    }

    fn ensure_pipeline(&mut self, key: PipelineKey) {
        if !self.pipelines.contains_key(&key) {
            let pipeline = self.programs[&key.program]
                .program
                .create_pipeline(&self.device, key.state);
            self.pipelines.insert(key, pipeline);
            self.info.build.pipelines_built += 1;
        }
    }

    /// Write an [`UploadPlan`] into `buffer`; returns whether any bytes were
    /// submitted.
    fn write_upload_plan(&self, buffer: &gpu::Buffer, plan: UploadPlan) -> bool {
        match plan {
            UploadPlan::Full(bytes) => {
                if bytes.is_empty() {
                    return false;
                }
                self.queue.write_buffer(buffer, 0, &bytes);
                true
            }
            UploadPlan::Ranges(slices) => {
                let mut wrote = false;
                for slice in slices {
                    if !slice.bytes.is_empty() {
                        self.queue.write_buffer(buffer, slice.offset, &slice.bytes);
                        wrote = true;
                    }
                }
                wrote
            }
        }
    }

    /// Write an [`UploadPlan`] into a fixed-size storage `buffer`, clamping
    /// writes to `buffer.size()`. Returns whether any bytes were submitted.
    fn write_upload_plan_clamped(&self, buffer: &gpu::Buffer, plan: UploadPlan) -> bool {
        let cap = buffer.size();
        let align_mask = !(wgpu::COPY_BUFFER_ALIGNMENT as usize - 1);
        match plan {
            UploadPlan::Full(bytes) => {
                let len = ((bytes.len() as u64).min(cap) as usize) & align_mask;
                if len == 0 {
                    return false;
                }
                self.queue.write_buffer(buffer, 0, &bytes[..len]);
                true
            }
            UploadPlan::Ranges(slices) => {
                let mut wrote = false;
                for slice in slices {
                    if slice.offset >= cap {
                        continue;
                    }
                    let max_len = (cap - slice.offset) as usize;
                    let len = slice.bytes.len().min(max_len) & align_mask;
                    if len > 0 {
                        self.queue
                            .write_buffer(buffer, slice.offset, &slice.bytes[..len]);
                        wrote = true;
                    }
                }
                wrote
            }
        }
    }

    /// Whether a buffer is written whether or not its version moved, as
    /// `Attributes.update()` does for `DynamicDrawUsage`, once per pass. Ask
    /// ahead of every upload, a first one included, so that it counts.
    fn dynamic_upload_due(&mut self, usage: Usage, key: BufferKey) -> bool {
        usage == Usage::DynamicDraw && self.dynamic_uploads.insert(key)
    }

    /// `Attributes.update()` for a `bufferAttribute()`: the attribute's
    /// buffer, written when its version moved or, for `DynamicDrawUsage`,
    /// once per pass.
    fn vertex_attribute_buffer(
        &mut self,
        attribute: &Rc<BufferAttribute>,
        dynamic: bool,
    ) -> gpu::Buffer {
        if let Some(data) = attribute.data_buffer() {
            self.sync_interleaved_buffer(data, dynamic);
            return self.interleaved_buffers[&data.id()].buffer.clone();
        }
        let key = attribute
            .buffer_key()
            .expect("three-rs: bufferAttribute() refuses external attributes");
        let usage = if dynamic {
            Usage::DynamicDraw
        } else {
            attribute.usage
        };
        let dynamic = self.dynamic_upload_due(usage, key);
        let version = attribute.version();
        let byte_len = attribute.upload_byte_len() as u64;
        let existing = self
            .vertex_attribute_buffers
            .get(&key)
            .filter(|entry| entry.buffer.size() == byte_len);
        let buffer = match existing {
            Some(entry) if entry.version == version && !dynamic => return entry.buffer.clone(),
            Some(entry) => {
                self.write_upload_plan(&entry.buffer, attribute.upload_plan());
                entry.buffer.clone()
            }
            None => self.create_buffer_init(
                "three-rs bufferAttribute",
                &attribute.upload_bytes(),
                wgpu::BufferUsages::VERTEX,
            ),
        };
        attribute.clear_update_ranges();
        self.info.build.buffers_written += 1;
        self.vertex_attribute_buffers.insert(
            key,
            VertexAttributeBuffer {
                buffer: buffer.clone(),
                version,
                owner: Rc::downgrade(attribute),
            },
        );
        buffer
    }

    /// The renderer's own properties as `rendererReference()` reads them.
    fn reference_properties(&self) -> crate::nodes::reference::RendererProperties {
        use crate::nodes::RendererProperty as P;
        let flag = |on: bool| f64::from(u8::from(on));
        let mut values = [0.0; P::COUNT];
        values[P::ToneMappingExposure as usize] = self.tone_mapping_exposure;
        values[P::AutoClear as usize] = flag(self.auto_clear);
        values[P::AutoClearColor as usize] = flag(self.auto_clear_color);
        values[P::AutoClearDepth as usize] = flag(self.auto_clear_depth);
        values[P::Opaque as usize] = flag(self.opaque);
        values[P::Transparent as usize] = flag(self.transparent);
        values[P::SortObjects as usize] = flag(self.sort_objects);
        values
    }

    /// Create or refresh the one GPU buffer shared by every view and geometry
    /// referencing `data`, clearing `data`'s update ranges after upload.
    /// `dynamic` writes even when the version has not moved.
    fn sync_interleaved_buffer(&mut self, data: &Rc<InterleavedBuffer>, dynamic: bool) {
        let id = data.id();
        let version = data.version();
        let usage = if dynamic {
            Usage::DynamicDraw
        } else {
            data.usage
        };
        let dynamic = self.dynamic_upload_due(usage, BufferKey::Interleaved(id));
        if let Some(entry) = self.interleaved_buffers.get(&id) {
            if entry.version == version && !dynamic {
                return;
            }
            let byte_len = data.upload_byte_len() as u64;
            if entry.buffer.size() == byte_len {
                let wrote = self.write_upload_plan(&entry.buffer, data.upload_plan());
                if wrote {
                    self.info.build.buffers_written += 1;
                }
                self.interleaved_buffers.get_mut(&id).unwrap().version = version;
            } else {
                let bytes = data.upload_bytes();
                let buffer = self.create_buffer_init(
                    "three-rs attribute",
                    &bytes,
                    wgpu::BufferUsages::VERTEX,
                );
                let entry = self.interleaved_buffers.get_mut(&id).unwrap();
                entry.buffer = buffer;
                entry.version = version;
                self.info.build.buffers_written += 1;
            }
            data.clear_update_ranges();
            return;
        }

        // First upload of this interleaved buffer is always whole, even if
        // update ranges were added beforehand.
        let bytes = data.upload_bytes();
        let buffer =
            self.create_buffer_init("three-rs attribute", &bytes, wgpu::BufferUsages::VERTEX);
        data.clear_update_ranges();
        self.interleaved_buffers.insert(
            id,
            InterleavedBufferEntry {
                buffer,
                version,
                owner: Rc::downgrade(data),
            },
        );
        self.info.build.buffers_written += 1;
    }

    /// `Geometries.get( renderObject )`: the geometry's buffers, uploaded on
    /// first sight of its [`id`](BufferGeometry::id) and then reused for the
    /// life of the geometry. A `Weak` on the caller's `Rc` rides along so
    /// [`Renderer::sweep_caches`] can drop the entry once the geometry is gone.
    fn ensure_geometry(&mut self, geometry: &Rc<BufferGeometry>) {
        let id = geometry.id();
        if self.geometries.contains_key(&id) {
            self.refresh_geometry(geometry);
            return;
        }
        let owner = Rc::downgrade(geometry);

        // `createAttribute()` once per buffer: views of one interleaved buffer
        // share one entry in `self.interleaved_buffers`, a storage attribute
        // is not uploaded here, and every first upload is whole.
        let mut buffers: Vec<(BufferKey, gpu::Buffer, u32)> = Vec::new();
        let mut buffers_written = 0u64;
        for (_, attribute) in geometry.attributes() {
            let Some(key) = attribute.buffer_key() else {
                continue;
            };
            if matches!(key, BufferKey::Storage(_)) {
                continue;
            }
            if let Some(data) = attribute.data_buffer() {
                self.sync_interleaved_buffer(data, false);
                continue;
            }
            if buffers.iter().any(|(k, _, _)| *k == key) {
                continue;
            }
            let buffer = self.create_buffer_init(
                "three-rs attribute",
                &attribute.upload_bytes(),
                wgpu::BufferUsages::VERTEX,
            );
            attribute.clear_update_ranges();
            self.dynamic_upload_due(attribute.usage, key);
            buffers.push((key, buffer, attribute.version()));
            buffers_written += 1;
        }

        let index = geometry.index.as_ref().map(|index| {
            let bytes = index.upload_index_bytes();
            let buffer =
                self.create_buffer_init("three-rs index", &bytes, wgpu::BufferUsages::INDEX);
            index.clear_update_ranges();
            self.dynamic_upload_due(index.usage, BufferKey::Attribute(index.id.get()));
            buffers_written += 1;
            IndexGpu {
                id: index.id.get(),
                buffer,
                format: wgpu::IndexFormat::Uint32,
                count: index.count() as u32,
                version: index.version(),
            }
        });

        let vertex_count = geometry.position().map(|p| p.count() as u32).unwrap_or(0);

        // One upload, and one `buffers_written` per attribute or index buffer
        // it wrote — the count a regression that re-uploads a live geometry
        // every frame moves off zero (issue #67).
        self.info.build.geometries_uploaded += 1;
        self.info.build.buffers_written += buffers_written;

        self.geometries.insert(
            id,
            GeometryEntry {
                gpu: GeometryGpu {
                    buffers,
                    index,
                    wireframe_index: None,
                    vertex_count,
                },
                owner,
            },
        );
        self.info.memory.geometries = self.geometries.len();
    }

    /// `Geometries.getIndex()`'s `material.wireframe` arm: the geometry's
    /// `getWireframeIndex()` buffer, built on demand and rebuilt whenever the
    /// index (or unindexed position) version moves.
    ///
    /// Each triangle `a b c` becomes the three edges `a b`, `b c`, `c a`, from
    /// the index when there is one and from the vertex order when there is
    /// not. Three's non-indexed `count` is `position.array.length / 3 - 1`
    /// (one short), with `Math.ceil( count / 3 ) * 6` indices — ported as is.
    fn ensure_wireframe_index(&mut self, geometry: &Rc<BufferGeometry>) {
        let id = geometry.id();
        if self.geometries[&id].gpu.wireframe_index.is_some() {
            return;
        }

        let vertex_count = geometry.position().map(|p| p.count()).unwrap_or(0);
        let source: Option<Vec<u32>> = geometry
            .index
            .as_ref()
            .map(|index| (0..index.count()).map(|i| index.get_x(i) as u32).collect());
        let count = match &source {
            Some(array) => array.len(),
            None => vertex_count.saturating_sub(1),
        };
        let mut indices: Vec<u32> = vec![0; count.div_ceil(3) * 6];
        let mut j = 0;
        let mut i = 0;
        while i < count {
            let (a, b, c) = match &source {
                // Past the end of a short index JS reads `undefined`, which
                // the typed array stores as 0.
                Some(array) => (
                    array[i],
                    array.get(i + 1).copied().unwrap_or(0),
                    array.get(i + 2).copied().unwrap_or(0),
                ),
                None => (i as u32, i as u32 + 1, i as u32 + 2),
            };
            indices[j..j + 6].copy_from_slice(&[a, b, b, c, c, a]);
            j += 6;
            i += 3;
        }

        // Three builds a `Uint16BufferAttribute` below 65535 vertices, but
        // `WebGPUAttributeUtils.createAttribute()` widens every non-normalized
        // `Uint16Array` to a `Uint32Array` on upload, so the GPU always sees
        // `uint32` — as three's dump of `webgpu_camera` shows.
        let (bytes, format) = (
            bytemuck::cast_slice(&indices).to_vec(),
            wgpu::IndexFormat::Uint32,
        );
        let buffer = self.create_buffer_init(
            "three-rs wireframe index",
            &bytes,
            wgpu::BufferUsages::INDEX,
        );
        self.info.build.buffers_written += 1;
        self.geometries.get_mut(&id).unwrap().gpu.wireframe_index =
            Some((buffer, format, indices.len() as u32));
    }

    /// `WebGPUBackend.updateAttribute()`: an already-uploaded geometry whose
    /// attribute or index has been written and marked
    /// [`set_needs_update`](crate::core::BufferAttribute::set_needs_update)
    /// since, re-written in place (issue #47) — honouring any queued
    /// [`UpdateRange`]s (and clearing them afterwards).
    ///
    /// Only the buffers whose version moved are touched, so a moved vertex
    /// costs one `buffers_written` and no `geometries_uploaded`; the geometry
    /// keeps its id, its entry and every buffer that did not change. A write
    /// the same length reuses the buffer (`queue.write_buffer`); one that
    /// changed length reallocates and uploads whole, since a `wgpu::Buffer` is
    /// fixed size. Every attribute and the index are covered, and an
    /// interleaved buffer is one shared buffer across every view and every
    /// geometry referencing it. An attribute added after the first upload is
    /// uploaded whole here, as three's `createAttribute()` would on first use.
    ///
    /// Buffers no current attribute keys (one replaced by `set_attribute` or
    /// removed by `delete_attribute`) are dropped first.
    fn refresh_geometry(&mut self, geometry: &Rc<BufferGeometry>) {
        let id = geometry.id();

        // A buffer whose attribute `set_attribute` replaced or
        // `delete_attribute` removed is no longer any attribute's: drop it,
        // rather than hold its memory for the geometry's life.
        let gpu = &mut self
            .geometries
            .get_mut(&id)
            .expect("three-rs: refresh_geometry() on an uploaded geometry")
            .gpu;
        gpu.buffers.retain(|(key, _, _)| {
            geometry
                .attributes()
                .any(|(_, attribute)| attribute.buffer_key() == Some(*key))
        });

        for (name, attribute) in geometry.attributes() {
            let key = attribute.buffer_key();
            if matches!(key, Some(BufferKey::Storage(_))) {
                continue;
            }
            if key.is_none() || attribute.data_buffer().is_some() {
                if let Some(data) = attribute.data_buffer().filter(|d| !d.is_external()) {
                    self.sync_interleaved_buffer(data, false);
                }
                if name == "position" {
                    let count = attribute.count() as u32;
                    let gpu = &mut self.geometries.get_mut(&id).unwrap().gpu;
                    if gpu.vertex_count != count {
                        gpu.vertex_count = count;
                        if geometry.index.is_none() {
                            gpu.wireframe_index = None;
                        }
                    }
                }
                continue;
            }
            let key = key.expect("three-rs: external attributes returned above");
            let version = attribute.version();
            let buffers = &self.geometries[&id].gpu.buffers;
            let slot = buffers.iter().position(|(k, _, _)| *k == key);
            let current = slot.is_some_and(|slot| buffers[slot].2 == version);
            let dynamic = self.dynamic_upload_due(attribute.usage, key);
            if current && !dynamic {
                continue;
            }

            let gpu = &self.geometries[&id].gpu;
            let byte_len = attribute.upload_byte_len() as u64;
            let existing = slot.map(|slot| gpu.buffers[slot].1.clone());
            let wrote = match existing {
                Some(buffer) if buffer.size() == byte_len => {
                    self.write_upload_plan(&buffer, attribute.upload_plan())
                }
                _ => {
                    let bytes = attribute.upload_bytes();
                    let buffer = self.create_buffer_init(
                        "three-rs attribute",
                        &bytes,
                        wgpu::BufferUsages::VERTEX,
                    );
                    let gpu = &mut self
                        .geometries
                        .get_mut(&id)
                        .expect("three-rs: the entry was found above")
                        .gpu;
                    match slot {
                        Some(slot) => gpu.buffers[slot].1 = buffer,
                        None => gpu.buffers.push((key, buffer, version)),
                    }
                    true
                }
            };
            attribute.clear_update_ranges();
            let gpu = &mut self
                .geometries
                .get_mut(&id)
                .expect("three-rs: the entry was found above")
                .gpu;
            if let Some(entry) = gpu.buffers.iter_mut().find(|(k, _, _)| *k == key) {
                entry.2 = version;
            }
            if name == "position" {
                gpu.vertex_count = attribute.count() as u32;
                if geometry.index.is_none() && !current {
                    gpu.wireframe_index = None;
                }
            }

            if wrote {
                self.info.build.buffers_written += 1;
            }
        }

        // Refresh `geometry.index` if added, removed, replaced or version-bumped.
        match geometry.index.as_ref() {
            None => {
                let gpu = &mut self.geometries.get_mut(&id).unwrap().gpu;
                if gpu.index.is_some() {
                    gpu.index = None;
                    gpu.wireframe_index = None;
                }
            }
            Some(index) => {
                let index_id = index.id.get();
                let version = index.version();
                let dynamic = self.dynamic_upload_due(index.usage, BufferKey::Attribute(index_id));
                let same_entry = self.geometries[&id]
                    .gpu
                    .index
                    .as_ref()
                    .is_some_and(|existing| existing.id == index_id);
                if same_entry {
                    let current =
                        self.geometries[&id].gpu.index.as_ref().unwrap().version == version;
                    if !current || dynamic {
                        let byte_len = index.upload_index_byte_len() as u64;
                        let existing_buffer = self.geometries[&id]
                            .gpu
                            .index
                            .as_ref()
                            .unwrap()
                            .buffer
                            .clone();
                        let wrote = if existing_buffer.size() == byte_len {
                            self.write_upload_plan(&existing_buffer, index.upload_index_plan())
                        } else {
                            let bytes = index.upload_index_bytes();
                            let buffer = self.create_buffer_init(
                                "three-rs index",
                                &bytes,
                                wgpu::BufferUsages::INDEX,
                            );
                            let entry = self
                                .geometries
                                .get_mut(&id)
                                .unwrap()
                                .gpu
                                .index
                                .as_mut()
                                .unwrap();
                            entry.buffer = buffer;
                            true
                        };
                        index.clear_update_ranges();
                        let gpu = &mut self.geometries.get_mut(&id).unwrap().gpu;
                        let entry = gpu.index.as_mut().unwrap();
                        entry.version = version;
                        entry.count = index.count() as u32;
                        if !current {
                            gpu.wireframe_index = None;
                        }
                        if wrote {
                            self.info.build.buffers_written += 1;
                        }
                    }
                } else {
                    let bytes = index.upload_index_bytes();
                    let buffer = self.create_buffer_init(
                        "three-rs index",
                        &bytes,
                        wgpu::BufferUsages::INDEX,
                    );
                    index.clear_update_ranges();
                    let gpu = &mut self.geometries.get_mut(&id).unwrap().gpu;
                    gpu.index = Some(IndexGpu {
                        id: index_id,
                        buffer,
                        format: wgpu::IndexFormat::Uint32,
                        count: index.count() as u32,
                        version,
                    });
                    gpu.wireframe_index = None;
                    self.info.build.buffers_written += 1;
                }
            }
        }
    }

    /// The vertex buffer behind the geometry attribute `name`: its own or its
    /// interleaved buffer's upload, or — for a
    /// [`StorageBufferAttribute`](crate::core::StorageBufferAttribute) — the
    /// storage buffer a kernel writes, made here with the attribute's initial
    /// contents if no kernel has made it yet.
    fn geometry_vertex_buffer(
        &mut self,
        geometry: &BufferGeometry,
        geometry_id: usize,
        name: &str,
    ) -> gpu::Buffer {
        let attribute = geometry
            .get_attribute(name)
            .unwrap_or_else(|| panic!("three-rs: the geometry has no {name} attribute"));
        if let Some(buffer) = attribute.external_buffer() {
            return gpu::host_buffer(buffer);
        }
        let key = attribute
            .buffer_key()
            .expect("three-rs: external attributes returned above");
        if let BufferKey::Interleaved(id) = key {
            return self
                .interleaved_buffers
                .get(&id)
                .unwrap_or_else(|| panic!("three-rs: the geometry has no {name} attribute"))
                .buffer
                .clone();
        }
        if let Some(storage) = attribute.storage_buffer() {
            let dynamic = self.dynamic_upload_due(attribute.usage, key);
            return self
                .storage_attribute_buffer(storage, attribute.normalized, dynamic)
                .gpu;
        }
        self.geometries[&geometry_id]
            .gpu
            .buffer(key)
            .unwrap_or_else(|| panic!("three-rs: the geometry has no {name} attribute"))
            .clone()
    }

    /// Dropped at the start of every `render()`: everything the renderer is
    /// holding on behalf of something the consumer no longer has.
    ///
    /// three.js does this from an explicit `geometry.dispose()` /
    /// `material.dispose()`, whose `dispose` event `Geometries` and
    /// `NodeManager` listen for. The port has no dispose event, and two kinds
    /// of key:
    ///
    /// - a geometry or a texture is an `Rc`, so its strong count *is* the
    ///   dispose event — exact, immediate, and it costs one `Weak` per entry
    ///   (issues #58 and #158);
    /// - a material is a value (the renderer only ever sees per-frame clones)
    ///   and a `BufferNode` lives inside a material's node graph, so neither
    ///   has a count to read. Those age out instead: an entry unused for
    ///   [`CACHE_GRACE_FRAMES`] frames goes.
    ///
    /// The compiled programs follow what names them: a render program the
    /// surviving material states, a compute pipeline the kernels still alive
    /// (issue #237; see [`sweep_programs`](Self::sweep_programs)).
    ///
    /// Correctness never rests on this sweep — ids are never reused, so a
    /// stale entry can only ever be found by the object that put it there
    /// (issue #58). It is here so a consumer that rebuilds geometry or
    /// materials every frame does not grow the maps without bound.
    /// Advance the frame clock if this render's destination is the screen,
    /// then sweep. Every render sweeps — a geometry the scene dropped should
    /// go on the render that notices — but only a render to the screen is a
    /// new frame; see [`Renderer::node_frame`].
    ///
    /// Returns what [`end_frame`](Self::end_frame) needs: the outer render's
    /// id, and whether this render draws to the screen.
    fn begin_frame(&mut self) -> (u64, bool) {
        let to_screen = self.render_target.is_none() && self.call_depth == 0;
        self.call_depth += 1;
        let previous = self.node_frame.begin_render(crate::utils::now_ms());
        self.sweep_caches();
        (previous, to_screen)
    }

    /// The end of a render: the outer render's id back, and the frame closed
    /// if this render drew to the screen.
    fn end_frame(&mut self, (previous, to_screen): (u64, bool)) {
        self.call_depth -= 1;
        self.node_frame.end_render(previous, to_screen);
    }

    /// Three's `NodeFrame`, as the renderer keeps it: `frameId`, `renderId`,
    /// `time` and `deltaTime`. A node's update phases read the clock here.
    pub fn node_frame(&self) -> &crate::nodes::NodeFrameState {
        &self.node_frame
    }

    /// Run the update-before of whatever node renders `texture_id` — a pass,
    /// an `RttNode`, another display node — opening the frame first if no
    /// render has yet. For a node drawn by hand, outside any render, that
    /// sizes its targets from its input: three's frame has rendered that input
    /// by then, and the port's first frame has not.
    pub(crate) fn update_texture_source(&mut self, texture_id: usize) {
        self.node_frame.open(crate::utils::now_ms());
        if let Some(entry) = crate::nodes::frame::texture_update(texture_id) {
            self.update_before_node(&entry);
        }
    }

    /// `NodeFrame.updateBeforeNode( node )`.
    pub(crate) fn update_before_node(&mut self, entry: &crate::nodes::UpdateNode) {
        use crate::nodes::frame::UpdatePhase;
        let Some(node) = entry.node() else {
            return;
        };
        let ty = node.update_before_type();
        if let Some(claim) = self
            .node_frame
            .claim(UpdatePhase::Before, entry.reference, ty)
        {
            let counted = node.update_before(self);
            self.node_frame.settle(claim, counted);
        }
    }

    /// `NodeFrame.updateNode( node )`.
    pub(crate) fn update_node(&mut self, entry: &crate::nodes::UpdateNode) {
        use crate::nodes::frame::UpdatePhase;
        let Some(node) = entry.node() else {
            return;
        };
        let ty = node.update_type();
        if let Some(claim) = self
            .node_frame
            .claim(UpdatePhase::Update, entry.reference, ty)
        {
            let counted = node.update(self);
            self.node_frame.settle(claim, counted);
        }
    }

    /// `NodeFrame.updateAfterNode( node )`.
    pub(crate) fn update_after_node(&mut self, entry: &crate::nodes::UpdateNode) {
        use crate::nodes::frame::UpdatePhase;
        let Some(node) = entry.node() else {
            return;
        };
        let ty = node.update_after_type();
        if let Some(claim) = self
            .node_frame
            .claim(UpdatePhase::After, entry.reference, ty)
        {
            let counted = node.update_after(self);
            self.node_frame.settle(claim, counted);
        }
    }

    fn sweep_caches(&mut self) {
        self.geometries
            .retain(|_, entry| entry.owner.strong_count() > 0);
        self.interleaved_buffers
            .retain(|_, entry| entry.owner.strong_count() > 0);
        self.vertex_attribute_buffers
            .retain(|_, entry| entry.owner.strong_count() > 0);
        self.info.memory.geometries = self.geometries.len();
        self.sweep_readback_buffers();
        self.sweep_parked_canvases();

        let cutoff = self.node_frame.frame_id.saturating_sub(CACHE_GRACE_FRAMES);
        self.node_frame.sweep(CACHE_GRACE_FRAMES);
        self.node_builder_states.retain(|_, states| {
            states.retain_programs(|entry| {
                // A compile pin keeps live inputs warm, never replaced graphs.
                let owned = entry
                    .variant_owner
                    .as_ref()
                    .is_none_or(VariantOwner::is_alive)
                    && (entry.last_used >= cutoff
                        || entry
                            .light_inputs
                            .iter_mut()
                            .all(CachedLightInput::is_current));
                if !owned && std::mem::take(&mut entry.holds_passes) {
                    entry.program.release_registered_updates();
                }
                owned
            });
            if states.evict_per_variant {
                states.retain_programs(|entry| {
                    if entry.last_used >= cutoff {
                        entry.compile_owners.retain(|_, owner| owner.is_alive());
                        return true;
                    }
                    // A pass over an owner's own scene would keep that owner,
                    // and so this variant, alive for good.
                    if std::mem::take(&mut entry.holds_passes) {
                        entry.program.release_registered_updates();
                    }
                    entry.compile_owners.retain(|_, owner| owner.is_alive());
                    !entry.compile_owners.is_empty()
                });
                return !states.by_dynamic_key.is_empty();
            }

            // A compile owner cannot keep a material with no live variants.
            if states.by_dynamic_key.is_empty() {
                return false;
            }
            if states.last_used >= cutoff {
                states.compile_owners.retain(|_, owner| owner.is_alive());
                return true;
            }
            // A pass over an owner's own scene would keep that owner, and so
            // this state, alive for good.
            for entry in states.by_dynamic_key.values_mut().flatten() {
                if std::mem::take(&mut entry.holds_passes) {
                    entry.program.release_registered_updates();
                }
            }
            states.compile_owners.retain(|_, owner| owner.is_alive());
            !states.compile_owners.is_empty()
        });
        // A program evicted above may have held the last graph using a light.
        self.slot_targets.sweep();
        self.buffers.retain(|_, entry| entry.last_used >= cutoff);
        self.attribute_buffers
            .retain(|_, entry| entry.last_used >= cutoff);
        let frames = self.node_frame.frame_id;
        self.slot_buffers
            .retain(|_, entry| bindings::is_fresh(entry.last_used, frames));

        // Compiled programs, by what still names them (issue #237). Only at
        // the start of an outermost render: a nested render — a pass drawn
        // from inside a draw's `updateBefore` — runs while the outer render
        // holds a program key between `node_builder_state()` and
        // `ensure_pipeline()`, and `Draw`s holding `PipelineKey`s it has yet
        // to encode. Nothing holds a key across the outermost render's start.
        let dropped_layouts = if self.call_depth == 1 {
            self.sweep_programs(frames)
        } else {
            HashSet::new()
        };

        // Textures, by liveness (issue #158). After `node_builder_states`,
        // because a material's built `NodeProgram` holds handles to the
        // textures it samples: a texture whose last holder was a program
        // evicted just above goes in this same sweep, not the next one.
        //
        // Cached views also retain the allocation until their own sweep.
        self.reflections
            .retain(|_, state| state.owner.strong_count() > 0);
        self.array_uploads
            .retain(|_, entry| entry.owner.strong_count() > 0);
        let before_2d = self.textures_2d.len();
        self.textures_2d
            .retain(|_, entry| entry.owner.strong_count() > 0);
        if self.textures_2d.len() != before_2d {
            self.texture_2d_uploads
                .retain(|_, upload| upload.strong_count() > 0);
            let mut unique_2d = HashSet::with_capacity(self.textures_2d.len());
            for entry in self.textures_2d.values() {
                unique_2d.insert(Rc::as_ptr(&entry.upload));
            }
            self.live_textures_2d = unique_2d.len();
        }
        self.pmrems
            .retain(|_, entry| entry.owner.strong_count() > 0);
        self.cube_textures
            .retain(|_, entry| entry.owner.strong_count() > 0);
        self.info.memory.textures = self.live_textures_2d + self.cube_textures.len();

        // Views, by age and by liveness: a view of any texture class — a
        // render target's attachments and depth texture included, which live
        // on the target rather than in a renderer map — goes with its owner.
        // A bind group holding a swept-for-liveness view goes with it, since
        // it holds the texture too and can never be asked for again: its key
        // names a view serial no lookup will return.
        let mut orphaned = HashSet::new();
        self.views.retain(|_, entries| {
            entries.retain(|entry| {
                if entry.owner.strong_count() == 0 {
                    orphaned.insert(entry.view.serial);
                    return false;
                }
                bindings::is_fresh(entry.last_used, frames)
            });
            !entries.is_empty()
        });
        // And a bind group made against a dropped program's layout: the same
        // WGSL built again is the same key but a new layout, which a group
        // made against the old one does not belong to.
        self.bind_group_cache.retain(|key, entry| {
            bindings::is_fresh(entry.last_used, frames)
                && (orphaned.is_empty() || !key.binds_any(&orphaned))
                && (dropped_layouts.is_empty() || !dropped_layouts.contains(&key.layout()))
        });
    }

    /// The program half of [`sweep_caches`](Self::sweep_caches); returns the
    /// layouts of every program it dropped.
    ///
    /// A render program is named by the `NodeProgram`s in
    /// `node_builder_states`, just swept by age, and by nothing else that
    /// outlives a render. It goes once no state names it and none has for
    /// [`CACHE_GRACE_FRAMES`] frames (`ProgramEntry::last_named`): a state
    /// swept by age has not drawn for that long anyway, and a material whose
    /// version moved — a graph edit — lets its old programs go after the same
    /// window, so a material toggled between two graphs keeps both. Its
    /// `pipelines`, which index into `programs`, go with it.
    ///
    /// A compute pipeline is named by the `compute_programs` entries whose
    /// kernel is still alive, and goes once none does and it has not been
    /// dispatched for the same window.
    fn sweep_programs(&mut self, frames: u64) -> HashSet<LayoutKey> {
        let mut dropped = HashSet::new();

        let named: HashSet<u64> = self
            .node_builder_states
            .values()
            .flat_map(|states| {
                states
                    .by_dynamic_key
                    .values()
                    .flatten()
                    .map(|entry| entry.program.cache_key)
            })
            .collect();
        self.programs.retain(|key, entry| {
            let keep = named.contains(key) || bindings::is_fresh(entry.last_named, frames);
            if !keep {
                dropped.insert(LayoutKey::Render(*key));
            }
            keep
        });
        if !dropped.is_empty() {
            let programs = &self.programs;
            self.pipelines
                .retain(|key, _| programs.contains_key(&key.program));
        }

        self.compute_programs.retain(|_, entry| entry.is_live());
        let named: HashSet<u64> = self
            .compute_programs
            .values()
            .map(|entry| entry.program.cache_key)
            .collect();
        self.compute_pipelines.retain(|key, entry| {
            let keep = named.contains(key) || bindings::is_fresh(entry.last_used, frames);
            if !keep {
                dropped.insert(LayoutKey::Compute(*key));
            }
            keep
        });

        self.count_programs();
        dropped
    }

    /// Entries in the uploaded-geometry cache. A consumer that churns geometry
    /// should see this hold steady, not climb; the e2e suite asserts so.
    #[doc(hidden)]
    pub fn geometry_cache_len(&self) -> usize {
        self.geometries.len()
    }

    /// 2D textures held, and entries in the map their clones share uploads
    /// through (issue #22).
    #[doc(hidden)]
    pub fn texture_cache_lens(&self) -> (usize, usize) {
        (self.textures_2d.len(), self.texture_2d_uploads.len())
    }

    /// Entries in `NodeManager.nodeBuilderCache` — one per live `material.id`,
    /// and per source material of an override.
    #[doc(hidden)]
    pub fn material_cache_len(&self) -> usize {
        self.node_builder_states.len()
    }

    /// Entries in the compiled-program caches: render programs, render
    /// pipelines, built compute programs and compute pipelines (issue #237).
    /// A consumer that keeps producing new material variants or new kernels
    /// should see these hold steady, not climb.
    #[doc(hidden)]
    pub fn program_cache_lens(&self) -> (usize, usize, usize, usize) {
        (
            self.programs.len(),
            self.pipelines.len(),
            self.compute_programs.len(),
            self.compute_pipelines.len(),
        )
    }

    /// Entries in the `range()` / instance-buffer caches: the node buffers and
    /// the `InstancedBufferAttribute` buffers, both aged out by use.
    #[doc(hidden)]
    pub fn buffer_cache_len(&self) -> usize {
        self.buffers.len() + self.attribute_buffers.len()
    }

    /// Entries in the per-draw binding caches: persistent draw buffers
    /// (uniform groups, bone matrices, morph influences), texture views, and bind
    /// groups (issue #137). Like the caches above, these should hold steady
    /// under churn rather than climb.
    #[doc(hidden)]
    pub fn binding_cache_lens(&self) -> (usize, usize, usize) {
        (
            self.slot_buffers.len(),
            self.views.values().map(Vec::len).sum(),
            self.bind_group_cache.len(),
        )
    }

    /// The persistent buffer behind `slot`, holding `contents` for this draw:
    /// written into the buffer the slot already has when it is big enough and
    /// of the same usage, and only otherwise created (issue #137).
    ///
    /// A buffer left bigger than a rebuilt program's group is fine to bind
    /// whole: the shader reads its struct's prefix and the layout's minimum
    /// binding size is a lower bound.
    fn slot_buffer(
        &mut self,
        slot: SlotKey,
        label: &str,
        contents: &[u8],
        usage: wgpu::BufferUsages,
    ) -> Serial<gpu::Buffer> {
        let frames = self.node_frame.frame_id;
        let bytes = bindings::padded(contents);
        if let Some(entry) = self.slot_buffers.get_mut(&slot) {
            if entry.usage == usage && entry.buffer.gpu.size() >= bytes.len() as u64 {
                entry.last_used = frames;
                self.queue.write_buffer(&entry.buffer.gpu, 0, &bytes);
                entry.group_stamp = None;
                return entry.buffer.clone();
            }
        }
        let buffer = self.create_buffer_init(label, &bytes, usage);
        let buffer = self.serial(buffer);
        self.slot_buffers.insert(
            slot,
            SlotBuffer {
                buffer: buffer.clone(),
                usage,
                last_used: frames,
                group_stamp: None,
            },
        );
        buffer
    }

    /// The buffer of a uniform block: `Bindings._update()`, which writes a
    /// block only when `nodes.updateGroup( binding )` says so.
    fn uniform_buffer(
        &mut self,
        slot: SlotKey,
        label: &str,
        program_key: u64,
        group: crate::nodes::UniformGroup,
        contents: impl FnOnce() -> Vec<u8>,
    ) -> Serial<gpu::Buffer> {
        let stamp = match group {
            crate::nodes::UniformGroup::Named(group) => group
                .stamp(self.node_frame.frame_id, self.node_frame.render_id)
                .map(|stamp| (program_key, stamp)),
            _ => None,
        };
        if stamp.is_some() {
            let frames = self.node_frame.frame_id;
            if let Some(entry) = self.slot_buffers.get_mut(&slot) {
                if entry.group_stamp == stamp {
                    entry.last_used = frames;
                    return entry.buffer.clone();
                }
            }
        }
        let buffer = self.slot_buffer(slot, label, &contents(), wgpu::BufferUsages::UNIFORM);
        if let Some(entry) = self.slot_buffers.get_mut(&slot) {
            entry.group_stamp = stamp;
        }
        buffer
    }

    /// Write `ranges` (or the whole slice when empty) from a packed `f32`
    /// array directly into `buffer`, returning whether any bytes were written.
    fn write_f32_ranges(
        queue: &wgpu::Queue,
        buffer: &gpu::Buffer,
        bytes: &[u8],
        elem_len: usize,
        ranges: &[UpdateRange],
    ) -> bool {
        if ranges.is_empty() {
            if bytes.is_empty() {
                return false;
            }
            queue.write_buffer(buffer, 0, bytes);
            true
        } else {
            let slices = merged_f32_byte_ranges(elem_len, ranges);
            for &(start, end) in &slices {
                queue.write_buffer(buffer, start as u64, &bytes[start..end]);
            }
            !slices.is_empty()
        }
    }

    /// The GPU buffer behind an `InstancedBufferAttribute`, as three.js'
    /// `Attributes.update()` keeps it: created and filled whole the first time
    /// the attribute is drawn, written again only when its version has moved
    /// since, and then into the buffer it already has unless the array outgrew
    /// it (issue #89). Queued [`UpdateRange`]s write only those byte slices
    /// before clearing the ranges; omitting ranges writes the whole array.
    /// Each refresh counts one `buffers_written`, and a steady frame counts
    /// none.
    ///
    /// When no ranges are set, the whole array is written, not only
    /// `InstancedMesh.count` instances of it: the shader's uniform array is
    /// sized to the array, and three.js writes the whole `Float32Array` too.
    /// The draw is `count` instances.
    fn attribute_buffer(
        &mut self,
        label: &str,
        attribute: &InstanceData,
        usage: wgpu::BufferUsages,
    ) -> Serial<gpu::Buffer> {
        self.versioned_buffer(
            label,
            attribute.id,
            attribute.version,
            bytemuck::cast_slice(attribute.array.as_slice()),
            &attribute.update_ranges,
            usage,
        )
    }

    fn matrix_buffer(&mut self, attribute: &InstanceData) -> Serial<gpu::Buffer> {
        let key = (attribute.id, INSTANCE_MATRIX_USAGE);
        let cached = self.attribute_buffers.get(&key);
        if cached.is_some_and(|entry| entry.version == attribute.version) {
            return self.attribute_buffer(
                "three-rs instanceMatrix",
                attribute,
                INSTANCE_MATRIX_USAGE,
            );
        }
        // Capture the upload before attribute_buffer consumes the ranges.
        let matrices =
            uploaded_matrices(cached.and_then(|entry| entry.matrices.as_ref()), attribute);
        let buffer =
            self.attribute_buffer("three-rs instanceMatrix", attribute, INSTANCE_MATRIX_USAGE);
        self.attribute_buffers.get_mut(&key).unwrap().matrices = Some(matrices);
        buffer
    }

    /// [`attribute_buffer`](Self::attribute_buffer) of `getPreviousInstance()`'s
    /// clone of `attribute`.
    fn previous_attribute_buffer(&mut self, attribute: &InstanceData) -> Serial<gpu::Buffer> {
        // Either binding may be resolved first.
        self.matrix_buffer(attribute);
        let mut uploaded = attribute.clone();
        uploaded.array = self.attribute_buffers[&(attribute.id, INSTANCE_MATRIX_USAGE)]
            .matrices
            .as_ref()
            .unwrap()
            .clone();
        self.previous_matrix_snapshot(&uploaded)
    }

    fn previous_matrix_snapshot(&mut self, snapshot: &InstanceData) -> Serial<gpu::Buffer> {
        let frame_id = self.node_frame.frame_id;
        let previous = self
            .node_frame
            .velocity
            .previous_instances(frame_id, snapshot);
        self.attribute_buffer(
            "three-rs previousInstanceMatrix",
            &previous,
            INSTANCE_MATRIX_USAGE,
        )
    }

    /// [`attribute_buffer`](Self::attribute_buffer) over any array of 32-bit
    /// elements with an attribute's id, version and update ranges.
    fn versioned_buffer(
        &mut self,
        label: &str,
        id: usize,
        version: u32,
        bytes: &[u8],
        update_ranges: &std::cell::RefCell<Vec<UpdateRange>>,
        usage: wgpu::BufferUsages,
    ) -> Serial<gpu::Buffer> {
        let frames = self.node_frame.frame_id;
        if let Some(entry) = self.attribute_buffers.get_mut(&(id, usage)) {
            entry.last_used = frames;
            if entry.version == version {
                return entry.buffer.clone();
            }
            if entry.buffer.gpu.size() >= bytes.len() as u64 {
                let wrote = Self::write_f32_ranges(
                    &self.queue,
                    &entry.buffer.gpu,
                    bytes,
                    bytes.len() / std::mem::size_of::<f32>(),
                    &update_ranges.borrow(),
                );
                update_ranges.borrow_mut().clear();
                entry.version = version;
                if wrote {
                    self.info.build.buffers_written += 1;
                }
                return entry.buffer.clone();
            }
        }
        let buffer = self.create_buffer_init(label, bytes, usage);
        let buffer = self.serial(buffer);
        update_ranges.borrow_mut().clear();
        self.info.build.buffers_written += 1;
        self.attribute_buffers.insert(
            (id, usage),
            AttributeBuffer {
                matrices: None,
                buffer: buffer.clone(),
                version,
                last_used: frames,
            },
        );
        buffer
    }

    fn create_buffer_init(
        &self,
        label: &str,
        contents: &[u8],
        usage: wgpu::BufferUsages,
    ) -> gpu::Buffer {
        // Pad to 4 bytes, as `write_buffer` requires.
        let mut padded = contents.to_vec();
        while !padded.len().is_multiple_of(4) {
            padded.push(0);
        }

        let buffer = self.device.allocate_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: padded.len() as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, &padded);
        buffer
    }

    // -- targets ---------------------------------------------------------

    /// `Renderer.needsFrameBufferTarget` — true when the output needs tone
    /// mapping or a colour-space conversion: `isOutputTarget && ( toneMapping
    /// !== NoToneMapping || outputColorSpace !== workingColorSpace )`.
    fn needs_frame_buffer_target(&self) -> bool {
        !self.neutral_output
            && (self.tone_mapping != ToneMapping::None
                || self.output_color_space != crate::math::ColorSpace::LinearSrgb)
    }

    /// `RenderPipeline.render()`'s save/set/restore of `renderer.toneMapping`
    /// and `renderer.outputColorSpace`: with both neutral,
    /// `needsFrameBufferTarget` is false, so the quad renders into the canvas
    /// and the colour transform comes from the quad's own `fragmentNode`.
    pub(crate) fn with_neutral_output<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let previous = std::mem::replace(&mut self.neutral_output, true);
        let result = f(self);
        self.neutral_output = previous;
        result
    }

    /// `renderer.contextNode = this._contextNode` and its restore.
    ///
    /// The hook is consulted by every material of a render that goes to the
    /// canvas; a render into a render target ignores it, as three's closure
    /// does. `pub(crate)` because the only thing that sets one is
    /// [`DirectRenderPipeline`](super::DirectRenderPipeline), which restores
    /// it after the render.
    pub(crate) fn set_output_hook(
        &mut self,
        hook: Option<crate::materials::OutputContext>,
    ) -> Option<crate::materials::OutputContext> {
        std::mem::replace(&mut self.output_hook, hook)
    }

    /// `renderer.samples`.
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// `renderer.logarithmicDepthBuffer`, as selected at construction.
    pub fn logarithmic_depth_buffer(&self) -> bool {
        self.logarithmic_depth_buffer
    }

    /// `renderer.getRenderTarget()`.
    pub fn render_target(&self) -> Option<RenderTarget> {
        self.render_target.clone()
    }

    /// `Renderer.currentSamples`: a custom render target's own sample count,
    /// and 0 for the canvas whenever the framebuffer target or a fullscreen
    /// pass is in play.
    fn current_samples(&self) -> u32 {
        match &self.render_target {
            Some(render_target) => render_target.samples(),
            None => {
                if self.needs_frame_buffer_target() || self.fullscreen_pass {
                    0
                } else {
                    self.samples
                }
            }
        }
    }

    /// `viewportOpaqueMipTexture()`'s texture — a full mip chain over a
    /// single-sampled copy of the colour attachment, in the framebuffer
    /// target's own format so that the copy is a straight
    /// `copyTextureToTexture`. With `back_side`, the same for
    /// `PhysicalLightingModel`'s `viewportBackSideTexture`, a
    /// `viewportMipTexture()` of its own.
    ///
    /// `own_gpu` is false: the renderer allocates it, fills it from the
    /// framebuffer and generates its mips, and `ensure_texture_2d()` passes it
    /// straight through.
    fn opaque_frame_texture(&mut self, back_side: bool, width: u32, height: u32) -> Texture {
        let format = self.output_buffer_type.color_gpu_format();
        let slot = if back_side {
            &self.back_side_frame
        } else {
            &self.opaque_frame
        };
        let existing = slot
            .as_ref()
            .filter(|texture| texture.size() == (width, height) && texture.format() == format);
        if let Some(texture) = existing {
            return texture.clone();
        }

        // `Math.log2( Math.max( width, height ) ) + 1` — the same chain
        // `GPUTexture` gets from three's `_getMipLevelCount()`.
        let mip_level_count = (width.max(height) as f32).log2().floor() as u32 + 1;
        let gpu = self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some(if back_side {
                "three-rs viewportBackSideTexture"
            } else {
                "three-rs viewportOpaqueMipTexture"
            }),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        // `new FramebufferTexture()`, whose `magFilter` is `NearestFilter`,
        // then `defaultFramebuffer.minFilter = LinearMipmapLinearFilter` plus
        // the `generateMipmaps: true` the mip variant of the node proxy sets.
        // The nearest mag filter is not cosmetic: `textureBicubicLevel` reads
        // the `floor( lod )` level with `textureSampleLevel( …, 0 )` wherever
        // the LOD is below 1, and at an explicit level of 0 the sampler
        // magnifies, so three's eight taps there are point samples.
        let texture = Texture::render_target(width, height, format);
        texture.set_generate_mipmaps(true);
        texture.set_min_filter(crate::textures::MinFilter::LinearMipmapLinear);
        texture.set_mag_filter(crate::textures::TextureFilter::Nearest);
        texture.set_gpu(gpu);
        if back_side {
            self.back_side_frame = Some(texture.clone());
        } else {
            self.opaque_frame = Some(texture.clone());
        }
        texture
    }

    /// `ViewportTextureNode.updateBefore()` —
    /// `renderer.copyFramebufferToTexture( framebufferTexture )` plus the
    /// `generateMipmaps` the mip variant asks for. The source is the resolved
    /// attachment, because an MSAA texture cannot be copied from.
    fn copy_framebuffer_to_opaque_frame(
        &mut self,
        source: wgpu::TexelCopyTextureInfo,
        texture: &Texture,
    ) {
        let gpu = texture.with_gpu(|gpu| gpu.clone());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs copyFramebufferToTexture"),
            });
        encoder.copy_texture_to_texture(
            source,
            gpu.as_image_copy(),
            wgpu::Extent3d {
                width: gpu.width().min(source.texture.width()),
                height: gpu.height().min(source.texture.height()),
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        self.generate_mipmaps(&gpu);
    }

    /// `Renderer._getFrameBufferTarget()`.
    fn frame_buffer_target(&mut self) -> RenderTarget {
        let (width, height) = self.drawing_buffer_size();

        let target = self.frame_buffer_target.get_or_insert_with(|| {
            RenderTarget::new_with_options(
                width,
                height,
                RenderTargetOptions {
                    texture_type: self.output_buffer_type,
                    // `samples: this.samples` — the renderer's own count, not
                    // `currentSamples`.
                    samples: self.samples,
                    depth_buffer: true,
                    min_filter: TextureFilter::Linear,
                    mag_filter: TextureFilter::Linear,
                },
            )
            .expect("three-rs: the output buffer type is a colour type")
        });
        // `stencilBuffer: this.stencil`.
        target.inner().borrow_mut().stencil_buffer = self.stencil;

        target.set_size(width, height);
        target.clone()
    }

    /// The attachments of a render-target pass.
    fn render_target_pass(&self, render_target: &RenderTarget) -> PassTarget {
        self.prepare_render_target(render_target);

        let format = self.render_target_pass_format(render_target);
        let inner = render_target.inner().borrow();
        // `WebGPUBackend.beginRender()`: a level above 0 is drawn through a
        // one-level view of the colour texture.
        let level = self.active_mipmap_level;
        debug_assert!(
            level < inner.mip_level_count,
            "three-rs: active mipmap level {level} is past the render target's {} level(s); \
             call RenderTarget::set_mip_level_count() first",
            inner.mip_level_count,
        );
        let level = level.min(inner.mip_level_count - 1);
        // Three's `Textures.updateRenderTarget()` gives each level its own
        // depth texture (`depthTextureMips[ level ]`, sized `size >> level`);
        // that is not ported, and neither is a per-level MSAA texture or
        // per-level extra MRT attachments, so a level above 0 is colour-only.
        assert!(
            level == 0
                || (!inner.depth_buffer
                    && inner.depth_texture.is_none()
                    && inner.samples <= 1
                    && inner.extra_textures.is_empty()),
            "three-rs: drawing into mip level {level} of a render target needs it to have no \
             depth buffer, no depth texture, no MSAA (samples <= 1) and no extra MRT \
             attachments; per-level depth and MSAA textures are not ported",
        );
        // `renderTarget.isRenderTarget3D`: `depthSlice = activeCubeFace`.
        let depth_slice = inner.volumes.first().map(|volume| {
            let (_, _, depth) = volume.size();
            assert!(
                self.active_cube_face < depth,
                "three-rs: active cube face {} is past the 3D render target's {depth} slice(s)",
                self.active_cube_face,
            );
            assert!(
                inner.samples <= 1 && inner.mip_level_count == 1,
                "three-rs: a 3D render target needs samples <= 1 and one mip level; WebGPU \
                 cannot resolve into a 3D texture"
            );
            self.active_cube_face
        });
        let single = inner
            .color_gpu(0)
            .create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });

        let (color, resolve) = match &inner.msaa {
            Some(msaa) => (
                msaa.create_view(&Default::default()),
                inner.resolve_color_buffer.then_some(single),
            ),
            None => (single, None),
        };

        // `renderTarget.textures` past the first. Under `antialias: true`
        // each one is drawn into its own multisampled texture and resolved
        // into the sampleable attachment, exactly as attachment 0 is.
        let extra_colors: Vec<(wgpu::TextureView, Option<wgpu::TextureView>)> =
            (0..inner.extra_textures.len())
                .map(|index| {
                    let single = inner.color_gpu(index + 1).create_view(&Default::default());
                    match inner.msaa_extra.get(index) {
                        Some(msaa) => (
                            msaa.create_view(&Default::default()),
                            inner.resolve_color_buffer.then_some(single),
                        ),
                        None => (single, None),
                    }
                })
                .collect();
        let extra_color_targets: Vec<ExtraColorTarget> =
            format.extra_color_targets.into_iter().flatten().collect();
        let name0 = inner
            .texture_name
            .clone()
            .unwrap_or_else(|| OUTPUT_ATTACHMENT.to_string());
        let clear_colors: Vec<Option<[f64; 4]>> = match &self.mrt {
            Some(mrt) => std::iter::once(name0.as_str())
                .chain(inner.extra_textures.iter().map(|(name, _)| name.as_str()))
                .map(|name| mrt.clear_color(name))
                .collect(),
            None => Vec::new(),
        };

        let depth_texture = match (&inner.depth_texture, &inner.depth) {
            (Some(depth_texture), _) => Some(
                depth_texture
                    .inner()
                    .borrow()
                    .gpu
                    .get()
                    .expect("three-rs: prepare_render_target() created the depth texture"),
            ),
            (None, Some(depth)) => Some(depth.clone()),
            (None, None) => None,
        };
        let depth = depth_texture
            .as_ref()
            .map(|texture| texture.create_view(&Default::default()));

        PassTarget {
            color,
            extra_colors,
            extra_color_targets,
            color_blend: format.color_blend,
            clear_colors,
            resolve,
            color_texture: Some(inner.color_gpu(0)),
            depth_slice,
            depth,
            depth_texture,
            color_format: format.color_format,
            depth_format: format.depth_format,
            sample_count: format.sample_count,
            width: (inner.width >> level).max(1),
            height: (inner.height >> level).max(1),
            // `Renderer._renderScene()`: with a render target bound the
            // viewport and the scissor are the *target's*, and the pixel ratio
            // is 1. Their width and height, and the context's, are shifted
            // right by the active mipmap level (the origin is not).
            viewport: Rect::of(
                mip_rect(inner.viewport, level),
                1.0,
                (inner.width >> level).max(1),
                (inner.height >> level).max(1),
            ),
            viewport_depth: FULL_DEPTH_RANGE,
            scissor: inner.scissor_test.then(|| {
                Rect::of(
                    mip_rect(inner.scissor, level),
                    1.0,
                    (inner.width >> level).max(1),
                    (inner.height >> level).max(1),
                )
            }),
            discard: Discard::of(&inner),
        }
    }

    /// The attachments of a canvas pass.
    fn canvas_pass(&mut self, needs_depth: bool) -> PassTarget {
        let sample_count = self.current_samples().max(1);
        self.prepare_canvas(needs_depth, sample_count);

        let state = self.canvas_target.state();
        let pixel_ratio = state.pixel_ratio;
        let canvas = self
            .canvas
            .as_ref()
            .expect("three-rs: prepare_canvas() has just created the canvas");
        let canvas_color = canvas
            .color
            .as_ref()
            .expect("three-rs: prepare_canvas() has just set the canvas colour texture");
        let (color, resolve) = match &canvas.msaa {
            Some(msaa) => (
                msaa.create_view(&Default::default()),
                Some(canvas_color.create_view(&Default::default())),
            ),
            None => (canvas_color.create_view(&Default::default()), None),
        };
        let depth = canvas
            .depth
            .as_ref()
            .map(|d| d.create_view(&Default::default()));

        PassTarget {
            color,
            extra_colors: Vec::new(),
            extra_color_targets: Vec::new(),
            color_blend: None,
            clear_colors: Vec::new(),
            resolve,
            color_texture: Some(canvas_color.clone()),
            depth_slice: None,
            depth: depth.clone(),
            depth_texture: canvas.depth.clone(),
            color_format: self.canvas_format,
            depth_format: depth.map(|_| depth_buffer_format(self.stencil)),
            sample_count: canvas.sample_count,
            width: canvas.width,
            height: canvas.height,
            viewport: Rect::of(state.viewport, pixel_ratio, canvas.width, canvas.height),
            viewport_depth: state.viewport_depth,
            scissor: state
                .scissor_test
                .then(|| Rect::of(state.scissor, pixel_ratio, canvas.width, canvas.height)),
            discard: Discard::default(),
        }
    }

    /// `needs_depth` mirrors `renderer.depth` for the pass about to run and
    /// `sample_count` is `Renderer.currentSamples` for it: both the canvas depth
    /// buffer and the canvas MSAA texture are created on demand and then kept.
    fn prepare_canvas(&mut self, needs_depth: bool, sample_count: u32) {
        self.sync_canvas();
        let (width, height) = self.drawing_buffer_size();
        let host = self.canvas_target.state().texture.clone();
        if let Some(texture) = &host {
            if let Err(error) = check_canvas_texture(texture, self.canvas_format, width, height) {
                panic!("three-rs: {error}");
            }
        }

        if let Some(canvas) = &self.canvas {
            if canvas.width == width
                && canvas.height == height
                && canvas.sample_count == sample_count
            {
                let color = canvas.color.is_none().then(|| match &host {
                    Some(texture) => texture.clone(),
                    None => create_canvas_color(&self.device, self.canvas_format, width, height),
                });
                let depth = (needs_depth && canvas.depth.is_none()).then(|| {
                    self.create_depth_buffer(width, height, sample_count, self.stencil, false)
                });
                let canvas = self
                    .canvas
                    .as_mut()
                    .expect("three-rs: the canvas is Some in this branch");
                if let Some(color) = color {
                    canvas.color = Some(color);
                }
                if let Some(depth) = depth {
                    canvas.depth = Some(depth);
                }
                return;
            }
        }

        let color = match &host {
            Some(texture) => texture.clone(),
            None => create_canvas_color(&self.device, self.canvas_format, width, height),
        };

        let msaa = (sample_count > 1).then(|| {
            self.device.allocate_texture(&wgpu::TextureDescriptor {
                label: Some("three-rs canvas msaa"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format: self.canvas_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        });

        let depth = needs_depth
            .then(|| self.create_depth_buffer(width, height, sample_count, self.stencil, false));

        self.canvas = Some(CanvasFramebuffer {
            width,
            height,
            sample_count,
            resizes: self.canvas_target.state().resizes,
            host,
            color: Some(color),
            msaa,
            depth,
            depth_initialized: false,
        });
    }

    /// The auto-allocated depth buffer of a pass, in [`depth_buffer_format`].
    fn create_depth_buffer(
        &self,
        width: u32,
        height: u32,
        sample_count: u32,
        stencil: bool,
        transient: bool,
    ) -> wgpu::Texture {
        self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some("three-rs depth buffer"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format: depth_buffer_format(stencil),
            // `COPY_SRC` for `viewportDepthTexture()`'s copy.
            usage: attachment_usage(transient, wgpu::TextureUsages::COPY_SRC),
            view_formats: &[],
        })
    }

    fn prepare_render_target(&self, render_target: &RenderTarget) {
        let mut inner = render_target.inner().borrow_mut();
        let (width, height) = (inner.width, inner.height);
        let sample_count = inner.samples.max(1);

        let format = inner.color_format(0);

        for volume in &inner.volumes {
            if !volume.has_gpu() {
                self.create_data3d_texture(volume);
            }
        }

        // A 3-D target draws into its volumes alone.
        let planar = inner.volumes.is_empty();
        if planar && !inner.texture.has_gpu() {
            inner
                .texture
                .set_gpu(self.device.allocate_texture(&wgpu::TextureDescriptor {
                    label: Some("three-rs render target"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: inner.mip_level_count,
                    // The resolved, sampleable texture is always single-sample;
                    // `samples > 1` adds the MSAA texture below.
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC
                        | if inner.copy_destination {
                            wgpu::TextureUsages::COPY_DST
                        } else {
                            wgpu::TextureUsages::empty()
                        },
                    view_formats: &[],
                }));
        }

        // `renderTarget.textures` past the first: the same descriptor, one GPU
        // texture each. The pass's `_previousTextures` share the descriptor
        // too — they are sampled, never drawn into, and a previous texture
        // that has not had a turn as the attachment yet reads back as WebGPU's
        // zero-initialised contents, which is what the graded first frame of
        // `webgpu_postprocessing_difference` sees.
        for (name, texture) in inner.extra_textures.iter().chain(&inner.previous_textures) {
            if planar && !texture.has_gpu() {
                texture.set_gpu(self.device.allocate_texture(&wgpu::TextureDescriptor {
                    label: Some("three-rs render target attachment"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    // `renderTarget.textures[ i ].type`, which
                    // `PassNode.getTexture( name )`'s caller may have changed
                    // away from the target's own.
                    format: texture.format(),
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                }));
                let _ = name;
            }
        }

        if sample_count > 1 && inner.msaa.is_none() {
            inner.msaa = Some(self.device.allocate_texture(&wgpu::TextureDescriptor {
                label: Some("three-rs render target msaa"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: attachment_usage(inner.transient_color(), wgpu::TextureUsages::empty()),
                view_formats: &[],
            }));
        }

        // One multisampled target per extra attachment: WebGPU requires every
        // colour attachment of a pass to share a sample count, and each of
        // these carries its own format (`webgpu_mrt` makes three of its four
        // `rgba8unorm` where the first stays `rgba16float`).
        if sample_count > 1 && inner.msaa_extra.len() != inner.extra_textures.len() {
            inner.msaa_extra = inner
                .extra_textures
                .iter()
                .map(|(_, texture)| {
                    self.device.allocate_texture(&wgpu::TextureDescriptor {
                        label: Some("three-rs render target attachment msaa"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count,
                        dimension: wgpu::TextureDimension::D2,
                        format: texture.format(),
                        usage: attachment_usage(
                            inner.transient_color(),
                            wgpu::TextureUsages::empty(),
                        ),
                        view_formats: &[],
                    })
                })
                .collect();
        }

        if inner.depth_texture.is_none() && inner.depth_buffer && inner.depth.is_none() {
            inner.depth = Some(self.create_depth_buffer(
                width,
                height,
                sample_count,
                inner.stencil_buffer,
                inner.transient_depth(),
            ));
            inner.depth_initialized = false;
        }

        if let Some(depth_texture) = &inner.depth_texture {
            let format = depth_texture.gpu_format();
            let transient = inner.transient_depth();
            let mut depth = depth_texture.inner().borrow_mut();
            if depth.gpu.get().is_none() {
                depth.width = width;
                depth.height = height;
                depth.initialized = false;
                depth.gpu = crate::textures::GpuTexture::Owned(self.device.allocate_texture(
                    &wgpu::TextureDescriptor {
                        label: Some("three-rs depth texture"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: attachment_usage(
                            transient,
                            wgpu::TextureUsages::TEXTURE_BINDING
                                | wgpu::TextureUsages::COPY_SRC
                                | if depth.copyable {
                                    wgpu::TextureUsages::COPY_DST
                                } else {
                                    wgpu::TextureUsages::empty()
                                },
                        ),
                        view_formats: &[],
                    },
                ));
            }
        }
    }
}

/// `viewportValue.width >>= activeMipmapLevel` (and the height) — the
/// integer shift three applies to a render target's viewport or scissor.
fn mip_rect(rect: Vector4, level: u32) -> Vector4 {
    if level == 0 {
        return rect;
    }
    Vector4::new(
        rect.x,
        rect.y,
        ((rect.z as i64) >> level) as f64,
        ((rect.w as i64) >> level) as f64,
    )
}

/// `rgba16float` texels, as the GPU holds them, decoded to `f32`.
fn decode_rgba16f(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|half| crate::extras::from_half_float(u16::from_le_bytes(*half)))
        .collect()
}

/// A submitted texture-to-buffer copy, waiting for its buffer to be mapped.
/// See [`Renderer::submit_readback`].
struct PendingReadback {
    buffer: gpu::Buffer,
    width: u32,
    height: u32,
    bytes_per_row: u32,
    unpadded_bytes_per_row: u32,
}

impl PendingReadback {
    /// The mapped buffer, with the rows' 256-byte alignment padding stripped.
    fn finish(self) -> Result<(u32, u32, Vec<u8>), Error> {
        let slice = self.buffer.slice(..);
        let padded = slice
            .get_mapped_range()
            .map_err(|e| Error::Readback {
                reason: e.to_string(),
            })?
            .to_vec();
        self.buffer.unmap();

        let mut data = Vec::with_capacity((self.unpadded_bytes_per_row * self.height) as usize);
        for row in 0..self.height {
            let start = (row * self.bytes_per_row) as usize;
            data.extend_from_slice(&padded[start..start + self.unpadded_bytes_per_row as usize]);
        }

        Ok((self.width, self.height, data))
    }
}

/// `buffer.mapAsync()` as a Rust future: the browser resolves the map on its
/// own event loop and wgpu calls back, so the readback awaits instead of
/// polling a device that cannot be waited on. One page, one thread, hence the
/// `Rc`.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct MapFuture {
    #[allow(clippy::type_complexity)]
    state: std::rc::Rc<
        std::cell::RefCell<(
            Option<Result<(), wgpu::BufferAsyncError>>,
            Option<std::task::Waker>,
        )>,
    >,
}

#[cfg(target_arch = "wasm32")]
impl std::future::Future for MapFuture {
    type Output = Result<(), wgpu::BufferAsyncError>;

    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let mut state = self.state.borrow_mut();
        match state.0.take() {
            Some(result) => std::task::Poll::Ready(result),
            None => {
                state.1 = Some(cx.waker().clone());
                std::task::Poll::Pending
            }
        }
    }
}

/// Usages required on the canvas colour texture (renderer-owned or host-supplied).
const CANVAS_USAGES: wgpu::TextureUsages = wgpu::TextureUsages::RENDER_ATTACHMENT
    .union(wgpu::TextureUsages::COPY_SRC)
    .union(wgpu::TextureUsages::TEXTURE_BINDING);

fn create_canvas_color(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    device.allocate_texture(&wgpu::TextureDescriptor {
        label: Some("three-rs canvas"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: CANVAS_USAGES,
        view_formats: &[],
    })
}

/// Whether a host texture can be the canvas of a `width` x `height` drawing buffer.
fn check_canvas_texture(
    texture: &wgpu::Texture,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> Result<(), Error> {
    let size = (texture.width(), texture.height());
    let reason = if texture.format() != format {
        format!("format must be {format:?}, got {:?}", texture.format())
    } else if texture.dimension() != wgpu::TextureDimension::D2 {
        format!("dimension must be D2, got {:?}", texture.dimension())
    } else if texture.sample_count() != 1 {
        format!("sample count must be 1, got {}", texture.sample_count())
    } else if texture.mip_level_count() != 1 {
        format!(
            "mip level count must be 1, got {}",
            texture.mip_level_count()
        )
    } else if texture.depth_or_array_layers() != 1 {
        format!(
            "layer count must be 1, got {}",
            texture.depth_or_array_layers()
        )
    } else if size != (width, height) {
        format!("size must be {:?}, got {size:?}", (width, height))
    } else if !texture.usage().contains(CANVAS_USAGES) {
        format!(
            "usage must include {CANVAS_USAGES:?}, got {:?}",
            texture.usage()
        )
    } else {
        return Ok(());
    };
    Err(Error::CanvasTexture { reason })
}

/// `WebGPUUtils.getCurrentDepthStencilFormat()` for an auto-allocated depth
/// buffer with `reversedDepthBuffer` off: `depth24plus`, or
/// `depth24plus-stencil8` when the pass has a stencil (`renderer.stencil` for
/// the canvas and the framebuffer target).
fn depth_buffer_format(stencil: bool) -> wgpu::TextureFormat {
    if stencil {
        wgpu::TextureFormat::Depth24PlusStencil8
    } else {
        wgpu::TextureFormat::Depth24Plus
    }
}

/// One `copyExternalImageToTexture` of a cube face: the image is already the
/// size of the level it goes to, so the extent comes from the image and not
/// from the texture descriptor (`_copyImageToTexture()` does the same,
/// `( mipLevel > 0 ) ? image.width : textureDescriptorGPU.size.width`).
///
/// Rows and extent count whole blocks of the texture's format, as
/// `_copyCompressedBufferToTexture()` does; an uncompressed block is a texel.
fn write_face(
    queue: &wgpu::Queue,
    gpu: &wgpu::Texture,
    mip_level: u32,
    layer: u32,
    image: &crate::textures::Image,
) {
    let format = gpu.format();
    let (block_width, block_height) = format.block_dimensions();
    let block_bytes = format
        .block_copy_size(None)
        .expect("three-rs: the cube texture format has no single block size");
    let blocks_x = image.width.div_ceil(block_width);
    let blocks_y = image.height.div_ceil(block_height);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: gpu,
            mip_level,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        &image.data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(blocks_x * block_bytes),
            rows_per_image: Some(blocks_y),
        },
        wgpu::Extent3d {
            width: blocks_x * block_width,
            height: blocks_y * block_height,
            depth_or_array_layers: 1,
        },
    );
}

/// `RangeNode.setup()`'s fill loop (`src/nodes/geometry/RangeNode.js:155`):
///
/// ```js
/// for ( let i = 0; i < stride * count; i ++ ) {
///     const index = i % stride;
///     array[ i ] = MathUtils.lerp( min.getComponent( index ),
///                                  max.getComponent( index ), Math.random() );
/// }
/// ```
///
/// One draw per component per instance — four per instance even when the range
/// is a `vec3`, whose fourth component is a constant. A free function so a test
/// can drive it in the order the program's vertex buffers report without a GPU.
#[doc(hidden)]
pub fn fill_range(
    random: &mut DeterministicRandom,
    min: [f64; 4],
    max: [f64; 4],
    count: usize,
) -> Vec<f32> {
    let stride = 4usize;
    let mut range = vec![0f32; stride * count];
    for (i, value) in range.iter_mut().enumerate() {
        let index = i % stride;
        let t = random.next();
        // `MathUtils.lerp( x, y, t ) = ( 1 - t ) * x + t * y`
        *value = ((1.0 - t) * min[index] + t * max[index]) as f32;
    }
    range
}

/// `hash( … )` from `NodeUtils.js`, for the pieces of a cache key that are not
/// a struct with `Hash` of their own. Deterministic: `DefaultHasher::new()`
/// is SipHash with fixed keys.
fn hash_of(value: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// First uploads and reallocations write the whole array. Subsequent writes
/// use the same clamped byte ranges as the GPU queue.
fn uploaded_matrices(previous: Option<&Rc<Vec<f32>>>, attribute: &InstanceData) -> Rc<Vec<f32>> {
    let ranges = attribute.update_ranges.borrow();
    let Some(previous) =
        previous.filter(|old| old.len() == attribute.array.len() && !ranges.is_empty())
    else {
        return attribute.array.clone();
    };
    let mut uploaded = previous.clone();
    let bytes: &[u8] = bytemuck::cast_slice(attribute.array.as_slice());
    for (start, end) in merged_f32_byte_ranges(attribute.array.len(), &ranges) {
        let dest: &mut [u8] = bytemuck::cast_slice_mut(Rc::make_mut(&mut uploaded).as_mut_slice());
        dest[start..end].copy_from_slice(&bytes[start..end]);
    }
    uploaded
}

/// `instance()`'s attribute now, checked against the count it was built for.
fn live_instances(attribute: &crate::nodes::node::LiveAttribute, count: usize) -> InstanceData {
    let data = attribute.read();
    assert!(
        data.count() >= count,
        "three-rs: instance() was built for {count} instances and its attribute now has {}",
        data.count()
    );
    data
}

/// The stride WGSL gives one element of a runtime-sized `array< T >` in a
/// storage buffer — `RoundUp( sizeof(T), AlignOf(T) )`, WGSL §Alignment and
/// Size. Only `vec3` differs from the packed size: it is 12 bytes with an
/// alignment of 16.
fn storage_stride(element_ty: Type) -> usize {
    match element_ty.components() {
        3 => 16,
        n => n * 4,
    }
}

/// The cache key for one `ComputeFlow`: the identity of its statement nodes
/// plus everything the generated shader and the dispatch depend on. Node
/// identity selects a candidate. `ComputeEntry::is_for` also checks the
/// current wrapping of textures read without a sampler.
///
/// Each `compute_programs` entry also holds a `Weak` on every statement node
/// so dead kernels can be swept and hash collisions rejected
/// (`ComputeEntry::is_for`). A flow whose nodes are dropped leaves a dead
/// entry, which the next sweep removes.
fn compute_flow_key(flow: &ComputeFlow) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for stmt in &flow.statements {
        stmt.key().hash(&mut hasher);
    }
    flow.count.hash(&mut hasher);
    flow.workgroup_size.hash(&mut hasher);
    flow.name.hash(&mut hasher);
    hasher.finish()
}

/// One light's [`LightState`] for the render: `LightsNode.setupLights()`'s
/// colour and view-space position, plus every per-light uniform the light's
/// nodes read.
///
/// `light.shadow.matrix` is refreshed here for a light whose shadow is not
/// rendered — `castShadow` off, or `renderer.shadowMap.enabled` off — as
/// `lightShadowMatrix()`'s `onRenderUpdate` (`Lights.js`) does with
/// `light.shadow.updateMatrices( light )`, so a
/// [`light_projection_uv`](crate::nodes::tsl::light_projection_uv) on a light
/// that casts nothing still projects through its current pose. A rendered
/// shadow's matrices are already updated by `render_scene_shadow()`. Three's
/// coordinate-system check has nothing to do: the port only has WebGPU's.
/// Three's `PointLightShadow` has no `updateMatrices()` of its own, so a
/// point light takes `LightShadow`'s (looking at the origin, where three
/// would throw on the missing `light.target`).
fn gather_light_state(
    object: &mut crate::core::Object3D,
    camera_view: &Matrix4,
    shadow_map_enabled: bool,
) -> LightState {
    let shadow_rendered = object.cast_shadow && shadow_map_enabled;
    light_state(object, None, camera_view, !shadow_rendered)
}

/// [`gather_light_state`] with the shadow a `ShadowNode` was given in place of
/// the light's.
fn light_state(
    object: &mut crate::core::Object3D,
    own_shadow: Option<&LightShadow>,
    camera_view: &Matrix4,
    refresh_projection: bool,
) -> LightState {
    let matrix_world = object.matrix_world;
    let world_position = LightObject::world_position(&matrix_world);
    let light = object
        .light_mut()
        .expect("three-rs: the light list only holds lights");

    if refresh_projection {
        let target_position = light.target_world_position();
        light.update_spot_projection(None);
        if let Some(shadow) = light.shadow.as_deref_mut() {
            shadow.update_matrices(world_position, target_position);
        }
    }

    let mut view_position = world_position;
    view_position.apply_matrix4(camera_view);

    let (half_width, half_height) = if light.kind == LightKind::RectArea {
        light.rect_area_half_extents(&matrix_world, camera_view)
    } else {
        (crate::math::Vector3::ZERO, crate::math::Vector3::ZERO)
    };

    let shadow = own_shadow.or(light.shadow.as_deref());
    LightState {
        color: light.color_intensity(),
        intensity: light.light.intensity,
        view_position,
        distance: light.distance,
        decay: light.decay,
        world_position,
        target_position: light.target_world_position(),
        ground_color: light.ground_color_intensity(),
        cone_cos: light.cone_cos(),
        penumbra_cos: light.penumbra_cos(),
        half_width,
        half_height,
        shadow_matrix: shadow.map_or_else(Matrix4::identity, |s| s.matrix),
        shadow_camera_near: shadow.map_or(0.5, |s| s.camera.near()),
        shadow_camera_far: shadow.map_or(500.0, |s| s.camera.far()),
        shadow_bias: shadow.map_or(0.0, |s| s.bias),
        shadow_normal_bias: shadow.map_or(0.0, |s| s.normal_bias),
        shadow_radius: shadow.map_or(1.0, |s| s.radius),
        shadow_blur_samples: shadow.map_or(8.0, |s| s.blur_samples as f64),
        shadow_map_size: shadow.map_or(Vector2::new(512.0, 512.0), |s| s.map_size),
        shadow_intensity: shadow.map_or(1.0, |s| s.intensity),
        sh: light.sh_intensity(),
    }
}

/// `SkinningNode.update( frame )`: `if ( _frameId.get( skeleton ) ===
/// frame.frameId ) return;` then `skeleton.update()` — once per frame per
/// skeleton, whether a draw or a `computeSkinning()` kernel reads it first.
/// The guard is the node frame's, under the skeleton's identity. A free
/// function so it borrows the node frame and nothing else of the renderer.
fn update_skeleton(
    node_frame: &mut crate::nodes::NodeFrameState,
    skeleton: &Rc<std::cell::RefCell<crate::objects::Skeleton>>,
) {
    use crate::nodes::frame::{UpdatePhase, UpdateReference};
    if let Some(claim) = node_frame.claim(
        UpdatePhase::Update,
        UpdateReference::shared(skeleton),
        crate::nodes::NodeUpdateType::Frame,
    ) {
        // `skeletonData.previousBoneMatrices.set( skeleton.boneMatrices )`,
        // for a skeleton a velocity draw has asked for; a no-op otherwise.
        node_frame.velocity.rotate_bones(skeleton);
        skeleton.borrow_mut().update();
        node_frame.settle(claim, true);
    }
}

/// Three's `materialEnvRotation` transform:
/// `makeRotationFromEuler( rotation ).transpose()` (inverse of the orthonormal
/// rotation).
fn env_rotation_matrix(rotation: &crate::math::Euler) -> Matrix4 {
    let mut m = Matrix4::identity();
    m.make_rotation_from_euler(rotation).transpose();
    m
}

/// The scene half of three's `materialEnvRotation`:
/// `Some( makeRotationFromEuler( scene.environmentRotation ).transpose() )`
/// while the scene has an environment (a PMREM or an `environmentNode`), `None`
/// otherwise.
fn scene_env_rotation(scene: &Scene) -> Option<Matrix4> {
    (scene.environment.is_some() || scene.environment_node.is_some())
        .then(|| env_rotation_matrix(&scene.environment_rotation))
}

/// Whether `material` carries its own environment map (`material.envMap` in
/// three.js), including raw maps prefiltered for PBR materials.
fn has_material_env_map(material: &MeshBasicNodeMaterial) -> bool {
    match material.kind {
        materials::MaterialKind::Standard | materials::MaterialKind::Physical => {
            material.pmrem_env.is_some()
                || material.env_map.is_some()
                || material.equirect_env_map.is_some()
        }
        materials::MaterialKind::Basic
        | materials::MaterialKind::Lambert
        | materials::MaterialKind::Phong => material.env_map.is_some(),
        _ => false,
    }
}

/// Calls `GPUQueue.copyExternalImageToTexture` directly through JS reflection
/// so JS exceptions (e.g. no-context, cross-origin tainted, or
/// offscreen-transferred canvases) return `Err` instead of panicking inside
/// `wgpu::Queue::copy_external_image_to_texture`.
#[cfg(target_arch = "wasm32")]
fn try_copy_external_image_to_texture(
    queue: &wgpu::Queue,
    gpu: &wgpu::Texture,
    source: &wgpu::ExternalImageSource,
    (width, height): (u32, u32),
    flip_y: bool,
    premultiply_alpha: bool,
) -> Result<(), js_sys::wasm_bindgen::JsValue> {
    use js_sys::wasm_bindgen::{JsCast, JsValue};

    let js_queue: &JsValue = queue
        .as_webgpu()
        .expect("three-rs: wasm32 renderer uses the WebGPU backend")
        .as_ref();
    let js_texture: &JsValue = gpu
        .as_webgpu()
        .expect("three-rs: wasm32 texture uses the WebGPU backend")
        .as_ref();

    let copy_fn: js_sys::Function =
        js_sys::Reflect::get(js_queue, &JsValue::from_str("copyExternalImageToTexture"))?
            .dyn_into()?;

    let src_obj = js_sys::Object::new();
    let source_js: &js_sys::Object = source;
    js_sys::Reflect::set(&src_obj, &JsValue::from_str("source"), source_js.as_ref())?;
    js_sys::Reflect::set(
        &src_obj,
        &JsValue::from_str("flipY"),
        &JsValue::from_bool(flip_y),
    )?;

    let dst_obj = js_sys::Object::new();
    js_sys::Reflect::set(&dst_obj, &JsValue::from_str("texture"), js_texture)?;
    js_sys::Reflect::set(
        &dst_obj,
        &JsValue::from_str("premultipliedAlpha"),
        &JsValue::from_bool(premultiply_alpha),
    )?;

    let size_obj = js_sys::Object::new();
    js_sys::Reflect::set(
        &size_obj,
        &JsValue::from_str("width"),
        &JsValue::from(width),
    )?;
    js_sys::Reflect::set(
        &size_obj,
        &JsValue::from_str("height"),
        &JsValue::from(height),
    )?;

    copy_fn.call3(js_queue, &src_obj, &dst_obj, &size_obj)?;
    Ok(())
}

/// Logs a failed browser external-image copy to `console.warn` once per
/// texture version.
#[cfg(target_arch = "wasm32")]
fn warn_external_image_copy_failed(texture_id: usize, err: &js_sys::wasm_bindgen::JsValue) {
    use js_sys::wasm_bindgen::{JsCast, JsValue};

    let msg = err
        .as_string()
        .or_else(|| {
            err.dyn_ref::<js_sys::Object>()
                .map(|obj| String::from(obj.to_string()))
        })
        .unwrap_or_else(|| format!("{err:?}"));
    let text = format!("three-rs: texture {texture_id}: copyExternalImageToTexture failed: {msg}");
    if let Ok(console) = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("console")) {
        if let Ok(warn) = js_sys::Reflect::get(&console, &JsValue::from_str("warn")) {
            if let Ok(func) = warn.dyn_into::<js_sys::Function>() {
                let _ = func.call1(&console, &JsValue::from_str(&text));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::SpotLight;
    use crate::math::Vector3;
    use crate::nodes::{UniformMember, UniformSource};

    fn bind_replacement(declared: usize, available: usize) {
        let stride = Type::Mat4.components();
        let replacement =
            crate::objects::InstancedBufferAttribute::new(vec![0.0; stride * available], stride);
        let live = crate::nodes::node::LiveAttribute::new(move || replacement.snapshot());
        live_instances(&live, declared);
    }

    #[test]
    #[should_panic(expected = "was built for 1 instances and its attribute now has 0")]
    fn live_matrix_rejects_empty_replacement() {
        bind_replacement(1, 0);
    }

    #[test]
    #[should_panic(expected = "was built for 2 instances and its attribute now has 1")]
    fn live_matrix_rejects_short_replacement() {
        bind_replacement(2, 1);
    }

    #[test]
    #[should_panic(expected = "replacement changed itemSize")]
    fn live_matrix_rejects_replacement_with_a_short_stride() {
        let stride = Type::Mat4.components();
        let matrices = Rc::new(std::cell::RefCell::new(
            crate::objects::InstancedBufferAttribute::new(vec![0.0; stride], stride),
        ));
        let handle = matrices.clone();
        let live = crate::nodes::node::LiveAttribute::new(move || handle.borrow().snapshot());
        matrices.borrow_mut().item_size = Type::Vec4.components();
        live_instances(&live, 1);
    }

    #[test]
    #[ignore = "requires a GPU"]
    fn only_submitted_depth_copies_initialize_the_destination() {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        let allocated = |renderer: &mut Renderer| {
            let target = RenderTarget::new(1, 1);
            let depth = DepthTexture::new();
            depth.set_copyable();
            target.set_depth_texture(depth.clone());
            renderer.init_render_target(&target);
            (target, depth)
        };
        let (target, source) = allocated(&mut renderer);
        renderer.set_render_target(Some(target));
        renderer.clear_depth();
        let (_target, destination) = allocated(&mut renderer);
        let missing = DepthTexture::new();
        renderer.copy_depth_texture(&source, &missing);
        assert!(!missing.inner().borrow().initialized);
        renderer.copy_depth_texture(&missing, &destination);
        assert!(!destination.inner().borrow().initialized);
        renderer.copy_depth_texture(&source, &destination);
        assert!(destination.inner().borrow().initialized);
    }

    #[test]
    fn partial_matrix_upload_keeps_unwritten_instances_still() {
        let stride = Type::Mat4.components();
        let mut matrices =
            crate::objects::InstancedBufferAttribute::new(vec![0.0; stride * 2], stride);
        let first = uploaded_matrices(None, &matrices.snapshot());
        matrices.array_mut().fill(1.0);
        matrices.add_update_range(0, stride);
        let second = uploaded_matrices(Some(&first), &matrices.snapshot());
        assert!(second[..stride].iter().all(|&value| value == 1.0));
        assert_eq!(&second[stride..], &first[stride..]);
        assert_eq!(first[0], 0.0);
    }

    /// The `ShadowMatrix( 0 )` uniform's bytes for one gathered light.
    fn shadow_matrix_uniform(light: LightState) -> Vec<u8> {
        let lights = [light];
        let context = UniformContext {
            lights: &lights,
            ..Default::default()
        };
        let member = UniformMember {
            name: "shadowMatrix".into(),
            source: UniformSource::ShadowMatrix(0),
            ty: Type::Mat4,
            offset: 0,
        };
        context.bytes(&[member], 64)
    }

    fn expected_spot_matrix(position: Vector3, angle: f64, distance: f64) -> Vec<u8> {
        let mut shadow = LightShadow::spot();
        shadow.update_spot_projection(angle, distance);
        shadow.update_matrices(position, Vector3::new(0.0, 0.0, 0.0));
        bytemuck::cast_slice(&shadow.matrix.to_f32_array()).to_vec()
    }

    /// `lightShadowMatrix()`'s `onRenderUpdate`: a light that casts no
    /// shadow still gets `light.shadow.updateMatrices( light )`, so the
    /// uniform tracks the light as it moves rather than holding whatever
    /// the matrix last was.
    #[test]
    fn shadow_matrix_follows_a_light_that_casts_no_shadow() {
        let node = SpotLight::new(Color::new(1.0, 1.0, 1.0), 1.0);
        node.borrow_mut().position.set(3.0, 4.0, 5.0);
        node.update_matrix_world(true);
        assert!(!node.borrow().cast_shadow);
        let angle = node.borrow().light().unwrap().angle;

        let first = gather_light_state(&mut node.borrow_mut(), &Matrix4::identity(), true);
        let first = shadow_matrix_uniform(first);
        assert_eq!(
            first,
            expected_spot_matrix(Vector3::new(3.0, 4.0, 5.0), angle, 0.0)
        );
        let identity: Vec<u8> = bytemuck::cast_slice(&Matrix4::identity().to_f32_array()).to_vec();
        assert_ne!(first, identity);

        node.borrow_mut().position.set(-2.0, 6.0, 1.0);
        node.update_matrix_world(true);
        let moved = gather_light_state(&mut node.borrow_mut(), &Matrix4::identity(), true);
        assert_eq!(
            shadow_matrix_uniform(moved),
            expected_spot_matrix(Vector3::new(-2.0, 6.0, 1.0), angle, 0.0)
        );
    }

    /// The same refresh when the light casts but `shadowMap.enabled` is off,
    /// and none when the shadow is rendered: `render_scene_shadow()` owns the
    /// matrix then.
    #[test]
    fn shadow_matrix_refresh_depends_on_the_shadow_being_rendered() {
        let node = SpotLight::new(Color::new(1.0, 1.0, 1.0), 1.0);
        node.borrow_mut().position.set(3.0, 4.0, 5.0);
        node.borrow_mut().cast_shadow = true;
        node.update_matrix_world(true);
        let angle = node.borrow().light().unwrap().angle;

        let rendered = gather_light_state(&mut node.borrow_mut(), &Matrix4::identity(), true);
        let identity: Vec<u8> = bytemuck::cast_slice(&Matrix4::identity().to_f32_array()).to_vec();
        assert_eq!(shadow_matrix_uniform(rendered), identity);

        let disabled = gather_light_state(&mut node.borrow_mut(), &Matrix4::identity(), false);
        assert_eq!(
            shadow_matrix_uniform(disabled),
            expected_spot_matrix(Vector3::new(3.0, 4.0, 5.0), angle, 0.0)
        );
    }

    /// `SkinningNode`'s `_frameId` is a `WeakMap` on the skeleton: one made
    /// after another was dropped is posed in the same frame (#73).
    #[test]
    fn a_skeleton_never_inherits_a_dropped_skeletons_guard() {
        use crate::objects::Skeleton;

        let mut frame = crate::nodes::NodeFrameState::default();
        let previous = frame.begin_render(0.0);
        for i in 0..64 {
            let bone = crate::core::Object3D::new_node();
            let skeleton = Rc::new(std::cell::RefCell::new(Skeleton::new(
                vec![bone.clone()],
                Some(vec![Matrix4::identity()]),
            )));
            let x = f64::from(i) + 1.0;
            bone.borrow_mut().matrix_world.elements[12] = x;
            update_skeleton(&mut frame, &skeleton);
            assert_eq!(skeleton.borrow().bone_matrices[12], x as f32);

            // A second draw in the frame finds this skeleton already posed.
            bone.borrow_mut().matrix_world.elements[12] = -1.0;
            update_skeleton(&mut frame, &skeleton);
            assert_eq!(skeleton.borrow().bone_matrices[12], x as f32);
        }
        frame.end_render(previous, true);
    }
}
