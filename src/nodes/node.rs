//! Port of `three.js/src/nodes/core/` — the node graph itself.
//!
//! Three's nodes are mutable JS objects that grow builder state as they are
//! visited. Here a node is an immutable `Rc<Node>` paired with a never-reused
//! monotonic id (`NodeRef::key()`, matching three.js' `Node.id`), and every
//! piece of per-build state the builder would have hung off the node (usage
//! count, property name, varying slot, uniform slot) lives in the builder
//! keyed by that id. See `docs/nodes.md` §1.

use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::rc::Rc;

use super::builder::NodeBuilder;
use crate::core::{AttributeId, TypedArray, UpdateRange};
use crate::math::{Color, Matrix4, Vector2, Vector3};
use crate::objects::InstanceData;
use crate::textures::{
    CubeDepthTexture, CubeTexture, Data3DTexture, DataArrayTexture, DataTexture, DepthTexture,
    Texture, Wrapping,
};

/// A WGSL value type. Three carries these as strings (`'vec3'`); the closed set
/// is the part of `NodeBuilder`'s type vocabulary the ladder has reached.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    /// No value — a statement's type, or a `fn` with no return.
    Void,
    /// `bool`.
    Bool,
    /// `f32`.
    F32,
    /// `i32`.
    I32,
    /// `u32`.
    U32,
    /// `vec2<f32>`.
    Vec2,
    /// `vec3<f32>`.
    Vec3,
    /// `vec4<f32>`.
    Vec4,
    /// `vec2<u32>`.
    UVec2,
    /// `vec2<i32>`.
    IVec2,
    /// `vec3<u32>` — MaterialX's `mx_hash_vec3` packs its three byte hashes
    /// into one.
    UVec3,
    /// `vec4<u32>` — the `skinIndex` attribute, which three.js declares
    /// `attribute( 'skinIndex', 'uvec4' )` and uploads as a `Uint32Array`.
    UVec4,
    /// `vec3<i32>` / `vec4<i32>` — TSL's `ivec3()` / `ivec4()`.
    IVec3,
    /// `vec4<i32>` — TSL's `ivec4()`.
    IVec4,
    /// `vec2<bool>` / `vec3<bool>` / `vec4<bool>` — TSL's `bvec2()` … `bvec4()`,
    /// and what a component-wise comparison of two vectors is.
    BVec2,
    /// `vec3<bool>`.
    BVec3,
    /// `vec4<bool>`.
    BVec4,
    /// `mat2` — `RotateNode`'s vec2 path emits `mat2x2<f32>( cos, sin, -sin, cos )`.
    Mat2,
    /// `mat3x3<f32>`.
    Mat3,
    /// `mat4x4<f32>`.
    Mat4,
}

impl Type {
    /// `NodeBuilder.getTypeLength()`.
    pub fn components(self) -> usize {
        match self {
            Type::Void => 0,
            Type::Bool | Type::F32 | Type::I32 | Type::U32 => 1,
            Type::Vec2 | Type::UVec2 | Type::IVec2 | Type::BVec2 => 2,
            Type::Vec3 | Type::UVec3 | Type::IVec3 | Type::BVec3 => 3,
            Type::Vec4 | Type::UVec4 | Type::IVec4 | Type::BVec4 => 4,
            Type::Mat2 => 4,
            Type::Mat3 => 9,
            Type::Mat4 => 16,
        }
    }

    /// `NodeBuilder.getComponentType()`.
    pub fn component_type(self) -> Type {
        match self {
            Type::UVec2 | Type::UVec3 | Type::UVec4 => Type::U32,
            Type::IVec2 | Type::IVec3 | Type::IVec4 => Type::I32,
            Type::BVec2 | Type::BVec3 | Type::BVec4 => Type::Bool,
            Type::Vec2 | Type::Vec3 | Type::Vec4 | Type::Mat2 | Type::Mat3 | Type::Mat4 => {
                Type::F32
            }
            other => other,
        }
    }

    /// The vector type with `self`'s component type and `n` components.
    pub fn vector_of(component: Type, n: usize) -> Type {
        match (component, n) {
            (_, 1) => component,
            (Type::U32, 2) => Type::UVec2,
            (Type::I32, 2) => Type::IVec2,
            (Type::U32, 3) => Type::UVec3,
            (Type::I32, 3) => Type::IVec3,
            (Type::I32, 4) => Type::IVec4,
            (Type::Bool, 2) => Type::BVec2,
            (Type::Bool, 3) => Type::BVec3,
            (Type::Bool, 4) => Type::BVec4,
            (Type::F32, 2) => Type::Vec2,
            (Type::F32, 3) => Type::Vec3,
            (Type::F32, 4) => Type::Vec4,
            (Type::U32, 4) => Type::UVec4,
            other => panic!("three-rs: the node builder only makes vectors of {other:?}"),
        }
    }

    /// Whether this is one of the matrix types.
    pub fn is_matrix(self) -> bool {
        matches!(self, Type::Mat2 | Type::Mat3 | Type::Mat4)
    }
}

/// Which of the generated shader's uniform blocks a uniform lives in.
///
/// Three has a `UniformGroupNode` per uniform; the ladder uses `renderGroup`
/// (per render call — camera, time, viewport), `objectGroup` (per render
/// object — model matrices, material values) and, under an `ArrayCamera`,
/// `sharedUniformGroup( 'cameraIndex' )` — the one `u32` the backend swaps
/// per sub-camera (`docs/nodes.md` §40).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UniformGroup {
    /// `renderGroup` — per render call: camera, time, viewport.
    Render,
    /// `cameraIndex`'s group, which three sorts between the two others
    /// (`@group( 1 )` in `webgpu_camera_array`'s dump).
    CameraIndex,
    /// `objectGroup` — per render object: model matrices, material values.
    Object,
    /// A group an application made; see [`UniformGroupNode`].
    Named(UniformGroupNode),
}

impl UniformGroup {
    /// `UniformGroupNode.order`, by which the groups take their
    /// `@group( n )` indices.
    pub(crate) fn order(self) -> i32 {
        match self {
            UniformGroup::Render | UniformGroup::CameraIndex => SHARED_GROUP_ORDER,
            UniformGroup::Object => OBJECT_GROUP_ORDER,
            UniformGroup::Named(group) => group.0.order,
        }
    }

    pub(crate) fn struct_name(self) -> &'static str {
        match self {
            UniformGroup::Render => "render",
            UniformGroup::CameraIndex => "cameraIndex",
            UniformGroup::Object => "object",
            UniformGroup::Named(group) => group.name(),
        }
    }
}

/// `sharedUniformGroup()`'s default `order`, and `renderGroup`'s.
pub(crate) const SHARED_GROUP_ORDER: i32 = 0;
/// `objectGroup`'s `order`.
const OBJECT_GROUP_ORDER: i32 = 1;

/// `UniformGroupNode` — a uniform block of its own, written when its update
/// type says so rather than on every draw. Made by
/// [`uniform_group`](crate::nodes::tsl::uniform_group), and given to a uniform
/// with [`NodeRef::set_group`].
///
/// It is a `Copy` handle to data that lives as long as the program, as
/// three's module-level groups do; make one per block, not one per frame.
#[derive(Clone, Copy)]
pub struct UniformGroupNode(&'static UniformGroupData);

struct UniformGroupData {
    name: &'static str,
    order: i32,
    update_type: crate::nodes::NodeUpdateType,
    version: Cell<u64>,
}

impl UniformGroupNode {
    pub(crate) fn new(
        name: &'static str,
        order: i32,
        update_type: crate::nodes::NodeUpdateType,
    ) -> Self {
        Self(Box::leak(Box::new(UniformGroupData {
            name,
            order,
            update_type,
            version: Cell::new(0),
        })))
    }

    /// `group.name`: the block's name in the generated WGSL.
    pub fn name(self) -> &'static str {
        self.0.name
    }

    /// `group.needsUpdate = true`: write the block's values again at the next
    /// draw. What a group with [`NodeUpdateType::None`] waits for.
    ///
    /// [`NodeUpdateType::None`]: crate::nodes::NodeUpdateType::None
    pub fn needs_update(self) {
        self.0.version.set(self.0.version.get() + 1);
    }

    /// `NodeManager.updateGroup()`: a block written under one stamp is
    /// written again only under another. `None` writes on every draw.
    pub(crate) fn stamp(self, frame_id: u64, render_id: u64) -> Option<(u64, u64)> {
        use crate::nodes::NodeUpdateType::*;
        let tick = match self.0.update_type {
            None => 0,
            Frame => frame_id,
            Render => render_id,
            Object => return Option::None,
        };
        Some((self.0.version.get(), tick))
    }
}

impl PartialEq for UniformGroupNode {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for UniformGroupNode {}

impl Hash for UniformGroupNode {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.0 as *const UniformGroupData as usize).hash(state);
    }
}

impl std::fmt::Debug for UniformGroupNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UniformGroupNode( {} )", self.0.name)
    }
}

impl From<UniformGroupNode> for UniformGroup {
    fn from(group: UniformGroupNode) -> Self {
        UniformGroup::Named(group)
    }
}

/// How often a uniform block has to be rewritten — `Node.updateType`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UpdateType {
    /// Written once per render call.
    Render,
    /// Written once per render object.
    Object,
}

/// Where a uniform's bytes come from. The renderer owns the values; the node
/// graph only names them. This is the whole of `NodeUpdateType` /
/// `UniformNode.update()` for the ladder so far.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum UniformSource {
    /// `cameraProjectionMatrix` — `camera.projectionMatrix`.
    CameraProjectionMatrix,
    /// `cameraViewMatrix` — `camera.matrixWorldInverse`.
    CameraViewMatrix,
    /// `cameraIndex` — `uniform( 0, 'uint' ).setName( 'u_cameraIndex' )`, the
    /// sub-camera an `ArrayCamera` draw is for. The backend binds one group
    /// per sub-camera rather than rewriting it, so the value written here is
    /// never read; see `Draw::sub_cameras` in the renderer.
    CameraIndex,
    /// `cameraWorldMatrix` — `camera.matrixWorld`.
    CameraWorldMatrix,
    /// `cameraPosition` — `camera.matrixWorld`'s translation, which
    /// `getIBLVolumeRefraction` takes the world-space view vector from.
    CameraPosition,
    /// `modelWorldMatrix` — `object.matrixWorld`.
    ModelWorldMatrix,
    /// `modelNormalMatrix` — `object.normalMatrix`.
    ModelNormalMatrix,
    /// `cameraProjectionMatrixInverse` — `camera.projectionMatrixInverse`.
    /// `Line2NodeMaterial.setupPosition()` needs it to push a clip-space
    /// position back through the camera.
    CameraProjectionMatrixInverse,
    /// `modelWorldMatrixInverse` — `uniform( new Matrix4() ).onObjectUpdate( (
    /// { object }, self ) => self.value.copy( object.matrixWorld ).invert() )`.
    ModelWorldMatrixInverse,
    /// `materialColor` — `MeshBasicMaterial.color` in the working space.
    MaterialColor,
    /// `materialOpacity` — `Material.opacity`.
    MaterialOpacity,
    /// `materialAlphaTest` — `Material.alphaTest`.
    MaterialAlphaTest,
    /// `materialReflectivity` — `MeshLambertMaterial.reflectivity` and
    /// friends.
    MaterialReflectivity,
    /// `materialEnvIntensity` — `MeshStandardMaterial.envMapIntensity`, the
    /// scale `EnvironmentNode` puts on both IBL terms.
    MaterialEnvIntensity,
    /// `materialRotation` — `SpriteMaterial.rotation`.
    MaterialRotation,
    /// `MeshPhongMaterial.shininess` / `.specular` / `.emissive` /
    /// `.emissiveIntensity`.
    MaterialShininess,
    /// `MeshPhongMaterial.specular`.
    MaterialSpecular,
    /// `MeshPhongMaterial.emissive` / `MeshStandardMaterial.emissive`.
    MaterialEmissive,
    /// `emissiveIntensity` — the scale on [`UniformSource::MaterialEmissive`].
    MaterialEmissiveIntensity,
    /// `materialAnisotropyVector` — `MeshPhysicalMaterial.anisotropy` and
    /// `.anisotropyRotation` as one `vec2( a * cos( r ), a * sin( r ) )`.
    MaterialAnisotropyVector,
    /// `MeshPhysicalMaterial.retroreflectivity`.
    MaterialRetroreflectivity,
    /// `MeshPhysicalMaterial.clearcoat` / `.clearcoatRoughness` /
    /// `.clearcoatNormalScale`.
    MaterialClearcoat,
    /// `MeshPhysicalMaterial.clearcoatRoughness`.
    MaterialClearcoatRoughness,
    /// `MeshPhysicalMaterial.clearcoatNormalScale`.
    MaterialClearcoatNormalScale,
    /// `MeshPhysicalMaterial.transmission` / `.thickness` /
    /// `.attenuationDistance` / `.attenuationColor` — `KHR_materials_transmission`
    /// and `KHR_materials_volume`.
    MaterialTransmission,
    /// `MeshPhysicalMaterial.thickness`.
    MaterialThickness,
    /// `MeshPhysicalMaterial.attenuationDistance`.
    MaterialAttenuationDistance,
    /// `MeshPhysicalMaterial.attenuationColor`, in the working space.
    MaterialAttenuationColor,
    /// `materialEnvRotation` — the env map's rotation matrix.
    EnvRotationMatrix,
    /// `backgroundRotation` — `scene.backgroundRotation`.
    BackgroundRotation,
    /// `backgroundBlurriness` — `scene.backgroundBlurriness`.
    BackgroundBlurriness,
    /// `backgroundIntensity` — `scene.backgroundIntensity`.
    BackgroundIntensity,
    /// `reference( 'color' | 'near' | 'far' | 'density', …, scene.fog )
    /// .setGroup( renderGroup )` — the classic `scene.fog`'s parameters, which
    /// `NodeManager.updateFog()` binds as render-group uniforms so that a fog
    /// whose values change never rebuilds a program. The colour is in the
    /// working space.
    FogColor,
    /// `scene.fog.near` — `Fog`'s linear near distance.
    FogNear,
    /// `scene.fog.far` — `Fog`'s linear far distance.
    FogFar,
    /// `scene.fog.density` — `FogExp2`'s density.
    FogDensity,
    /// `time` — `TimerNode.GLOBAL`, seconds since the renderer started.
    Time,
    /// `deltaTime` — `TimerNode.DELTA`, `frame.deltaTime`: the seconds since
    /// the previous `NodeFrame.update()`.
    DeltaTime,
    /// `frameId` — `TimerNode.FRAME`, `uniform( 0, 'uint' )` updated from
    /// `frame.frameId`: the count of `NodeFrame.update()` calls.
    FrameId,
    /// `viewportSize` — the render target's pixel dimensions.
    ViewportSize,
    /// `viewport` — `ScreenNode.VIEWPORT`, the whole rectangle as
    /// `( x, y, width, height )` in physical pixels. `ScreenNode.update()`
    /// takes it from the bound render target, or from
    /// `renderer.getViewport()` times the pixel ratio.
    Viewport,
    /// `screenDPR` — `uniform( 1 ).onRenderUpdate( ( { renderer } ) =>
    /// renderer.getPixelRatio() )`.
    ScreenDpr,
    /// `PointsNodeMaterial.js`' `scale` — `uniform( 1 ).setGroup( renderGroup
    /// ).onRenderUpdate( ( { renderer } ) => 0.5 * renderer.getSize( _size ).y )`:
    /// half the renderer's logical height for perspective point-size
    /// attenuation.
    PointSizeScale,
    /// `cameraNear` — `uniform( 'float' ).setName( 'cameraNear' )
    /// .setGroup( renderGroup ).onRenderUpdate( ( { camera } ) => camera.near )`.
    CameraNear,
    /// `cameraFar` — as [`UniformSource::CameraNear`], from `camera.far`.
    CameraFar,
    /// `LightsNode`'s per-light members, by index into the renderer's light
    /// list for the pass. The dumps put all four in the **render** group:
    /// `light.color * light.intensity` (linear), the cutoff distance, the decay
    /// exponent, and the light's position through the camera view matrix.
    LightColorIntensity(usize),
    /// Raw intensity for a registered light node.
    LightIntensity(usize),
    /// The cutoff distance — see [`UniformSource::LightColorIntensity`].
    LightCutoffDistance(usize),
    /// The decay exponent — see [`UniformSource::LightColorIntensity`].
    LightDecay(usize),
    /// The light's position through the camera view matrix — see
    /// [`UniformSource::LightColorIntensity`].
    LightViewPosition(usize),
    /// `Morph.js`' `base = uniform( 1 )`, updated per object to
    /// `1 - Σ morphTargetInfluences` (or 1 when the targets are relative).
    MorphBase,
    /// `lightPosition( light )` / `lightTargetPosition( light )` — the world
    /// positions `lightTargetDirection` differences.
    LightWorldPosition(usize),
    /// `lightTargetPosition( light )` — see [`UniformSource::LightWorldPosition`].
    LightTargetPosition(usize),
    /// `HemisphereLightNode`: `light.groundColor * light.intensity` (linear).
    LightGroundColor(usize),
    /// `SpotLightNode`'s `coneCosNode` / `penumbraCosNode`.
    LightConeCos(usize),
    /// `SpotLightNode.penumbraCosNode` — see [`UniformSource::LightConeCos`].
    LightPenumbraCos(usize),
    /// `RectAreaLightNode.halfWidth` — view-space half-width axis of the light
    /// at `index` in the renderer's light list.
    LightHalfWidth(usize),
    /// `RectAreaLightNode.halfHeight` — view-space half-height axis of the
    /// light at `index` in the renderer's light list.
    LightHalfHeight(usize),
    /// `ShadowNode`'s per-shadow references: `lightShadowMatrix( light )`, the
    /// shadow camera's near and far planes (`PointShadowNode`) and
    /// `reference( …, shadow )` for the five scalars.
    ShadowMatrix(usize),
    /// The shadow camera's near plane — see [`UniformSource::ShadowMatrix`].
    ShadowCameraNear(usize),
    /// The shadow camera's far plane — see [`UniformSource::ShadowMatrix`].
    ShadowCameraFar(usize),
    /// `reference( 'bias', 'float', shadow )`.
    ShadowBias(usize),
    /// `reference( 'normalBias', 'float', shadow )`.
    ShadowNormalBias(usize),
    /// `reference( 'radius', 'float', shadow )` — the blur radius.
    ShadowRadius(usize),
    /// `reference( 'blurSamples', 'float', shadow )` — the VSM blur passes'
    /// tap count.
    ShadowBlurSamples(usize),
    /// `reference( 'mapSize', 'vec2', shadow )` — the shadow map's resolution.
    ShadowMapSize(usize),
    /// `reference( 'intensity', 'float', shadow )`.
    ShadowIntensity(usize),
    /// `materialLineWidth` — `MaterialNode.LINE_WIDTH`, i.e.
    /// `material.linewidth`. Only a fat-line material reads it; a hairline
    /// `Line` ignores it, as WebGL and WebGPU both do.
    MaterialLineWidth,
    /// `materialLineScale` — `MaterialNode.LINE_SCALE`, i.e. `material.scale`.
    MaterialLineScale,
    /// `materialLineDashSize` — `MaterialNode.LINE_DASH_SIZE`, i.e.
    /// `material.dash_size`.
    MaterialLineDashSize,
    /// `materialLineGapSize` — `MaterialNode.LINE_GAP_SIZE`, i.e.
    /// `material.gap_size`.
    MaterialLineGapSize,
    /// `materialLineDashOffset` — `MaterialNode.LINE_DASH_OFFSET`, i.e.
    /// `material.dash_offset`.
    MaterialLineDashOffset,
    /// `materialMetalness` / `materialRoughness` / `materialBumpScale`.
    MaterialMetalness,
    /// `MeshStandardMaterial.roughness`.
    MaterialRoughness,
    /// `MeshStandardMaterial.bumpScale`.
    MaterialBumpScale,
    /// `MeshPhysicalMaterial`'s `ior` / `specularIntensity` / `specularColor`,
    /// and `MeshStandardMaterial.normalScale`.
    MaterialIor,
    /// `MeshPhysicalMaterial.specularIntensity`.
    MaterialSpecularIntensity,
    /// `MeshPhysicalMaterial.specularColor`, in the working space.
    MaterialSpecularColor,
    /// `MeshPhysicalMaterial.sheen` / `.sheenColor` / `.sheenRoughness`.
    MaterialSheen,
    /// `MeshPhysicalMaterial.sheenColor`, in the working space.
    MaterialSheenColor,
    /// `MeshPhysicalMaterial.sheenRoughness`.
    MaterialSheenRoughness,
    /// `MeshPhysicalMaterial.diffuseRoughness`.
    MaterialDiffuseRoughness,
    /// `MeshPhysicalMaterial.iridescence` — `KHR_materials_iridescence`.
    MaterialIridescence,
    /// `MeshPhysicalMaterial.iridescenceIOR`.
    MaterialIridescenceIor,
    /// `iridescenceThicknessRange[ 1 ]` — three reaches the range through
    /// `reference( '1', 'float', material.iridescenceThicknessRange )` and
    /// `reference( '0', … )`, two separate float uniforms, the maximum built
    /// first.
    MaterialIridescenceThicknessMax,
    /// `iridescenceThicknessRange[ 0 ]`.
    MaterialIridescenceThicknessMin,
    /// `MeshStandardMaterial.normalScale`.
    MaterialNormalScale,
    /// `MeshStandardMaterial.aoMapIntensity` — the scale in `materialAO`'s
    /// `tex.r.sub( 1 ).mul( aoMapIntensity ).add( 1 )`.
    MaterialAoMapIntensity,
    /// `material.lightMapIntensity` (`MeshBasicMaterial`, `MeshLambertMaterial`,
    /// `MeshPhongMaterial`, `MeshStandardMaterial`, `MeshToonMaterial`) — the
    /// scale in `materialLightMap`'s `tex.rgb.mul( lightMapIntensity )`.
    MaterialLightMapIntensity,
    /// `material.displacementScale`, read in the vertex stage.
    MaterialDisplacementScale,
    /// `material.displacementBias`, read in the vertex stage.
    MaterialDisplacementBias,
    /// `MeshPhysicalMaterial.dispersion` — `materialDispersion`.
    MaterialDispersion,
    /// `PointsMaterial.size` — `materialPointSize`.
    MaterialPointSize,
    /// `toneMappingExposure` — `renderer.toneMappingExposure`.
    ToneMappingExposure,
    /// `reference( 'bindMatrix', 'mat4' )` / `reference( 'bindMatrixInverse',
    /// 'mat4' )` — `SkinnedMesh`'s two bind matrices, in the object group.
    BindMatrix,
    /// `bindMatrixInverse` — see [`UniformSource::BindMatrix`].
    BindMatrixInverse,
    /// `reference( 'center', 'vec2', object )` — `Sprite.center`, read by
    /// `SpriteNodeMaterial.setupPositionView()`, in the object group.
    ObjectCenter,
    /// `VelocityNode.previousModelWorldMatrix` — the object's `matrixWorld`
    /// as the last velocity draw of it left it (`getPreviousMatrix( object
    /// )`), in the object group. See [`crate::nodes::velocity`].
    PreviousModelWorldMatrix,
    /// `VelocityNode.currentProjectionMatrix` — the camera's projection, or
    /// the unjittered one `setProjectionMatrix()` handed the node, in the
    /// render group.
    VelocityProjectionMatrix,
    /// `VelocityNode.previousProjectionMatrix` — last frame's
    /// `currentProjectionMatrix` for this camera.
    PreviousProjectionMatrix,
    /// `VelocityNode.previousCameraViewMatrix` — last frame's
    /// `camera.matrixWorldInverse` for this camera.
    PreviousCameraViewMatrix,
    /// A plain `uniform( value )` the example supplies.
    Value(Vec<f64>),
    /// `uniform( value )` whose `.value` is written between draws — three.js'
    /// `UniformNode` is always this; [`UniformSource::Value`] is the special
    /// case of one that never moves. `SSAAPassNode.sampleWeight` is the port's
    /// first: one node, one program, eight different values across the eight
    /// accumulation draws of a frame.
    Settable(SettableValue),
    /// A `uniform()` inside a node whose `updateType` is
    /// `NodeUpdateType.OBJECT`: three calls `node.update( frame )` with
    /// `frame.object` set to the render object about to be drawn, and the
    /// callback writes `uniformNode.value` before that object's bindings are
    /// built. `webgpu_instance_uniform`'s `InstanceUniformNode` is the ladder's
    /// first — twelve meshes share one material, one program and one pipeline,
    /// and differ only in the three floats this uniform resolves to.
    ///
    /// The port has no place to hang a `mesh.color` the way the page does, so
    /// the callback receives the object itself and answers from whatever the
    /// application keyed to it. See `docs/nodes.md` §18.
    ObjectUpdate(ObjectUpdate),
    /// `materialReference( property, type )` — a property of the material
    /// being drawn, by three's name; see
    /// [`ReferenceObject`](crate::nodes::ReferenceObject).
    MaterialReference {
        /// The property's path in three's spelling.
        property: Rc<str>,
        /// The type it is read as.
        ty: Type,
    },
    /// `rendererReference( property, type )`.
    RendererReference(crate::nodes::RendererProperty),
    /// A uniform that holds a *reference* to an application object and reads
    /// it when the buffer is written: three's `uniform( skinnedMesh.bindMatrix
    /// )` (the `Matrix4` itself, not a copy of its elements) and
    /// `objectWorldMatrix( object3d )` (`Object3DNode` with an explicit object,
    /// whose `OBJECT` update reads `object3d.matrixWorld`). Unlike
    /// [`UniformSource::ObjectUpdate`] it does not need a render object, so a
    /// compute kernel can read it: `computeSkinning()` and
    /// `webgpu_skinning_points` are the first. See `docs/nodes.md` §44.
    Live(LiveValue),
    /// `cameraNormalMatrix` — `uniform( camera.normalMatrix )`. Nothing in
    /// `WebGPURenderer` ever writes a camera's `normalMatrix` (only
    /// `WebGLRenderer` updates it, and only for the objects it draws), so
    /// three uploads the identity it was constructed with, and so does this.
    CameraNormalMatrix,
    /// `materialRefractionRatio` — `uniform( 0 ).onObjectUpdate( ( { material
    /// } ) => material.refractionRatio )`.
    MaterialRefractionRatio,
    /// `highpModelViewMatrix` — `uniform( 'mat4' ).onObjectUpdate( … )`:
    /// `camera.matrixWorldInverse * object.matrixWorld`, multiplied on the CPU
    /// in double precision.
    HighpModelViewMatrix,
    /// `highpModelNormalViewMatrix` — the normal matrix of
    /// [`UniformSource::HighpModelViewMatrix`]'s product, per object.
    HighpModelNormalViewMatrix,
    /// `Object3DNode`'s vector and scalar scopes: [`Object3DScope`] of the
    /// object drawn (`ModelNode`, `object` `None`) or of an explicit one
    /// (`objectPosition( object3d )` and friends), whose `matrixWorld` the
    /// [`LiveValue`] reads when the buffer is written.
    Object3D {
        /// Which value of the object.
        scope: Object3DScope,
        /// The explicit object's `matrixWorld`, or `None` for the object the
        /// draw is for. For [`Object3DScope::Direction`] it is instead the
        /// world direction itself, three components, since
        /// `getWorldDirection()` refreshes the object's world matrix and
        /// negates for a camera, which only the object can tell.
        object: Option<LiveValue>,
    },
}

/// `Object3DNode`'s scopes other than `WORLD_MATRIX`, which has a uniform
/// source of its own ([`UniformSource::ModelWorldMatrix`], or
/// [`UniformSource::Live`] for an explicit object).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Object3DScope {
    /// `POSITION` — `setFromMatrixPosition( matrixWorld )`, a `vec3`.
    Position,
    /// `SCALE` — `setFromMatrixScale( matrixWorld )`, a `vec3`.
    Scale,
    /// `DIRECTION` — `getWorldDirection()`, the normalised `+z` column of
    /// `matrixWorld`, a `vec3`.
    Direction,
    /// `VIEW_POSITION` — the world position through the rendering camera's
    /// `matrixWorldInverse`, a `vec3`.
    ViewPosition,
    /// `RADIUS` — the bounding sphere of the *drawn* object's geometry,
    /// through the scoped object's `matrixWorld`, a `float`. three reads
    /// `frame.object.geometry` even for an explicit object, and so does this.
    Radius,
}

/// The reader behind [`UniformSource::Live`]. Compares and hashes by
/// identity, like [`SettableValue`]: the value moves, the program does not.
#[derive(Clone)]
pub struct LiveValue(Rc<dyn Fn() -> Vec<f64>>);

impl LiveValue {
    pub(crate) fn new(read: impl Fn() -> Vec<f64> + 'static) -> Self {
        Self(Rc::new(read))
    }

    /// The value now.
    pub(crate) fn get(&self) -> Vec<f64> {
        (self.0)()
    }
}

impl std::fmt::Debug for LiveValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LiveValue")
            .field(&Rc::as_ptr(&self.0).cast::<u8>())
            .finish()
    }
}

impl PartialEq for LiveValue {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::hash::Hash for LiveValue {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (Rc::as_ptr(&self.0).cast::<u8>() as usize).hash(state);
    }
}

/// The callback behind [`UniformSource::ObjectUpdate`] — `Node.update( frame )`
/// narrowed to what an `OBJECT` update can read: `frame.object`, and the one
/// question a node on the ladder asks `frame.renderer`, `isOccluded()`.
///
/// Two callbacks with the same behaviour are still two uniforms, so, like
/// [`SettableValue`], this compares by identity: the program cache must not
/// merge two per-object uniforms that happen to be spelled alike.
#[derive(Clone)]
pub struct ObjectUpdate(Rc<ObjectUpdateFn>);

/// The body of an [`ObjectUpdate`]: three's `update( frame )`.
pub(crate) type ObjectUpdateFn = dyn Fn(&NodeFrame) -> Vec<f64>;

/// `NodeFrame` as a node's `update( frame )` sees it, narrowed to what the
/// port's object-update uniforms read.
///
/// three hands the node the whole frame, renderer included; the port hands it
/// the render object and the renderer's occlusion results for the render
/// context being drawn, which is all `frame.renderer.isOccluded( object )`
/// reads (`webgpu_occlusion`, `docs/nodes.md` §39).
///
/// This is the per-object view of the frame. The frame itself — `frameId`,
/// `renderId`, the clock and the update maps — is
/// [`NodeFrameState`](crate::nodes::NodeFrameState), which the renderer owns
/// (`docs/nodes.md` §57).
#[derive(Clone, Copy)]
pub struct NodeFrame<'a> {
    /// `frame.object` — the render object about to be drawn.
    pub object: &'a crate::core::Object3D,
    /// `renderContextData.occluded` for the current render context: the ids of
    /// the objects whose last resolved occlusion query drew no samples. `None`
    /// until a query has resolved, as three's is `undefined`.
    pub(crate) occluded: Option<&'a std::collections::HashSet<u32>>,
}

impl<'a> NodeFrame<'a> {
    /// `frame.renderer.isOccluded( object )`: whether the last occlusion query
    /// the current render context resolved for `object` drew no samples.
    /// Results arrive asynchronously, a frame or more after the draw, so this
    /// is `false` until then, as it is in three.
    pub fn is_occluded(&self, object: &crate::core::Object3D) -> bool {
        self.occluded.is_some_and(|set| set.contains(&object.id))
    }
}

impl ObjectUpdate {
    pub(crate) fn new(update: impl Fn(&crate::core::Object3D) -> Vec<f64> + 'static) -> Self {
        Self(Rc::new(move |frame: &NodeFrame| update(frame.object)))
    }

    /// An update that reads more of the frame than its object — see
    /// [`NodeFrame`].
    pub(crate) fn with_frame(update: impl Fn(&NodeFrame) -> Vec<f64> + 'static) -> Self {
        Self(Rc::new(update))
    }

    /// `node.update( frame )` — the value for one render object.
    pub(crate) fn value(&self, frame: &NodeFrame) -> Vec<f64> {
        (self.0)(frame)
    }
}

impl std::fmt::Debug for ObjectUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ObjectUpdate")
            .field(&Rc::as_ptr(&self.0).cast::<u8>())
            .finish()
    }
}

impl PartialEq for ObjectUpdate {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::hash::Hash for ObjectUpdate {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (Rc::as_ptr(&self.0).cast::<u8>() as usize).hash(state);
    }
}

/// The cell behind [`UniformSource::Settable`]. Two cells with equal contents
/// are still two uniforms, so this compares and hashes by identity — a value
/// that changes must not be part of any cache key.
#[derive(Clone, Debug)]
pub struct SettableValue(Rc<RefCell<Vec<f64>>>);

impl SettableValue {
    /// Wraps a starting value.
    pub fn new(values: Vec<f64>) -> Self {
        Self(Rc::new(RefCell::new(values)))
    }

    /// `uniformNode.value = …`.
    pub fn set(&self, values: Vec<f64>) {
        *self.0.borrow_mut() = values;
    }

    /// `uniformNode.value`.
    pub fn get(&self) -> Vec<f64> {
        self.0.borrow().clone()
    }
}

impl PartialEq for SettableValue {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::hash::Hash for SettableValue {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (Rc::as_ptr(&self.0) as *const u8 as usize).hash(state);
    }
}

impl UniformSource {
    pub(crate) fn update_type(&self) -> UpdateType {
        match self {
            UniformSource::ModelWorldMatrix
            | UniformSource::ModelNormalMatrix
            | UniformSource::MaterialColor
            | UniformSource::MaterialOpacity
            | UniformSource::MaterialAlphaTest
            | UniformSource::MaterialReflectivity
            | UniformSource::MaterialEnvIntensity
            | UniformSource::MaterialShininess
            | UniformSource::MaterialSpecular
            | UniformSource::MaterialEmissive
            | UniformSource::MaterialEmissiveIntensity
            | UniformSource::ModelWorldMatrixInverse
            | UniformSource::MaterialLineWidth
            | UniformSource::MaterialLineScale
            | UniformSource::MaterialLineDashSize
            | UniformSource::MaterialLineGapSize
            | UniformSource::MaterialLineDashOffset
            | UniformSource::MaterialMetalness
            | UniformSource::MaterialRoughness
            | UniformSource::MaterialBumpScale
            | UniformSource::MaterialIor
            | UniformSource::MaterialSpecularIntensity
            | UniformSource::MaterialSpecularColor
            | UniformSource::MaterialSheen
            | UniformSource::MaterialSheenColor
            | UniformSource::MaterialSheenRoughness
            | UniformSource::MaterialDiffuseRoughness
            | UniformSource::MaterialRetroreflectivity
            | UniformSource::MaterialIridescence
            | UniformSource::MaterialIridescenceIor
            | UniformSource::MaterialIridescenceThicknessMax
            | UniformSource::MaterialIridescenceThicknessMin
            | UniformSource::MaterialNormalScale
            | UniformSource::MaterialAoMapIntensity
            | UniformSource::MaterialLightMapIntensity
            | UniformSource::MaterialDisplacementScale
            | UniformSource::MaterialDisplacementBias
            | UniformSource::MaterialDispersion
            | UniformSource::MaterialPointSize
            | UniformSource::EnvRotationMatrix
            | UniformSource::MorphBase
            | UniformSource::BindMatrix
            | UniformSource::BindMatrixInverse
            | UniformSource::ObjectCenter
            | UniformSource::PreviousModelWorldMatrix
            | UniformSource::Value(_)
            | UniformSource::Settable(_)
            | UniformSource::ObjectUpdate(_)
            | UniformSource::MaterialReference { .. }
            | UniformSource::Live(_) => UpdateType::Object,
            _ => UpdateType::Render,
        }
    }
}

/// `UniformNode`.
#[derive(Debug)]
pub struct UniformNode {
    /// Where the uniform's bytes come from.
    pub source: UniformSource,
    /// The uniform's WGSL type.
    pub ty: Type,
    /// Which uniform block the uniform is bound in.
    pub group: UniformGroup,
    /// Three names camera uniforms explicitly and numbers the rest
    /// `nodeUniformN`. A `Cell` because three's `UniformNode.setName()`
    /// renames the node in place, so every reference to it sees the new name
    /// ([`NodeRef::set_name`] on a uniform).
    pub name: std::cell::Cell<Option<&'static str>>,
}

/// Where an array-typed uniform buffer's contents come from — `BufferNode`.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum BufferSource {
    /// `InstancedMesh.instanceMatrix`.
    InstanceMatrix,
    /// `InstancedMesh.instanceColor` — `setColorAt()`'s three floats per
    /// instance, always a `stepMode: 'instance'` vertex buffer (three.js wraps
    /// it in a fresh `InstancedBufferAttribute( colors.array, 3 )` and never
    /// takes the uniform branch for it).
    InstanceColor,
    /// `RangeNode` resolved per instance:
    /// `lerp( min[c], max[c], Math.random() )`. `min`/`max` are the `Vector4`s
    /// `RangeNode.setup()` builds out of the min/max values: a scalar splats
    /// into all four components, a `Color` fills `xyz` and leaves `w` at 1, and
    /// any other vector takes `x`, `y`, `z || 0`, `w || 0` — so a `vec3` range
    /// has `w` **0** at both ends, not 1.
    Range {
        /// The low end of the range, one component per channel.
        min: [f64; 4],
        /// The high end of the range, one component per channel.
        max: [f64; 4],
    },
    /// `Morph.js`' `uniformArray( mesh.morphTargetInfluences, 'float' )` — one
    /// `vec4` per morph target with the influence in `.x`.
    MorphInfluences,
    /// `uniformArray( values )` — a constant array the application supplies,
    /// already padded to one `vec4` per element the way
    /// `UniformArrayNode.updateBuffer()` pads it. `BloomNode.bloomTintColors`
    /// is the ladder's first; `GodraysNode`, `SSAONode`, `GTAONode` and
    /// `SSRNode` want the same node.
    ///
    /// The values travel in an `Rc` so the buffer can be cached on the node's
    /// identity and uploaded once, like [`BufferSource::Attribute`].
    UniformArray(Rc<Vec<f32>>),
    /// `Camera.js`' `uniformArray( matrices ).setGroup( renderGroup )
    /// .setName( 'cameraViewMatrices' )` — every `ArrayCamera` sub-camera's
    /// `matrixWorldInverse`, rewritten per render. A render-group buffer, the
    /// only one.
    CameraViewMatrices,
    /// The same for `cameraProjectionMatrices` — the sub-cameras'
    /// `projectionMatrix`.
    CameraProjectionMatrices,
    /// The same for `cameraViewports` — the sub-cameras' `viewport`, as set:
    /// not scaled by the pixel ratio.
    CameraViewports,
    /// `ClippingNode`'s `uniformArray( intersectionPlanes ).setGroup(
    /// renderGroup )` — the clipping context's intersection planes in view
    /// space, one `vec4` each, written per draw from the draw's context.
    ClippingIntersection,
    /// The same for the context's `unionPlanes`.
    ClippingUnion,
    /// `buffer( previousBoneMatrices, 'mat4', bones )` — `Skinning.js`'
    /// `getPreviousSkinnedPosition()`: the skeleton's bone matrices as they
    /// were before this frame's `skeleton.update()`, for the
    /// `positionPrevious` of a draw into a `velocity` MRT.
    PreviousBoneMatrices,
    /// `referenceBuffer( 'skeleton.boneMatrices', 'mat4', bones )` — the
    /// skeleton's bone matrices as one `array< mat4x4<f32>, N >`. Three falls
    /// back to a bone *texture* when `bones * 64` passes the uniform buffer
    /// limit; the ladder's skeletons fit (Michelle is 65 bones, 4160 bytes).
    BoneMatrices,
    /// A per-instance attribute the caller fills itself — three.js'
    /// `new InstancedBufferAttribute( array, itemSize )` on the geometry, e.g.
    /// `BatchedText`'s `aGlyphUV` / `aGlyphBounds` / `aColor` / `aOpacity`.
    /// Only ever a vertex buffer: the uniform path has no equivalent.
    Attribute(Rc<Vec<f32>>),
    /// `instancedArray( count, type )` — a GPU-only *storage* buffer
    /// (`StorageBufferNode`, `StorageInstancedBufferAttribute` with no array
    /// behind it). Zero-filled once by the renderer and never re-uploaded: the
    /// only thing that ever writes it is a compute pass.
    ///
    /// Declared `array< T >` with **no** element count, because
    /// `WGSLNodeBuilder.getStorageAccess()` emits a runtime-sized array; the
    /// `count` on the [`BufferNode`] is only what the renderer allocates.
    Storage,
    /// `instancedArray( count, 'uint' ).toAtomic()` — [`BufferSource::Storage`]
    /// whose elements are declared `atomic< T >`
    /// (`WGSLNodeBuilder.getUniforms()`'s `bufferNode.isAtomic` arm), so the
    /// only way to touch one is an [`atomic function`](Node::Atomic).
    AtomicStorage,
    /// `storage( indirectAttribute, struct( … ), count )` — an
    /// `IndirectStorageBufferAttribute` read and written through a named WGSL
    /// struct (`StructTypeNode`). Declared as the struct itself rather than
    /// wrapped in `{ value : array< … > }`, which is
    /// `WGSLNodeBuilder.isCustomStruct()`'s single-struct case. `init` is the
    /// attribute's `Uint32Array`, uploaded once when the GPU buffer is made;
    /// see [`crate::core::IndirectStorageBufferAttribute`].
    Struct {
        /// The struct's name and member list.
        layout: Rc<StructLayout>,
        /// The attribute's initial contents, uploaded once.
        init: Rc<Vec<u32>>,
    },
    /// `storage( attribute, type, count )` over an attribute that *has* a CPU
    /// array — `computeSkinning()`'s `storage( new InstancedBufferAttribute(
    /// position.array, 3 ), 'vec3' )`, or a `StorageInstancedBufferAttribute(
    /// array, itemSize )`. Uploaded once, when the GPU buffer is made, then
    /// left to the kernels. `init` is the array's bits already laid out at the
    /// storage stride (a `vec3` padded to 16 bytes, as
    /// `WebGPUAttributeUtils.createAttribute()` pads it).
    ///
    /// `read_only` is `.toReadOnly()`: `var<storage, read>` in a kernel too.
    StorageData {
        /// The array's bits, already laid out at the storage stride.
        init: Rc<Vec<u32>>,
        /// `.toReadOnly()` — `var<storage, read>` rather than `read_write`.
        read_only: bool,
    },
    /// Live CPU data shared by storage and geometry views.
    StorageAttribute {
        /// Attribute holding the CPU revision and update ranges.
        attribute: crate::core::StorageBufferAttribute,
        /// Whether compute may only read the binding.
        read_only: bool,
        /// Whether compute uses atomic integer elements.
        atomic: bool,
    },
    /// `buffer( skeleton.boneMatrices, 'mat4', bones )` — `computeSkinning()`'s
    /// bone matrices: a plain uniform `BufferNode` over the skeleton's own
    /// array rather than `SkinningNode`'s `referenceBuffer`, so it is resolved
    /// from the skeleton it names and not from a render object. The
    /// skeleton's `OnObjectUpdate` (`skeleton.update()`, once per frame) runs
    /// when the buffer is written.
    SkeletonBoneMatrices(SkeletonRef),
    /// `LightProbeNode.lightProbe` — `uniformArray( 9 × Vector3 )` holding the
    /// probe at this index of the renderer's light list, each coefficient
    /// already multiplied by `light.intensity` (`LightProbeNode.update()`).
    /// One `vec4` per coefficient, rewritten per draw like
    /// [`BufferSource::MorphInfluences`], because the probe can change between
    /// frames while the program does not.
    LightProbe(usize),
    /// `uniformArray( values )` over an array the application keeps changing
    /// — `LightProbeHelper`'s `uniformArray( lightProbe.sh.coefficients )`,
    /// which shares the probe's own `Vector3`s. The reader returns the
    /// elements already padded to four floats each; the buffer is rewritten
    /// per draw. Compares by identity, as [`UniformSource::Live`] does.
    Live(LiveValue),
    /// `referenceBuffer( property, type, count )` over the object being drawn:
    /// already padded elements, rewritten per draw.
    ObjectUpdate(ObjectUpdate),
    /// `BufferAttributeNode` over a `BufferAttribute` the application made.
    /// Only ever a vertex buffer; the format, stride and offset are the
    /// attribute's.
    VertexAttribute {
        /// The attribute the shader reads.
        attribute: AttributeRef,
        /// `DynamicDrawUsage`: uploaded once per pass.
        dynamic: bool,
    },
    /// `buffer( value, type, count )` — the application's own array, uploaded
    /// when its version moves.
    Value(BufferValue),
    /// `instance( matrices, colors )`'s attributes, read at every draw. A
    /// uniform buffer or a vertex buffer, as [`BufferSource::InstanceMatrix`].
    InstancedAttribute(LiveAttribute),
    /// `getPreviousInstance()` — the same attribute as it was last frame.
    PreviousInstancedAttribute(LiveAttribute),
    /// CPU snapshot of storage matrices, whose current pose is bound separately.
    PreviousStorageMatrices(LiveAttribute),
    /// `getPreviousInstance()` of the drawn `InstancedMesh`.
    PreviousInstanceMatrix,
}

/// The attribute behind [`BufferSource::InstancedAttribute`], compared by
/// identity like [`LiveValue`].
#[derive(Clone)]
pub struct LiveAttribute(Rc<dyn Fn() -> InstanceData>);

impl LiveAttribute {
    pub(crate) fn new(read: impl Fn() -> InstanceData + 'static) -> Self {
        let item_size = read().item_size;
        Self(Rc::new(move || {
            let data = read();
            assert_eq!(
                data.item_size, item_size,
                "three-rs: instance() replacement changed itemSize"
            );
            data
        }))
    }

    /// The attribute now.
    pub(crate) fn read(&self) -> InstanceData {
        (self.0)()
    }

    fn address(&self) -> usize {
        Rc::as_ptr(&self.0).cast::<u8>() as usize
    }
}

impl PartialEq for LiveAttribute {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// `BufferNode.value`, its version and its update ranges, compared by
/// identity: the array moves, the program does not.
#[derive(Clone)]
pub struct BufferValue(Rc<BufferValueInner>);

struct BufferValueInner {
    /// Keys the GPU buffer, beside the instanced attributes'.
    id: AttributeId,
    array: RefCell<TypedArray>,
    /// The fewest elements the declared WGSL array can be bound to.
    min_len: usize,
    version: Cell<u32>,
    update_ranges: RefCell<Vec<UpdateRange>>,
}

impl BufferValue {
    pub(crate) fn new(array: TypedArray, min_len: usize) -> Self {
        let value = Self(Rc::new(BufferValueInner {
            id: AttributeId::next(),
            array: RefCell::new(array),
            min_len,
            version: Cell::new(0),
            update_ranges: RefCell::new(Vec::new()),
        }));
        value.assert_bindable();
        value
    }

    fn assert_bindable(&self) {
        let array = self.0.array.borrow();
        assert_eq!(
            array.kind().bytes_per_element(),
            std::mem::size_of::<u32>(),
            "three-rs: buffer() takes a 32-bit array, got {:?}",
            array.kind()
        );
        assert!(
            array.len() >= self.0.min_len,
            "three-rs: buffer() declares {} array elements and was given {}",
            self.0.min_len,
            array.len()
        );
    }

    pub(crate) fn update(&self, write: impl FnOnce(&mut TypedArray)) {
        write(&mut self.0.array.borrow_mut());
        self.0.version.set(self.0.version.get().wrapping_add(1));
        self.assert_bindable();
    }

    pub(crate) fn id(&self) -> usize {
        self.0.id.get()
    }

    pub(crate) fn version(&self) -> u32 {
        self.0.version.get()
    }

    pub(crate) fn update_ranges(&self) -> &RefCell<Vec<UpdateRange>> {
        &self.0.update_ranges
    }

    /// The array's bytes, one 32-bit word per element.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let array = self.0.array.borrow();
        let mut bytes = Vec::with_capacity(self.0.min_len * std::mem::size_of::<u32>());
        for index in 0..self.0.min_len {
            array.push_bytes(index, array.kind(), &mut bytes);
        }
        bytes
    }
}

impl PartialEq for BufferValue {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl BufferSource {
    /// A `var<storage>` binding rather than a `var<uniform>` one — every
    /// `StorageBufferNode` shape the port has.
    pub(crate) fn is_storage(&self) -> bool {
        matches!(
            self,
            BufferSource::Storage
                | BufferSource::AtomicStorage
                | BufferSource::Struct { .. }
                | BufferSource::StorageData { .. }
                | BufferSource::StorageAttribute { .. }
        )
    }

    /// The group the binding joins and the name three gives it: the three
    /// camera arrays are `renderGroup` buffers named by `setName()`, the
    /// clipping planes are unnamed `renderGroup` buffers, and everything else
    /// is an object-group `NodeBuffer_N` (`None`).
    pub(crate) fn group_and_name(&self) -> (UniformGroup, Option<&'static str>) {
        match self {
            BufferSource::CameraViewMatrices => (UniformGroup::Render, Some("cameraViewMatrices")),
            BufferSource::CameraProjectionMatrices => {
                (UniformGroup::Render, Some("cameraProjectionMatrices"))
            }
            BufferSource::CameraViewports => (UniformGroup::Render, Some("cameraViewports")),
            // `setGroup( renderGroup )` without a name: `NodeBuffer_N`.
            BufferSource::ClippingIntersection | BufferSource::ClippingUnion => {
                (UniformGroup::Render, None)
            }
            _ => (UniformGroup::Object, None),
        }
    }
}

/// The skeleton behind [`BufferSource::SkeletonBoneMatrices`], compared by
/// identity: one skeleton is one buffer however many kernels read it.
#[derive(Clone)]
pub struct SkeletonRef(pub(crate) Rc<RefCell<crate::objects::Skeleton>>);

impl PartialEq for SkeletonRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The attribute behind [`BufferSource::VertexAttribute`], compared by
/// identity.
#[derive(Clone)]
pub struct AttributeRef(pub(crate) Rc<crate::core::BufferAttribute>);

impl PartialEq for AttributeRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// One member of a [`StructLayout`] — an entry of `struct( { … } )`'s object.
#[derive(Clone, Debug, PartialEq)]
pub struct StructMember {
    /// The member's name in WGSL.
    pub name: &'static str,
    /// The member's WGSL type.
    pub ty: Type,
    /// `{ type: 'uint', atomic: true }` — declared `atomic< u32 >`.
    pub atomic: bool,
}

/// `struct( members, name )` — `StructTypeNode`: a named WGSL struct whose
/// members keep their declaration order.
#[derive(Clone, Debug, PartialEq)]
pub struct StructLayout {
    /// The struct's name in WGSL.
    pub name: &'static str,
    /// The struct's members, in declaration order.
    pub members: Vec<StructMember>,
}

impl StructLayout {
    /// `struct DrawBuffer {\n\tvertexCount : u32,\n … };` —
    /// `WGSLNodeBuilder.getStructMembers()`'s spelling, `atomic< u32 >` with
    /// the spaces three puts inside it.
    pub(crate) fn wgsl(&self) -> String {
        let members: Vec<String> = self
            .members
            .iter()
            .map(|m| {
                let ty = crate::nodes::wgsl::type_name(m.ty);
                if m.atomic {
                    format!("\t{} : atomic< {ty} >", m.name)
                } else {
                    format!("\t{} : {ty}", m.name)
                }
            })
            .collect();
        format!("struct {} {{\n{}\n}};", self.name, members.join(",\n"))
    }

    /// The member's index, by name — `.get( name )`.
    pub(crate) fn member(&self, name: &str) -> usize {
        self.members
            .iter()
            .position(|m| m.name == name)
            .unwrap_or_else(|| panic!("three-rs: struct {} has no member {name}", self.name))
    }
}

/// `workgroupArray( type, count )` — `WorkgroupInfoNode`: a `var<workgroup>`
/// array every invocation of one workgroup shares.
///
/// Its identity is the array: two `workgroupArray()` calls are two arrays,
/// each named `WorkgroupArray_N` by the builder in first-use order.
#[derive(Debug)]
pub struct WorkgroupArrayDef {
    /// The array's element type.
    pub element_ty: Type,
    /// The number of elements.
    pub count: usize,
    /// `.toAtomic()`.
    pub atomic: bool,
}

/// The identity of one `BufferNode` / `InstanceBuffer`, from a never-reused
/// counter — the same shape as `BufferGeometry.id` and `Material.id`.
///
/// The renderer caches a `range()` buffer's one-and-only random fill under
/// this. It used to be `Rc::as_ptr( &buffer )`, which a *later* buffer
/// inherits the moment this one's material is dropped, and which would then be
/// served the dead buffer's fill: the same freed-address bug as issue #58's
/// geometry cache, silent rather than loud because the contents are random
/// either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BufferId(usize);

impl BufferId {
    pub(crate) fn next() -> Self {
        thread_local! {
            static BUFFER_ID: Cell<usize> = const { Cell::new(0) };
        }
        BUFFER_ID.with(|id| {
            let next = id.get();
            id.set(next + 1);
            BufferId(next)
        })
    }

    /// The number itself, for keying on.
    pub fn get(&self) -> usize {
        self.0
    }
}

/// The CPU-side buffer behind one or more *instanced vertex attributes* —
/// three.js' `InstancedBufferAttribute` / `InstancedInterleavedBuffer`.
///
/// `RangeNode.setup()` and `createInstanceMatrixNode()` both branch on
/// `uniformBufferSize <= builder.getUniformBufferLimit()`: under the limit the
/// data is a uniform buffer indexed by `instanceIndex` ([`BufferNode`]), over it
/// an instanced attribute, which is what lifts the ~1024-instance cap the
/// 64 KiB uniform binding imposes. `Rc` identity is the buffer's identity, so
/// two `range( 0, 1 )` calls are two buffers with two different random fills,
/// exactly as two `RangeNode`s are in three.js.
#[derive(Debug)]
pub struct InstanceBuffer {
    /// This buffer's identity — see [`BufferId`].
    pub id: BufferId,
    /// Where the buffer's contents come from.
    pub source: BufferSource,
    /// The instance count — `InstancedBufferAttribute.count`.
    pub count: usize,
    /// Floats per instance, i.e. the attribute stride in components: 16 for the
    /// interleaved instance matrix (`new InstancedInterleavedBuffer( array, 16,
    /// 1 )`), 4 for a `range()`.
    pub item_size: usize,
    /// The buffer steps once per *vertex*: `attributeArray()`'s
    /// `StorageBufferAttribute` read through `.toAttribute()`, which is not an
    /// `InstancedBufferAttribute`. `false` for everything else here.
    pub per_vertex: bool,
}

impl InstanceBuffer {
    /// `GPUVertexBufferLayout.arrayStride`.
    pub(crate) fn array_stride(&self) -> u64 {
        match &self.source {
            BufferSource::VertexAttribute { attribute, .. } => {
                attribute.0.desc("", 0).array_stride()
            }
            _ => (self.item_size * std::mem::size_of::<f32>()) as u64,
        }
    }

    /// The byte offset of the component `offset` 32-bit words into an item.
    pub(crate) fn byte_offset(&self, offset: usize) -> u64 {
        let item = match &self.source {
            BufferSource::VertexAttribute { attribute, .. } => attribute.0.desc("", 0).offset(),
            _ => 0,
        };
        item + (offset * std::mem::size_of::<f32>()) as u64
    }

    /// Whether both bind as one vertex buffer: two views of one
    /// `InterleavedBuffer` do, as do two nodes over one attribute.
    pub(crate) fn same_vertex_buffer(&self, other: &Self) -> bool {
        match (&self.source, &other.source) {
            (
                BufferSource::VertexAttribute { attribute, dynamic },
                BufferSource::VertexAttribute {
                    attribute: other_attribute,
                    dynamic: other_dynamic,
                },
            ) => {
                dynamic == other_dynamic
                    && self.per_vertex == other.per_vertex
                    && attribute.0.buffer_key() == other_attribute.0.buffer_key()
            }
            _ => self.id == other.id,
        }
    }
}

/// `BufferNode` — `buffer( array, type, count )`.
#[derive(Debug)]
pub struct BufferNode {
    /// This buffer's identity — see [`BufferId`].
    pub id: BufferId,
    /// Where the buffer's contents come from.
    pub source: BufferSource,
    /// The type of one element.
    pub element_ty: Type,
    /// The number of elements.
    pub count: usize,
}

/// The texture a `TextureNode` / `CubeTextureNode` samples.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum TextureSource {
    /// `texture( Texture )` — a sampled `texture_2d<f32>`.
    Texture2D(Texture),
    /// `texture( DepthTexture )` — a sampled `texture_depth_2d`.
    Depth(DepthTexture),
    /// A `DepthTexture` with `compareFunction` set, bound as
    /// `texture_depth_2d` + `sampler_comparison` and read with
    /// `textureSampleCompare` — `ShadowNode`'s shadow map.
    ShadowMap(DepthTexture),
    /// `cubeTexture( CubeTexture )` — a sampled `texture_cube<f32>`.
    Cube(CubeTexture),
    /// `DataArrayTexture` — the morph-target data texture.
    DataArray(DataArrayTexture),
    /// `DataTexture` — `BatchedMesh`' matrices / colours / indirect tables.
    Data(DataTexture),
    /// A point light's shadow map — `cubeTexture( CubeDepthTexture )`.
    CubeDepth(CubeDepthTexture),
    /// `texture3D( Data3DTexture | Storage3DTexture )` — a sampled
    /// `texture_3d<f32>`.
    Texture3D(Data3DTexture),
    /// `storageTexture( StorageTexture )` — a `texture_storage_2d<format,
    /// access>`, what `textureStore()` writes and `.load()` reads.
    Storage(Texture, StorageAccess),
    /// `storageTexture( Storage3DTexture )` — `texture_storage_3d`.
    Storage3D(Data3DTexture, StorageAccess),
    /// `uniformTexture( Texture )` — a binding of its own, whose texture can
    /// be swapped without a rebuild.
    Uniform2D(Rc<TextureSlot<Texture>>),
    /// `uniformCubeTexture( CubeTexture )` — the same for a cube texture.
    UniformCube(Rc<TextureSlot<CubeTexture>>),
}

/// The binding of a `TextureNode` whose `mergeable` is false: one per node,
/// however many of them hold the same texture.
#[derive(Debug)]
pub struct TextureSlot<T> {
    id: crate::textures::TextureId,
    value: RefCell<T>,
}

impl<T: Clone> TextureSlot<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            id: crate::textures::TextureId::next(),
            value: RefCell::new(value),
        }
    }

    /// `textureNode.value`.
    pub(crate) fn get(&self) -> T {
        self.value.borrow().clone()
    }

    /// `textureNode.value = value`.
    pub(crate) fn set(&self, value: T) {
        *self.value.borrow_mut() = value;
    }
}

impl TextureSource {
    /// `WGSLNodeBuilder.isUnfilterable()`: wrapping baked into a colour
    /// tap, or `None` when the sampler supplies it at draw time.
    pub(crate) fn load_wrapping(&self, float32_filterable: bool) -> Option<(Wrapping, Wrapping)> {
        let fallback = |format| !float32_filterable && crate::textures::is_float32_format(format);
        match self {
            Self::Texture2D(t) => {
                (t.is_unfilterable() || fallback(t.format())).then(|| t.wrapping())
            }
            Self::DataArray(t) => {
                (t.is_unfilterable() || fallback(t.format())).then(|| t.wrapping())
            }
            Self::Uniform2D(slot) => Self::Texture2D(slot.get()).load_wrapping(float32_filterable),
            _ => None,
        }
    }

    /// The texture's id — `Texture.id`, whichever class it is.
    pub(crate) fn id(&self) -> usize {
        match self {
            TextureSource::Texture2D(t) | TextureSource::Storage(t, _) => t.id(),
            TextureSource::Depth(t) | TextureSource::ShadowMap(t) => t.id(),
            TextureSource::Cube(t) => t.id(),
            TextureSource::DataArray(t) => t.id(),
            TextureSource::Data(t) => t.id(),
            TextureSource::CubeDepth(t) => t.id(),
            TextureSource::Texture3D(t) | TextureSource::Storage3D(t, _) => t.id(),
            TextureSource::Uniform2D(slot) => slot.id.get(),
            TextureSource::UniformCube(slot) => slot.id.get(),
        }
    }

    /// The texture a [`TextureSlot`] holds now, as the source an ordinary
    /// binding of it has. `None` for every other source.
    pub(crate) fn slot_value(&self) -> Option<TextureSource> {
        match self {
            TextureSource::Uniform2D(slot) => Some(TextureSource::Texture2D(slot.get())),
            TextureSource::UniformCube(slot) => Some(TextureSource::Cube(slot.get())),
            _ => None,
        }
    }

    /// Bound as a storage texture rather than a sampled one. A texture a
    /// kernel stores into and a material samples is two bindings of one
    /// texture, so the builder keys its binding names on this as well as on
    /// [`id`](Self::id).
    pub(crate) fn is_storage_binding(&self) -> bool {
        matches!(
            self,
            TextureSource::Storage(..) | TextureSource::Storage3D(..)
        )
    }
}

/// `NodeAccess` for a `StorageTextureNode` — the `access` of its
/// `texture_storage_*` declaration.
///
/// `StorageTextureNode`'s default is `WRITE_ONLY`; `WGSLNodeBuilder
/// .getStorageAccess()` forces `READ_ONLY` outside the compute stage, which the
/// builder applies when it declares the binding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StorageAccess {
    /// `texture_storage_2d<format, write>` — `StorageTextureNode`'s default.
    #[default]
    WriteOnly,
    /// `texture_storage_2d<format, read>` — forced outside the compute stage.
    ReadOnly,
    /// `texture_storage_2d<format, read_write>`.
    ReadWrite,
}

impl StorageAccess {
    /// `WGSLNodeBuilder`'s `accessNames`.
    pub(crate) fn wgsl(self) -> &'static str {
        match self {
            StorageAccess::WriteOnly => "write",
            StorageAccess::ReadOnly => "read",
            StorageAccess::ReadWrite => "read_write",
        }
    }

    /// The `wgpu` spelling, for the bind group layout.
    pub(crate) fn wgpu(self) -> wgpu::StorageTextureAccess {
        match self {
            StorageAccess::WriteOnly => wgpu::StorageTextureAccess::WriteOnly,
            StorageAccess::ReadOnly => wgpu::StorageTextureAccess::ReadOnly,
            StorageAccess::ReadWrite => wgpu::StorageTextureAccess::ReadWrite,
        }
    }
}

impl TextureSource {
    /// The texture's liveness, for the renderer's view cache to sweep on; see
    /// [`TextureOwner`](crate::textures::TextureOwner).
    pub(crate) fn owner(&self) -> crate::textures::TextureOwner {
        match self {
            TextureSource::Texture2D(texture) => texture.owner(),
            TextureSource::Depth(depth) | TextureSource::ShadowMap(depth) => depth.owner(),
            TextureSource::Cube(cube) => cube.owner(),
            TextureSource::DataArray(data) => data.owner(),
            TextureSource::Data(data) => data.owner(),
            TextureSource::CubeDepth(cube) => cube.owner(),
            TextureSource::Texture3D(data) | TextureSource::Storage3D(data, _) => data.owner(),
            TextureSource::Storage(texture, _) => texture.owner(),
            TextureSource::Uniform2D(slot) => slot.get().owner(),
            TextureSource::UniformCube(slot) => slot.get().owner(),
        }
    }
}

/// How a `TextureNode` reads its texture — `WGSLNodeBuilder.generateTexture*`.
#[derive(Clone, Debug)]
pub enum SampleMode {
    /// `textureSample( t, t_sampler, uv )`.
    Sample,
    /// `textureSampleLevel( t, t_sampler, uv, level )`.
    Level(NodeRef),
    /// `textureSampleBias( t, t_sampler, uv, bias )` — `textureNode.bias(
    /// value )`. `FXAANode` samples its input at a bias of `-100`, pinning
    /// every tap to the top mip.
    Bias(NodeRef),
    /// `textureSampleGrad( t, t_sampler, uv, gradX, gradY )` —
    /// `textureNode.grad( gradX, gradY )` (`generateTextureGrad()`), each
    /// gradient built as a `vec2`.
    Grad(NodeRef, NodeRef),
    /// `textureGather( component, t, t_sampler, uv[, offset] )` —
    /// `textureNode.gather( component )`, optionally `.offset( ivec2 )`
    /// (`WGSLNodeBuilder.generateTextureGather()`): one channel of the four
    /// texels a bilinear tap would read, from mip level 0.
    Gather {
        /// Which channel to gather (0–3).
        component: NodeRef,
        /// An optional texel offset — `.offset( ivec2 )`.
        offset: Option<NodeRef>,
    },
    /// `textureGatherCompare( t, t_sampler, uv, depth[, offset] )` —
    /// `depthNode.gather().compare( depth )` on a depth texture with a
    /// comparison sampler (`generateTextureGatherCompare()`): the four
    /// texels' comparison results.
    GatherCompare {
        /// The depth value each of the four texels is compared against.
        compare: NodeRef,
        /// An optional texel offset — `.offset( ivec2 )`.
        offset: Option<NodeRef>,
    },
    /// The non-filterable path: `textureLoad` against `textureDimensions`,
    /// with no sampler binding at all. What Three emits for a depth texture.
    Load,
    /// `textureLoad( t, coord, layer, u32( 0u ) )` on a 2-D-array texture —
    /// `textureLoad( … ).depth( layer )`, with no clamping and no sampler.
    LoadLayer(NodeRef),
    /// [`LoadLayer`](Self::LoadLayer) at a mip level:
    /// `textureLoad( t, coord, layer, u32( level ) )`.
    LoadLayerLevel(NodeRef, NodeRef),
    /// `textureSample( t, t_sampler, uv, i32( layer ) )` on a 2-D-array
    /// texture — `texture( map, uv ).depth( layer )`. Three builds the depth
    /// node as `'int'`, so a float layer arrives truncated by `i32()`. An
    /// unfilterable array is read with a wrapped, clamped `textureLoad`.
    SampleLayer(NodeRef),
    /// `textureSampleCompare( t, t_sampler, uv, depth )` — the depth-compare
    /// read `ShadowFilterNode`'s `depthCompare` lowers to.
    Compare(NodeRef),
    /// `textureLoad( t, coord, u32( 0u ) )` — an unclamped texel fetch at an
    /// integer coordinate, what `Batch.js` reads its data textures with. When
    /// the node's type is a scalar the snippet is swizzled (`.x`), which is
    /// how Three's `textureLoad( … ).x` on the `r32uint` indirect table lands
    /// in one `u32` property.
    LoadTexel,
    /// [`LoadTexel`](Self::LoadTexel) at a mip level:
    /// `textureLoad( t, coord, u32( level ) )`.
    LoadTexelLevel(NodeRef),
    /// `storageTexture( t ).load( coord )` — `textureLoad( t, coord )` on a
    /// `texture_storage_*`, which takes no level argument
    /// (`WGSLNodeBuilder.generateStorageTextureLoad()`).
    StorageLoad,
    /// `storageTexture( t ).load( coord ).depth( layer )` — `textureLoad( t,
    /// coord, i32( layer ) )` on a `texture_storage_2d_array`.
    StorageLoadLayer(NodeRef),
}

/// A WGSL builtin input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Builtin {
    /// `@builtin( vertex_index )`.
    VertexIndex,
    /// `@builtin( instance_index )`.
    InstanceIndex,
    /// `@builtin( position )` in the fragment stage.
    FragCoord,
    /// `@builtin( front_facing )` — `FrontFacingNode`.
    FrontFacing,
    /// `output.depth`, the fragment stage's `@builtin( frag_depth )` output —
    /// `WGSLNodeBuilder.getFragDepth()`. Only an assignment target.
    FragDepth,
    /// `invocationLocalIndex` — `@builtin( local_invocation_index )`, which
    /// `WGSLNodeBuilder.getInvocationLocalIndex()` adds to the compute entry
    /// point's parameters only when a kernel reads it.
    InvocationLocalIndex,
    /// `workgroupId` / `localId` / `globalId` / `numWorkgroups` —
    /// `ComputeBuiltinNode`. The compute entry point always declares these four
    /// (`WGSLNodeBuilder.getAttributes( 'compute' )`), so reading one only names
    /// the parameter.
    WorkgroupId,
    /// `@builtin( local_invocation_id )` — see [`Builtin::WorkgroupId`].
    LocalId,
    /// `@builtin( global_invocation_id )` — see [`Builtin::WorkgroupId`].
    GlobalId,
    /// `@builtin( num_workgroups )` — see [`Builtin::WorkgroupId`].
    NumWorkgroups,
    /// `subgroupSize` — `@builtin( subgroup_size )`. Three's
    /// `computeBuiltin( 'subgroupSize', 'uint' )` only writes the name: the
    /// parameter is the one `WGSLNodeBuilder.getAttributes( 'compute' )`
    /// appends after the four above when the device has `subgroups`. The port
    /// declares it, and `enable subgroups;`, when a kernel reads it or calls a
    /// subgroup function (`docs/nodes.md` §84).
    SubgroupSize,
    /// `invocationSubgroupIndex` — `@builtin( subgroup_invocation_id )`,
    /// registered by `WGSLNodeBuilder.getInvocationSubgroupIndex()` when the
    /// flow reads it, so it comes before the four fixed parameters, like
    /// [`Builtin::InvocationLocalIndex`].
    InvocationSubgroupIndex,
    /// `subgroupIndex` — `@builtin( subgroup_id )`, registered by
    /// `WGSLNodeBuilder.getSubgroupIndex()`; see
    /// [`Builtin::InvocationSubgroupIndex`].
    SubgroupIndex,
}

impl Builtin {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Builtin::VertexIndex => "vertexIndex",
            Builtin::InstanceIndex => "instanceIndex",
            Builtin::FragCoord => "fragCoord",
            Builtin::FrontFacing => "isFront",
            Builtin::FragDepth => "output.depth",
            Builtin::InvocationLocalIndex => "invocationLocalIndex",
            Builtin::WorkgroupId => "workgroupId",
            Builtin::LocalId => "localId",
            Builtin::GlobalId => "globalId",
            Builtin::NumWorkgroups => "numWorkgroups",
            Builtin::SubgroupSize => "subgroupSize",
            Builtin::InvocationSubgroupIndex => "invocationSubgroupIndex",
            Builtin::SubgroupIndex => "subgroupIndex",
        }
    }

    pub(crate) fn ty(self) -> Type {
        match self {
            Builtin::VertexIndex
            | Builtin::InstanceIndex
            | Builtin::InvocationLocalIndex
            | Builtin::SubgroupSize
            | Builtin::InvocationSubgroupIndex
            | Builtin::SubgroupIndex => Type::U32,
            Builtin::WorkgroupId
            | Builtin::LocalId
            | Builtin::GlobalId
            | Builtin::NumWorkgroups => Type::UVec3,
            Builtin::FragCoord => Type::Vec4,
            Builtin::FrontFacing => Type::Bool,
            Builtin::FragDepth => Type::F32,
        }
    }
}

/// `SubgroupFunctionNode.getInputType()`: the longer of the two inputs'
/// types, a matrix counting as length 0, and `b`'s on a tie.
pub(crate) fn subgroup_input_type(a: Option<&NodeRef>, b: Option<&NodeRef>) -> Type {
    let length = |node: Option<&NodeRef>| match node.map(NodeRef::ty) {
        Some(ty) if ty.is_matrix() => 0,
        Some(ty) => ty.components(),
        None => 0,
    };
    if length(a) > length(b) {
        a.map(NodeRef::ty)
    } else {
        b.map(NodeRef::ty)
    }
    // Three returns `bType`, `null` for a one-input function whose input is a
    // matrix; the port's `Type` has no null, and a matrix is its own type.
    .or_else(|| a.map(NodeRef::ty))
    .unwrap_or(Type::Void)
}

/// `SubgroupFunctionNode.generateNodeType()`: `subgroupElect` is a `bool`,
/// `subgroupBallot` a `uvec4`, everything else its input type.
fn subgroup_type(method: &str, a: Option<&NodeRef>, b: Option<&NodeRef>) -> Type {
    match method {
        "subgroupElect" => Type::Bool,
        "subgroupBallot" => Type::UVec4,
        _ => subgroup_input_type(a, b),
    }
}

/// `VarNode` — a `var<private>` that caches its value's first use.
#[derive(Debug)]
pub struct VarDef {
    /// `toVar( 'name' )`; `None` numbers it `nodeVarN`. A `String` because a
    /// sub-build layer prefixes the name with its own (`NORMAL_normalView`) —
    /// see `docs/nodes.md` §7.
    pub name: Option<String>,
    /// The node whose value is cached.
    pub value: NodeRef,
    /// The variable's WGSL type.
    pub ty: Type,
}

/// Sampling choices used by `webgpu_centroid_sampling`. The variants pair
/// each interpolation type with a sampling mode valid for that type in WGSL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    /// Use the ordinary varying declaration, including flat integer inputs.
    #[default]
    Default,
    /// Interpolate at a covered point inside the primitive.
    PerspectiveCentroid,
    /// Interpolate at each multisample location.
    PerspectiveSample,
    /// Use the first vertex of each primitive.
    FlatFirst,
    /// Use a vertex selected by the implementation.
    FlatEither,
}

/// `VaryingNode` — a value computed in the vertex stage and interpolated.
#[derive(Debug)]
pub struct VaryingDef {
    /// `toVarying( 'name' )`; `None` numbers it `nodeVaryingN`.
    pub name: Option<&'static str>,
    /// The node whose value is carried across stages.
    pub value: NodeRef,
    /// The varying's WGSL type.
    pub ty: Type,
    /// u32 varyings need `@interpolate(flat, either)`.
    pub flat: bool,
}

/// `ShaderNode` / `Fn()`. With `layout` set, a real WGSL `fn` is emitted and
/// called; without it the body is inlined at every call site — which is what
/// Three does for `saturation`/`hue`, and why their expressions appear
/// expanded three times in the dumped shader.
pub struct FnDef {
    /// The `fn`'s name in WGSL when `layout` is set; `None` numbers it.
    pub name: Option<&'static str>,
    /// The parameters' names and types, in declaration order.
    pub params: Vec<(&'static str, Type)>,
    /// The return type.
    pub ret: Type,
    /// Whether a real WGSL `fn` is emitted, rather than inlining the body.
    pub layout: bool,
    /// Builds the call's result node from the argument nodes.
    #[allow(clippy::type_complexity)]
    pub body: Box<dyn Fn(&[NodeRef]) -> NodeRef>,
}

impl std::fmt::Debug for FnDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FnDef").field("name", &self.name).finish()
    }
}

/// A node type defined outside the crate: the port of `class MyNode extends
/// Node` with a `setup( builder )` override, the shape every addon in
/// `examples/jsm/tsl/` has.
///
/// **`setup` composes; it never emits.** It returns a graph of the existing
/// [`Node`] variants, and the builder builds that graph in its place. It
/// cannot write a WGSL statement of its own, declare a binding, or change how
/// a variant is generated. Three's addons never override `generate` either:
/// they override `setup` (and `updateBefore`, which is #162). A node that needs
/// a statement shape nothing can compose into belongs in the crate as a
/// variant, where the exhaustive `match` in the builder and the dump gates see
/// it (#155 decision 2).
///
/// The builder calls `setup` once per build, the first time it reaches the
/// node, and keeps the result as three keeps `nodeProperties.outputNode`: in
/// the builder's per-build data, keyed on the node's identity and scoped by
/// [`isolate`](crate::nodes::tsl::isolate). Two reaches of one
/// `Node::Custom` share one expansion; two `Node::Custom`s over equal structs
/// are two nodes. See `docs/nodes.md` §45.
///
/// ```ignore
/// struct Double(NodeRef);
///
/// impl CustomNode for Double {
///     fn type_name(&self) -> &'static str { "DoubleNode" }
///     fn node_type(&self) -> Type { self.0.ty() }
///     fn setup(&self, _: &NodeBuilder) -> NodeRef { self.0.clone().mul(2.0) }
/// }
///
/// let doubled = custom(Double(uv().x()));
/// ```
pub trait CustomNode {
    /// three's `static get type()`: the class name, `'RGBShiftNode'`. Only
    /// `Debug` output and panic messages read it.
    fn type_name(&self) -> &'static str;

    /// `Node.getNodeType( builder )`: the WGSL type of the value `setup`
    /// returns. The port needs it before the build, because the TSL methods
    /// that wrap this node (`.mul()`, `.x()`, …) type their result eagerly.
    fn node_type(&self) -> Type;

    /// `Node.isCacheable( builder )`: whether a node reached more than once
    /// is built into a var once and read from there. r187dev's `Node.build()`
    /// does that for every cacheable node with a value (`cacheResult`), not
    /// only for `TempNode`s, so the default is `true`, as three's is.
    /// `false` builds the output again at every reach.
    fn is_cacheable(&self) -> bool {
        true
    }

    /// `Node.setup( builder )`: the graph this node stands for.
    ///
    /// `builder` is shared, not mutable: the only thing to ask it is
    /// [`context`](crate::nodes::NodeBuilder::context), three's
    /// `builder.context`, as installed by an enclosing
    /// [`context`](crate::nodes::tsl::context) node. The TSL functions called
    /// here see the same context through the crate's own accessors.
    fn setup(&self, builder: &crate::nodes::NodeBuilder) -> NodeRef;

    /// What `node.assign( value )` writes, for a node that overrides
    /// `assign()`, as `ViewportDepthNode` does. `None`: the node's own output.
    fn assign_target(&self) -> Option<NodeRef> {
        None
    }

    /// `Node.updateReference( frame )`: what the once-a-frame or once-a-render
    /// guard on the update methods is keyed on. Nodes that answer the same
    /// value share one update. `None` keys it on the node itself.
    fn update_reference(&self) -> Option<crate::nodes::UpdateReference> {
        None
    }

    /// `updateBeforeType`. Anything but `None` puts the node in the
    /// material's update-before list; see `docs/nodes.md` §57.
    fn update_before_type(&self) -> crate::nodes::NodeUpdateType {
        crate::nodes::NodeUpdateType::None
    }
    /// `updateType`.
    fn update_type(&self) -> crate::nodes::NodeUpdateType {
        crate::nodes::NodeUpdateType::None
    }
    /// `updateAfterType`.
    fn update_after_type(&self) -> crate::nodes::NodeUpdateType {
        crate::nodes::NodeUpdateType::None
    }
    /// `updateBefore( frame )`. `false` leaves the guard untouched, as
    /// three's `=== false` does. See [`NodeUpdate`](crate::nodes::NodeUpdate).
    fn update_before(&self, _renderer: &mut crate::renderer::Renderer) -> bool {
        true
    }
    /// `update( frame )`.
    fn update(&self, _renderer: &mut crate::renderer::Renderer) -> bool {
        true
    }
    /// `updateAfter( frame )`.
    fn update_after(&self, _renderer: &mut crate::renderer::Renderer) -> bool {
        true
    }
}

/// A [`CustomNode`] seen through [`NodeUpdate`](crate::nodes::NodeUpdate), so
/// the renderer drives it like any other updating node.
pub(crate) struct CustomUpdate(pub(crate) Rc<dyn CustomNode>);

impl crate::nodes::NodeUpdate for CustomUpdate {
    fn update_before_type(&self) -> crate::nodes::NodeUpdateType {
        self.0.update_before_type()
    }
    fn update_type(&self) -> crate::nodes::NodeUpdateType {
        self.0.update_type()
    }
    fn update_after_type(&self) -> crate::nodes::NodeUpdateType {
        self.0.update_after_type()
    }
    fn update_before(&self, renderer: &mut crate::renderer::Renderer) -> bool {
        self.0.update_before(renderer)
    }
    fn update(&self, renderer: &mut crate::renderer::Renderer) -> bool {
        self.0.update(renderer)
    }
    fn update_after(&self, renderer: &mut crate::renderer::Renderer) -> bool {
        self.0.update_after(renderer)
    }
}

impl std::fmt::Debug for dyn CustomNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.type_name())
    }
}

/// `context( node, { … } )`'s value: the `builder.context` keys a
/// [`Node::Context`] installs for its subgraph, merged over the ones already
/// in force (`builder.addContext()`).
///
/// Three's values are arbitrary JS; the port's are nodes (`getViewZ: () =>
/// scenePassViewZ` is `.set( "getViewZ", scene_pass_view_z )`), held in
/// `BuildContext`'s string-keyed `extra` map, which is where #155 decision 6
/// put addon keys. The typed core keys (`setupNormal`, the material side, …)
/// are installed by the material's own setup and cannot be set from here.
#[derive(Clone, Debug, Default)]
pub struct ContextValue {
    pub(crate) entries: Vec<(&'static str, NodeRef)>,
    /// `{ uniformFlow: … }`, which is not a node: see
    /// [`uniform_flow`](Self::uniform_flow).
    pub(crate) uniform_flow: Option<bool>,
    /// `{ nodeName: … }`, which is not a node: see
    /// [`node_name`](Self::node_name).
    pub(crate) node_name: Option<&'static str>,
    /// `{ getUV: textureNode => … }`, the callback form: see
    /// [`replace_default_uv_with`](crate::nodes::tsl::replace_default_uv_with).
    pub(crate) get_uv: Option<UvCallback>,
    /// `{ overrideNodes: … }`: see
    /// [`override_nodes`](crate::nodes::tsl::override_nodes).
    pub(crate) override_nodes: Option<Rc<NodeOverrides>>,
    /// `builder.addSubBuild( name )`, for the nodes set up inside.
    pub(crate) sub_build: Option<&'static str>,
    /// `{ onBeforePipelineCallbacks, onAfterPipelineCallbacks }`.
    pub(crate) pipeline_events: Option<Rc<PipelineEvents>>,
}

/// `getUV`: the uv for a texture tap made without one.
#[derive(Clone)]
pub(crate) struct UvCallback(pub(crate) Rc<dyn Fn(&TextureSource) -> NodeRef>);

impl std::fmt::Debug for UvCallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UvCallback")
    }
}

/// A callback an [`EventNode`](crate::nodes::tsl::on_before_render_pipeline)
/// leaves on the pipeline that builds it.
pub(crate) type PipelineCallback = Rc<dyn Fn(&mut crate::renderer::Renderer)>;

/// `RenderPipeline._contextData`'s two callback arrays, filled while the
/// pipeline's quad material builds.
#[derive(Default)]
pub(crate) struct PipelineEvents {
    pub(crate) before: std::cell::RefCell<Vec<PipelineCallback>>,
    pub(crate) after: std::cell::RefCell<Vec<PipelineCallback>>,
}

impl std::fmt::Debug for PipelineEvents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PipelineEvents")
    }
}

/// What a node is replaced by: three's override callback, given the builder.
#[derive(Clone)]
pub struct NodeOverride(pub(crate) Rc<dyn Fn(&NodeBuilder) -> NodeRef>, usize);

impl NodeOverride {
    /// `builder => node`.
    pub fn new(callback: impl Fn(&NodeBuilder) -> NodeRef + 'static) -> Self {
        Self(Rc::new(callback), next_node_id())
    }

    /// Identity, for a program cache key.
    pub(crate) fn key(&self) -> usize {
        self.1
    }
}

impl From<NodeRef> for NodeOverride {
    fn from(node: NodeRef) -> Self {
        Self::new(move |_| node.clone())
    }
}

impl From<&NodeRef> for NodeOverride {
    fn from(node: &NodeRef) -> Self {
        node.clone().into()
    }
}

impl std::fmt::Debug for NodeOverride {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NodeOverride")
    }
}

/// `overrideNodes`' map: the nodes replaced, by identity. `None` is three's
/// `null` callback, a node left as it is.
#[derive(Clone, Debug, Default)]
pub(crate) struct NodeOverrides(pub(crate) Vec<(NodeRef, Option<NodeOverride>)>);

impl NodeOverrides {
    /// `overrideNodes.get( node )`: the last entry for a target wins, as in a
    /// JS `Map`. An accessor that is a node per material here and one node in
    /// three (`normalView`) is matched as the accessor.
    pub(crate) fn get(&self, node: &NodeRef) -> Option<NodeOverride> {
        let accessor = super::tsl::shared_accessor(node);
        self.0
            .iter()
            .rev()
            .find(|(target, _)| {
                target.key() == node.key()
                    || (accessor.is_some() && accessor == super::tsl::shared_accessor(target))
            })
            .and_then(|(_, value)| value.clone())
    }
}

impl ContextValue {
    /// An empty set of context entries.
    pub fn new() -> Self {
        Self::default()
    }

    /// `{ …, key: value }`. A later `set` of the same key wins, as the later
    /// of two properties does in a JS object literal.
    pub fn set(mut self, key: &'static str, value: impl Into<NodeRef>) -> Self {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push((key, value.into()));
        self
    }

    /// `{ …, uniformFlow: on }` — what [`uniform_flow`] installs. Under it a
    /// `select()` with both branches is WGSL's `select( f, t, cond )` rather
    /// than an `if`/`else` over a var (`ConditionalNode.generate()`), so it
    /// stays in uniform control flow.
    ///
    /// [`uniform_flow`]: crate::nodes::tsl::uniform_flow
    pub fn uniform_flow(mut self, on: bool) -> Self {
        self.uniform_flow = Some(on);
        self
    }

    /// `{ …, nodeName: name }` — what [`set_name`] installs. The first
    /// `uniform()` built inside clears it, and takes the name unless it has
    /// one of its own.
    ///
    /// [`set_name`]: crate::nodes::tsl::set_name
    pub fn node_name(mut self, name: &'static str) -> Self {
        self.node_name = Some(name);
        self
    }
}

/// What [`debug`](crate::nodes::tsl::debug)'s callback is handed: three's
/// `callback( builder, snippet )`, with the two things of the builder a
/// debugging callback reads.
#[derive(Clone, Copy, Debug)]
pub struct DebugInfo<'a> {
    /// `builder.shaderStage`: `"vertex"`, `"fragment"` or `"compute"`.
    pub stage: &'static str,
    /// `builder.flow.code`: the statements emitted so far in the current
    /// scope (the stage's `main`, or the `Fn()` being built), one per line,
    /// with one level of indentation removed.
    pub flow: &'a str,
    /// The debugged node's snippet, which is also the debug node's own.
    pub snippet: &'a str,
}

/// A [`debug`](crate::nodes::tsl::debug) callback.
#[derive(Clone)]
pub struct DebugCallback(pub(crate) Rc<dyn Fn(&DebugInfo<'_>)>);

impl DebugCallback {
    /// Wrap `callback`.
    pub fn new(callback: impl Fn(&DebugInfo<'_>) + 'static) -> Self {
        Self(Rc::new(callback))
    }
}

impl std::fmt::Debug for DebugCallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DebugCallback")
    }
}

/// The node set. Closed on purpose: an exhaustive `match` in the builder is
/// what tells the next rung it has added something the generator cannot emit.
/// [`Node::Custom`] is the one opening, and it can only compose the others.
#[derive(Debug)]
#[non_exhaustive]
pub enum Node {
    /// A literal. `values` holds one entry per component.
    Const {
        /// The literal's WGSL type.
        ty: Type,
        /// One entry per component.
        values: Vec<f64>,
    },
    /// `array< f32, N >( … )` — `QuadMesh`'s `vertexNode`.
    ConstArray {
        /// The array's element type.
        element_ty: Type,
        /// The array's contents, one entry per component of each element.
        values: Vec<f64>,
    },
    /// The same literal array held in a `var<private> nodeVarN : array< T, N >`
    /// rather than written out at each use — three.js' `TempNode` promotion of
    /// an `array()` that the flow reads more than once, which `BloomNode`'s
    /// composite does five times (`dump/m11`).
    ArrayVar {
        /// The array's element type.
        element_ty: Type,
        /// The array's contents, one entry per component of each element.
        values: Vec<f64>,
    },
    /// `UniformNode`.
    Uniform(Rc<UniformNode>),
    /// `BufferNode` element access: `NodeBuffer_N.value[ index ]`.
    BufferElement {
        /// The buffer being indexed.
        buffer: Rc<BufferNode>,
        /// The element index.
        index: NodeRef,
    },
    /// A geometry attribute.
    Attribute {
        /// The attribute's name in WGSL.
        name: &'static str,
        /// The attribute's WGSL type.
        ty: Type,
    },
    /// `builder.geometry.hasAttribute( name ) ? attribute : fallback`, for an
    /// accessor that has a value of its own on a geometry without `attribute`.
    AttributeOr {
        /// The [`Node::Attribute`] read when the geometry has it.
        attribute: NodeRef,
        /// The node read when it does not.
        fallback: NodeRef,
    },
    /// `instancedBufferAttribute( buffer, type, stride, offset )`: a vertex
    /// attribute whose buffer steps once per instance. `offset` is in floats
    /// from the start of the instance; the stride is the buffer's `item_size`,
    /// which is all three.js' own call sites use.
    InstancedAttribute {
        /// The per-instance buffer.
        buffer: Rc<InstanceBuffer>,
        /// The offset into one instance's data, in floats.
        offset: usize,
        /// The attribute's WGSL type.
        ty: Type,
    },
    /// A WGSL builtin input.
    Builtin(Builtin),
    /// `BuiltinNode` — a name written into the shader as it is.
    NamedBuiltin {
        /// The WGSL name.
        name: Rc<str>,
    },
    /// `ArrayNode` — `array( [ node, … ] )`, whose elements are nodes.
    /// [`ConstArray`](Node::ConstArray) is the literal one.
    Array {
        /// The array's element type.
        element_ty: Type,
        /// The number of elements.
        count: usize,
        /// The elements; `None` fills the array with the type's default.
        values: Option<Vec<NodeRef>>,
    },
    /// `SetNode` — `source` with `len` components from `start` on replaced.
    Set {
        /// The vector the other components come from.
        source: NodeRef,
        /// The first component replaced.
        start: usize,
        /// How many components are replaced.
        len: usize,
        /// The new components.
        value: NodeRef,
    },
    /// `ComputeNode` used as a value — `Fn( () => { …; return x } )().compute(
    /// count )` set as a material's `positionNode`. Outside the compute stage
    /// it generates `output` (`properties.outputComputeNode`); the kernel
    /// itself runs from `updateBefore()` (`NodeUpdateType.FRAME`), which the
    /// builder records in
    /// [`NodeProgram::update_before`](crate::nodes::NodeProgram) for the
    /// renderer to dispatch. See `docs/nodes.md` §44 and §57.
    Compute {
        /// The compute kernel's statements and dispatch size.
        flow: Rc<crate::nodes::ComputeFlow>,
        /// The value read outside the compute stage.
        output: NodeRef,
    },
    /// `VarNode` — a cached `var<private>`.
    Var(Rc<VarDef>),
    /// `VarNode` with `intent` set. Analysis decides per shader stage
    /// whether the value needs a local declaration.
    VarIntent(Rc<VarDef>),
    /// The uv of a texture tap made without one — `uvNode === null`, decided
    /// when the tap is built: `builder.context.getUV( textureNode )`, else
    /// the texture's own `uv( channel )`.
    DefaultUv {
        /// The texture the tap reads, what a `getUV` callback is handed.
        texture: TextureSource,
        /// `uv( texture.channel )`.
        uv: NodeRef,
    },
    /// `VarNode` with `readOnly` set — `node.toConst()`. A WGSL `let`, so it is
    /// declared where it is assigned and, unlike a `var<private>`, cannot be
    /// written again.
    Let(Rc<VarDef>),
    /// `VaryingNode`.
    Varying(Rc<VaryingDef>),
    /// `VaryingNode.setInterpolation( type, sampling )`. Keeping the mode on
    /// this node preserves the public fields of an ordinary `VaryingDef`.
    InterpolatedVarying(Rc<VaryingDef>, Interpolation),
    /// A `var<private>` with a fixed name that the setup code assigns
    /// explicitly — `PropertyNode` (`DiffuseColor`, `Output`, …).
    Property {
        /// The property's name in WGSL.
        name: &'static str,
        /// The property's WGSL type.
        ty: Type,
    },
    /// A parameter of an emitted `fn` — a name that is already in scope.
    Param {
        /// The parameter's name in WGSL.
        name: &'static str,
        /// The parameter's WGSL type.
        ty: Type,
    },
    /// A statement: `target = value`.
    Assign {
        /// The assignment's left-hand side.
        target: NodeRef,
        /// The assignment's right-hand side.
        value: NodeRef,
    },
    /// `OperatorNode`.
    Op {
        /// The WGSL operator, e.g. `"+"`.
        op: &'static str,
        /// The left operand.
        a: NodeRef,
        /// The right operand.
        b: NodeRef,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `MathNode` — a WGSL builtin call.
    Math {
        /// The WGSL builtin's name, e.g. `"sin"`.
        name: &'static str,
        /// The call's arguments.
        args: Vec<NodeRef>,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `SplitNode`.
    Swizzle {
        /// The node being swizzled.
        node: NodeRef,
        /// The swizzle mask, e.g. `"xyz"`.
        components: &'static str,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `ConvertNode` / a single-argument constructor: `vec4<f32>( x )`.
    Cast {
        /// The node being converted.
        node: NodeRef,
        /// The target WGSL type.
        ty: Type,
    },
    /// `OperatorNode` with one operand: `( - x )`.
    Neg {
        /// The negated node.
        node: NodeRef,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `JoinNode` — `vec4<f32>( a, b, c, d )`.
    Join {
        /// The joined components.
        args: Vec<NodeRef>,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `ArrayElementNode`: `m[ 3u ]`, `array< f32, 3 >( … )[ vertexIndex ]`.
    Element {
        /// The array or vector being indexed.
        node: NodeRef,
        /// The element index.
        index: NodeRef,
        /// The element's WGSL type.
        ty: Type,
    },
    /// `TextureNode` — a texture sample.
    Texture {
        /// The texture being sampled.
        texture: Rc<TextureSource>,
        /// The sample coordinate.
        uv: NodeRef,
        /// How the texture is read.
        mode: SampleMode,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `TextureSizeNode` — `textureDimensions( t, level )`, a `vec2<u32>`.
    TextureSize {
        /// The texture being measured.
        texture: Rc<TextureSource>,
        /// The mip level.
        level: NodeRef,
    },
    /// `varyingProperty( type, name )` — a *named* varying assigned to by
    /// statement rather than built from a value. Unlike [`Node::Varying`] it
    /// is declared as soon as either stage mentions it, so a varying the
    /// fragment stage never reads still appears in `VaryingsStruct`, exactly
    /// as `vBatchIndirectId` does in Three's dump.
    VaryingProperty {
        /// The varying's name in WGSL.
        name: &'static str,
        /// The varying's WGSL type.
        ty: Type,
        /// Whether the varying needs `@interpolate(flat, either)`.
        flat: bool,
    },
    /// A call into a [`Node::Code`] / inlined `Fn()`.
    Call {
        /// The function being called.
        def: Rc<FnDef>,
        /// The call's arguments.
        args: Vec<NodeRef>,
    },
    /// `CodeNode` itself — a `wgslFn()` as a node rather than as a call, which
    /// is the shape another `wgslFn`'s `includes` list needs it in. Building
    /// one emits its declaration into `// codes` and nothing else; it has no
    /// value, so nothing but an `includes` list may hold one.
    Code(Rc<crate::nodes::code::CodeDef>),
    /// `FunctionCallNode` over a `wgslFn()` — a call into hand-written WGSL
    /// the node system copies through verbatim. See [`crate::nodes::code`].
    CodeCall {
        /// The hand-written WGSL function being called.
        def: Rc<crate::nodes::code::CodeDef>,
        /// The call's arguments.
        args: Vec<NodeRef>,
    },
    /// A sequence of statements followed by the value they produce — the shape
    /// an inlined `Fn()` body with `toVar()` statements has. Three has no node
    /// for it: its `ShaderNode` call simply flows its body's statements into the
    /// current stage and returns the last expression, which is what this does.
    Block {
        /// The statements built ahead of `result`.
        statements: Vec<NodeRef>,
        /// The block's value.
        result: NodeRef,
        /// `BypassNode`: written like any block, but set up `result` first,
        /// so its nodes' updates run before the statements' ones.
        bypass: bool,
    },
    /// `Loop( count, ( { i } ) => { … } )` — `for ( var i : i32 = 0; i < n; i ++ )`.
    Loop {
        /// `Loop( { start, end }, … )`'s `start`. `None` is three.js'
        /// `Loop( count, … )` shorthand, whose start is the literal `0`; a
        /// node start is written out as it stands, so
        /// `webgpu_postprocessing_anamorphic`'s negated half-sample count
        /// reaches the loop header as `i32( ( - nodeVar1 ) )`.
        start: Option<NodeRef>,
        /// `Loop( { start, end }, … )`'s `end`, or `Loop( count, … )`'s
        /// count — the loop's exclusive upper bound.
        count: NodeRef,
        /// The loop index, as it appears inside `body` (`Node::Param`). Its
        /// type is `Loop( { type } )`: `i32`, or `f32` for `hashBlur`'s
        /// `type: 'float'`, which also changes the step to `i += 1.`.
        index: NodeRef,
        /// `Loop( { condition } )` — `"<"` unless the caller asked for
        /// another comparison (`boxBlur`'s `"<="`).
        condition: &'static str,
        /// `Loop( { update } )` — `i += update` in place of the default step.
        update: Option<NodeRef>,
        /// The loop body's statements.
        body: Vec<NodeRef>,
    },
    /// `Break()` — a bare `break;` out of the innermost `Loop`.
    Break,
    /// `Continue()` — a bare `continue;` to the next iteration of the
    /// innermost `Loop`.
    Continue,
    /// `textureStore( storageTexture, coord, value )` — a statement.
    ///
    /// `StorageTextureNode.generateStore()` writes the coordinate as
    /// `vec2<u32>( … )` (`vec3<u32>` for a 3D texture) around whatever the
    /// caller passed, so a `uvec2` coordinate is wrapped once more, exactly as
    /// three's dump shows.
    TextureStore {
        /// The storage texture being written.
        texture: Rc<TextureSource>,
        /// The texel coordinate.
        coord: NodeRef,
        /// The array layer, for a `texture_storage_2d_array` only.
        layer: Option<NodeRef>,
        /// The value stored.
        value: NodeRef,
    },
    /// `If( cond, () => { … } )` as a bare statement (`setupDiscard`),
    /// optionally with the `.Else( … )` / `.ElseIf( … )` arm `StackNode` adds.
    ///
    /// `ElseIf` is not a shape of its own: `StackNode.ElseIf()` puts a whole
    /// nested `If` inside the else block, so `If( a ).ElseIf( b )` is
    /// `else_body: vec![ if_then( b, … ) ]` and generates as a nested
    /// `if`/`else`, which is exactly what three emits.
    If {
        /// The branch condition.
        cond: NodeRef,
        /// The `if` block's statements.
        body: Vec<NodeRef>,
        /// Empty for a one-armed `If`, in which case no `else` is emitted and
        /// the generated text is byte-identical to what it was before the arm
        /// existed.
        else_body: Vec<NodeRef>,
    },
    /// `If( cond, () => { … } )` — a one-armed conditional over a result var
    /// that was initialised before it. `pre` holds the statements three.js
    /// emits ahead of the result var (its `toConst` lines), `result` is the var
    /// itself and `body` the statements inside the block, the last of which
    /// assigns `result`. The node's value is the result var.
    IfVar {
        /// The statements built ahead of `result`.
        pre: Vec<NodeRef>,
        /// The initialised result variable.
        result: NodeRef,
        /// The branch condition.
        cond: NodeRef,
        /// The block's statements, the last of which assigns `result`.
        body: Vec<NodeRef>,
    },
    /// `Discard()` — a bare `discard;`.
    Discard,
    /// `return value;` inside an emitted `fn` — what an `If( cond, () => {
    /// return x; } )` in a `Fn()` body compiles to (`neutralToneMapping`'s
    /// early out).
    Return {
        /// The returned value.
        value: NodeRef,
    },
    /// `x.not()` — `( ! x )`. A `bool`, or a `bvecN` for an `N`-vector
    /// operand (`OperatorNode.getNodeType()`'s `'!'` arm).
    Not {
        /// The negated node.
        node: NodeRef,
    },
    /// `x.bitNot()` — `( ~ x )`, typed `getIntegerType( typeA )`.
    BitNot {
        /// The negated node.
        node: NodeRef,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `cond.select( a, b )` — lowered to an `if`/`else` writing a result var,
    /// exactly as Three does.
    Select {
        /// The branch condition.
        cond: NodeRef,
        /// The value when `cond` is true.
        a: NodeRef,
        /// The value when `cond` is false.
        b: NodeRef,
        /// The result's WGSL type.
        ty: Type,
    },
    /// `storageStruct.get( 'member' )` — `MemberNode` on a
    /// [`BufferSource::Struct`] storage buffer: `NodeBuffer_N.member`.
    StructMember {
        /// The struct buffer.
        buffer: Rc<BufferNode>,
        /// The member's index in the struct's layout.
        member: usize,
    },
    /// `AtomicFunctionNode` — `atomicStore( &pointer, value )` and the rest of
    /// the family. `pointer` is a struct member or buffer element declared
    /// `atomic< T >`. As a bare statement it is one `atomicX( … );` line; read
    /// as a value as well, its result is held in a `let` first.
    Atomic {
        /// The WGSL atomic function's name, e.g. `"atomicAdd"`.
        method: &'static str,
        /// The atomic value being operated on.
        pointer: NodeRef,
        /// The operand, when the method takes one.
        value: Option<NodeRef>,
    },
    /// `WorkgroupInfoNode` — the array itself. Read through
    /// [`Node::Element`], which is how `.element( i )` reaches it.
    Workgroup(Rc<WorkgroupArrayDef>),
    /// `BarrierNode` — `workgroupBarrier()` / `storageBarrier()` /
    /// `textureBarrier()`, `scope` being the prefix.
    Barrier {
        /// The barrier's WGSL prefix, e.g. `"workgroup"`.
        scope: &'static str,
    },
    /// `SubgroupFunctionNode` — `subgroupAdd( e )`, `subgroupShuffle( e, id )`,
    /// `quadSwapX( e )` and the rest of the family
    /// (`src/nodes/gpgpu/SubgroupFunctionNode.js`). Reaching one enables
    /// `subgroups` in the stage that builds it.
    Subgroup {
        /// The WGSL builtin's name, e.g. `"subgroupAdd"` — three's
        /// `SubgroupFunctionNode.SUBGROUP_ADD` and friends.
        method: &'static str,
        /// `aNode`; `None` only for `subgroupElect()`.
        a: Option<NodeRef>,
        /// `bNode`: the lane id, shuffle mask or delta of the two-input forms.
        b: Option<NodeRef>,
    },
    /// A node type defined outside the crate; see [`CustomNode`]. Built by
    /// building what its `setup` returns.
    Custom(Rc<dyn CustomNode>),
    /// `ContextNode` — `node.context( { … } )`. Builds `node` with `value`'s
    /// keys merged into `builder.context`, and restores the previous context
    /// afterwards.
    Context {
        /// The node built under the merged context.
        node: NodeRef,
        /// The context entries merged in.
        value: Rc<ContextValue>,
    },
    /// `IsolateNode` — `isolate( node )`. Builds `node` in a `NodeCache` of
    /// its own, whose parent is the cache in force where the isolate is
    /// built: what `node`'s subgraph sets up, counts or declares for the first
    /// time stays inside it.
    Isolate {
        /// The node built in its own cache.
        node: NodeRef,
    },
    /// `IsolateNode` with `parent = false` — `cache( node, false )`. As
    /// [`Node::Isolate`], but its `NodeCache` has no parent, so nothing built
    /// outside is visible inside either.
    IsolateRoot {
        /// The node built in its own cache.
        node: NodeRef,
    },
    /// `ExpressionNode` — `expression( snippet, type )`: raw WGSL. A value
    /// type prints `snippet` where the node is read; `void` writes it to the
    /// flow as a statement. Not cacheable: each read prints it again.
    Expression {
        /// The WGSL, verbatim.
        snippet: Rc<str>,
        /// Its type, `Void` for a statement.
        ty: Type,
    },
    /// `DebugNode` — `debug( node, callback )`: `node`'s snippet, passed
    /// through after `callback` (or a log of the flow so far) has seen it.
    Debug {
        /// The node debugged.
        node: NodeRef,
        /// `null` logs the stage's flow code to stderr, as three's `log()`
        /// does to the console.
        callback: Option<DebugCallback>,
    },
    /// `structType( values )` — `StructNode`: a value of a [`struct_type`]
    /// (`StructTypeNode`) built from one value per member, in member order.
    /// Always held in a var of the struct's type, which is where three's
    /// `StructNode` lands too (`nodeVar31 = StructType0( … )` in the TRAA
    /// dump); its [`ty`](NodeRef::ty) is [`Type::Void`] because the port's
    /// `Type` has no struct case, and only [`Node::StructGet`] reads it.
    ///
    /// [`struct_type`]: crate::nodes::tsl::struct_type
    StructNew {
        /// The struct's layout.
        layout: Rc<StructLayout>,
        /// One value per member.
        values: Vec<NodeRef>,
    },
    /// `outputStruct( ...members )` — `OutputStructNode`, a fragment stage's
    /// whole result as one `@location( i )` member per value, each of its own
    /// type. It is only ever a material's `outputNode`
    /// (`DepthOfFieldNode`'s CoC pass writes its near and far fields this
    /// way); the builder turns it into the `OutputType` struct and its
    /// `output.mN = …` lines, as it does an [`MrtNode`]'s members, and it
    /// has no value of its own.
    ///
    /// [`MrtNode`]: crate::nodes::MrtNode
    OutputStruct {
        /// The members, by location.
        members: Vec<NodeRef>,
    },
    /// `structNode.get( name )` — `MemberNode` over a [`Node::StructNew`]
    /// (or over a block or `Fn()` whose result is one): `{ var }.{ member }`.
    StructGet {
        /// The struct value read.
        value: NodeRef,
        /// Its layout.
        layout: Rc<StructLayout>,
        /// The member's index in the layout.
        member: usize,
    },
}

impl Node {
    /// `Node.isGlobal()`: whether three keeps the node's data for the whole
    /// build rather than in the cache of the subgraph that reached it.
    pub(crate) fn is_global(&self) -> bool {
        matches!(
            self,
            Node::Var(_)
                | Node::VarIntent(_)
                | Node::Let(_)
                | Node::Property { .. }
                | Node::VaryingProperty { .. }
                | Node::Varying(_)
                | Node::InterpolatedVarying(..)
                | Node::Attribute { .. }
                | Node::InstancedAttribute { .. }
                | Node::Code(_)
        )
    }
}

/// Program keys can outlive both graph nodes and override callbacks.
pub(crate) fn next_node_id() -> usize {
    thread_local! {
        static NODE_ID: Cell<usize> = const { Cell::new(1) };
    }
    NODE_ID.with(|cell| {
        let next = cell.get();
        cell.set(next + 1);
        next
    })
}

/// A handle on a node. Fluent TSL methods hang off this; see `tsl.rs`.
#[derive(Clone, Debug)]
pub struct NodeRef(Rc<Node>, usize, Option<Rc<NodePair>>);

/// Both handles retain the original unanchored nodes, never each other.
pub(crate) struct NodePair(NodeRef, NodeRef);

impl std::fmt::Debug for NodePair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NodePair")
    }
}

impl NodePair {
    pub(crate) fn new(a: NodeRef, b: NodeRef) -> Rc<Self> {
        Rc::new(Self(a, b))
    }

    pub(crate) fn handles(self: &Rc<Self>) -> (NodeRef, NodeRef) {
        let anchor = |mut node: NodeRef| {
            node.2 = Some(self.clone());
            node
        };
        (anchor(self.0.clone()), anchor(self.1.clone()))
    }
}

pub(crate) struct WeakNode(std::rc::Weak<Node>, usize);

impl WeakNode {
    pub(crate) fn new(node: &NodeRef) -> Self {
        debug_assert!(node.2.is_none());
        Self(Rc::downgrade(node.as_rc()), node.key())
    }
    pub(crate) fn upgrade(&self) -> Option<NodeRef> {
        Some(NodeRef(self.0.upgrade()?, self.1, None))
    }
}

impl NodeRef {
    /// Wraps a node in a new handle with a never-reused identity.
    pub fn new(node: Node) -> Self {
        NodeRef(Rc::new(node), next_node_id(), None)
    }

    /// The `Rc<Node>` this handle wraps.
    pub fn as_rc(&self) -> &Rc<Node> {
        &self.0
    }

    /// The `Node` this handle wraps.
    pub fn node(&self) -> &Node {
        &self.0
    }

    /// The never-reused identity the builder and program caches key per-node
    /// state on — the port's equivalent of three.js' `Node.id`.
    pub fn key(&self) -> usize {
        self.1
    }

    /// `Node.getNodeType( builder )`.
    pub fn ty(&self) -> Type {
        match &*self.0 {
            Node::Const { ty, .. } => *ty,
            Node::ConstArray { element_ty, .. } => *element_ty,
            Node::ArrayVar { element_ty, .. } => *element_ty,
            Node::Uniform(u) => u.ty,
            Node::BufferElement { buffer, .. } => buffer.element_ty,
            Node::Attribute { ty, .. } => *ty,
            Node::AttributeOr { attribute, .. } => attribute.ty(),
            Node::InstancedAttribute { ty, .. } => *ty,
            Node::Builtin(b) => b.ty(),
            Node::NamedBuiltin { .. } => Type::F32,
            Node::Array { element_ty, .. } => *element_ty,
            Node::Set { source, .. } => source.ty(),
            Node::Var(v) => v.ty,
            Node::VarIntent(v) => v.ty,
            Node::DefaultUv { uv, .. } => uv.ty(),
            Node::Let(v) => v.ty,
            Node::Varying(v) | Node::InterpolatedVarying(v, _) => v.ty,
            Node::TextureSize { .. } => Type::UVec2,
            Node::VaryingProperty { ty, .. } => *ty,
            Node::Property { ty, .. } => *ty,
            Node::Param { ty, .. } => *ty,
            Node::Assign { target, .. } => target.ty(),
            Node::Op { ty, .. } => *ty,
            Node::Math { ty, .. } => *ty,
            Node::Swizzle { ty, .. } => *ty,
            Node::Cast { ty, .. } => *ty,
            Node::Neg { ty, .. } => *ty,
            Node::Join { ty, .. } => *ty,
            Node::Element { ty, .. } => *ty,
            Node::Texture { ty, .. } => *ty,
            Node::Call { def, .. } => def.ret,
            Node::Code(_) => Type::Void,
            Node::CodeCall { def, .. } => def.ret,
            Node::IfVar { result, .. } => result.ty(),
            Node::Select { ty, .. } => *ty,
            Node::Block { result, .. } => result.ty(),
            Node::Loop { .. }
            | Node::If { .. }
            | Node::Discard
            | Node::Break
            | Node::Continue
            | Node::TextureStore { .. }
            | Node::Return { .. } => Type::Void,
            Node::Not { node } => Type::vector_of(Type::Bool, node.ty().components().max(1)),
            Node::BitNot { ty, .. } => *ty,
            Node::StructMember { buffer, member } => match &buffer.source {
                BufferSource::Struct { layout, .. } => layout.members[*member].ty,
                _ => unreachable!("three-rs: a struct member is only built on a struct buffer"),
            },
            // `AtomicFunctionNode.getNodeType()` is the pointer's type.
            Node::Atomic { pointer, .. } => pointer.ty(),
            Node::Workgroup(def) => def.element_ty,
            Node::Barrier { .. } => Type::Void,
            Node::Subgroup { method, a, b } => subgroup_type(method, a.as_ref(), b.as_ref()),
            Node::Compute { output, .. } => output.ty(),
            Node::Custom(custom) => custom.node_type(),
            Node::Context { node, .. }
            | Node::Isolate { node }
            | Node::IsolateRoot { node }
            | Node::Debug { node, .. } => node.ty(),
            Node::Expression { ty, .. } => *ty,
            Node::StructNew { .. } | Node::OutputStruct { .. } => Type::Void,
            Node::StructGet { layout, member, .. } => layout.members[*member].ty,
        }
    }
}

impl From<&NodeRef> for NodeRef {
    fn from(n: &NodeRef) -> Self {
        n.clone()
    }
}

/// `float( x )` from a Rust number — the `From` impls are what let TSL methods
/// take `impl Into<NodeRef>` and read like the JS.
macro_rules! const_from {
    ($t:ty, $ty:expr) => {
        impl From<$t> for NodeRef {
            fn from(v: $t) -> Self {
                NodeRef::new(Node::Const {
                    ty: $ty,
                    values: vec![v as f64],
                })
            }
        }
    };
}

const_from!(f64, Type::F32);
const_from!(f32, Type::F32);
const_from!(i32, Type::I32);
const_from!(u32, Type::U32);

impl From<bool> for NodeRef {
    fn from(v: bool) -> Self {
        NodeRef::new(Node::Const {
            ty: Type::Bool,
            values: vec![if v { 1.0 } else { 0.0 }],
        })
    }
}

impl From<Color> for NodeRef {
    fn from(c: Color) -> Self {
        NodeRef::new(Node::Const {
            ty: Type::Vec3,
            values: vec![c.r, c.g, c.b],
        })
    }
}

impl From<Vector2> for NodeRef {
    fn from(v: Vector2) -> Self {
        NodeRef::new(Node::Const {
            ty: Type::Vec2,
            values: vec![v.x, v.y],
        })
    }
}

impl From<Vector3> for NodeRef {
    fn from(v: Vector3) -> Self {
        NodeRef::new(Node::Const {
            ty: Type::Vec3,
            values: vec![v.x, v.y, v.z],
        })
    }
}

impl From<Matrix4> for NodeRef {
    fn from(m: Matrix4) -> Self {
        NodeRef::new(Node::Const {
            ty: Type::Mat4,
            values: m.elements.to_vec(),
        })
    }
}

/// A lazily-initialised accessor singleton. Three's `positionLocal` etc. are
/// module-level node objects, and their object identity is what makes the
/// builder emit one `var` shared by every reference; `thread_local!` + `Rc`
/// clone reproduces that.
pub(crate) struct Lazy<T: 'static> {
    cell: RefCell<Option<T>>,
}

impl<T: Clone + 'static> Default for Lazy<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + 'static> Lazy<T> {
    pub const fn new() -> Self {
        Lazy {
            cell: RefCell::new(None),
        }
    }

    pub fn get(&self, init: impl FnOnce() -> T) -> T {
        let mut slot = self.cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(init());
        }
        slot.as_ref()
            .expect("three-rs: the lazy slot was filled in just above")
            .clone()
    }
}

// The program cache key hashes the binding descriptions, which bottom out in
// these three types. Their `Hash` impls are written by hand rather than derived
// so that they reach every field the *generated program* depends on and no
// field that is only a value: a texture's pixels, an instanced attribute's
// array. Three.js draws the same line in `Node.getCacheKey()`, where a texture
// contributes its uuid and never its image.

impl std::hash::Hash for UniformSource {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            UniformSource::LightColorIntensity(i)
            | UniformSource::LightIntensity(i)
            | UniformSource::LightCutoffDistance(i)
            | UniformSource::LightDecay(i)
            | UniformSource::LightViewPosition(i)
            | UniformSource::LightWorldPosition(i)
            | UniformSource::LightTargetPosition(i)
            | UniformSource::LightGroundColor(i)
            | UniformSource::LightConeCos(i)
            | UniformSource::LightPenumbraCos(i)
            | UniformSource::LightHalfWidth(i)
            | UniformSource::LightHalfHeight(i)
            | UniformSource::ShadowMatrix(i)
            | UniformSource::ShadowCameraNear(i)
            | UniformSource::ShadowCameraFar(i)
            | UniformSource::ShadowBias(i)
            | UniformSource::ShadowNormalBias(i)
            | UniformSource::ShadowRadius(i)
            | UniformSource::ShadowBlurSamples(i)
            | UniformSource::ShadowMapSize(i)
            | UniformSource::ShadowIntensity(i) => i.hash(state),
            // A baked `uniform( value )`: two materials can generate identical
            // WGSL and differ only here (a texture's uv matrix, say), so the
            // bits are part of the key.
            UniformSource::Value(values) => {
                values.len().hash(state);
                for value in values {
                    value.to_bits().hash(state);
                }
            }
            // Identity, never contents: the whole point is that the value
            // moves between draws while the program stays one program.
            UniformSource::Settable(cell) => cell.hash(state),
            UniformSource::Live(value) => value.hash(state),
            UniformSource::MaterialReference { property, ty } => {
                property.hash(state);
                ty.hash(state);
            }
            UniformSource::RendererReference(property) => property.hash(state),
            _ => {}
        }
    }
}

impl std::hash::Hash for BufferSource {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            BufferSource::Range { min, max } => {
                for value in min.iter().chain(max.iter()) {
                    value.to_bits().hash(state);
                }
            }
            // Identity, never contents — the array behind an instanced
            // attribute is megabytes and is resolved per draw anyway.
            BufferSource::Attribute(data) | BufferSource::UniformArray(data) => {
                (Rc::as_ptr(data) as *const u8 as usize).hash(state)
            }
            // The layout is spelled into the WGSL, which the key already
            // hashes; the initial contents are a value and stay out.
            BufferSource::Struct { layout, .. } => {
                layout.name.hash(state);
                for member in &layout.members {
                    member.name.hash(state);
                    member.ty.hash(state);
                    member.atomic.hash(state);
                }
            }
            // The array is a value; `.toReadOnly()` is spelt into the WGSL.
            BufferSource::StorageData { read_only, .. } => read_only.hash(state),
            BufferSource::StorageAttribute {
                attribute,
                atomic,
                read_only,
            } => {
                attribute.id().hash(state);
                atomic.hash(state);
                read_only.hash(state);
            }
            BufferSource::SkeletonBoneMatrices(skeleton) => {
                (Rc::as_ptr(&skeleton.0) as *const u8 as usize).hash(state)
            }
            BufferSource::LightProbe(index) => index.hash(state),
            BufferSource::Live(value) => value.hash(state),
            BufferSource::Value(value) => value.id().hash(state),
            BufferSource::InstancedAttribute(attribute)
            | BufferSource::PreviousStorageMatrices(attribute)
            | BufferSource::PreviousInstancedAttribute(attribute) => {
                attribute.address().hash(state)
            }
            BufferSource::ObjectUpdate(update) => update.hash(state),
            BufferSource::VertexAttribute { attribute, dynamic } => {
                (Rc::as_ptr(&attribute.0) as usize).hash(state);
                dynamic.hash(state);
            }
            BufferSource::InstanceMatrix
            | BufferSource::PreviousInstanceMatrix
            | BufferSource::InstanceColor
            | BufferSource::MorphInfluences
            | BufferSource::BoneMatrices
            | BufferSource::PreviousBoneMatrices
            | BufferSource::CameraViewMatrices
            | BufferSource::CameraProjectionMatrices
            | BufferSource::CameraViewports
            | BufferSource::ClippingIntersection
            | BufferSource::ClippingUnion
            | BufferSource::Storage
            | BufferSource::AtomicStorage => {}
        }
    }
}

impl std::hash::Hash for TextureSource {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            // The builder resolves taps against the current filters. The
            // generated WGSL and binding kind also key the compiled program.
            TextureSource::Texture2D(texture) => {
                texture.id().hash(state);
                texture.is_unfilterable().hash(state);
            }
            TextureSource::Depth(texture) | TextureSource::ShadowMap(texture) => {
                texture.id().hash(state)
            }
            TextureSource::Cube(texture) => texture.id().hash(state),
            TextureSource::DataArray(texture) => {
                texture.id().hash(state);
                texture.is_unfilterable().hash(state);
            }
            TextureSource::Data(texture) => texture.id().hash(state),
            TextureSource::CubeDepth(texture) => texture.id().hash(state),
            TextureSource::Texture3D(texture) => texture.id().hash(state),
            // The access is part of the declaration, so it is part of the key.
            TextureSource::Storage(texture, access) => {
                texture.id().hash(state);
                access.hash(state);
            }
            TextureSource::Storage3D(texture, access) => {
                texture.id().hash(state);
                access.hash(state);
            }
            // The slot, not the texture it holds: a swap keeps the program.
            TextureSource::Uniform2D(slot) => slot.id.get().hash(state),
            TextureSource::UniformCube(slot) => slot.id.get().hash(state),
        }
    }
}

/// Derived but for `Attribute`, whose `Rc<Vec<f32>>` is the caller's whole
/// per-instance array — `BatchedText` hands it four floats per glyph.
impl std::fmt::Debug for BufferSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BufferSource::InstanceMatrix => f.write_str("InstanceMatrix"),
            BufferSource::PreviousInstanceMatrix => f.write_str("PreviousInstanceMatrix"),
            BufferSource::CameraViewports => f.write_str("CameraViewports"),
            BufferSource::Value(value) => f.debug_tuple("Value").field(&value.id()).finish(),
            BufferSource::InstancedAttribute(attribute) => f
                .debug_tuple("InstancedAttribute")
                .field(&attribute.address())
                .finish(),
            BufferSource::PreviousStorageMatrices(attribute) => f
                .debug_tuple("PreviousStorageMatrices")
                .field(&attribute.address())
                .finish(),
            BufferSource::PreviousInstancedAttribute(attribute) => f
                .debug_tuple("PreviousInstancedAttribute")
                .field(&attribute.address())
                .finish(),
            BufferSource::InstanceColor => f.write_str("InstanceColor"),
            BufferSource::Storage => f.write_str("Storage"),
            BufferSource::AtomicStorage => f.write_str("AtomicStorage"),
            BufferSource::Struct { layout, init } => f
                .debug_struct("Struct")
                .field("layout", &layout.name)
                .field("init", &format_args!("{} words", init.len()))
                .finish(),
            BufferSource::Range { min, max } => f
                .debug_struct("Range")
                .field("min", min)
                .field("max", max)
                .finish(),
            BufferSource::MorphInfluences => f.write_str("MorphInfluences"),
            BufferSource::BoneMatrices => f.write_str("BoneMatrices"),
            BufferSource::PreviousBoneMatrices => f.write_str("PreviousBoneMatrices"),
            BufferSource::CameraViewMatrices => f.write_str("CameraViewMatrices"),
            BufferSource::CameraProjectionMatrices => f.write_str("CameraProjectionMatrices"),
            BufferSource::ClippingIntersection => f.write_str("ClippingIntersection"),
            BufferSource::ClippingUnion => f.write_str("ClippingUnion"),
            BufferSource::Attribute(data) => f
                .debug_tuple("Attribute")
                .field(&format_args!("{} floats", data.len()))
                .finish(),
            BufferSource::UniformArray(data) => f
                .debug_tuple("UniformArray")
                .field(&format_args!("{} floats", data.len()))
                .finish(),
            BufferSource::StorageAttribute {
                attribute,
                atomic,
                read_only,
            } => f
                .debug_struct("StorageAttribute")
                .field("id", &attribute.id())
                .field("atomic", atomic)
                .field("read_only", read_only)
                .finish(),
            BufferSource::StorageData { init, read_only } => f
                .debug_struct("StorageData")
                .field("init", &format_args!("{} words", init.len()))
                .field("read_only", read_only)
                .finish(),
            BufferSource::SkeletonBoneMatrices(skeleton) => f
                .debug_tuple("SkeletonBoneMatrices")
                .field(&format_args!("{} bones", skeleton.0.borrow().bones.len()))
                .finish(),
            BufferSource::LightProbe(index) => f.debug_tuple("LightProbe").field(index).finish(),
            BufferSource::Live(value) => f.debug_tuple("Live").field(value).finish(),
            BufferSource::ObjectUpdate(update) => {
                f.debug_tuple("ObjectUpdate").field(update).finish()
            }
            BufferSource::VertexAttribute { attribute, dynamic } => f
                .debug_struct("VertexAttribute")
                .field("count", &attribute.0.count())
                .field("dynamic", dynamic)
                .finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_uniform_group_is_stamped_by_its_update_type() {
        use crate::nodes::NodeUpdateType;
        let group = |update_type| UniformGroupNode::new("block", 0, update_type);
        let same = |group: UniformGroupNode, a: (u64, u64), b: (u64, u64)| {
            let stamp = group.stamp(a.0, a.1);
            stamp.is_some() && stamp == group.stamp(b.0, b.1)
        };

        let frame = group(NodeUpdateType::Frame);
        assert!(same(frame, (1, 1), (1, 2)));
        assert!(!same(frame, (1, 2), (2, 2)));
        let render = group(NodeUpdateType::Render);
        assert!(!same(render, (1, 1), (1, 2)));
        assert!(!same(group(NodeUpdateType::Object), (1, 1), (1, 1)));

        let manual = group(NodeUpdateType::None);
        assert!(same(manual, (1, 1), (2, 3)));
        let before = manual.stamp(1, 1);
        manual.needs_update();
        assert_ne!(before, manual.stamp(1, 1));
    }

    #[test]
    fn override_key_is_stable_on_clone_and_never_reused_after_drop() {
        let mut seen = HashSet::new();
        for _ in 0..256 {
            let callback = NodeOverride::new(|_| crate::nodes::tsl::float(1.0));
            assert_eq!(callback.key(), callback.clone().key());
            assert!(seen.insert(callback.key()), "reused override key");
        }
    }

    #[test]
    fn node_ref_key_is_stable_on_clone_and_never_reused_after_drop() {
        let mut seen = HashSet::new();
        for i in 0..256 {
            let node = NodeRef::new(Node::Const {
                ty: Type::F32,
                values: vec![i as f64],
            });
            let cloned = node.clone();
            assert_eq!(node.key(), cloned.key());
            assert!(
                seen.insert(node.key()),
                "NodeRef::key() reused id {} on iteration {i}",
                node.key()
            );
        }
    }
}
