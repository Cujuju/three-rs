//! Ports of `three.js/src/materials/nodes` — under `WebGPURenderer` every
//! material is a `NodeMaterial`, so this is the only material path.

mod base;
pub use base::MaterialObject;
pub(crate) mod blending;
pub(crate) mod constants;
pub(crate) mod dfg_lut;
pub mod environment;
pub(crate) mod fields;
pub mod lighting_model;
pub(crate) mod line2;
pub(crate) mod material_lightings;
mod node_material;
pub mod phong;
pub mod physical;
#[doc(hidden)]
pub mod spot_light;
pub(crate) mod toon;
pub mod transmission;

pub use node_material::{
    background_color_node, background_environment_color_node, background_node_color_node,
    background_pmrem_color_node, background_vertex_node, instanced_range, output_fragment_node,
    quad_vertex_node, render_output, render_output_to, setup, shadow_material, shadow_material_for,
    tone_mapping_node, AoContext, MrtContext, OutputContext, SetupContext,
};

pub use blending::{BlendEquation, BlendFactor, BlendMode, Blending};

use std::cell::Cell;
use std::sync::{Arc, OnceLock, Weak};

use crate::math::Color;
use crate::nodes::NodeRef;
use crate::textures::{CubeTexture, Texture};

/// `Material.id` — three.js' module-level `let _materialId = 0` counter, handed
/// out in construction order. It is what the renderer's program cache keys a
/// material on (`RenderObjects.get()` chains on the material object itself),
/// so it has to behave like an object identity even though the material is a
/// value here:
///
/// - every `MeshBasicNodeMaterial::new()` / `default()` gets a fresh id;
/// - **`clone()` gets a fresh id too**, as `Material.clone()` does — `new
///   this.constructor().copy( this )` is a new object with a new `id`. A clone
///   that later diverges (a different `map`, say) therefore can never be
///   served the original's program.
///
/// The renderer snapshots a material into its render list by cloning it, and
/// takes the key from the source before it does, so that per-frame copy is not
/// a new material as far as the cache is concerned.
#[derive(Debug, Eq)]
pub struct MaterialId(usize, OnceLock<Arc<()>>);

// Observing the lifetime must never change a key's equality, order or hash.
impl PartialEq for MaterialId {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Ord for MaterialId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl PartialOrd for MaterialId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::hash::Hash for MaterialId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl MaterialId {
    fn next() -> Self {
        thread_local! {
            static MATERIAL_ID: Cell<usize> = const { Cell::new(0) };
        }
        MATERIAL_ID.with(|id| {
            let next = id.get();
            id.set(next + 1);
            Self::of(next)
        })
    }

    /// The id a snapshot was taken from, for a copy that stands for the
    /// original and is never drawn itself.
    pub(crate) fn of(key: usize) -> Self {
        Self(key, OnceLock::new())
    }

    /// Allocate only for precompiled originals, never for per-draw snapshots.
    pub(crate) fn lifetime(&self) -> Weak<()> {
        Arc::downgrade(self.1.get_or_init(|| Arc::new(())))
    }

    /// The number itself, for keying on.
    pub fn get(&self) -> usize {
        self.0
    }
}

/// A fresh id, never a copy — see the type's docs.
impl Clone for MaterialId {
    fn clone(&self) -> Self {
        Self::next()
    }
}

/// `three.js/src/constants.js` sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// `FrontSide`.
    Front,
    /// `BackSide`.
    Back,
    /// `DoubleSide` — `_getPrimitiveState()` leaves `cullMode` at `'none'`, so
    /// the front-face winding no longer matters. `BatchedText`'s material.
    Double,
}

/// `three.js/src/constants.js` depth functions — `Material.depthFunc`, which
/// `WebGPUPipelineUtils._getDepthCompare()` maps one-to-one onto a WebGPU
/// compare function when `depthTest` is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DepthFunc {
    /// `NeverDepth`.
    Never,
    /// `AlwaysDepth`.
    Always,
    /// `LessDepth`.
    Less,
    /// `LessEqualDepth` — three's default.
    #[default]
    LessEqual,
    /// `EqualDepth`.
    Equal,
    /// `GreaterEqualDepth`.
    GreaterEqual,
    /// `GreaterDepth`.
    Greater,
    /// `NotEqualDepth`.
    NotEqual,
}

/// `three.js/src/constants.js` stencil functions — `Material.stencilFunc`,
/// which `WebGPUPipelineUtils._getStencilCompare()` maps one-to-one onto a
/// WebGPU compare function while `stencil_write` is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StencilFunc {
    /// `NeverStencilFunc`.
    Never,
    /// `LessStencilFunc`.
    Less,
    /// `EqualStencilFunc`.
    Equal,
    /// `LessEqualStencilFunc`.
    LessEqual,
    /// `GreaterStencilFunc`.
    Greater,
    /// `NotEqualStencilFunc`.
    NotEqual,
    /// `GreaterEqualStencilFunc`.
    GreaterEqual,
    /// `AlwaysStencilFunc` — three's default.
    #[default]
    Always,
}

/// `three.js/src/constants.js` stencil operations — `Material.stencilFail`,
/// `.stencilZFail` and `.stencilZPass`, as `_getStencilOperation()` maps them.
/// `Increment` and `Decrement` clamp, as WebGPU's `increment-clamp` and
/// `decrement-clamp` do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StencilOp {
    /// `ZeroStencilOp`.
    Zero,
    /// `KeepStencilOp` — three's default.
    #[default]
    Keep,
    /// `ReplaceStencilOp` — writes `stencil_ref`.
    Replace,
    /// `IncrementStencilOp` (clamped).
    Increment,
    /// `DecrementStencilOp` (clamped).
    Decrement,
    /// `IncrementWrapStencilOp`.
    IncrementWrap,
    /// `DecrementWrapStencilOp`.
    DecrementWrap,
    /// `InvertStencilOp`.
    Invert,
}

/// `three.js/src/constants.js` tone-mapping modes — the ones the port needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ToneMapping {
    /// `NoToneMapping`.
    #[default]
    None,
    /// `ReinhardToneMapping`.
    Reinhard,
    /// `ACESFilmicToneMapping`.
    AcesFilmic,
    /// `LinearToneMapping` — `clamp( color * exposure, 0, 1 )`.
    Linear,
    /// `NeutralToneMapping` — the Khronos PBR Neutral tone mapper.
    Neutral,
    /// `AgXToneMapping` — Blender's AgX, through Rec. 2020.
    AgX,
    /// `CineonToneMapping` — Hejl and Burgess-Dawson's filmic operator,
    /// [`cineon_tone_mapping`](crate::nodes::tsl::cineon_tone_mapping).
    Cineon,
    /// `CustomToneMapping` — an operator of the application's. Three looks it
    /// up in the renderer's library, where `addToneMapping()` put it; the
    /// port's mode carries it.
    Custom(CustomToneMapping),
}

/// The operator behind [`ToneMapping::Custom`]: the linear `rgb` colour and
/// the exposure to the mapped `rgb`. Two compare equal when they are one
/// function.
///
/// ```
/// use three_rs::{materials::{CustomToneMapping, ToneMapping}, nodes::NodeRef};
/// fn halve(color: NodeRef, exposure: NodeRef) -> NodeRef {
///     color.mul(exposure).mul(0.5)
/// }
/// let mode = ToneMapping::Custom(CustomToneMapping::new(halve));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct CustomToneMapping(fn(NodeRef, NodeRef) -> NodeRef);

impl CustomToneMapping {
    /// Wraps `operator( color, exposure )`.
    pub fn new(operator: fn(NodeRef, NodeRef) -> NodeRef) -> Self {
        Self(operator)
    }

    pub(crate) fn apply(self, color: NodeRef, exposure: NodeRef) -> NodeRef {
        (self.0)(color, exposure)
    }
}

impl PartialEq for CustomToneMapping {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::fn_addr_eq(self.0, other.0)
    }
}

impl Eq for CustomToneMapping {}

impl std::hash::Hash for CustomToneMapping {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.0 as usize).hash(state);
    }
}

/// `three.js/src/constants.js` texture combine operations — `Material.combine`:
/// how `BasicLightingModel.finish()` blends the environment into the light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Combine {
    /// `MultiplyOperation` — `mix( light, light * env, strength )`; the default.
    #[default]
    Multiply,
    /// `MixOperation` — `mix( light, env, strength )`.
    Mix,
    /// `AddOperation` — `light + env * strength`.
    Add,
}

/// `three.js/src/constants.js` normal map types — `Material.normalMapType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NormalMapType {
    /// `TangentSpaceNormalMap` — through the TBN frame; the default.
    #[default]
    TangentSpace,
    /// `ObjectSpaceNormalMap` — through `transformNormalToView()`.
    ObjectSpace,
}

/// Which `NodeMaterial` subclass this is — i.e. which `setupLightingModel()`
/// the fragment flow runs. three.js models it with subclasses; here the flow is
/// one function with a `match`, so a new lighting model cannot be silently
/// skipped in one of the setup steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MaterialKind {
    /// `MeshBasicNodeMaterial` — `BasicLightingModel`, `lights = false`.
    #[default]
    Basic,
    /// `MeshPhongNodeMaterial` — `PhongLightingModel`.
    Phong,
    /// `MeshLambertNodeMaterial` — `new PhongLightingModel( false )`, three's
    /// own comment being "( specular ) -> force lambert". The same flow as
    /// [`Phong`](MaterialKind::Phong) with the Blinn-Phong specular lobe and
    /// the two material properties that feed it removed.
    Lambert,
    /// `SpriteNodeMaterial` — `BasicLightingModel` like `Basic`, but it
    /// overrides `setupPositionView()` with the billboarded quad.
    Sprite,
    /// `MeshStandardNodeMaterial` — `PhysicalLightingModel` with a constant
    /// dielectric F0 of 0.04 and an F90 of 1.
    Standard,
    /// `MeshPhysicalNodeMaterial` — the same lighting model, but
    /// `setupSpecular()` derives F0 from the `ior` and modulates it by
    /// `specularColor` / `specularColorMap` / `specularIntensity`. That block
    /// is the whole delta over `Standard`; `GLTFLoader` picks it whenever the
    /// asset uses `KHR_materials_specular` or `KHR_materials_ior`.
    Physical,
    /// `PointsNodeMaterial extends SpriteNodeMaterial`. `setupVertex()` returns
    /// `super.setupVertex()` — the plain MVP path — when `object.isPoints`, so
    /// the sprite quad expansion is *not* taken; on a `Sprite`, it runs
    /// `setupVertexSprite()` to expand each quad corner by `sizeNode` or
    /// `materialPointSize`, with optional perspective `sizeAttenuation`.
    Points,
    /// `MeshNormalNodeMaterial` — no lighting model at all. It overrides
    /// `setupDiffuseColor()` outright with the packed view-space normal, so it
    /// takes neither the `colorNode` path nor the opacity / alpha-test /
    /// opaque-clamp tail.
    Normal,
    /// `Line2NodeMaterial` — the fat line. `BasicLightingModel` like `Basic`,
    /// plus an overridden `setupPosition()` (the screen-space quad) and
    /// `setupDiffuseColor()` (round-cap coverage, per-end instance colour).
    /// See `crate::materials::line2`.
    Line2,
    /// `LineDashedNodeMaterial` — hairline dashed lines (`Line` and
    /// `LineSegments`). Like `Basic` (`LineBasicNodeMaterial`), plus
    /// `setupVariants()` reading `lineDistance`, `scale`, `dashSize`,
    /// `gapSize`, `dashOffset` and their node overrides to discard gaps.
    LineDashed,
    /// `MeshToonNodeMaterial` — `ToonLightingModel`: the Lambert flow with
    /// the direct light's `dotNL` replaced by a lookup in
    /// [`gradient_map`](MeshBasicNodeMaterial::gradient_map) (or a fixed
    /// two-step ramp without one). See `crate::materials::toon`.
    Toon,
    /// `ShadowNodeMaterial` / `ShadowMaterial` — `ShadowMaskModel`: a
    /// transparent shadow-catcher surface whose fragment alpha is scaled by
    /// `1 - shadowMask`, where `shadowMask` is the product of each
    /// shadow-casting direct light's shadow factor.
    Shadow,
    /// `MeshMatcapNodeMaterial` — unlit: `setupVariants()` multiplies the
    /// diffuse colour by [`matcap`](MeshBasicNodeMaterial#structfield.matcap), read at
    /// `matcapUV`, the view normal projected onto a frame facing the eye.
    Matcap,
}

/// Port of `MeshBasicNodeMaterial.js` + the `NodeMaterial.js` / `Material.js`
/// fields the ladder uses. Defaults mirror three.js: white, opaque,
/// `FrontSide`, depth test on with `LessEqualDepth`, depth write on,
/// `reflectivity = 1`.
///
/// # Changing a material after its first frame
///
/// The renderer builds a material's shader program once and looks it up by
/// `id` and `version` from then on (`docs/scene-graph.md`, "Program cache"),
/// exactly as `WebGPURenderer` does. So the rule is three.js':
///
/// - a field the *program* depends on — any node (`color_node`,
///   `position_node`, `fragment_node`, …), any map or `env_map`, `kind`,
///   `lights`, `lights_node`, `lighting_model`, `environment_specular`, `flat_shading`, `fog`, `transparent`,
///   `combine`, `normal_map_type`, `shadow_side`,
///   `blending`, `alpha_to_coverage`, `world_units`, `dashed`, `size_attenuation`, `mask_node`, `mask_shadow_node`, `cast_shadow_node`, `cast_shadow_position_node`,
///   and toggling `dash_offset` between `0.0` and non-zero — needs
///   [`set_needs_update`](Self::set_needs_update) after it changes, which is
///   `material.needsUpdate = true`. Without it the old program keeps drawing.
/// - a field the program reads as a **uniform** — `color`, `opacity`,
///   `specular`, `shininess`, `emissive`, `emissive_intensity`, `metalness`,
///   `roughness`, `bump_scale`, `size`, `rotation`, `reflectivity`,
///   `refraction_ratio`, `env_map_intensity`, `env_map_rotation`, `linewidth`,
///   `displacement_scale`, `displacement_bias`, `light_map_intensity`, a non-zero `dispersion`,
///   `scale`, `dash_size`, `gap_size`, and a non-zero `dash_offset` — is uploaded every
///   frame and needs nothing, as in three.js.
/// - `side`, `depth_test`, `depth_write`, `depth_func`, `color_write`, the
///   `polygon_offset*` and `stencil_*` fields and the blend factors are
///   pipeline state, keyed per draw, and need nothing either.
/// - a map's (or `env_map`'s) filters and wrap modes need nothing: they are
///   part of the program's cache key, read off the textures at every draw, as
///   three's WebGPU backend reads them in `getMaterialCacheKey()`.
#[derive(Clone, Debug)]
pub struct MeshBasicNodeMaterial {
    /// `Material.id`. Read-only in spirit; see [`MaterialId`] for why a clone
    /// gets a new one.
    pub id: MaterialId,
    /// Serialized identity and event listeners, fresh on clone.
    pub object: MaterialObject,
    /// r187 only applies dithering in WebGL. WebGPU preserves the flag.
    pub dithering: bool,
    /// Linear RGB blend constant for custom blending.
    pub blend_color: Color,
    /// Alpha blend constant for custom blending.
    pub blend_alpha: f64,
    /// WebGL clipping intersection flag for serialization.
    pub clip_intersection: bool,
    /// WebGL shadow clipping flag for serialization.
    pub clip_shadows: bool,
    /// Allow the scene override material to replace this material.
    pub allow_override: bool,
    /// Tone mapping preference for serialization.
    pub tone_mapped: bool,
    /// Application data included in Material JSON when nonempty.
    pub user_data: std::rc::Rc<serde_json::Value>,
    /// `Material.version` — "starts at 0 and counts how many times
    /// `needsUpdate` is set to true". Part of the program cache key.
    pub version: u32,
    /// Which `NodeMaterial` subclass this stands in for — see [`MaterialKind`].
    pub kind: MaterialKind,
    /// `Material.color` — `MeshBasicMaterial`'s diffuse colour.
    pub color: Color,
    /// `Material.opacity`.
    pub opacity: f64,
    /// `MeshBasicMaterial.reflectivity` — the mix factor `BasicEnvironmentNode`
    /// blends the reflected environment colour in by.
    pub reflectivity: f64,
    /// `MeshBasicMaterial.refractionRatio` — the index ratio
    /// [`refract_view`](crate::nodes::tsl::refract_view) bends the view ray by
    /// (`materialRefractionRatio`).
    ///
    /// 0.98 for the kinds whose three.js material has the property — Basic
    /// ([`new`](Self::new)), [`lambert`](Self::lambert) and
    /// [`phong`](Self::phong) — and 0 from every other constructor, whose
    /// material has none. Three's `materialRefractionRatio` is one shared
    /// `uniform( 0 )` that `onObjectUpdate` leaves alone when
    /// `material.refractionRatio` is `undefined`, so such a material reads 0
    /// until a Basic, Lambert or Phong draw writes it, and the last value
    /// written after that; the port writes this field every draw instead.
    pub refraction_ratio: f64,
    /// `MeshBasicMaterial.envMap`, `MeshLambertMaterial.envMap` and
    /// `MeshPhongMaterial.envMap` — `setupEnvironment()` turns it into
    /// `BasicEnvironmentNode( cubeTexture( envMap ) )`, read along the reflect
    /// or refract vector its [`Mapping`](crate::textures::Mapping) names.
    /// Standard and Physical prefilter the cube automatically.
    pub env_map: Option<CubeTexture>,
    /// A 2-D longitude/latitude `envMap` for Standard and Physical.
    /// An explicit `pmrem_env` takes precedence, then `env_map`, then this map.
    pub equirect_env_map: Option<Texture>,
    /// `material.combine` — how [`env_map`](Self::env_map) blends into the
    /// outgoing light, on the kinds that read it.
    pub combine: Combine,
    /// `MeshStandardMaterial.envMap` on a PBR material, which
    /// `NodeMaterial.setupEnvironment()` turns into `EnvironmentNode(
    /// pmremTexture( envMap ) )` rather than a plain cube read. The handle
    /// comes from a
    /// [`PmremEnvironment`](crate::nodes::pmrem_node::PmremEnvironment), which
    /// owns the generated atlas; `scene.environment` reaches the same place by
    /// being copied onto every material that has none of its own.
    pub pmrem_env: Option<environment::PmremHandle>,
    /// `MeshStandardMaterial.envMapIntensity` — scales the radiance and
    /// irradiance of the material's own [`pmrem_env`](Self::pmrem_env)
    /// (`materialEnvIntensity`). Without a material environment,
    /// `Scene::environment_intensity` is used instead, matching three.js
    /// `MaterialProperties.js`.
    pub env_map_intensity: f64,
    /// `MeshStandardMaterial.envMapRotation` / `MeshBasicMaterial.envMapRotation`
    /// — rotates the material's own [`pmrem_env`](Self::pmrem_env) or
    /// [`env_map`](Self::env_map) (`materialEnvRotation`). When the material
    /// has no own env map and `Scene::environment` / `Scene::environment_node`
    /// is set, `Scene::environment_rotation` is used instead, matching three.js
    /// `MaterialProperties.js`.
    pub env_map_rotation: crate::math::Euler,
    /// `NodeMaterial.colorNode` — replaces the `materialColor` uniform in
    /// `setupDiffuseColor()`.
    pub color_node: Option<NodeRef>,
    /// `NodeMaterial.opacityNode` — replaces the `materialOpacity` uniform in
    /// `setupDiffuseColor()`, so `DiffuseColor.a` is multiplied by a node's
    /// value instead. `float( opacityNode )` narrows a wider node to its first
    /// component, which is how `opacityNode = texture( map )` becomes
    /// `DiffuseColor.w * texel.x`.
    pub opacity_node: Option<NodeRef>,
    /// `NodeMaterial.alphaTestNode` — `diffuseColor.a.lessThanEqual( node
    /// ).discard()` at the end of `setupDiffuseColor()`.
    ///
    /// Takes precedence over [`alpha_test`](Self::alpha_test), as in three.
    pub alpha_test_node: Option<NodeRef>,
    /// `Material.alphaTest` — when positive, `setupDiffuseColor()` discards
    /// against the `materialAlphaTest` object uniform
    /// (`webgpu_shadowmap_pointlight`'s spheres use 0.5). The shadow pass
    /// copies it onto its override material, so cut-away texels cast no
    /// shadow either.
    pub alpha_test: f64,
    /// `Material.alphaHash` — when set, `setupDiffuseColor()` discards the
    /// fragments whose alpha is below `getAlphaHashThreshold( positionLocal )`
    /// (see `crate::nodes::alpha_hash`), the stochastic stand-in for
    /// blending that `webgpu_materials_alphahash` renders.
    pub alpha_hash: bool,
    /// `Material.alphaMap` — `materialOpacity` becomes `opacity * texture(
    /// alphaMap )` (`MaterialNode.OPACITY`), a `vec4` product that the alpha
    /// assign narrows back to its `.x`. Copied onto the shadow pass's
    /// override material like [`alpha_test`](Self::alpha_test).
    pub alpha_map: Option<Texture>,
    /// `NodeMaterial.emissiveNode` — `setupLighting()`'s EMISSIVE tail:
    /// `EmissiveColor = vec3( emissiveNode )` and `outgoingLight +=
    /// EmissiveColor`. On a Phong or Standard material the `materialEmissive`
    /// uniform already takes that path; on an unlit `MeshBasicNodeMaterial`
    /// this node is the only way in, which is what `webgpu_instance_uniform`
    /// uses it for.
    pub emissive_node: Option<NodeRef>,
    /// `MeshPhongMaterial.specular` / `.shininess` / `.emissive` /
    /// `.emissiveIntensity`. The dumps show all four reaching the shader as
    /// object-group uniforms on every Phong material, even the ones the example
    /// never sets.
    /// `MeshPhongMaterial.specular` — the Blinn-Phong specular tint. Read by
    /// [`Phong`](MaterialKind::Phong) only; [`Lambert`](MaterialKind::Lambert)
    /// forces the specular lobe off.
    pub specular: Color,
    /// `MeshPhongMaterial.shininess` — the Blinn-Phong specular exponent.
    pub shininess: f64,
    /// `MeshPhongNodeMaterial.shininessNode` — replaces the
    /// `materialShininess` uniform.
    pub shininess_node: Option<NodeRef>,
    /// `Material.emissive` — the uniform tail `NodeMaterial.setupLighting()`
    /// adds to `outgoingLight` on a lit material.
    pub emissive: Color,
    /// `Material.emissiveIntensity` — multiplies [`emissive`](Self::emissive).
    pub emissive_intensity: f64,
    /// `Material.flatShading` — `NodeMaterial.setupNormal()` picks `normalFlat`
    /// (the screen-space derivative frame) over the interpolated vertex normal,
    /// so there is no `normal` attribute and no normal varying at all.
    pub flat_shading: bool,
    /// `NodeMaterial.lights`. `false` is the light spheres' material: no
    /// lighting flow at all, `outgoingLight = DiffuseColor.rgb`.
    pub lights: bool,
    /// `material.lightsNode = lights( [ light1 ] )` — the selective-lights
    /// form, from [`lights`](crate::nodes::tsl::lights): lights, in the scene
    /// or not, or indices into the scene's list. `None` means "every light in
    /// the scene", which is what `LightsNode` defaults to.
    pub lights_node: Option<crate::nodes::LightsNode>,
    /// The `lightingModel` of `material.lightsNode = lights( [ … ] ).context(
    /// { lightingModel } )` — a user-defined
    /// [`LightingModel`](lighting_model::LightingModel) that the `LightsNode`
    /// drives in place of a built-in one.
    ///
    /// `LightingContextNode.setup()` reads `this.lightingModel ||
    /// builder.context.lightingModel`, so the material's own
    /// `setupLightingModel()` wins: this is read only by the kinds that have
    /// none of their own — `Points`, `Sprite`, and `Basic` standing in for a
    /// bare `NodeMaterial` — and ignored, as in three, by Phong, Lambert,
    /// Standard and Physical. A program input, like `lights_node`.
    pub lighting_model: Option<std::rc::Rc<dyn lighting_model::LightingModel>>,
    /// Whether `PhysicalLightingModel.indirectSpecular()` reads the
    /// environment's specular radiance. `true` is three's model.
    ///
    /// `false` is the patch `webgpu_postprocessing_ssr_denoise` applies to
    /// `PhysicalLightingModel.prototype.indirectSpecular`, where screen-space
    /// reflections supply all the specular: `builder.context.radiance =
    /// vec3( 0 )` and, on a clearcoat model, `clearcoatRadiance.assign(
    /// vec3( 0 ) )`, before the original method runs. The environment's
    /// diffuse term (`iblIrradiance`) is untouched, and `EnvironmentNode`
    /// still samples `radiance`, as three's dump does; only the read in
    /// `indirectSpecular` becomes the zero vector. Three patches the
    /// prototype for the whole page; the port scopes it to the material,
    /// which the page applies to every material in the scene. Read by
    /// Standard and Physical only, and a program input, like `lights`
    /// (`docs/nodes.md` §89).
    pub environment_specular: bool,
    /// `material.maskNode` — `NodeMaterial.setupDiscard()` turns it into
    /// `If( mask.not(), () => Discard() )` at the top of the fragment.
    pub mask_node: Option<NodeRef>,
    /// `NodeMaterial.maskShadowNode` — the mask used when rendering this
    /// material into shadow maps; it does not cut the visible surface.
    /// `Renderer._getShadowNodes()` falls back to [`mask_node`](Self::mask_node)
    /// when this is `None`.
    pub mask_shadow_node: Option<NodeRef>,
    /// `material.castShadowNode` — the colour this material casts into the
    /// shadow map's colour target, which receivers tint their shadow by when
    /// `renderer.shadowMap.transmitted` is on (`docs/nodes.md` §43).
    /// `Renderer._getShadowNodes()` reads its `.rgb` and `.a`.
    pub cast_shadow_node: Option<NodeRef>,
    /// `NodeMaterial.castShadowPositionNode` — overrides the local-space
    /// position used when rendering this material into shadow maps.
    /// `Renderer._getShadowNodes()` falls back to [`position_node`](Self::position_node)
    /// when this is `None`.
    pub cast_shadow_position_node: Option<NodeRef>,
    /// `material.receivedShadowPositionNode` —
    /// `ShadowBaseNode.setupShadowPosition()` assigns it to
    /// `shadowPositionWorld` instead of `positionWorld`.
    pub received_shadow_position_node: Option<NodeRef>,
    /// `Material.fog` — `false` on the shadow-pass material, which is why the
    /// shadow programs carry no fog mix even though `scene.fog` is set.
    pub fog: bool,
    /// `MeshStandardMaterial.metalness` / `.roughness` and the three maps the
    /// example uses. `map` multiplies the diffuse colour; `roughnessMap` takes
    /// its green channel and `metalnessMap` its blue, which is the glTF
    /// packing three.js follows.
    pub metalness: f64,
    /// `MeshStandardMaterial.roughness`.
    pub roughness: f64,
    /// `Material.map` — the base colour texture; multiplies
    /// [`color`](Self::color).
    pub map: Option<Texture>,
    /// `Material.vertexColors` — `setupDiffuseColor()` multiplies the diffuse
    /// colour by `vertexColor()`, so one `LineSegments` (or one mesh) can carry
    /// a colour per vertex instead of one per draw call. The geometry needs a
    /// three-component `color` attribute; see
    /// [`vertex_color`](crate::nodes::tsl::vertex_color) for the one divergence
    /// from three's node.
    pub vertex_colors: bool,
    /// `MeshStandardMaterial.roughnessMap` — its green channel multiplies
    /// [`roughness`](Self::roughness).
    pub roughness_map: Option<Texture>,
    /// `MeshStandardMaterial.metalnessMap` — its blue channel multiplies
    /// [`metalness`](Self::metalness).
    pub metalness_map: Option<Texture>,
    /// `MeshStandardMaterial.emissiveMap` — `MaterialNode.EMISSIVE`'s
    /// `emissiveNode.mul( texture )`, where `emissiveNode` is already
    /// `emissive * emissiveIntensity`. The multiply is a `vec4` one in three
    /// (`vec4( emissive, 1 ) * tex`) and the `.xyz` is taken afterwards, which
    /// is why the port builds it the same way rather than multiplying `vec3`s.
    pub emissive_map: Option<Texture>,
    /// `MeshToonMaterial.gradientMap` — the ramp `ToonLightingModel` reads
    /// the direct light's `dotNL * 0.5 + 0.5` through. Read by the `Toon`
    /// kind only.
    pub gradient_map: Option<Texture>,
    /// `MeshStandardMaterial.aoMap` / `.aoMapIntensity` — `materialAO`,
    /// `tex.r.sub( 1 ).mul( aoMapIntensity ).add( 1 )`, assigned to the
    /// `AmbientOcclusion` property by `NodeMaterial.setupAmbientOcclusion()`.
    /// Read by every lit mesh kind (Basic, Lambert, Phong, Toon, Standard,
    /// Physical), as three's `aoMap` is.
    pub ao_map: Option<Texture>,
    /// `MeshStandardMaterial.aoMapIntensity` — multiplies
    /// [`ao_map`](Self::ao_map)'s contribution.
    pub ao_map_intensity: f64,
    /// `material.lightMap` (`MeshBasicMaterial`, `MeshLambertMaterial`,
    /// `MeshPhongMaterial`, `MeshStandardMaterial`, `MeshToonMaterial`) —
    /// baked indirect light. `setupLightMap()` adds
    /// [`material_light_map`](crate::nodes::tsl::material_light_map) to the
    /// `irradiance` (`IrradianceNode`); on Basic it replaces the constant
    /// white indirect light (`BasicLightMapNode`).
    pub light_map: Option<Texture>,
    /// `material.lightMapIntensity`, on the same materials as
    /// [`light_map`](Self::light_map) — the `materialLightMap` scale.
    pub light_map_intensity: f64,
    /// `material.specularMap` (`MeshBasicMaterial`, `MeshLambertMaterial`,
    /// `MeshPhongMaterial`) — its red channel is
    /// [`material_specular_strength`](crate::nodes::tsl::material_specular_strength),
    /// which scales Phong's direct specular lobe and the
    /// [`env_map`](Self::env_map) blend.
    pub specular_map: Option<Texture>,
    /// `NodeMaterial.aoNode` — replaces `materialAO`, map included, in
    /// `setupAmbientOcclusion()`.
    pub ao_node: Option<NodeRef>,
    /// `material.displacementMap` — its red channel moves each vertex along
    /// its normal in `setupPosition()`, on every kind and in the shadow pass.
    pub displacement_map: Option<Texture>,
    /// `material.displacementScale` — scales
    /// [`displacement_map`](Self::displacement_map)'s texel.
    pub displacement_scale: f64,
    /// `material.displacementBias` — added to the scaled texel.
    pub displacement_bias: f64,
    /// `MeshMatcapMaterial.matcap` — the lit-sphere image the
    /// [`Matcap`](MaterialKind::Matcap) kind reads; a grey ramp without one.
    pub matcap: Option<Texture>,
    /// `MeshStandardMaterial.bumpMap` / `.bumpScale` — `BumpMapNode`.
    pub bump_map: Option<Texture>,
    /// `MeshStandardMaterial.bumpScale` — scales [`bump_map`](Self::bump_map)'s
    /// derivative before it perturbs the normal.
    pub bump_scale: f64,
    /// `MeshPhysicalMaterial`'s own fields. Nothing on this rung sets them, but
    /// rung 10's glTF materials will: `KHR_materials_specular` is
    /// `specularIntensity` + `specularColor`, and `ior` drives the dielectric
    /// F0. They are carried here so the material API does not have to change
    /// shape when `MaterialKind::Physical` arrives.
    pub clearcoat: f64,
    /// `MeshPhysicalMaterial.clearcoatRoughness`.
    pub clearcoat_roughness: f64,
    /// `MeshPhysicalMaterial.clearcoatMap` — `MaterialNode.CLEARCOAT`
    /// multiplies `clearcoat` by the texel's red channel.
    pub clearcoat_map: Option<Texture>,
    /// `MeshPhysicalMaterial.clearcoatRoughnessMap` —
    /// `MaterialNode.CLEARCOAT_ROUGHNESS` multiplies `clearcoatRoughness` by
    /// the texel's green channel.
    pub clearcoat_roughness_map: Option<Texture>,
    /// `MeshPhysicalMaterial.sheen` / `.sheenColor` / `.sheenRoughness` —
    /// `KHR_materials_sheen`. `sheen` is the intensity and `sheen_color` the
    /// tint; `MaterialNode.SHEEN` is `sheenColor.mul( sheen )` and the shader
    /// carries both as separate uniforms, which is why the multiply is in the
    /// WGSL and not here.
    ///
    /// `sheen > 0` is `MeshPhysicalNodeMaterial.useSheen`: it is what turns the
    /// whole sheen half of `PhysicalLightingModel` on, so a sheen colour with a
    /// zero intensity generates exactly the shader it did before.
    pub sheen: f64,
    /// `MeshPhysicalMaterial.sheenColor` — the sheen lobe's tint.
    pub sheen_color: Color,
    /// `MeshPhysicalMaterial.sheenColorMap` — `MaterialNode.SHEEN` multiplies
    /// the tint by the texel's colour.
    pub sheen_color_map: Option<Texture>,
    /// `MeshPhysicalMaterial.sheenRoughness`.
    pub sheen_roughness: f64,
    /// `MeshPhysicalMaterial.sheenRoughnessMap` —
    /// `MaterialNode.SHEEN_ROUGHNESS` multiplies the roughness by the
    /// texel's alpha, before the clamp.
    pub sheen_roughness_map: Option<Texture>,
    /// `MeshPhysicalMaterial.diffuseRoughness` — `KHR_materials_diffuse_roughness`.
    /// `diffuse_roughness > 0` is `MeshPhysicalNodeMaterial.useDiffuseRoughness`,
    /// which swaps the Lambert diffuse lobe of `PhysicalLightingModel` for
    /// the energy-preserving Oren–Nayar one (EON).
    pub diffuse_roughness: f64,
    /// `MeshPhysicalMaterial.diffuseRoughnessMap` —
    /// `MaterialNode.DIFFUSE_ROUGHNESS` multiplies
    /// [`diffuse_roughness`](Self::diffuse_roughness) by the texel's red channel.
    pub diffuse_roughness_map: Option<Texture>,
    /// `MeshPhysicalMaterial.ior` — drives the dielectric F0 that
    /// `setupSpecular()` derives before `specular_color` modulates it.
    pub ior: f64,
    /// `MeshPhysicalMaterial.specularIntensity` — `KHR_materials_specular`.
    pub specular_intensity: f64,
    /// `MeshPhysicalMaterial.specularIntensityMap` —
    /// `MaterialNode.SPECULAR_INTENSITY` multiplies the intensity by the
    /// texel's alpha.
    pub specular_intensity_map: Option<Texture>,
    /// `MeshPhysicalMaterial.specularColor` — `KHR_materials_specular`.
    pub specular_color: Color,
    /// `material.specularNode`.
    pub specular_node: Option<NodeRef>,
    /// `MeshStandardMaterial.normalMap` and `.normalScale`. `GLTFLoader`
    /// flips `normalScale.y` on a geometry that has a normal map but no
    /// `tangent` attribute (`useDerivativeTangents`), which is where Michelle's
    /// `( 1, -1 )` comes from — it is not in the asset.
    pub normal_map: Option<Texture>,
    /// `Material.normalScale` — scales [`normal_map`](Self::normal_map)'s `x`
    /// and `y` before it perturbs the surface normal.
    pub normal_scale: crate::math::Vector2,
    /// `material.normalMapType` — the space [`normal_map`](Self::normal_map)
    /// stores its directions in.
    pub normal_map_type: NormalMapType,
    /// `MeshPhysicalMaterial.specularColorMap` — multiplies `specularColor`.
    pub specular_color_map: Option<Texture>,
    /// `MeshPhysicalMaterial.anisotropy` / `.anisotropyRotation` /
    /// `.anisotropyMap` — `KHR_materials_anisotropy`. The pair reaches the
    /// shader as one `materialAnisotropyVector` uniform,
    /// `vec2( anisotropy * cos( rotation ), anisotropy * sin( rotation ) )`,
    /// exactly as three's `MeshPhysicalNodeMaterial` builds it.
    pub anisotropy: f64,
    /// `MeshPhysicalMaterial.anisotropyRotation`, in radians.
    pub anisotropy_rotation: f64,
    /// `MeshPhysicalMaterial.anisotropyMap` — its red and green channels give
    /// the per-texel anisotropy strength and rotation.
    pub anisotropy_map: Option<Texture>,
    /// `MeshPhysicalMaterial.retroreflectivity`, from 0 to 1 — how much of the
    /// specular lobe is evaluated about the reflected view, sending light back
    /// towards its source. Above 0 it adds the retroreflective lobe to the
    /// program, so crossing 0 needs
    /// [`set_needs_update`](Self::set_needs_update).
    pub retroreflectivity: f64,
    /// `MeshPhysicalNodeMaterial.retroreflectivityNode` — replaces
    /// [`retroreflectivity`](Self::retroreflectivity), and turns the lobe on
    /// whatever that field holds.
    pub retroreflectivity_node: Option<NodeRef>,
    /// `MeshPhysicalMaterial.iridescence` — `KHR_materials_iridescence`'s
    /// strength. `iridescence > 0` is `MeshPhysicalNodeMaterial.useIridescence`,
    /// the flag that turns on `evalIridescence` and the iridescent F0 in
    /// `computeMultiscattering`, so every material with the default 0
    /// generates exactly the shader it did before.
    pub iridescence: f64,
    /// `MeshPhysicalMaterial.iridescenceMap`. Available to explicit texture references.
    /// Three's WebGPU physical shader reads only the scalar strength.
    pub iridescence_map: Option<Texture>,
    /// `MeshPhysicalMaterial.iridescenceIOR` — the thin film's index of
    /// refraction.
    pub iridescence_ior: f64,
    /// `MeshPhysicalMaterial.iridescenceThicknessRange` — `[ minimum, maximum ]`
    /// in nanometres. With no
    /// [`iridescence_thickness_map`](Self::iridescence_thickness_map) only the
    /// maximum is read, which is three's own behaviour, not a typo.
    pub iridescence_thickness_range: [f64; 2],
    /// `MeshPhysicalMaterial.iridescenceThicknessMap` — its **green** channel
    /// interpolates the film thickness between the two ends of
    /// [`iridescence_thickness_range`](Self::iridescence_thickness_range).
    pub iridescence_thickness_map: Option<Texture>,
    /// `MeshPhysicalMaterial.clearcoatNormalMap` / `.clearcoatNormalScale`.
    /// The clearcoat lobe's own normal, through the same TBN sub-build the
    /// base normal map uses.
    pub clearcoat_normal_map: Option<Texture>,
    /// `MeshPhysicalMaterial.clearcoatNormalScale` — scales
    /// [`clearcoat_normal_map`](Self::clearcoat_normal_map)'s `x` and `y`.
    pub clearcoat_normal_scale: crate::math::Vector2,
    /// `MeshPhysicalMaterial.transmission` / `.thickness` /
    /// `.attenuationDistance` / `.attenuationColor` —
    /// `KHR_materials_transmission` and `KHR_materials_volume`. A non-zero
    /// `transmission` moves the object into the renderer's transmission pass.
    pub transmission: f64,
    /// `MeshPhysicalMaterial.transmissionMap` — `MaterialNode.TRANSMISSION`
    /// multiplies `transmission` by the texel's red channel.
    pub transmission_map: Option<Texture>,
    /// `MeshPhysicalMaterial.thickness` — `KHR_materials_volume`; the modelled
    /// thickness of the transmissive medium.
    pub thickness: f64,
    /// `MeshPhysicalMaterial.thicknessMap` — `MaterialNode.THICKNESS`
    /// multiplies `thickness` by the texel's green channel.
    pub thickness_map: Option<Texture>,
    /// `MeshPhysicalMaterial.attenuationDistance` — `KHR_materials_volume`;
    /// the distance light travels through the medium before it is tinted by
    /// [`attenuation_color`](Self::attenuation_color).
    pub attenuation_distance: f64,
    /// `MeshPhysicalMaterial.attenuationColor` — `KHR_materials_volume`.
    pub attenuation_color: Color,
    /// `MeshPhysicalMaterial.dispersion` — `KHR_materials_dispersion`. Above
    /// zero (`useDispersion`), a transmissive material refracts red, green and
    /// blue each at its own index.
    pub dispersion: f64,
    /// `MeshPhysicalNodeMaterial`'s node inputs, each replacing the uniform
    /// and the map of the same name.
    pub physical_nodes: PhysicalNodes,
    /// `material.normalNode` — e.g. `normalMap( texture( map ) )`.
    pub normal_node: Option<NodeRef>,
    /// `NodeMaterial.positionNode` — replaces `positionLocal`.
    ///
    /// **Deviation from r186, deliberate** (plan §5.2, `docs/nodes.md` §10):
    /// three's `setupPosition()` assigns the instance transform *first* and
    /// `positionNode` *after*, so `positionNode` discards the instance matrix.
    /// The port assigns `positionNode` first and then the instance transform.
    /// `SpriteNodeMaterial` reads it a second time in `setupPositionView()`.
    pub position_node: Option<NodeRef>,
    /// `SpriteNodeMaterial.scaleNode` / `.rotationNode`.
    pub scale_node: Option<NodeRef>,
    /// `SpriteNodeMaterial.rotationNode` — replaces the `materialRotation`
    /// uniform.
    pub rotation_node: Option<NodeRef>,
    /// `PointsNodeMaterial.sizeNode` — the point size in pixels when the
    /// material draws a [`Sprite`](crate::objects::Sprite) (instanced quads)
    /// rather than `Points`. Read by `setupVertexSprite()` only.
    pub size_node: Option<NodeRef>,
    /// `PointsMaterial.size` — the `materialPointSize` uniform. Read by
    /// [`material_point_size`](crate::nodes::tsl::material_point_size) and by
    /// `PointsNodeMaterial.setupVertexSprite()` when [`size_node`](Self::size_node)
    /// is `None` (on a [`Sprite`](crate::objects::Sprite); a `Points` object
    /// always draws 1-pixel primitives in WebGPU).
    pub size: f64,
    /// `SpriteMaterial.rotation` — the `materialRotation` uniform.
    pub rotation: f64,
    /// `LineBasicMaterial.linewidth` — the `materialLineWidth` uniform.
    ///
    /// A hairline `Line` ignores it, as three.js says: "WebGL and WebGPU ignore
    /// this setting and always render line primitives with a width of one
    /// pixel". It is read by the fat-line material, which turns each segment
    /// into a screen-space quad and so can honour a width.
    pub linewidth: f64,
    /// `LineDashedMaterial.scale` — multiplies the line distance before the
    /// dash/gap modulo (`materialLineScale`). Read by
    /// [`LineDashed`](MaterialKind::LineDashed) and dashed
    /// [`Line2`](MaterialKind::Line2).
    pub scale: f64,
    /// `LineDashedMaterial.dashSize` — length of each drawn dash
    /// (`materialLineDashSize`).
    pub dash_size: f64,
    /// `LineDashedMaterial.gapSize` — length of each gap between dashes
    /// (`materialLineGapSize`).
    pub gap_size: f64,
    /// `LineDashedNodeMaterial.dashOffset` / `Line2NodeMaterial.dashOffset` —
    /// phase shift added to the scaled line distance (`materialLineDashOffset`
    /// when non-zero, literal `0.0` otherwise, matching three's
    /// `MaterialNode.LINE_DASH_OFFSET`).
    ///
    /// Because `0.0` compiles as a literal rather than a uniform, animating
    /// `dash_offset` from `0.0` silently does nothing until
    /// [`set_needs_update`](Self::set_needs_update) is called. To animate
    /// `dash_offset` from `0.0` with no update call, set
    /// `offset_node = Some(material_line_dash_offset())` so the uniform is
    /// always bound.
    pub dash_offset: f64,
    /// `LineDashedNodeMaterial.offsetNode` / `Line2NodeMaterial.offsetNode` —
    /// replaces `materialLineDashOffset`.
    pub offset_node: Option<NodeRef>,
    /// `LineDashedNodeMaterial.dashScaleNode` /
    /// `Line2NodeMaterial.dashScaleNode` — replaces `materialLineScale`.
    pub dash_scale_node: Option<NodeRef>,
    /// `LineDashedNodeMaterial.dashSizeNode` /
    /// `Line2NodeMaterial.dashSizeNode` — replaces `materialLineDashSize`.
    pub dash_size_node: Option<NodeRef>,
    /// `LineDashedNodeMaterial.gapSizeNode` / `Line2NodeMaterial.gapSizeNode`
    /// — replaces `materialLineGapSize`.
    pub gap_size_node: Option<NodeRef>,
    /// `SpriteNodeMaterial.sizeAttenuation` / `PointsMaterial.sizeAttenuation`.
    /// Defaults to `true`. On a `PointsNodeMaterial` drawing a `Sprite` under a
    /// perspective camera, `true` scales `pointSize` by
    /// `( 0.5 * renderer.size().1 ) / -positionView.z`; on an orthographic
    /// camera or when `false`, no distance attenuation is applied. On a
    /// `SpriteNodeMaterial`, `false` multiplies the scale by `-mvPosition.z`
    /// under a perspective camera only; under an orthographic camera or when
    /// `true`, that factor is omitted.
    pub size_attenuation: bool,
    /// `NodeMaterial.vertexNode` — replaces the whole clip-position flow.
    pub vertex_node: Option<NodeRef>,
    /// `NodeMaterial.fragmentNode` — replaces the whole fragment flow.
    pub fragment_node: Option<NodeRef>,
    /// `NodeMaterial.outputNode` — replaces only what `output.color` is written
    /// from. The standard flow still runs and still writes the `Output`
    /// property, so the custom node can read `DiffuseColor`, `Output` and the
    /// normal accessors.
    pub output_node: Option<NodeRef>,
    /// `NodeMaterial.backdropNode` — what the diffuse light is replaced
    /// with: `LightsNode.setup()` assigns it to `totalDiffuse` on a lit
    /// material, `setupLighting()` makes it the outgoing light on an unlit
    /// one. Usually a [`viewport_shared_texture`] tap — the scene behind the
    /// object, read back. A material with one goes in the transparent list
    /// whatever [`transparent`](Self::transparent) says, so that it draws
    /// after what it reads.
    ///
    /// [`viewport_shared_texture`]: crate::nodes::display::viewport_shared_texture
    pub backdrop_node: Option<NodeRef>,
    /// `NodeMaterial.backdropAlphaNode` — blend [`backdrop_node`](Self::backdrop_node)
    /// over the lit diffuse by this much instead of replacing it.
    pub backdrop_alpha_node: Option<NodeRef>,
    /// `NodeMaterial.mrtNode` — the material's own MRT overrides, merged over
    /// the renderer's (the pass's) by `NodeMaterial.setup()`. Read only when a
    /// render target with more than one colour attachment is bound, which is
    /// what makes it inert for every material that is not drawn into one.
    ///
    /// `webgpu_postprocessing_bloom_selective` gives each of its fifty spheres
    /// a material whose `mrtNode` is `mrt( { bloomIntensity: uniform( 0 or 1 )
    /// } )`, over the pass's `mrt( { output, bloomIntensity: float( 0 ) } )`.
    pub mrt_node: Option<crate::nodes::MrtNode>,
    /// `MeshStandardNodeMaterial.metalnessNode` / `.roughnessNode` — the two
    /// `setupVariants()` inputs, replacing the `materialMetalness` /
    /// `materialRoughness` uniforms (and their maps). `webgpu_deferred`'s
    /// resolve material reads both out of the G-buffer.
    pub metalness_node: Option<NodeRef>,
    /// `MeshStandardNodeMaterial.roughnessNode` — see
    /// [`metalness_node`](Self::metalness_node).
    pub roughness_node: Option<NodeRef>,
    /// `NodeMaterial.depthNode` — `setupDepth()`'s value, written to the
    /// fragment stage's `@builtin( frag_depth )` output. Set only when the
    /// material is drawn with a depth buffer (three checks
    /// `depthWrite || depthTest` and the target's `depthBuffer`).
    /// `Renderer._getShadowNodes()` also writes it into shadow maps, where
    /// `camera_near` / `camera_far` are the shadow camera's.
    pub depth_node: Option<NodeRef>,
    /// `NodeMaterial.contextNode = overrideNodes( [ … ] )` — the three
    /// accessors `webgpu_deferred`'s resolve material reads out of the
    /// G-buffer instead of out of the geometry. See `docs/nodes.md` §27.
    pub context_overrides: Option<crate::nodes::tsl::OverrideNodes>,
    /// `NodeMaterial.contextNode = context( { … } )` — builder-context keys
    /// installed for the whole of the material's setup, the way
    /// [`context`](crate::nodes::tsl::context) installs them for one subgraph.
    /// The keys the port reads are the ones `RetroPassNode` sets: `getUV`,
    /// which every [`texture`](crate::nodes::tsl::texture) tap of a material
    /// map takes in place of its default `uv()`, and `getTextureLevel`, which
    /// turns its `textureSample` into a `textureSampleLevel`. See
    /// `docs/nodes.md` §79.
    pub context_node: Option<crate::nodes::ContextValue>,
    /// `Material.side` — which face(s) are drawn.
    pub side: Side,
    /// `Material.shadowSide` — which face(s) cast shadows. `None` is three's
    /// `null`: the opposite of [`side`](Self::side), or `side` itself under VSM.
    pub shadow_side: Option<Side>,
    /// `Material.visible` — `_projectObject()` skips an object whose material is
    /// not visible.
    pub visible: bool,
    /// `Material.transparent` — which of the render list's two arrays the object
    /// goes into, and so whether it is sorted front-to-back or back-to-front.
    pub transparent: bool,
    /// `Material.forceSinglePass` — a transparent `DoubleSide` material is
    /// drawn once, both faces together, instead of as three's back-then-front
    /// pair.
    pub force_single_pass: bool,
    /// `Material.wireframe` — only `MeshBasicMaterial` and its kin expose it.
    /// It reaches no shader: `WebGPUUtils.getPrimitiveTopology()` turns a
    /// wireframe `Mesh` into a `line-list`, and `Geometries.getIndex()`
    /// swaps the geometry's index for `getWireframeIndex()`'s — each
    /// triangle's three edges as six indices (see `Renderer`'s
    /// `wireframe_index`).
    pub wireframe: bool,
    /// `Material.blending` — `NormalBlending` by default, which together with
    /// `transparent: false` is what keeps a pipeline blend-state-free.
    pub blending: Blending,
    /// `Material.premultipliedAlpha` — selects the other half of the
    /// `_getBlending()` table.
    pub premultiplied_alpha: bool,
    /// `Material.alphaToCoverage` — read by `builder.isOpaque()`, by
    /// `Line2NodeMaterial`'s `alphaLine`, and by the pipeline's
    /// `alphaToCoverageEnabled` (with more than one sample).
    pub alpha_to_coverage: bool,
    /// `Line2NodeMaterial.worldUnits` (`_useWorldUnits`) — the fat line's
    /// `linewidth` is in world units rather than screen pixels. Read by
    /// `setup()` and by `LineSegments2.raycast()`; ignored by every other
    /// material. A program input: set it before the first frame, or call
    /// [`set_needs_update`](Self::set_needs_update).
    pub world_units: bool,
    /// `Line2NodeMaterial.dashed` (`_useDash`) — turns on dashing for a fat
    /// line, reading `instanceDistanceStart` / `instanceDistanceEnd` (set by
    /// `Line2::compute_line_distances` / `LineSegments2::compute_line_distances`).
    /// Ignored by every other material; thin lines use
    /// [`LineDashed`](MaterialKind::LineDashed). A program input: set it before
    /// the first frame, or call [`set_needs_update`](Self::set_needs_update).
    pub dashed: bool,
    /// `Material.blendSrc` / `.blendDst` / `.blendEquation` and the three
    /// `*Alpha` overrides (`None` is Three's `null`), read only under
    /// `CustomBlending`.
    pub blend_src: BlendFactor,
    /// `Material.blendDst`.
    pub blend_dst: BlendFactor,
    /// `Material.blendEquation`.
    pub blend_equation: BlendEquation,
    /// `Material.blendSrcAlpha`.
    pub blend_src_alpha: Option<BlendFactor>,
    /// `Material.blendDstAlpha`.
    pub blend_dst_alpha: Option<BlendFactor>,
    /// `Material.blendEquationAlpha`.
    pub blend_equation_alpha: Option<BlendEquation>,
    /// `Material.depthTest`.
    pub depth_test: bool,
    /// `Material.depthWrite`.
    pub depth_write: bool,
    /// `Material.depthFunc` — the depth compare while `depth_test` is on.
    pub depth_func: DepthFunc,
    /// `Material.polygonOffset` — whether to apply depth bias on triangle-list
    /// draws (`WebGPUPipelineUtils.createRenderPipeline()`). Pipeline state.
    pub polygon_offset: bool,
    /// `Material.polygonOffsetFactor` — slope-scaled depth bias (`depthBiasSlopeScale`).
    pub polygon_offset_factor: f64,
    /// `Material.polygonOffsetUnits` — constant depth bias (`depthBias`, truncated to `i32`).
    pub polygon_offset_units: f64,
    /// `Material.colorWrite` — `false` masks every colour channel
    /// (`GPUColorWrite.NONE`), as the stencil-writing caps in
    /// `webgpu_clipping_stencil` do. Pipeline state.
    pub color_write: bool,
    /// `Material.stencilWrite` — turns the stencil test and the `stencil_*`
    /// operations on. Without it the pipeline keeps WebGPU's default stencil
    /// face state, as `_getStencilState()` does. Takes effect only on a
    /// renderer created with
    /// [`RendererParameters::stencil`](crate::renderer::RendererParameters::stencil),
    /// whose depth buffer has a stencil aspect. Pipeline state.
    pub stencil_write: bool,
    /// `Material.stencilWriteMask` — the pipeline's `stencilWriteMask`.
    pub stencil_write_mask: u32,
    /// `Material.stencilFunc` — the stencil compare.
    pub stencil_func: StencilFunc,
    /// `Material.stencilRef` — `setStencilReference()` for each draw.
    pub stencil_ref: u32,
    /// `Material.stencilFuncMask` — the pipeline's `stencilReadMask`.
    pub stencil_func_mask: u32,
    /// `Material.stencilFail` — the op when the stencil test fails.
    pub stencil_fail: StencilOp,
    /// `Material.stencilZFail` — the op when the stencil test passes and the
    /// depth test fails.
    pub stencil_z_fail: StencilOp,
    /// `Material.stencilZPass` — the op when both tests pass.
    pub stencil_z_pass: StencilOp,
    /// `Material.name`.
    pub name: std::borrow::Cow<'static, str>,
}

/// `MeshPhysicalNodeMaterial`'s node inputs (`clearcoatNode`, `sheenNode`, …).
///
/// Each one set replaces its `material*` accessor, uniform and map together.
/// `clearcoat`, `sheen`, `iridescence`, `anisotropy`, `diffuse_roughness`,
/// `transmission` and `dispersion` also turn their feature on, as three's
/// `use*` getters do (`value > 0 || node !== null`). Read by
/// [`Physical`](MaterialKind::Physical) only.
#[derive(Clone, Debug, Default)]
pub struct PhysicalNodes {
    /// `clearcoatNode` — a `float`.
    pub clearcoat: Option<NodeRef>,
    /// `clearcoatRoughnessNode` — a `float`.
    pub clearcoat_roughness: Option<NodeRef>,
    /// `clearcoatNormalNode` — a view-space `vec3`.
    pub clearcoat_normal: Option<NodeRef>,
    /// `diffuseRoughnessNode` — a `float`.
    pub diffuse_roughness: Option<NodeRef>,
    /// `sheenNode` — the `vec3` tint, intensity included.
    pub sheen: Option<NodeRef>,
    /// `sheenRoughnessNode` — a `float`, used unclamped.
    pub sheen_roughness: Option<NodeRef>,
    /// `iridescenceNode` — a `float`.
    pub iridescence: Option<NodeRef>,
    /// `iridescenceIORNode` — a `float`.
    pub iridescence_ior: Option<NodeRef>,
    /// `iridescenceThicknessNode` — a `float`, in nanometres.
    pub iridescence_thickness: Option<NodeRef>,
    /// `specularIntensityNode` — a `float`.
    pub specular_intensity: Option<NodeRef>,
    /// `specularColorNode` — a `vec3`.
    pub specular_color: Option<NodeRef>,
    /// `iorNode` — a `float`.
    pub ior: Option<NodeRef>,
    /// `transmissionNode` — a `float`.
    pub transmission: Option<NodeRef>,
    /// `thicknessNode` — a `float`.
    pub thickness: Option<NodeRef>,
    /// `attenuationDistanceNode` — a `float`.
    pub attenuation_distance: Option<NodeRef>,
    /// `attenuationColorNode` — a `vec3`.
    pub attenuation_color: Option<NodeRef>,
    /// `dispersionNode` — a `float`.
    pub dispersion: Option<NodeRef>,
    /// `anisotropyNode` — the `vec2` direction scaled by the strength.
    pub anisotropy: Option<NodeRef>,
}

impl PhysicalNodes {
    /// Whether any input is set.
    pub(crate) fn any(&self) -> bool {
        [
            &self.clearcoat,
            &self.clearcoat_roughness,
            &self.clearcoat_normal,
            &self.diffuse_roughness,
            &self.sheen,
            &self.sheen_roughness,
            &self.iridescence,
            &self.iridescence_ior,
            &self.iridescence_thickness,
            &self.specular_intensity,
            &self.specular_color,
            &self.ior,
            &self.transmission,
            &self.thickness,
            &self.attenuation_distance,
            &self.attenuation_color,
            &self.dispersion,
            &self.anisotropy,
        ]
        .iter()
        .any(|node| node.is_some())
    }
}

impl Default for MeshBasicNodeMaterial {
    fn default() -> Self {
        Self {
            id: MaterialId::next(),
            object: MaterialObject::default(),
            dithering: false,
            blend_color: Color::new(0.0, 0.0, 0.0),
            blend_alpha: 0.0,
            clip_intersection: false,
            clip_shadows: false,
            allow_override: true,
            tone_mapped: true,
            user_data: std::rc::Rc::new(serde_json::json!({})),
            version: 0,
            kind: MaterialKind::Basic,
            color: Color::new(1.0, 1.0, 1.0),
            opacity: 1.0,
            // `MeshPhongMaterial`'s own defaults: specular 0x111111,
            // shininess 30, emissive black, emissiveIntensity 1. `new Color(
            // 0x111111 )` is `setHex( hex, SRGBColorSpace )`, so the stored
            // value is the *linear* 0.0056, not 17/255 — eleven times dimmer,
            // and visible as a blown-out highlight on any Phong material that
            // does not override `specularNode`.
            specular: Color::from_hex(0x111111),
            shininess: 30.0,
            shininess_node: None,
            emissive: Color::new(0.0, 0.0, 0.0),
            emissive_intensity: 1.0,
            flat_shading: false,
            lights: false,
            lights_node: None,
            lighting_model: None,
            environment_specular: true,
            mask_node: None,
            mask_shadow_node: None,
            cast_shadow_node: None,
            cast_shadow_position_node: None,
            received_shadow_position_node: None,
            fog: true,
            // `MeshStandardMaterial` defaults.
            metalness: 0.0,
            roughness: 1.0,
            map: None,
            vertex_colors: false,
            roughness_map: None,
            metalness_map: None,
            emissive_map: None,
            gradient_map: None,
            ao_map: None,
            ao_map_intensity: 1.0,
            light_map: None,
            light_map_intensity: 1.0,
            specular_map: None,
            ao_node: None,
            displacement_map: None,
            displacement_scale: 1.0,
            displacement_bias: 0.0,
            matcap: None,
            bump_map: None,
            bump_scale: 1.0,
            // `MeshPhysicalMaterial` defaults.
            clearcoat: 0.0,
            clearcoat_roughness: 0.0,
            clearcoat_map: None,
            clearcoat_roughness_map: None,
            sheen: 0.0,
            sheen_color: Color::new(0.0, 0.0, 0.0),
            sheen_color_map: None,
            sheen_roughness: 1.0,
            sheen_roughness_map: None,
            diffuse_roughness: 0.0,
            diffuse_roughness_map: None,
            ior: 1.5,
            specular_intensity: 1.0,
            specular_intensity_map: None,
            specular_color: Color::new(1.0, 1.0, 1.0),
            specular_node: None,
            normal_map: None,
            normal_scale: crate::math::Vector2::new(1.0, 1.0),
            normal_map_type: NormalMapType::TangentSpace,
            specular_color_map: None,
            anisotropy: 0.0,
            anisotropy_rotation: 0.0,
            anisotropy_map: None,
            retroreflectivity: 0.0,
            retroreflectivity_node: None,
            iridescence: 0.0,
            iridescence_ior: 1.3,
            iridescence_thickness_range: [100.0, 400.0],
            iridescence_map: None,
            iridescence_thickness_map: None,
            clearcoat_normal_map: None,
            clearcoat_normal_scale: crate::math::Vector2::new(1.0, 1.0),
            transmission: 0.0,
            // three's `MeshPhysicalMaterial` defaults: no volume at all.
            thickness: 0.0,
            transmission_map: None,
            thickness_map: None,
            attenuation_distance: f64::INFINITY,
            attenuation_color: Color::new(1.0, 1.0, 1.0),
            dispersion: 0.0,
            physical_nodes: PhysicalNodes::default(),
            normal_node: None,
            position_node: None,
            reflectivity: 1.0,
            refraction_ratio: 0.98,
            env_map: None,
            equirect_env_map: None,
            combine: Combine::Multiply,
            pmrem_env: None,
            env_map_intensity: 1.0,
            env_map_rotation: crate::math::Euler::default(),
            color_node: None,
            opacity_node: None,
            alpha_test_node: None,
            alpha_test: 0.0,
            alpha_hash: false,
            alpha_map: None,
            emissive_node: None,
            scale_node: None,
            size_node: None,
            size: 1.0,
            rotation_node: None,
            rotation: 0.0,
            linewidth: 1.0,
            scale: 1.0,
            dash_size: 3.0,
            gap_size: 1.0,
            dash_offset: 0.0,
            offset_node: None,
            dash_scale_node: None,
            dash_size_node: None,
            gap_size_node: None,
            size_attenuation: true,
            vertex_node: None,
            metalness_node: None,
            roughness_node: None,
            depth_node: None,
            context_overrides: None,
            context_node: None,
            fragment_node: None,
            output_node: None,
            backdrop_node: None,
            backdrop_alpha_node: None,
            mrt_node: None,
            side: Side::Front,
            shadow_side: None,
            visible: true,
            transparent: false,
            force_single_pass: false,
            wireframe: false,
            blending: Blending::Normal,
            premultiplied_alpha: false,
            alpha_to_coverage: false,
            world_units: false,
            dashed: false,
            blend_src: BlendFactor::SrcAlpha,
            blend_dst: BlendFactor::OneMinusSrcAlpha,
            blend_equation: BlendEquation::Add,
            blend_src_alpha: None,
            blend_dst_alpha: None,
            blend_equation_alpha: None,
            depth_test: true,
            depth_write: true,
            depth_func: DepthFunc::LessEqual,
            polygon_offset: false,
            polygon_offset_factor: 0.0,
            polygon_offset_units: 0.0,
            color_write: true,
            stencil_write: false,
            stencil_write_mask: 0xff,
            stencil_func: StencilFunc::Always,
            stencil_ref: 0,
            stencil_func_mask: 0xff,
            stencil_fail: StencilOp::Keep,
            stencil_z_fail: StencilOp::Keep,
            stencil_z_pass: StencilOp::Keep,
            name: "".into(),
        }
    }
}

impl MeshBasicNodeMaterial {
    /// Dispatch `dispose` before dropping the value. Renderer caches age out independently.
    pub fn dispose(self) {
        self.object.dispatch_dispose();
    }

    /// `new MeshBasicMaterial()` — a white, opaque [`Basic`](MaterialKind::Basic)
    /// material. Equivalent to [`Default::default`].
    pub fn new() -> Self {
        Self::default()
    }

    /// The fields set on this material that nothing in the port reads for its
    /// [`kind`](Self::kind), by their three.js names — the audit in
    /// `docs/api.md` ("Material fields the port does not read"). The renderer
    /// logs each one once per material when it builds the program; call
    /// [`check_supported`](Self::check_supported) to fail on them instead.
    ///
    /// The list is the kind's declared loud fields (the per-kind table in
    /// `src/materials/fields.rs`, which the flow dispatch in [`setup`] reads
    /// too) that this material sets, in the table's order. A field three's
    /// own class for that kind lacks (a `clearcoat` on a Standard material,
    /// say) is not listed: three ignores it too.
    pub fn unsupported_fields(&self) -> Vec<&'static str> {
        self.kind
            .table()
            .loud
            .iter()
            .filter(|field| field.is_set(self))
            .map(|field| field.name())
            .collect()
    }

    /// `useTransmission` — `transmission > 0 || transmissionNode !== null`:
    /// what routes a draw through the transmission pass.
    pub(crate) fn uses_transmission(&self) -> bool {
        self.transmission > 0.0 || self.physical_nodes.transmission.is_some()
    }

    /// `Err(Error::Unsupported)` for the first of
    /// [`unsupported_fields`](Self::unsupported_fields), so an application
    /// that would rather fail than draw a material differently from three can
    /// ask before its first frame.
    pub fn check_supported(&self) -> Result<(), crate::Error> {
        match self.unsupported_fields().first() {
            Some(&field) => Err(crate::Error::Unsupported {
                field,
                kind: self.kind,
            }),
            None => Ok(()),
        }
    }

    /// `material.needsUpdate = true`: `Material.js`' setter, which bumps
    /// `version` so the next frame builds the program afresh. Call it after
    /// changing anything the program depends on — the struct docs list what
    /// does and does not.
    pub fn set_needs_update(&mut self) {
        self.version += 1;
    }

    /// The sampler half of `RenderObject.getMaterialCacheKey()` on the WebGPU
    /// backend: for every texture-valued property, its `magFilter`,
    /// `minFilter`, `wrapS` and `wrapT` (`wrapR` and `mapping` where the
    /// texture type has them). See [`TextureSamplerKey`].
    pub(crate) fn texture_sampler_key(&self) -> TextureSamplerKey<'_> {
        TextureSamplerKey(self)
    }

    /// The blending fields `WebGPUPipelineUtils._getBlending()` reads, gathered
    /// into the struct the table takes.
    pub(crate) fn blend_mode(&self) -> BlendMode {
        BlendMode {
            blending: self.blending,
            premultiplied_alpha: self.premultiplied_alpha,
            blend_src: self.blend_src,
            blend_dst: self.blend_dst,
            blend_equation: self.blend_equation,
            blend_src_alpha: self.blend_src_alpha,
            blend_dst_alpha: self.blend_dst_alpha,
            blend_equation_alpha: self.blend_equation_alpha,
        }
    }

    /// `WebGPUPipelineUtils.createRenderPipeline()`'s `materialBlending`: the
    /// blend state of the colour target, or `None` when the gate says the
    /// pipeline gets none at all.
    pub(crate) fn blend_state(&self) -> Option<wgpu::BlendState> {
        let mode = self.blend_mode();
        if blending::needs_blend_state(&mode, self.transparent) {
            blending::blending(&mode)
        } else {
            None
        }
    }

    /// `_getStencilState()`'s face — the same on both sides, as
    /// `gl.stencilOp()` is — or `None` (WebGPU's default face) while
    /// `stencil_write` is off, as `createRenderPipeline()` leaves it.
    pub(crate) fn stencil_face(&self) -> Option<wgpu::StencilFaceState> {
        if !self.stencil_write {
            return None;
        }
        let op = |op: StencilOp| match op {
            StencilOp::Zero => wgpu::StencilOperation::Zero,
            StencilOp::Keep => wgpu::StencilOperation::Keep,
            StencilOp::Replace => wgpu::StencilOperation::Replace,
            StencilOp::Increment => wgpu::StencilOperation::IncrementClamp,
            StencilOp::Decrement => wgpu::StencilOperation::DecrementClamp,
            StencilOp::IncrementWrap => wgpu::StencilOperation::IncrementWrap,
            StencilOp::DecrementWrap => wgpu::StencilOperation::DecrementWrap,
            StencilOp::Invert => wgpu::StencilOperation::Invert,
        };
        Some(wgpu::StencilFaceState {
            compare: match self.stencil_func {
                StencilFunc::Never => wgpu::CompareFunction::Never,
                StencilFunc::Less => wgpu::CompareFunction::Less,
                StencilFunc::Equal => wgpu::CompareFunction::Equal,
                StencilFunc::LessEqual => wgpu::CompareFunction::LessEqual,
                StencilFunc::Greater => wgpu::CompareFunction::Greater,
                StencilFunc::NotEqual => wgpu::CompareFunction::NotEqual,
                StencilFunc::GreaterEqual => wgpu::CompareFunction::GreaterEqual,
                StencilFunc::Always => wgpu::CompareFunction::Always,
            },
            fail_op: op(self.stencil_fail),
            depth_fail_op: op(self.stencil_z_fail),
            pass_op: op(self.stencil_z_pass),
        })
    }

    /// `RenderList`'s `needsDoublePass( material )`: a transmissive
    /// `DoubleSide` material draws its back faces ahead of the transparent
    /// list, whatever `transparent` says.
    pub(crate) fn needs_double_pass(&self) -> bool {
        self.uses_transmission() && self.side == Side::Double && !self.force_single_pass
    }

    /// This material as `scene.overrideMaterial` draws an object that has
    /// `source`: `Renderer.renderObject()` copies onto it what decides the
    /// object's silhouette and blending.
    pub(crate) fn overriding(&self, source: &MeshBasicNodeMaterial) -> MeshBasicNodeMaterial {
        let mut material = self.snapshot();
        if source.position_node.is_some() {
            material.position_node = source.position_node.clone();
        }
        material.alpha_test = source.alpha_test;
        material.alpha_map = source.alpha_map.clone();
        material.displacement_map = source.displacement_map.clone();
        material.displacement_scale = source.displacement_scale;
        material.displacement_bias = source.displacement_bias;
        material.transparent = source.in_transparent_list();
        material
    }

    /// `RenderList.push()`'s choice of list: `transparent === true ||
    /// transmission > 0 || transmissionNode || backdropNode` — a material that
    /// reads the frame has to be drawn after it.
    pub(crate) fn in_transparent_list(&self) -> bool {
        self.transparent || self.uses_transmission() || self.backdrop_node.is_some()
    }

    /// `NodeBuilder.isOpaque()` — `transparent === false && blending ===
    /// NormalBlending && alphaToCoverage === false`. What decides whether
    /// `setupDiffuseColor()` ends with `diffuseColor.a = 1.0`.
    pub(crate) fn is_opaque(&self) -> bool {
        !self.transparent && self.blending == Blending::Normal && !self.alpha_to_coverage
    }

    /// `new SpriteNodeMaterial()`. `SpriteNodeMaterial`'s constructor sets
    /// `transparent = true` explicitly — "In Sprites, the transparent property
    /// is enabled by default" — which also takes it out of `isOpaque()`, so the
    /// fragment flow keeps its per-fragment alpha.
    pub fn sprite() -> Self {
        Self {
            kind: MaterialKind::Sprite,
            transparent: true,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new PointsNodeMaterial()`.
    ///
    /// `PointsNodeMaterial extends SpriteNodeMaterial`
    /// (`src/materials/nodes/PointsNodeMaterial.js`), so it inherits
    /// `transparent = true` — which puts a `Points` object in the *transparent*
    /// render list, gives its pipeline a `NormalBlending` blend state, and
    /// takes it out of `is_opaque` so the fragment flow
    /// keeps its per-fragment alpha. `alphaToCoverage` stays **off**: three.js'
    /// own dump of this pipeline has `alphaToCoverageEnabled: false`.
    pub fn points() -> Self {
        Self {
            kind: MaterialKind::Points,
            transparent: true,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new LineBasicNodeMaterial( { color } )`.
    ///
    /// **No `MaterialKind` of its own, and that is a finding, not a shortcut.**
    /// `LineBasicNodeMaterial` is a bare `NodeMaterial` that only calls
    /// `setDefaultValues( new LineBasicMaterial() )`, and every default it
    /// brings that this port models — `color` white, `opacity` 1, `fog` true,
    /// `lights` false (`NodeMaterial`'s own default), `transparent` false — is
    /// already `MeshBasicNodeMaterial`'s. `linewidth` / `linecap` / `linejoin`
    /// are SVGRenderer-only ("WebGL and WebGPU ignore this setting and always
    /// render line primitives with a width of one pixel"). `vertexColors` is on
    /// the shared material, since `setupDiffuseColor()` is where three reads
    /// it — see [`MeshBasicNodeMaterial::vertex_colors`]. Three's own dump of this
    /// material from the d3-three page (`docs/lines/LineBasicNodeMaterial_27.*`) is
    /// the `Basic` program statement for statement, so a second kind would
    /// generate identical WGSL.
    ///
    /// What makes a line a line is the *object*, not the material:
    /// `WebGPUUtils.getPrimitiveTopology( object, material )` reads
    /// `object.isLine` / `object.isLineSegments`.
    pub fn line(color: Color) -> Self {
        Self {
            color,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new LineDashedNodeMaterial( { color } )` — `LineDashedMaterial` under
    /// `WebGPURenderer`.
    ///
    /// Defaults mirror `LineDashedMaterial`: `scale = 1`, `dash_size = 3`,
    /// `gap_size = 1`, `dash_offset = 0`. Call
    /// [`Line::compute_line_distances`](crate::objects::Line::compute_line_distances)
    /// (or
    /// [`LineSegments::compute_line_distances`](crate::objects::LineSegments::compute_line_distances))
    /// on the line before rendering so its geometry carries `lineDistance`.
    pub fn line_dashed(color: Color) -> Self {
        Self {
            kind: MaterialKind::LineDashed,
            color,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new Line2NodeMaterial( { color, linewidth, vertexColors } )` — the
    /// fat line.
    ///
    /// `Line2NodeMaterial.setDefaultValues( new LineBasicMaterial() )` and then
    /// `this.blending = NoBlending` — three sets it in the constructor because
    /// the material writes its own coverage through the `discard` and must not
    /// have the result blended a second time. That default has teeth here: it
    /// makes `is_opaque` false, so the fragment flow does
    /// **not** emit `DiffuseColor.w = 1.0` (`docs/nodes.md` §8).
    ///
    /// `this._useAlphaToCoverage = true` is the constructor's other default,
    /// so `alpha_to_coverage` starts true; `webgpu_lines_fat` turns it off.
    pub fn line2(color: Color) -> Self {
        Self {
            kind: MaterialKind::Line2,
            color,
            blending: Blending::No,
            alpha_to_coverage: true,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new MeshNormalNodeMaterial()` — `MeshNormalMaterial` under
    /// `WebGPURenderer`.
    ///
    /// The whole subclass is one overridden `setupDiffuseColor()`:
    /// `diffuseColor = colorSpaceToWorking( vec4( packNormalToRGB( normalView
    /// ), opacity ), SRGBColorSpace )`. Nothing else about it differs from a
    /// `MeshBasicNodeMaterial`, so it is a [`MaterialKind`] rather than a type.
    pub fn normal() -> Self {
        Self {
            kind: MaterialKind::Normal,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new MeshDepthMaterial()` (`BasicDepthPacking`) — draws forward `[0, 1]`
    /// depth as `vec4(vec3(1 - depth), opacity)`, unlit and fog-free, for
    /// perspective and orthographic cameras via `frag_coord().z()`.
    ///
    /// A [`RenderTarget`](crate::RenderTarget) or `LinearSrgb` canvas gets raw
    /// `1 - depth`; the default `Srgb` canvas runs the renderer's sRGB OETF and
    /// tone mapping, unlike WebGL. Written via [`output_node`](Self::output_node),
    /// so instance/batch/vertex colours do not tint it and `alpha_map`, `map` and
    /// `opacity_node` feed `alpha_test`/`alpha_hash`/`mask_node` discards only,
    /// while output alpha is always `opacity` (even when opaque; set
    /// `transparent` to blend). No `RGBA`/`RGB`/`RGDepthPacking` (use a
    /// [`DepthTexture`](crate::DepthTexture) or `HalfFloat` target).
    pub fn depth() -> Self {
        let depth = crate::nodes::tsl::frag_coord().z().one_minus();
        Self {
            output_node: Some(crate::nodes::tsl::vec4_join(vec![
                depth.to(crate::nodes::Type::Vec3),
                crate::nodes::tsl::material_opacity(),
            ])),
            fog: false,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new MeshPhongNodeMaterial( { color } )`. `NodeMaterial.lights` is true
    /// for every lit material, which is what puts the `LightsNode` flow in the
    /// fragment stage.
    pub fn phong(color: Color) -> Self {
        Self {
            kind: MaterialKind::Phong,
            color,
            lights: true,
            ..Self::default()
        }
    }

    /// `new MeshLambertNodeMaterial( { color } )`.
    ///
    /// `MeshLambertMaterial`'s own defaults over `Material`'s are all shared
    /// with the Phong ones the struct already carries, so the constructor is
    /// the Phong one under a different [`MaterialKind`].
    pub fn lambert(color: Color) -> Self {
        Self {
            kind: MaterialKind::Lambert,
            color,
            lights: true,
            ..Self::default()
        }
    }
}

impl MeshBasicNodeMaterial {
    /// `new MeshToonNodeMaterial( { color, gradientMap } )`.
    ///
    /// `MeshToonMaterial`'s defaults over `Material`'s — white, `emissive`
    /// black at intensity 1, no maps — are all ones the struct already
    /// carries, and `lights = true` is the constructor's own.
    pub fn toon(color: Color, gradient_map: Option<Texture>) -> Self {
        Self {
            kind: MaterialKind::Toon,
            color,
            gradient_map,
            lights: true,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new MeshMatcapNodeMaterial( { matcap } )` — `MeshMatcapMaterial` under
    /// `WebGPURenderer`: white, unlit, fogged, coloured by the lit-sphere
    /// image, or by a grey ramp without one.
    pub fn matcap(matcap: Option<Texture>) -> Self {
        Self {
            kind: MaterialKind::Matcap,
            matcap,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new MeshStandardNodeMaterial( { color, roughness, metalness } )`.
    pub fn standard(color: Color, roughness: f64, metalness: f64) -> Self {
        Self {
            kind: MaterialKind::Standard,
            color,
            roughness,
            metalness,
            lights: true,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }

    /// `new MeshPhysicalNodeMaterial()` — a Standard material plus
    /// `setupSpecular()`'s ior/specular block. `GLTFLoader` builds one whenever
    /// the asset declares `KHR_materials_specular` or `KHR_materials_ior`.
    pub fn physical(color: Color, roughness: f64, metalness: f64) -> Self {
        Self {
            kind: MaterialKind::Physical,
            ..Self::standard(color, roughness, metalness)
        }
    }

    /// `new ShadowNodeMaterial()` / `new ShadowMaterial()` — a transparent
    /// shadow-catcher surface that renders only the shadows it receives.
    ///
    /// Mirrors three.js' defaults: `color` black (`0x000000`), `transparent`
    /// `true`, `opacity` `1.0`, `fog` `true`, `lights` `true`. Distinct from
    /// [`shadow_material`] / [`shadow_material_for`], which build the
    /// shadow pass' internal override material for shadow casters.
    pub fn shadow() -> Self {
        Self {
            kind: MaterialKind::Shadow,
            color: Color::new(0.0, 0.0, 0.0),
            transparent: true,
            lights: true,
            refraction_ratio: 0.0,
            ..Self::default()
        }
    }
}

/// three.js' name for a `NodeMaterial` whose kind is `Phong`. The struct is
/// shared because `WebGPURenderer` treats every material as a `NodeMaterial`
/// and the renderer must hold them in one list.
pub type MeshPhongNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `Lambert`. The struct is
/// shared for the reason [`MeshPhongNodeMaterial`] is.
pub type MeshLambertNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `Toon` — see
/// [`MeshBasicNodeMaterial::toon`].
pub type MeshToonNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `Matcap` — see
/// [`MeshBasicNodeMaterial::matcap`](fn@MeshBasicNodeMaterial::matcap).
pub type MeshMatcapNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `Sprite`.
pub type SpriteNodeMaterial = MeshBasicNodeMaterial;
/// three.js' name for a `NodeMaterial` whose kind is `Points`.
pub type PointsNodeMaterial = MeshBasicNodeMaterial;
/// three.js' name for a `NodeMaterial` whose kind is `Standard` — one struct,
/// one renderer list.
pub type MeshStandardNodeMaterial = MeshBasicNodeMaterial;
/// three.js' name for a `NodeMaterial` whose kind is `Physical` — see
/// [`MeshBasicNodeMaterial::physical`].
pub type MeshPhysicalNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `Normal` — see
/// [`MeshBasicNodeMaterial::normal`].
pub type MeshNormalNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `Line2` — see
/// [`MeshBasicNodeMaterial::line2`] and [`crate::addons::lines`].
pub type Line2NodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for the `NodeMaterial` a `Line` / `LineSegments` draws with.
/// It carries no state of its own — see [`MeshBasicNodeMaterial::line`].
pub type LineBasicNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is `LineDashed` — see
/// [`MeshBasicNodeMaterial::line_dashed`].
pub type LineDashedNodeMaterial = MeshBasicNodeMaterial;

/// three.js' name for a `NodeMaterial` whose kind is
/// [`Shadow`](MaterialKind::Shadow) (`ShadowNodeMaterial` / `ShadowMaterial`,
/// a transparent shadow-catcher surface) — see
/// [`MeshBasicNodeMaterial::shadow`].
pub type ShadowNodeMaterial = MeshBasicNodeMaterial;

/// The filters and wrap modes of a 2D map, which reach the generated WGSL (see
/// [`TextureSamplerKey`]).
pub(crate) fn hash_sampler_state<H: std::hash::Hasher>(map: Option<&Texture>, state: &mut H) {
    use std::hash::Hash;
    map.map(|t| {
        let t = t.borrow();
        (t.format, t.mag_filter, t.min_filter, t.wrap_s, t.wrap_t)
    })
    .hash(state);
}

/// What [`MeshBasicNodeMaterial::texture_sampler_key`] hashes: the sampler
/// state of every texture the material holds as a property, which is what
/// `RenderObject.getMaterialCacheKey()` appends for each `value.isTexture`
/// when `renderer.backend.isWebGPUBackend`:
///
/// ```js
/// valueKey += value.mapping;
/// valueKey += value.magFilter;
/// valueKey += value.minFilter;
/// valueKey += value.wrapS;
/// valueKey += value.wrapT;
/// valueKey += value.wrapR;
/// ```
///
/// They reach the generated WGSL. `NearestFilter` on both filters makes a map
/// unfilterable (`isUnfilterable()`): bound `non-filtering`, no sampler, every
/// tap a `textureLoad`. And that `textureLoad` wraps its coordinate through
/// `generateWrapFunction()`'s `tsl_coord_<s>S_<t>T_2d`, named after the wrap
/// pair. A program built before the change is the wrong program after it
/// (issue #276).
///
/// The renderer hashes this into the dynamic half of a draw's cache key at
/// every draw, rather than having the `Texture` setters bump
/// [`version`](MeshBasicNodeMaterial::version), for three reasons. A texture
/// is a shared handle with no way back to the materials that hold it, so a
/// setter has no material to bump. It is what three does: the state is read
/// off the texture when the key is computed, never pushed into the material.
/// And a key keeps both programs: a map toggled between `Linear` and
/// `Nearest` finds each in the cache after the first time, where a version
/// bump would throw the material's programs away on every toggle.
///
/// Like three's, it covers the material's own texture properties only, not a
/// `texture()` node inside `color_node` or another graph: those are values
/// of the node, not of the material. Each property is hashed as `None` or
/// its state, so the key is positional, as three's comma-joined string is.
pub(crate) struct TextureSamplerKey<'a>(&'a MeshBasicNodeMaterial);

impl std::hash::Hash for TextureSamplerKey<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let m = self.0;
        m.env_map
            .as_ref()
            .map(|t| {
                let t = t.borrow();
                (t.mapping, t.mag_filter, t.min_filter)
            })
            .hash(state);
        for map in [
            &m.alpha_map,
            &m.map,
            &m.roughness_map,
            &m.metalness_map,
            &m.emissive_map,
            &m.gradient_map,
            &m.ao_map,
            &m.light_map,
            &m.specular_map,
            &m.bump_map,
            &m.clearcoat_map,
            &m.clearcoat_roughness_map,
            &m.normal_map,
            &m.specular_color_map,
            &m.anisotropy_map,
            &m.iridescence_map,
            &m.iridescence_thickness_map,
            &m.clearcoat_normal_map,
            &m.transmission_map,
            &m.thickness_map,
            &m.displacement_map,
            &m.matcap,
            &m.sheen_color_map,
            &m.sheen_roughness_map,
            &m.specular_intensity_map,
            &m.diffuse_roughness_map,
        ] {
            hash_sampler_state(map.as_ref(), state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::tsl::{float, fog, range_fog_factor, vec3};
    use crate::nodes::NodeBuilder;

    #[test]
    fn depth_material_defaults_and_shader() {
        let mat = MeshBasicNodeMaterial::depth();
        assert_eq!(mat.kind, MaterialKind::Basic);
        assert!(!mat.lights);
        assert!(!mat.fog);
        assert_eq!(mat.refraction_ratio, 0.0);
        assert!(mat.color_node.is_none());
        assert!(mat.output_node.is_some());
        assert!(mat.check_supported().is_ok());

        // Passing a scene fog node must emit no fog mix because `fog == false`.
        let scene_fog = fog(vec3(0.0, 0.0, 1.0), range_fog_factor(1.0, 10.0));
        let flow = setup(&mat, &SetupContext::default(), Some(&scene_fog));
        let program = NodeBuilder::new().build(&flow);

        assert!(
            program
                .fragment_wgsl
                .contains("@builtin( position ) fragCoord"),
            "fragment shader should read @builtin(position):\n{}",
            program.fragment_wgsl
        );
        assert!(
            program.fragment_wgsl.contains("( 1.0 - fragCoord.z )"),
            "fragment shader should invert fragCoord.z:\n{}",
            program.fragment_wgsl
        );
        assert!(
            !program.fragment_wgsl.contains("mix("),
            "depth material must ignore scene fog:\n{}",
            program.fragment_wgsl
        );

        // `alpha_test`, `alpha_hash` and `mask_node` still discard with `output_node`.
        for (label, configure) in [
            (
                "alpha_test",
                (|m: &mut MeshBasicNodeMaterial| m.alpha_test = 0.5) as fn(&mut _),
            ),
            ("alpha_hash", |m: &mut MeshBasicNodeMaterial| {
                m.alpha_hash = true;
            }),
            ("mask_node", |m: &mut MeshBasicNodeMaterial| {
                m.mask_node = Some(float(0.0).greater_than(float(0.5)));
            }),
        ] {
            let mut m = MeshBasicNodeMaterial::depth();
            configure(&mut m);
            let p = NodeBuilder::new().build(&setup(&m, &SetupContext::default(), None));
            assert!(
                p.fragment_wgsl.contains("discard;"),
                "{label} must still emit discard:\n{}",
                p.fragment_wgsl
            );
        }
    }
}
