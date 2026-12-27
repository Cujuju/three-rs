//! Port of `three.js/examples/jsm/tsl/display/SSRNode.js` at r188 —
//! screen-space reflections, for a perspective camera, in both of three's
//! modes:
//!
//! - the default, "blur" SSR: one mirror ray per pixel, and roughness
//!   approximated afterwards by a chain of box-blurred mips;
//! - `stochastic: true`, meant to be denoised: a ray per pixel sampled from
//!   the GGX lobe with animated noise. The result is noisy
//!   ([`RecurrentDenoiseNode`](super::RecurrentDenoiseNode) cleans it), a
//!   second attachment carries the world-space length of the reflected ray,
//!   and there are no blur passes.
//!
//! **What the result is.** The effect runs between a pre-pass and the beauty
//! pass, and traces a [`reprojected_beauty`](super::reprojected_beauty()): the
//! previous frame's colour, moved to where it is now. Its output is the
//! reflected radiance, premultiplied by its coverage in alpha, with no BRDF
//! in it. A material takes it through
//! [`PassNode::set_context_indirect_specular`](crate::renderer::PassNode::set_context_indirect_specular),
//! which gives what a ray missed back to the environment.
//!
//! The march runs in uv and projected depth, where a view-space ray is a
//! straight line, through [`trace_linear`](super::trace_linear()).
//!
//! Up to three quads per frame, all at the drawing buffer's size times
//! `resolutionScale`:
//!
//! 1. `SSRNode.SSR` marches the reflected ray. With `stochastic` this is the
//!    only quad.
//! 2. without `stochastic` and once something reads the blurred result,
//!    `SSRNode.Copy` into mip 0 of the blur target, unblurred;
//! 3. and then `SSRNode.Blur` into mips 1–4, a [`box_blur`](super::box_blur)
//!    of the SSR target whose tap spacing is the mip index.
//!
//! [`SsrNode::blurred_texture_node`] reads the blur target at a level picked
//! by a roughness (`r² · 4`).
//!
//! **Compile-time switches.** `binaryRefine`, `stepExponent` and
//! `reflectNonMetals` are baked into the SSR material, and three's setters
//! rebuild it (`_buildSSRMaterial()`). The port builds the material in
//! [`SsrNode::new`] rather than in a lazy `setup()`.
//!
//! **Order within a frame.** Three's `setup()` builds the colour, depth and
//! normal nodes before itself, so the pre-pass is earlier in the frame's
//! update-before list. The port asks for the depth's pass explicitly at the
//! top of `update_before()`; the frame guard makes the pass's own later reach
//! a no-op. The beauty pass is not asked for: it reads this node.
//!
//! Not ported: an orthographic camera and a logarithmic depth buffer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::cameras::{PerspectiveCamera, RenderCamera};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, Matrix4};
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::{FnDef, Lazy, SettableValue, StructLayout, StructMember, Type};
use crate::nodes::tsl::{
    bind_analytic_noise, block, call, cross, discard, distance, dot, float,
    get_screen_position_and_depth, get_specular_dominant_factor, get_view_position,
    ggx_reflection_sample, if_then, int, is_background_depth, length, luminance, max, mix,
    output_struct, pass_depth_texture_uv, reflect, sample, shader_fn, struct_get, struct_new,
    struct_type, texture, texture_level, texture_sample, texture_size, texture_uv, to_const,
    to_var, uniform_settable, uv, vec2_join, vec3_join, vec4, vec4_join, SampleNode,
    ENV_RAY_LENGTH,
};
use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType, TextureSource};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{DepthTexture, MinFilter, Texture, TextureFilter, TextureType};

use super::box_blur::{box_blur_with, BoxBlurOptions};
use super::trace_linear::{trace_linear, TraceLinearOptions, TraceReads, TraceSample};

/// `blurRenderTarget.texture.mipmaps.push( {}, {}, {}, {}, {} )`: the blur
/// chain's levels, the first an unblurred copy.
const BLUR_MIPS: u32 = 5;

/// `MAX_STEPS`: the stochastic march's step count at `quality = 1`.
const MAX_STEPS: f64 = 64.0;

/// A source read at any uv: `node.sample( uv )`, the way three's `sample( (
/// uv ) => … )` node answers both its own default-uv read and a march's
/// `normalNode.sample( uvS )`.
pub type SampleFn = Rc<dyn Fn(NodeRef) -> NodeRef>;

/// `SSRNodeOptions`. [`SsrOptions::new`] is `{}`, every option at three's
/// default; the `with_*` methods set them.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct SsrOptions {
    /// `options.stochastic` — GGX-sampled rays instead of one mirror ray and
    /// a blur chain. False by default.
    pub stochastic: bool,
    /// `options.metalnessNode` — per-pixel metalness. Without `stochastic`
    /// and `reflect_non_metals`, a pixel at or below zero is discarded, so
    /// those need one.
    pub metalness: Option<NodeRef>,
    /// `options.roughnessNode` — per-pixel roughness, which picks
    /// [`SsrNode::node`]'s blur level, or with `stochastic` shapes the GGX
    /// lobe (`None` is then roughness 0).
    pub roughness: Option<NodeRef>,
    /// `options.reflectNonMetals` — without `stochastic`, also reflect
    /// surfaces whose metalness is zero. False by default.
    pub reflect_non_metals: bool,
    /// `options.binaryRefine` — bisect a hit between the last two march
    /// steps, eight times. False by default.
    pub binary_refine: bool,
}

impl SsrOptions {
    /// `{}`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `{ stochastic }`.
    pub fn with_stochastic(mut self, stochastic: bool) -> Self {
        self.stochastic = stochastic;
        self
    }

    /// `{ metalnessNode }`.
    pub fn with_metalness(mut self, metalness: impl Into<NodeRef>) -> Self {
        self.metalness = Some(metalness.into());
        self
    }

    /// `{ roughnessNode }`.
    pub fn with_roughness(mut self, roughness: impl Into<NodeRef>) -> Self {
        self.roughness = Some(roughness.into());
        self
    }

    /// `{ reflectNonMetals }`.
    pub fn with_reflect_non_metals(mut self, reflect_non_metals: bool) -> Self {
        self.reflect_non_metals = reflect_non_metals;
        self
    }

    /// `{ binaryRefine }`.
    pub fn with_binary_refine(mut self, binary_refine: bool) -> Self {
        self.binary_refine = binary_refine;
        self
    }
}

/// `ssr( colorNode, depthNode, normalNode, options )`.
///
/// `color` is the beauty the rays gather, its alpha how much of it is valid
/// — a [`reprojected_beauty`](super::reprojected_beauty()). `depth` is the
/// pre-pass's depth texture and `normal` its unit view-space normal at a uv.
/// `camera` is three's `options.camera`, the pre-pass's.
pub fn ssr(
    color: &SampleNode,
    depth: &DepthTexture,
    normal: &SampleNode,
    options: SsrOptions,
    camera: Rc<RefCell<PerspectiveCamera>>,
) -> SsrNode {
    SsrNode::new(color, depth, normal, options, camera)
}

/// `SSRNode` — see the module docs.
pub struct SsrNode(Rc<SsrState>);

/// The uniforms `SSRNode` exposes as properties.
struct Params {
    max_distance: SettableValue,
    thickness: SettableValue,
    intensity: SettableValue,
    max_luminance: SettableValue,
    quality: SettableValue,
    mirror_bias: SettableValue,
    screen_edge_fade: SettableValue,
}

/// The camera uniforms `updateBefore()` (and, in three, the uniforms'
/// object references) keep current, and the per-frame noise index.
struct CameraUniforms {
    projection: SettableValue,
    projection_inverse: SettableValue,
    world: SettableValue,
    near: SettableValue,
    resolution: SettableValue,
    /// `_noiseIndex`.
    noise_index: SettableValue,
}

/// The uniform nodes the SSR material reads, kept so a rebuild reads the
/// same uniforms.
#[derive(Clone)]
struct UniformNodes {
    max_distance: NodeRef,
    thickness: NodeRef,
    intensity: NodeRef,
    max_luminance: NodeRef,
    quality: NodeRef,
    mirror_bias: NodeRef,
    screen_edge_fade: NodeRef,
    projection: NodeRef,
    projection_inverse: NodeRef,
    world: NodeRef,
    near: NodeRef,
    resolution: NodeRef,
    noise_index: NodeRef,
}

/// The constructor's options and the compile-time properties: what
/// `_buildSSRMaterial()` reads.
struct Switches {
    stochastic: bool,
    reflect_non_metals: Cell<bool>,
    binary_refine: Cell<bool>,
    step_exponent: Cell<f64>,
}

/// The node's state, shared with the renderer's update-before registry.
pub(crate) struct SsrState {
    /// `this.colorNode`.
    color: SampleNode,
    /// `this.depthNode`'s texture, whose pass is the pre-pass.
    depth: DepthTexture,
    /// `this.normalNode`.
    normal: SampleNode,
    /// `this.metalnessNode`.
    metalness: Option<NodeRef>,
    /// `this.roughnessNode`.
    roughness: Option<NodeRef>,
    /// `this.camera`.
    camera: Rc<RefCell<PerspectiveCamera>>,
    /// `this._ssrRenderTarget`.
    ssr_target: RenderTarget,
    /// `this._blurRenderTarget`, with [`BLUR_MIPS`] levels.
    blur_target: RenderTarget,
    /// `_quadMesh` with `this._ssrMaterial`, rebuilt by the compile-time
    /// setters.
    ssr_quad: RefCell<QuadMesh>,
    /// `_quadMesh` with `this._copyMaterial`.
    copy_quad: QuadMesh,
    /// `_quadMesh` with `this._blurMaterial`. Rebuilt by
    /// [`SsrNode::set_blur_quality`], as three's `_buildBlurMaterial()` does.
    blur_quad: RefCell<QuadMesh>,
    /// `this._blurQuality`.
    blur_quality: Cell<u32>,
    /// `this._blurSpread`.
    blur_spread: (NodeRef, SettableValue),
    /// `this._blurEnabled` — whether the blur passes run: once a blurred
    /// texture node has been made.
    blur_enabled: Cell<bool>,
    /// `this.resolutionScale`.
    resolution_scale: Cell<f64>,
    params: Params,
    camera_uniforms: CameraUniforms,
    uniforms: UniformNodes,
    switches: Switches,
    /// `this.getTextureNode()`.
    node: NodeRef,
}

fn mat4_values(m: &Matrix4) -> Vec<f64> {
    m.elements.to_vec()
}

impl SsrNode {
    /// `new SSRNode( colorNode, depthNode, normalNode, options )`, with the
    /// materials `setup()` gives it.
    pub fn new(
        color: &SampleNode,
        depth: &DepthTexture,
        normal: &SampleNode,
        options: SsrOptions,
        camera: Rc<RefCell<PerspectiveCamera>>,
    ) -> Self {
        // `new RenderTarget( 1, 1, { depthBuffer: false, type: HalfFloatType } )`.
        let ssr_target = RenderTarget::new_with_options(
            1,
            1,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: 0,
                depth_buffer: false,
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
            },
        )
        .expect("three-rs: the SSR target is a colour type");
        ssr_target.set_texture_name(0, "Reflections");
        // `{ …, count: 2 }`, the second texture `RedFormat`.
        if options.stochastic {
            ssr_target.set_count(2);
            ssr_target.set_texture_name(1, "HitDistance");
            let hit_distance = &ssr_target.textures()[1];
            hit_distance.set_format(wgpu::TextureFormat::R16Float);
            hit_distance.clear_gpu();
        }
        // `{ …, minFilter: LinearMipmapLinearFilter, magFilter: LinearFilter }`
        // and five `mipmaps` entries: the levels exist, and are filled by the
        // blur passes rather than generated.
        let blur_target = RenderTarget::new_with_options(
            1,
            1,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: 0,
                depth_buffer: false,
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
            },
        )
        .expect("three-rs: the SSR blur target is a colour type");
        blur_target
            .texture()
            .set_min_filter(MinFilter::LinearMipmapLinear);
        blur_target.set_mip_level_count(BLUR_MIPS);

        let (max_distance, max_distance_value) = uniform_settable(Type::F32, vec![1.0]);
        let (thickness, thickness_value) = uniform_settable(Type::F32, vec![0.1]);
        let (intensity, intensity_value) = uniform_settable(Type::F32, vec![1.0]);
        let (max_luminance, max_luminance_value) = uniform_settable(Type::F32, vec![10.0]);
        let (quality, quality_value) = uniform_settable(Type::F32, vec![0.5]);
        let (mirror_bias, mirror_bias_value) = uniform_settable(Type::F32, vec![0.0]);
        let (screen_edge_fade, screen_edge_fade_value) = uniform_settable(Type::F32, vec![0.2]);
        let identity = mat4_values(&Matrix4::identity());
        let (projection, projection_value) = uniform_settable(Type::Mat4, identity.clone());
        let (projection_inverse, projection_inverse_value) =
            uniform_settable(Type::Mat4, identity.clone());
        let (world, world_value) = uniform_settable(Type::Mat4, identity);
        let (near, near_value) = uniform_settable(Type::F32, vec![camera.borrow().near]);
        let (resolution, resolution_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
        let (noise_index, noise_index_value) = uniform_settable(Type::F32, vec![0.0]);

        let ssr_texture = ssr_target.texture();

        // `this._copyMaterial.fragmentNode = texture( this._ssrRenderTarget.texture )`.
        let mut copy_material = MeshBasicNodeMaterial::new();
        copy_material.name = "SSRNode.Copy";
        copy_material.fragment_node = Some(texture(&ssr_texture));

        let blur_spread = uniform_settable(Type::F32, vec![1.0]);
        // `this._blurQuality = 2`.
        let blur_quality = 2;
        let blur_material = blur_material(&ssr_texture, blur_quality, blur_spread.0.clone());

        // `getTextureNode()`: the blurred reflection when there is a
        // roughness to blur it by, or the SSR target.
        let blur_enabled = !options.stochastic && options.roughness.is_some();
        let node = match &options.roughness {
            Some(roughness) if blur_enabled => {
                blurred_sample(&blur_target.texture(), roughness.clone(), uv())
            }
            _ => texture_uv(&ssr_texture, uv()),
        };

        let state = Rc::new(SsrState {
            color: color.clone(),
            depth: depth.clone(),
            normal: normal.clone(),
            metalness: options.metalness,
            roughness: options.roughness,
            camera,
            ssr_target,
            blur_target,
            ssr_quad: RefCell::new(QuadMesh::new(MeshBasicNodeMaterial::new())),
            copy_quad: QuadMesh::new(copy_material),
            blur_quad: RefCell::new(QuadMesh::new(blur_material)),
            blur_quality: Cell::new(blur_quality),
            blur_spread,
            blur_enabled: Cell::new(blur_enabled),
            resolution_scale: Cell::new(1.0),
            params: Params {
                max_distance: max_distance_value,
                thickness: thickness_value,
                intensity: intensity_value,
                max_luminance: max_luminance_value,
                quality: quality_value,
                mirror_bias: mirror_bias_value,
                screen_edge_fade: screen_edge_fade_value,
            },
            camera_uniforms: CameraUniforms {
                projection: projection_value,
                projection_inverse: projection_inverse_value,
                world: world_value,
                near: near_value,
                resolution: resolution_value,
                noise_index: noise_index_value,
            },
            uniforms: UniformNodes {
                max_distance,
                thickness,
                intensity,
                max_luminance,
                quality,
                mirror_bias,
                screen_edge_fade,
                projection,
                projection_inverse,
                world,
                near,
                resolution,
                noise_index,
            },
            switches: Switches {
                stochastic: options.stochastic,
                reflect_non_metals: Cell::new(options.reflect_non_metals),
                binary_refine: Cell::new(options.binary_refine),
                step_exponent: Cell::new(2.0),
            },
            node,
        });
        // `setup()`'s `_buildSSRMaterial()`.
        state.rebuild();
        // `passTexture( this, … )` for every texture: whichever one a
        // material samples, this node fills it first.
        for texture in state.ssr_target.textures() {
            register_texture_update(texture.id(), &state);
        }
        register_texture_update(state.blur_target.texture().id(), &state);
        Self(state)
    }

    /// `ssrNode.getTextureNode()`: without `stochastic` and with a roughness
    /// node the reflection blurred by it, or else the raw SSR target, at the
    /// quad's uv. The reflected radiance, premultiplied by the coverage in
    /// alpha.
    pub fn node(&self) -> NodeRef {
        self.0.node.clone()
    }

    /// `ssrNode.getTextureNode().sample( uv )` — [`node`](Self::node) at
    /// another uv, such as `screenUV` in a material of the beauty pass.
    pub fn sample(&self, uv: NodeRef) -> NodeRef {
        match &self.0.roughness {
            Some(roughness) if !self.stochastic() => {
                blurred_sample(&self.0.blur_target.texture(), roughness.clone(), uv)
            }
            _ => texture_uv(&self.0.ssr_target.texture(), uv),
        }
    }

    /// `ssrNode.getBlurredTextureNode( roughness )` — the reflection from the
    /// blur chain, at the level `roughness` picks. The blur passes run from
    /// here on. For the non-stochastic mode.
    pub fn blurred_texture_node(&self, roughness: impl Into<NodeRef>) -> SampleNode {
        self.0.blur_enabled.set(true);
        let texture = self.0.blur_target.texture();
        let roughness = roughness.into();
        sample(move |uv| blurred_sample(&texture, roughness.clone(), uv))
    }

    /// `ssrNode.getHitDistanceNode()` — with `stochastic`, the world-space
    /// length of the reflected ray times the specular dominant factor, or
    /// [`ENV_RAY_LENGTH`] where it missed. `None` without.
    pub fn hit_distance_node(&self) -> Option<NodeRef> {
        self.hit_distance_texture()
            .map(|texture| texture_uv(&texture, uv()))
    }

    /// The texture [`hit_distance_node`](Self::hit_distance_node) reads.
    pub fn hit_distance_texture(&self) -> Option<Texture> {
        self.0.ssr_target.textures().get(1).cloned()
    }

    /// `ssrNode.getRenderTarget()` — the SSR target: the reflection, and with
    /// `stochastic` the hit distance as its second texture.
    pub fn render_target(&self) -> RenderTarget {
        self.0.ssr_target.clone()
    }

    /// `ssrNode.stochastic`.
    pub fn stochastic(&self) -> bool {
        self.0.switches.stochastic
    }

    /// `ssrNode.maxDistance.value` — how far a reflection may reach, in
    /// world units. 1 by default.
    pub fn max_distance(&self) -> &SettableValue {
        &self.0.params.max_distance
    }

    /// `ssrNode.thickness.value` — how thick the depth buffer's surfaces are
    /// taken to be, in world units. 0.1 by default.
    pub fn thickness(&self) -> &SettableValue {
        &self.0.params.thickness
    }

    /// `ssrNode.intensity.value`. 1 by default.
    pub fn intensity(&self) -> &SettableValue {
        &self.0.params.intensity
    }

    /// `ssrNode.maxLuminance.value` — the luminance a reflection is clamped
    /// to, against fireflies. 10 by default.
    pub fn max_luminance(&self) -> &SettableValue {
        &self.0.params.max_luminance
    }

    /// `ssrNode.quality.value`, in [0, 1] — the fraction of the ray's
    /// screen-space pixels that are tested, or with `stochastic` the fraction
    /// of 64 steps taken. 0.5 by default.
    pub fn quality(&self) -> &SettableValue {
        &self.0.params.quality
    }

    /// `ssrNode.mirrorBias.value`, in [0, 1] — with `stochastic`, how far the
    /// GGX samples are pulled toward the mirror direction: less noise, more bias. 0 by
    /// default.
    pub fn mirror_bias(&self) -> &SettableValue {
        &self.0.params.mirror_bias
    }

    /// `ssrNode.screenEdgeFade.value` — with `stochastic`, the width (in uv)
    /// of the band at the screen's edges where a hit fades out. 0.2 by
    /// default.
    pub fn screen_edge_fade(&self) -> &SettableValue {
        &self.0.params.screen_edge_fade
    }

    /// `ssrNode.resolutionScale` — the targets' size as a fraction of the
    /// drawing buffer's. 1 by default.
    pub fn resolution_scale(&self) -> f64 {
        self.0.resolution_scale.get()
    }

    /// `ssrNode.resolutionScale = value`.
    pub fn set_resolution_scale(&self, value: f64) {
        self.0.resolution_scale.set(value);
    }

    /// `ssrNode.stepExponent` — with `stochastic`, the exponent of the
    /// march's `( i / steps ) ^ e` step spacing. 2 by default.
    pub fn step_exponent(&self) -> f64 {
        self.0.switches.step_exponent.get()
    }

    /// `ssrNode.stepExponent = value`: baked into the shader, so a change
    /// rebuilds the SSR material.
    pub fn set_step_exponent(&self, value: f64) {
        if value != self.0.switches.step_exponent.get() {
            self.0.switches.step_exponent.set(value);
            self.0.rebuild();
        }
    }

    /// `ssrNode.binaryRefine`.
    pub fn binary_refine(&self) -> bool {
        self.0.switches.binary_refine.get()
    }

    /// `ssrNode.binaryRefine = value`: baked into the shader, so a change
    /// rebuilds the SSR material.
    pub fn set_binary_refine(&self, value: bool) {
        if value != self.0.switches.binary_refine.get() {
            self.0.switches.binary_refine.set(value);
            self.0.rebuild();
        }
    }

    /// `ssrNode.reflectNonMetals`.
    pub fn reflect_non_metals(&self) -> bool {
        self.0.switches.reflect_non_metals.get()
    }

    /// `ssrNode.reflectNonMetals = value`: baked into the shader, so a
    /// change rebuilds the SSR material.
    pub fn set_reflect_non_metals(&self, value: bool) {
        if value != self.0.switches.reflect_non_metals.get() {
            self.0.switches.reflect_non_metals.set(value);
            self.0.rebuild();
        }
    }

    /// `ssrNode.blurQuality` — the box blur's half-width in taps.
    pub fn blur_quality(&self) -> u32 {
        self.0.blur_quality.get()
    }

    /// `ssrNode.blurQuality = value`: the size is baked into the blur's node
    /// tree, so a change rebuilds the material (`_buildBlurMaterial()`), and
    /// the same value is a no-op.
    pub fn set_blur_quality(&self, value: u32) {
        if value == self.0.blur_quality.get() {
            return;
        }
        self.0.blur_quality.set(value);
        let material = blur_material(
            &self.0.ssr_target.texture(),
            value,
            self.0.blur_spread.0.clone(),
        );
        self.0.blur_quad.borrow_mut().material = material;
    }

    /// The `SSRNode.SSR` quad material, as of the last rebuild, for
    /// `examples/dump_wgsl.rs` and the dump gate.
    #[doc(hidden)]
    pub fn quad_material(&self) -> MeshBasicNodeMaterial {
        self.0.ssr_quad.borrow().material.clone()
    }

    /// The `SSRNode.Copy` quad material.
    #[doc(hidden)]
    pub fn copy_material(&self) -> &MeshBasicNodeMaterial {
        &self.0.copy_quad.material
    }

    /// The `SSRNode.Blur` quad material, as of the current blur quality.
    #[doc(hidden)]
    pub fn blur_material(&self) -> MeshBasicNodeMaterial {
        self.0.blur_quad.borrow().material.clone()
    }
}

/// `passTexture( this, blurTarget.texture ).level( roughness² · mips )` at
/// `uv`.
fn blurred_sample(blur_texture: &Texture, roughness: NodeRef, uv: NodeRef) -> NodeRef {
    let mips = f64::from(BLUR_MIPS - 1);
    let level = roughness.mul(roughness.clone()).mul(mips).clamp(0.0, mips);
    texture_level(blur_texture, uv, level)
}

/// `_buildBlurMaterial()`: `boxBlur( texture( ssrTarget.texture ), { size:
/// blurQuality, separation: _blurSpread } )`. The blur reads the texture
/// through `texture()`, so each tap is a `.sample()` with its own uv matrix.
fn blur_material(ssr_texture: &Texture, size: u32, spread: NodeRef) -> MeshBasicNodeMaterial {
    let tap_texture = ssr_texture.clone();
    let fragment = box_blur_with(
        ssr_texture,
        BoxBlurOptions {
            size: float(size as f64),
            separation: spread,
            premultiplied_alpha: false,
        },
        &move |coord| texture_sample(&tap_texture, coord),
    );
    let mut material = MeshBasicNodeMaterial::new();
    material.name = "SSRNode.Blur";
    material.fragment_node = Some(fragment);
    material
}

impl SsrState {
    /// `SSRNode.setSize( width, height )`.
    fn set_size(&self, width: u32, height: u32) {
        let scale = self.resolution_scale.get();
        let scaled = |size: u32| ((scale * f64::from(size)).round() as u32).max(1);
        let (width, height) = (scaled(width), scaled(height));
        self.camera_uniforms
            .resolution
            .set(vec![width as f64, height as f64]);
        self.ssr_target.set_size(width, height);
        self.blur_target.set_size(width, height);
        // A full chain at this size is `floor(log2(max(w, h))) + 1` levels;
        // asking WebGPU for more than that fails texture creation, so a window
        // under 16 pixels on its long side gets fewer than [`BLUR_MIPS`].
        let full_chain = width.max(height).max(1).ilog2() + 1;
        self.blur_target
            .set_mip_level_count(BLUR_MIPS.min(full_chain));
    }

    /// `_buildSSRMaterial()`: the `ssr` `Fn()` as of the current switches,
    /// into the SSR quad's material.
    fn rebuild(&self) {
        let fragment = self.ssr_fragment();
        let mut material = MeshBasicNodeMaterial::new();
        material.name = "SSRNode.SSR";
        material.fragment_node = Some(fragment);
        self.ssr_quad.borrow_mut().material = material;
    }
}

impl NodeUpdate for SsrState {
    /// `this.updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// `SSRNode.updateBefore( frame )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        // The pre-pass first, without the contexts of the pass this node is
        // asked for from — see the module docs and `GtaoNode`'s.
        if let Some(pass) = crate::nodes::frame::texture_update(self.depth.id()) {
            let mut renderer = renderer.save_state();
            renderer.context_ao = None;
            renderer.context_shadow = None;
            renderer.context_indirect_specular = None;
            renderer.context_indirect_diffuse = None;
            renderer.update_before_node(&pass);
        }

        {
            // `_cameraWorldMatrix.value.copy( camera.matrixWorld )` and the
            // values three's object-referencing uniforms read at render time.
            let camera = self.camera.borrow();
            let u = &self.camera_uniforms;
            u.world
                .set(mat4_values(&RenderCamera::matrix_world(&*camera)));
            u.projection.set(mat4_values(&camera.projection_matrix));
            u.projection_inverse
                .set(mat4_values(&camera.projection_matrix_inverse));
            u.near.set(vec![camera.near]);
        }

        // `_rendererState = RendererUtils.resetRendererState( renderer, … )`.
        let mut renderer = renderer.reset_state();

        let (width, height) = renderer.drawing_buffer_size();
        self.set_size(width, height);

        // `this._noiseIndex.value = ( this._noiseIndex.value + 1 ) % 0x7fffffff`.
        let noise_index = self.camera_uniforms.noise_index.get()[0];
        self.camera_uniforms
            .noise_index
            .set(vec![(noise_index + 1.0) % 2_147_483_647.0]);

        // clear
        renderer.set_mrt(None);
        renderer.set_clear_color(Color::new(0.0, 0.0, 0.0), 0.0);

        // ssr
        renderer.set_render_target(Some(self.ssr_target.clone()));
        renderer.render_quad(&self.ssr_quad.borrow());

        // blur: mip 0 is the unblurred copy, every level after it spreads
        // the taps one texel further.
        if self.blur_enabled.get() {
            for i in 0..self.blur_target.mip_level_count() {
                self.blur_spread.1.set(vec![i as f64]);
                renderer.set_render_target_level(Some(self.blur_target.clone()), i);
                if i == 0 {
                    renderer.render_quad(&self.copy_quad);
                } else {
                    renderer.render_quad(&self.blur_quad.borrow());
                }
            }
        }

        // `RendererUtils.restoreRendererState( renderer, _rendererState )`.
        drop(renderer);
        true
    }
}

/// `pointToLineDistance( point, linePointA, linePointB )`.
/// <https://mathworld.wolfram.com/Point-LineDistance3-Dimensional.html>
fn point_to_line_distance(point: NodeRef, a: NodeRef, b: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                None,
                vec![
                    ("point", Type::Vec3),
                    ("linePointA", Type::Vec3),
                    ("linePointB", Type::Vec3),
                ],
                Type::F32,
                |args| {
                    let (point, a, b) = (&args[0], &args[1], &args[2]);
                    length(cross(point.sub(a.clone()), point.sub(b.clone())))
                        .div(length(b.sub(a.clone())))
                },
            )
        })
    });
    call(&def, vec![point, a, b])
}

/// `pointPlaneDistance( point, planePoint, planeNormal )`: `planeNormal` is
/// already normalized, so the denominator is 1.
/// <https://mathworld.wolfram.com/Point-PlaneDistance.html>
fn point_plane_distance(point: NodeRef, plane_point: NodeRef, plane_normal: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                None,
                vec![
                    ("point", Type::Vec3),
                    ("planePoint", Type::Vec3),
                    ("planeNormal", Type::Vec3),
                ],
                Type::F32,
                |args| {
                    let (point, plane_point, n) = (&args[0], &args[1], &args[2]);
                    let along =
                        |p: &NodeRef| n.x().mul(p.x()).add(n.y().mul(p.y())).add(n.z().mul(p.z()));
                    let d = to_var(None, along(plane_point).negate());
                    block(vec![d.clone()], along(point).add(d))
                },
            )
        })
    });
    call(&def, vec![point, plane_point, plane_normal])
}

/// `computeScreenBorderFactor( uvCoord, borderWidth )` — 1 inside the
/// screen, easing to 0 over `borderWidth` (in uv) at the nearest edge. A
/// `Fn` with a layout, so a real `fn` in the module.
fn compute_screen_border_factor(uv_coord: NodeRef, border_width: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                Some("computeScreenBorderFactor"),
                vec![("uvCoord", Type::Vec2), ("borderWidth", Type::F32)],
                Type::F32,
                |args| {
                    let (uv_coord, border_width) = (&args[0], &args[1]);
                    let border = border_width.max(1e-4);
                    // Distance to the nearest screen edge — uniform falloff
                    // at corners.
                    let edge_dist = uv_coord
                        .x()
                        .min(float(1.0).sub(uv_coord.x()))
                        .min(uv_coord.y().min(float(1.0).sub(uv_coord.y())));
                    // Two smoothsteps for a softer ease-in-out than one ramp.
                    let t = edge_dist.smoothstep(float(0.0), border);
                    t.smoothstep(float(0.0), float(1.0)).pow(0.125)
                },
            )
        })
    });
    call(&def, vec![uv_coord, border_width])
}

/// `struct( { color: 'vec4', hitDistance: 'float' } )`, the stochastic
/// path's result.
fn outputs_struct() -> Rc<StructLayout> {
    thread_local! { static CELL: Lazy<Rc<StructLayout>> = const { Lazy::new() }; }
    CELL.with(|cell| {
        cell.get(|| {
            struct_type(
                "StructType0",
                vec![
                    StructMember::new("color", Type::Vec4),
                    StructMember::new("hitDistance", Type::F32),
                ],
            )
        })
    })
}

/// The pixel being shaded: what the `ssr` `Fn()` reads before it marches.
struct Surface {
    uv_pos: NodeRef,
    depth: NodeRef,
    view_position: NodeRef,
    /// Stochastic only.
    world_position: Option<NodeRef>,
    view_normal: NodeRef,
    view_incident_dir: NodeRef,
    /// `viewReflectDir`.
    view_reflect_dir: NodeRef,
    /// What only the stochastic path has.
    stochastic: Option<Stochastic>,
}

/// The stochastic path's parts of a [`Surface`].
struct Stochastic {
    /// `sampleMarchNoise( uvNode, this._noiseIndex )`.
    noise: NodeRef,
    /// `this.screenEdgeFade.mul( glossiness )`.
    hit_border_width: NodeRef,
    /// `getSpecularDominantFactor( N·V, roughness )`.
    spec_dominant_factor: NodeRef,
}

/// The ray in uv and projected depth, clipped to the screen, and its steps.
struct Ray {
    d1_view_position: NodeRef,
    origin: NodeRef,
    end: NodeRef,
    /// Stochastic only.
    ray_len: Option<NodeRef>,
    total_step: NodeRef,
    uv_pixel_step_x: NodeRef,
}

/// The vars the shaded hit is left in.
struct Output {
    output: NodeRef,
    /// `hitDistance` and `hit`. The mirror path has no `hitDistance` and
    /// reads its `hit` nowhere, so neither is declared there.
    stochastic: Option<(NodeRef, NodeRef)>,
}

impl SsrState {
    /// `SSRNode.setup()`'s `ssr` `Fn()` — the `SSRNode.SSR` material's
    /// `fragmentNode` — for a perspective camera, as of the compile-time
    /// switches.
    #[inline(never)]
    fn ssr_fragment(&self) -> NodeRef {
        let u = &self.uniforms;
        let mut statements = Vec::new();
        let surface = self.ssr_surface(&mut statements);
        let ray = self.ssr_ray(&surface, &mut statements);

        let output = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
        statements.push(output.clone());
        let stochastic = surface.stochastic.as_ref().map(|_| {
            let hit_distance = to_var(None, float(0.0));
            let hit = to_var(None, float(0.0));
            statements.extend([hit_distance.clone(), hit.clone()]);
            (hit_distance, hit)
        });
        let out = Output { output, stochastic };

        self.ssr_march(&surface, &ray, &out, &mut statements);

        // A miss leaves the output empty, so the material's environment
        // fills it.
        if let Some((hit_distance, hit)) = &out.stochastic {
            statements.push(if_then(
                hit.equal(0.0),
                vec![hit_distance.assign(ENV_RAY_LENGTH)],
            ));
        }

        let output = &out.output;
        let lum = to_var(None, luminance(output.rgb()).max(1e-4));
        statements.extend([
            lum.clone(),
            output.rgb().mul_assign(u.max_luminance.div(lum).min(1.0)),
            // Scale the reflection colour by the user-controlled intensity.
            output.rgb().mul_assign(u.intensity.clone()),
            output.a().mul_assign(u.intensity.clone()),
        ]);

        let color = output.max(0.0);
        match out.stochastic {
            None => block(statements, color),
            Some((hit_distance, _)) => {
                let layout = outputs_struct();
                let result = to_var(None, struct_new(&layout, vec![color, hit_distance]));
                let color = struct_get(&result, &layout, "color");
                let hit_distance = struct_get(&result, &layout, "hitDistance");
                statements.push(result);
                // The struct is the top node; the body runs with its first
                // member, ahead of both `output.mN` writes.
                output_struct(vec![block(statements, color), hit_distance])
            }
        }
    }

    /// The `ssr` `Fn()` up to the reflected direction: the pixel's depth
    /// (background discarded), position, normal and incident direction,
    /// non-metals discarded without `stochastic` or `reflectNonMetals`, and
    /// the mirror direction or a GGX sample.
    #[inline(never)]
    fn ssr_surface(&self, statements: &mut Vec<NodeRef>) -> Surface {
        let u = &self.uniforms;
        let stochastic = self.switches.stochastic;
        let noise = stochastic.then(|| {
            let noise = to_var(
                None,
                bind_analytic_noise(u.resolution.clone(), 47)(uv(), u.noise_index.clone()),
            );
            statements.push(noise.clone());
            noise
        });

        // Reconstruct at the depth texel centre.
        let depth_size = to_const(
            None,
            texture_size(TextureSource::Depth(self.depth.clone()), int(0)).to(Type::Vec2),
        );
        let uv_pos = to_var(
            None,
            uv().mul(depth_size.clone())
                .floor()
                .add(0.5)
                .div(depth_size.clone()),
        );
        let depth = to_var(None, pass_depth_texture_uv(&self.depth, uv_pos.clone()));
        let view_position = to_var(
            None,
            get_view_position(uv_pos.clone(), depth.clone(), u.projection_inverse.clone()),
        );
        statements.extend([
            depth_size,
            uv_pos.clone(),
            depth.clone(),
            // Skip background pixels (cleared far-plane depth); the target is
            // cleared each frame.
            if_then(is_background_depth(depth.clone()), vec![discard()]),
            view_position.clone(),
        ]);
        let world_position = stochastic.then(|| {
            let world_position = to_var(
                None,
                u.world
                    .mul(vec4_join(vec![view_position.clone(), float(1.0)]))
                    .xyz(),
            );
            statements.push(world_position.clone());
            world_position
        });
        let view_normal = to_var(None, self.normal.node().rgb());
        let view_incident_dir = to_var(None, view_position.normalize());
        statements.extend([view_normal.clone(), view_incident_dir.clone()]);

        let Some(noise) = noise else {
            if !self.switches.reflect_non_metals.get() {
                let metalness = self.metalness.clone().expect(
                    "three-rs: SSR needs a metalness node, `stochastic` or `reflect_non_metals`",
                );
                statements.push(if_then(metalness.less_than_equal(0.0), vec![discard()]));
            }
            let view_reflect_dir = to_var(
                None,
                reflect(view_incident_dir.clone(), view_normal.clone()).normalize(),
            );
            statements.push(view_reflect_dir.clone());
            return Surface {
                uv_pos,
                depth,
                view_position,
                world_position,
                view_normal,
                view_incident_dir,
                view_reflect_dir,
                stochastic: None,
            };
        };

        let roughness = to_const(None, self.roughness.clone().unwrap_or_else(|| float(0.0)));
        let glossiness = roughness.div(0.25).min(1.0).one_minus();
        let hit_border_width = u.screen_edge_fade.mul(glossiness);

        let n = &view_normal;
        let v = to_var(None, view_incident_dir.negate().normalize());
        let xi = to_var(None, noise.clone());
        let ggx = |xi: NodeRef| ggx_reflection_sample(n.clone(), v.clone(), roughness.clone(), xi);
        let view_reflect_dir = to_var(None, ggx(xi.clone()));
        let spec_dominant_factor = to_var(
            None,
            get_specular_dominant_factor(dot(n.clone(), v.clone()).max(0.0), roughness.clone()),
        );
        statements.extend([
            v.clone(),
            xi.clone(),
            // Mirror bias trades the unbiased GGX lobe for lower variance.
            xi.y()
                .assign(mix(xi.y(), float(0.0), u.mirror_bias.mul(xi.w().sqrt()))),
            view_reflect_dir.clone(),
            // Sometimes the GGX sample faces away from the surface:
            // re-sample.
            if_then(
                dot(view_reflect_dir.clone(), n.clone()).less_than(0.0),
                vec![view_reflect_dir.assign(ggx(to_const(None, xi.add(xi.mul(7.0)).fract())))],
            ),
            spec_dominant_factor.clone(),
        ]);

        Surface {
            uv_pos,
            depth,
            view_position,
            world_position,
            view_normal,
            view_incident_dir,
            view_reflect_dir,
            stochastic: Some(Stochastic {
                noise,
                hit_border_width,
                spec_dominant_factor,
            }),
        }
    }

    /// The ray from the pixel to `maxDistance` along the reflected direction,
    /// clipped to the near plane and to the screen, and its step count.
    #[inline(never)]
    fn ssr_ray(&self, surface: &Surface, statements: &mut Vec<NodeRef>) -> Ray {
        let u = &self.uniforms;
        let near = &u.near;
        let uv_pos = &surface.uv_pos;
        let view_position = &surface.view_position;
        let view_reflect_dir = &surface.view_reflect_dir;

        let max_reflect_ray_len = to_var(
            None,
            u.max_distance.div(
                dot(
                    surface.view_incident_dir.negate(),
                    surface.view_normal.clone(),
                )
                .max(1e-4),
            ),
        );
        let d1_view_position = to_var(
            None,
            view_position.add(view_reflect_dir.mul(max_reflect_ray_len.clone())),
        );
        let t = near
            .negate()
            .sub(view_position.z())
            .div(view_reflect_dir.z());
        statements.extend([
            max_reflect_ray_len,
            d1_view_position.clone(),
            if_then(
                d1_view_position.z().greater_than(near.negate()),
                vec![d1_view_position.assign(view_position.add(view_reflect_dir.mul(t)))],
            ),
        ]);

        // The ray in uv and projected depth, where it is linear, clipped to
        // the screen so all steps land on visible texels.
        let origin = to_const(None, vec3_join(vec![uv_pos.clone(), surface.depth.clone()]));
        let ray_end = to_const(
            None,
            get_screen_position_and_depth(d1_view_position.clone(), u.projection.clone()),
        );
        let extent = to_const(None, ray_end.xy().sub(uv_pos.clone()));
        let exit = |extent: NodeRef, from: NodeRef| {
            extent
                .greater_than_equal(0.0)
                .select(from.one_minus(), from)
        };
        let exit_t = to_const(
            None,
            vec2_join(vec![
                exit(extent.x(), uv_pos.x()),
                exit(extent.y(), uv_pos.y()),
            ])
            .div(extent.abs().max(1e-9)),
        );
        let end = to_const(
            None,
            mix(
                origin.clone(),
                ray_end.clone(),
                exit_t.x().min(exit_t.y()).min(1.0),
            ),
        );

        // The dominant-axis ray length in texels.
        let pixels = to_const(
            None,
            end.xy().sub(uv_pos.clone()).mul(u.resolution.clone()).abs(),
        );
        statements.extend([
            origin.clone(),
            ray_end,
            extent,
            exit_t,
            end.clone(),
            pixels.clone(),
        ]);
        let longest = max(pixels.x(), pixels.y());

        // The mirror ray spends steps in proportion to its screen-space
        // length; the stochastic one a fixed, bounded count, for coherent
        // sampling.
        let quality = u.quality.clamp(0.0, 1.0);
        let mut ray_len = None;
        let steps = if surface.stochastic.is_some() {
            let len = to_var(None, longest.max(1.0));
            statements.push(len.clone());
            ray_len = Some(len);
            quality.mul(MAX_STEPS).max(1.0)
        } else {
            let steps = to_const(None, longest.mul(quality).trunc().max(1.0));
            statements.push(steps.clone());
            steps
        };
        let total_step = to_const(None, steps.to(Type::I32));

        let uv_pixel_step_x = to_var(
            None,
            vec2_join(vec![float(1.0).div(u.resolution.x()), float(0.0)]),
        );
        statements.extend([total_step.clone(), uv_pixel_step_x.clone()]);

        Ray {
            d1_view_position,
            origin,
            end,
            ray_len,
            total_step,
            uv_pixel_step_x,
        }
    }

    /// The trace toward the ray's end and `If( result.hit, … )`.
    #[inline(never)]
    fn ssr_march(&self, surface: &Surface, ray: &Ray, out: &Output, statements: &mut Vec<NodeRef>) {
        let u = &self.uniforms;
        let projection_inverse = &u.projection_inverse;
        let view_at =
            |uv: NodeRef, depth: NodeRef| get_view_position(uv, depth, projection_inverse.clone());

        // `sampleFraction( idx )`: the ray parameter of a step, uniform on
        // the mirror path. The stochastic one's exponential remap
        // concentrates samples near the origin, floored to a texel a step,
        // and its jitter dissolves banding.
        let sample_fraction = |index: NodeRef| match (&surface.stochastic, &ray.ray_len) {
            (Some(stochastic), Some(ray_len)) => {
                let index = to_const(None, index);
                max(
                    index
                        .add(stochastic.noise.z().sub(0.5))
                        .div(ray.total_step.to(Type::F32))
                        .pow(self.switches.step_exponent.get()),
                    index.div(ray_len.clone()),
                )
            }
            _ => index.div(ray.total_step.to(Type::F32)),
        };

        // The view-space point on the ray at `s`.
        let ray_point_at = |s: &NodeRef| {
            view_at(
                mix(ray.origin.xy(), ray.end.xy(), s.clone()),
                mix(ray.origin.z(), ray.end.z(), s.clone()),
            )
        };

        let facing = |uv: NodeRef| {
            dot(
                surface.view_reflect_dir.clone(),
                self.normal.sample(uv).rgb(),
            )
            .less_than(0.0)
        };

        // Gate by thickness so an occluder gap doesn't end the trace, and by
        // the normal so the ray reflects off a surface facing it.
        let accept_hit = |hit: TraceSample| {
            let v_p = to_const(None, view_at(hit.uv.clone(), hit.depth.clone()));
            let min_thickness = view_at(hit.uv.add(ray.uv_pixel_step_x.clone()), hit.depth.clone())
                .x()
                .sub(v_p.x())
                .mul(3.0);
            let away = point_to_line_distance(
                v_p,
                surface.view_position.clone(),
                ray.d1_view_position.clone(),
            );
            let tk = max(min_thickness, u.thickness.clone());
            // A hit that gets refined may use a wider coarse tolerance.
            let tolerance = match &hit.last_parameter {
                Some(last) => max(
                    tk,
                    distance(ray_point_at(last), ray_point_at(&hit.parameter)),
                ),
                None => tk,
            };
            is_background_depth(hit.depth)
                .not()
                .and(away.less_than_equal(tolerance))
                .and(facing(hit.uv))
        };
        let refine_hit = |hit: TraceSample| facing(hit.uv);

        let trace = trace_linear(
            &self.depth,
            &ray.origin,
            &ray.end,
            &TraceLinearOptions {
                steps: ray.total_step.sub(int(1)),
                parameter: &|index| sample_fraction(index.add(1.0)),
                accept_hit: &accept_hit,
                refine: self
                    .switches
                    .binary_refine
                    .get()
                    .then_some(&refine_hit as &dyn Fn(TraceSample) -> NodeRef),
                reads: TraceReads {
                    uv: true,
                    depth: true,
                    parameter: false,
                },
            },
        );
        let (Some(uv_s), Some(hit_depth)) = (trace.uv, trace.depth) else {
            unreachable!("three-rs: the march was asked for the hit's uv and depth");
        };
        let hit_d = to_const(None, hit_depth);
        statements.extend(trace.statements);
        statements.push(hit_d.clone());
        statements.push(if_then(
            trace.hit,
            self.ssr_shade_hit(surface, out, uv_s, hit_d),
        ));
    }

    /// `If( result.hit, … )`'s body: the hit's colour, its history support
    /// times the edge fade (stochastic) or distance fade (mirror) as
    /// coverage, and on the stochastic path its distance.
    #[inline(never)]
    fn ssr_shade_hit(
        &self,
        surface: &Surface,
        out: &Output,
        uv_s: NodeRef,
        hit_d: NodeRef,
    ) -> Vec<NodeRef> {
        let u = &self.uniforms;
        let v_p = to_var(
            None,
            get_view_position(uv_s.clone(), hit_d, u.projection_inverse.clone()),
        );
        let mut body = vec![v_p.clone()];

        // The mirror path's ratio² falloff re-grows past `maxDistance`, so
        // its over-range hits are misses; the stochastic path bounds its
        // reach by the ray length, so every hit shades.
        let distance_point_plane = if surface.stochastic.is_some() {
            float(0.0)
        } else {
            let distance = to_var(
                None,
                point_plane_distance(
                    v_p.clone(),
                    surface.view_position.clone(),
                    surface.view_normal.clone(),
                ),
            );
            body.push(distance.clone());
            distance
        };
        let within_range = to_var(
            None,
            distance_point_plane.less_than_equal(u.max_distance.clone()),
        );
        body.push(within_range.clone());

        // The alpha of a reprojected beauty is its history support, zero
        // where it is missing.
        let reflect_color = to_const(None, self.color.sample(uv_s.clone()));
        let weighted_color = reflect_color.rgb().mul(reflect_color.a());
        let coverage = reflect_color.a();
        let mut within = vec![reflect_color];

        if let (Some(stochastic), Some((hit_distance, hit)), Some(world_position)) = (
            &surface.stochastic,
            &out.stochastic,
            &surface.world_position,
        ) {
            // Near the screen borders the material's environment takes over.
            let border_factor = to_const(
                None,
                compute_screen_border_factor(uv_s, stochastic.hit_border_width.clone()),
            );
            let hit_world_position = u.world.mul(vec4_join(vec![v_p, float(1.0)])).xyz();
            within.extend([
                border_factor.clone(),
                hit.assign(1.0),
                out.output.assign(vec4_join(vec![
                    weighted_color.mul(border_factor.clone()),
                    coverage.mul(border_factor),
                ])),
                hit_distance.assign(
                    distance(world_position.clone(), hit_world_position)
                        .mul(stochastic.spec_dominant_factor.clone()),
                ),
            ]);
        } else {
            // The mirror path fades hits out toward `maxDistance`.
            let ratio = to_var(
                None,
                float(1.0).sub(distance_point_plane.div(u.max_distance.clone())),
            );
            let fade = to_const(None, ratio.mul(ratio.clone()));
            within.extend([
                ratio,
                fade.clone(),
                out.output.assign(vec4_join(vec![
                    weighted_color.mul(fade.clone()),
                    // The fade exceeds 1 for a hit behind the plane of the
                    // surface.
                    coverage.mul(fade.min(1.0)),
                ])),
            ]);
        }

        body.push(if_then(within_range, within));
        body
    }
}
