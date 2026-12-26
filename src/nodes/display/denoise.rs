//! Port of `three.js/examples/jsm/tsl/display/DenoiseNode.js` — the edge-aware
//! à-trous wavelet filter of SVGF, for the noisy output of a screen-space
//! effect (AO, GI, reflections) or a noisy texture (a light map). At three.js
//! r188.
//!
//! In screen space, [`temporal_denoise`] also accumulates the input in time.
//! In texture space, where [`DenoiseOptions::position`] is given, the filter
//! is guided by textures of the world-space position and normal.
//!
//! The passes, each a full-screen quad:
//!
//! - *temporal* (with `temporal`): reprojects the history along the velocity,
//!   or along the virtual motion of a glossy reflection, drops the texels of
//!   other surfaces, bounds the long history by a short one (the color
//!   anti-lag of ReLAX), and writes the color, the fast history with the
//!   temporal variance of the luminance, and the packed guides;
//! - *prepare*: the noise of each texel, from second differences of its
//!   neighborhood in space or from a variance texture, and in screen space
//!   without `temporal` the guides;
//! - *filter*, `iterations` times at growing strides: a 3x3 kernel stopped at
//!   differences of luminance (in standard deviations of the noise), normal,
//!   tangent plane, roughness and hit distance. `'quality'` fits a plane to
//!   the taps, `'fast'` takes their mean;
//! - *resolve* (texture space): the output, with the texels without data
//!   filled from their neighbors.
//!
//! The filter passes ping-pong the value with the standard deviation of its
//! noise in alpha, -1 for texels without data, and with `alpha` a second
//! signal with its own deviation. In screen space the guides are a compact
//! copy of the G-buffer at the resolution of the input: the view depth (0 for
//! the background) with the surface id * 256 + the history length, and the
//! octahedral view normal with the roughness and the hit distance factor
//! `h / ( h + d )`.
//!
//! Differences from three:
//!
//! - `node.value = texture` between two passes: a texture is an identity in
//!   the port's graph, so each filter source has a quad of its own, all
//!   reading the same `_step` and `_blurDeviation` uniforms, and the two
//!   history targets keep their roles and exchange their GPU textures
//!   (`Texture::swap_gpu`) where three reverses the array.
//! - In texture space three picks the output target from `iterations`. Here
//!   the output texture is fixed and the *order* of the two targets follows
//!   `iterations`, which gives every pass the same source and destination
//!   kinds.
//! - The passes that fill the input and the depth are updated in the first
//!   frame too. Three skips them there because they are not set up yet; the
//!   port's textures are registered with their updater from the start.
//! - The input is a bare texture, so `inputNode.uvNode` is not carried over:
//!   [`DenoiseNode::node`] reads the output along the uv set of the input's
//!   `channel`.
//! - The camera is a [`PerspectiveCamera`], as in the port's other display
//!   nodes: the orthographic branches are not ported.
//! - `dispose()` consumes the node: the targets' GPU textures go with their
//!   last handle, and the registry only holds the node weakly.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::cameras::RenderCamera;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Matrix4;
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::{SettableValue, TextureSource, Type};
use crate::nodes::tsl::{
    abs, atan, block, depth_texture_load, dot, exp, float, floor, get_normal_from_depth,
    get_view_position, if_then, int, is_background_depth, ivec2, length, loop_options, luminance,
    max, min_of, mix, output_struct, screen_coordinate, sqrt, struct_get, struct_new, struct_type,
    texture_load, texture_size, texture_uv, to_const, to_var, uniform_settable, uv, uv1, vec2,
    vec2_join, vec3, vec3_join, vec4, vec4_join, StructMember,
};
use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{DepthTexture, Texture, TextureFilter, TextureType};

use super::SampleFn;

/// `HISTORY_FIX` — the frames after which the temporal variance of a pixel is
/// trusted over its spatial estimate (SVGF).
const HISTORY_FIX: f64 = 4.0;
/// `FAST_FRAMES` — the length of the fast history of the color anti-lag
/// (ReLAX).
const FAST_FRAMES: f64 = 4.0;
/// `PLANE_TOLERANCE` — the distance to the tangent plane, relative to the view
/// depth, beyond which a history texel is another surface.
const PLANE_TOLERANCE: f64 = 0.02;
/// `ROUGHNESS_PHI` — specular: how fast the weight of a neighbor falls with
/// its difference of roughness.
const ROUGHNESS_PHI: f64 = 20.0;
/// `HIT_DISTANCE_PHI` — specular: how fast it falls with the difference of
/// hit distance factor.
const HIT_DISTANCE_PHI: f64 = 8.0;

/// The members of a pass's output struct, by attachment.
const MEMBERS: [&str; 4] = ["m0", "m1", "m2", "m3"];

/// `options.quality` — the preset of the filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DenoiseQuality {
    /// `'fast'`: two passes of a flat kernel at strides 1 and 3.
    #[default]
    Fast,
    /// `'quality'`: three passes in screen space, four in texture space, at
    /// strides that double, with a linear fit over the taps.
    Quality,
}

/// `options.normal`: a node that is `sample( uv )`d in screen space and
/// `load( texel )`ed in texture space.
#[derive(Clone)]
pub enum DenoiseNormal {
    /// `sample( ( uv ) => … )`: screen space only.
    Sample(SampleFn),
    /// A texture of the normals, in either space.
    Texture(Texture),
}

impl From<SampleFn> for DenoiseNormal {
    fn from(sample: SampleFn) -> Self {
        Self::Sample(sample)
    }
}

impl From<Texture> for DenoiseNormal {
    fn from(texture: Texture) -> Self {
        Self::Texture(texture)
    }
}

/// The guides and options of [`denoise`] and [`temporal_denoise`].
///
/// Screen space needs `depth` and `camera`; `position` switches to texture
/// space, which needs `normal`.
#[derive(Clone, Default)]
pub struct DenoiseOptions {
    /// Screen space: the depth of the scene.
    pub depth: Option<DepthTexture>,
    /// Screen space: the view-space normals of the scene, else they are
    /// reconstructed from the depth. Texture space: the world-space normal of
    /// each texel.
    pub normal: Option<DenoiseNormal>,
    /// Screen space: the camera the scene is rendered with.
    pub camera: Option<Rc<RefCell<PerspectiveCamera>>>,
    /// Texture space: the world-space position of each texel, with the id of
    /// its surface in alpha, 0 without a surface.
    pub position: Option<Texture>,
    /// Texture space: the variance of the luminance of each texel in red,
    /// negative without data.
    pub variance: Option<Texture>,
    /// Screen space, temporal: the velocity of the scene.
    pub velocity: Option<SampleFn>,
    /// Screen space, reflections: the roughness of the scene, in the first
    /// component.
    pub roughness: Option<SampleFn>,
    /// Screen space, reflections: the hit distance of each pixel of the
    /// input, in the first component. Used with `roughness`.
    pub hit_distance: Option<SampleFn>,
    /// Screen space: whether alpha is a second signal to filter, e.g. AO next
    /// to GI.
    pub alpha: bool,
    /// Whether the input has its coverage in alpha: radiance in screen space,
    /// a map in texture space.
    pub coverage: bool,
    /// The preset of the filter.
    pub quality: DenoiseQuality,
}

/// `denoise( node, options )` — filters a single noisy frame or texture. See
/// [`DenoiseNode`].
///
/// # Panics
///
/// With three's message, for a combination of options its constructor throws
/// on.
pub fn denoise(input: &Texture, options: DenoiseOptions) -> DenoiseNode {
    DenoiseNode::new(input, options, false)
}

/// `temporalDenoise( node, options )` — accumulates a noisy screen-space
/// effect in time before filtering it. It needs `velocity`. See
/// [`DenoiseNode`].
///
/// # Panics
///
/// As [`denoise`], and without a `velocity`.
pub fn temporal_denoise(input: &Texture, options: DenoiseOptions) -> DenoiseNode {
    DenoiseNode::new(input, options, true)
}

/// A uniform node and the handle its value is set through.
type Uniform = (NodeRef, SettableValue);

struct Uniforms {
    luminance_phi: Uniform,
    normal_phi: Uniform,
    plane_phi: Uniform,
    relative_noise: Uniform,
    max_frames: Uniform,
    /// `_size`.
    size: Uniform,
    /// `_step`.
    step: Uniform,
    /// `_blurDeviation`.
    blur_deviation: Uniform,
    /// `_footprintScale`.
    footprint_scale: Uniform,
    /// `_cameraProjectionMatrixInverse`.
    projection_inverse: Uniform,
    /// `_cameraWorldMatrix`.
    camera_world: Uniform,
    /// `_previousViewMatrix`.
    previous_view: Uniform,
    /// `_previousProjectionMatrix`.
    previous_projection: Uniform,
    /// `_previousProjectionMatrixInverse`.
    previous_projection_inverse: Uniform,
    /// `_jitterDelta`.
    jitter_delta: Uniform,
    /// `_historyValid`.
    history_valid: Uniform,
}

/// Which target a filter pass reads: `_input.value`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Source {
    /// `_prepareTarget`.
    Prepared,
    /// `_historyTargets[ 0 ]`.
    History,
    /// `_targets[ i ]`.
    Target(usize),
}

/// One full-screen pass, the key of its quad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pass {
    Temporal,
    Prepare,
    Filter {
        source: Source,
        last: bool,
        direct: bool,
    },
    Resolve,
}

/// The denoiser, see the module docs. Clones share it.
#[derive(Clone)]
pub struct DenoiseNode(Rc<DenoiseState>);

struct DenoiseState {
    input: Texture,
    options: DenoiseOptions,
    /// `alpha`: `options.alpha`, or the coverage in screen space.
    alpha: bool,
    temporal: bool,
    /// `_specular`: the filter follows the footprint of the reflection lobe.
    specular: bool,
    /// `_direct`: the first filter pass reads the history, without a prepare
    /// pass.
    direct: bool,
    iterations: Cell<u32>,
    auto_update: Cell<bool>,
    texture_needs_update: Cell<bool>,
    uniforms: Uniforms,
    /// `_targets`. In texture space the first one is the output.
    targets: [RenderTarget; 2],
    /// `_renderTarget`.
    render_target: Option<RenderTarget>,
    /// `_prepareTarget`.
    prepare_target: Option<RenderTarget>,
    /// `_historyTargets`: the current one and the previous one.
    history_targets: Option<[RenderTarget; 2]>,
    /// `_guideDepth` and `_guideNormal`, in screen space.
    guides: Option<(Texture, Texture)>,
    /// `_jitter`.
    jitter: Cell<(f64, f64)>,
    quads: RefCell<HashMap<Pass, Rc<QuadMesh>>>,
    node: NodeRef,
}

/// What an attachment holds, an entry of three's target layouts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Value,
    Alpha,
    Depth,
    Normal,
    NormalSpecular,
    Output,
    Color,
    Fast,
}

impl Kind {
    /// `'DenoiseNode.' + kind`.
    fn name(self) -> &'static str {
        match self {
            Self::Value => "DenoiseNode.value",
            Self::Alpha => "DenoiseNode.alpha",
            Self::Depth => "DenoiseNode.depth",
            Self::Normal => "DenoiseNode.normal",
            Self::NormalSpecular => "DenoiseNode.normalSpecular",
            Self::Output => "DenoiseNode.output",
            Self::Color => "DenoiseNode.color",
            Self::Fast => "DenoiseNode.fast",
        }
    }
}

/// `createTarget( layout )` — a half float render target with one texture per
/// entry of the layout.
fn create_target(layout: &[Kind]) -> RenderTarget {
    let target = RenderTarget::new_with_options(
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
    .expect("three-rs: the denoise targets are a HalfFloat colour type");
    target.set_count(layout.len());
    for (i, (kind, texture)) in layout.iter().zip(target.textures()).enumerate() {
        target.set_texture_name(i, kind.name());
        match kind {
            Kind::Alpha | Kind::Normal => texture.set_format(wgpu::TextureFormat::Rg16Float),
            Kind::Depth => texture.set_format(wgpu::TextureFormat::Rg32Float),
            _ => {}
        }
    }
    target
}

fn mat4_values(m: &Matrix4) -> Vec<f64> {
    m.elements.to_vec()
}

impl DenoiseNode {
    /// `new DenoiseNode( inputNode, { ...options, temporal } )`. The free
    /// functions [`denoise`] and [`temporal_denoise`] are the usual way in.
    pub fn new(input: &Texture, options: DenoiseOptions, temporal: bool) -> Self {
        let screen_space = options.position.is_none();
        assert!(
            !screen_space
                || (options.depth.is_some()
                    && options.camera.is_some()
                    && options.variance.is_none()),
            "THREE.DenoiseNode: Screen space needs depth and camera, and supports no variance."
        );
        assert!(
            screen_space
                || (matches!(options.normal, Some(DenoiseNormal::Texture(_)))
                    && !options.alpha
                    && !temporal),
            "THREE.DenoiseNode: Texture space needs normals, and supports neither alpha nor \
             temporal."
        );
        assert!(
            !temporal || options.velocity.is_some(),
            "THREE.DenoiseNode: Temporal needs velocity."
        );

        let alpha = options.alpha || (options.coverage && screen_space);
        let fast = options.quality == DenoiseQuality::Fast;
        let direct = fast && temporal;

        let values: &[Kind] = if alpha {
            &[Kind::Value, Kind::Alpha]
        } else {
            &[Kind::Value]
        };
        let guide_kinds = [
            Kind::Depth,
            if options.roughness.is_some() {
                Kind::NormalSpecular
            } else {
                Kind::Normal
            },
        ];

        let targets = [create_target(values), create_target(values)];
        let mut render_target = None;
        let mut prepare_target = None;
        let mut history_targets = None;
        let mut guides = None;
        if screen_space {
            render_target = Some(create_target(&[Kind::Output]));
            if !temporal || (alpha && !direct) {
                let mut layout = values.to_vec();
                if !temporal {
                    layout.extend(guide_kinds);
                }
                prepare_target = Some(create_target(&layout));
            }
            if temporal {
                let [depth, normal] = guide_kinds;
                let layout = [Kind::Color, Kind::Fast, depth, normal];
                history_targets = Some([create_target(&layout), create_target(&layout)]);
            }
            let (holder, first) = match (&history_targets, &prepare_target) {
                (Some([current, _]), _) => (current, 2),
                (None, Some(prepared)) => (prepared, values.len()),
                (None, None) => unreachable!("the input is prepared without a history"),
            };
            let textures = holder.textures();
            guides = Some((textures[first].clone(), textures[first + 1].clone()));
        } else {
            for target in &targets {
                target.texture().set_channel(input.channel());
            }
        }

        let f32_uniform = |v: f64| uniform_settable(Type::F32, vec![v]);
        let mat4_uniform = |m: &Matrix4| uniform_settable(Type::Mat4, mat4_values(m));
        let identity = Matrix4::identity();
        let projection_inverse = options
            .camera
            .as_ref()
            .map_or(identity, |camera| camera.borrow().projection_matrix_inverse);
        let uniforms = Uniforms {
            luminance_phi: f32_uniform(3.0),
            normal_phi: f32_uniform(64.0),
            plane_phi: f32_uniform(0.2),
            relative_noise: f32_uniform(0.05),
            max_frames: f32_uniform(8.0),
            size: uniform_settable(Type::Vec2, vec![0.0, 0.0]),
            step: uniform_settable(Type::I32, vec![1.0]),
            blur_deviation: uniform_settable(Type::Bool, vec![0.0]),
            footprint_scale: f32_uniform(1.0),
            projection_inverse: mat4_uniform(&projection_inverse),
            camera_world: mat4_uniform(&identity),
            previous_view: mat4_uniform(&identity),
            previous_projection: mat4_uniform(&identity),
            previous_projection_inverse: mat4_uniform(&identity),
            jitter_delta: uniform_settable(Type::Vec2, vec![0.0, 0.0]),
            history_valid: uniform_settable(Type::Bool, vec![0.0]),
        };

        let output = render_target.as_ref().unwrap_or(&targets[0]).texture();
        let output_uv = if output.channel() == 0 { uv() } else { uv1() };
        let node = to_var(None, texture_uv(&output, output_uv));

        let state = Rc::new(DenoiseState {
            input: input.clone(),
            specular: options.hit_distance.is_some() && options.roughness.is_some(),
            iterations: Cell::new(match (fast, screen_space) {
                (true, _) => 2,
                (false, true) => 3,
                (false, false) => 4,
            }),
            options,
            alpha,
            temporal,
            direct,
            auto_update: Cell::new(true),
            texture_needs_update: Cell::new(true),
            uniforms,
            targets,
            render_target,
            prepare_target,
            history_targets,
            guides,
            jitter: Cell::new((0.0, 0.0)),
            quads: RefCell::new(HashMap::new()),
            node,
        });
        register_texture_update(output.id(), &state);
        Self(state)
    }

    /// `denoiseNode.getTextureNode()` — the denoised result.
    pub fn node(&self) -> NodeRef {
        self.0.node.clone()
    }

    /// `denoiseNode.getTexture()` — the denoised result as a texture, e.g.
    /// the history of multi-bounce reflections.
    pub fn texture(&self) -> Texture {
        self.0.output().texture()
    }

    /// `denoiseNode.alpha` — whether alpha is a second signal to filter.
    /// Otherwise the alpha of the output is 1, or with `temporal` the weight
    /// of the current frame in the history, `1 / history length`.
    pub fn alpha(&self) -> bool {
        self.0.alpha
    }

    /// `denoiseNode.coverage` — whether the input has its coverage in alpha.
    pub fn coverage(&self) -> bool {
        self.0.options.coverage
    }

    /// `denoiseNode.temporal` — whether the node accumulates in time.
    pub fn temporal(&self) -> bool {
        self.0.temporal
    }

    /// `denoiseNode.quality` — the preset of the filter.
    pub fn quality(&self) -> DenoiseQuality {
        self.0.options.quality
    }

    /// `denoiseNode.iterations` — the number of filter passes: 2 for
    /// [`DenoiseQuality::Fast`], else 3 in screen space and 4 in texture
    /// space.
    pub fn iterations(&self) -> u32 {
        self.0.iterations.get()
    }

    /// `denoiseNode.iterations = value`.
    ///
    /// # Panics
    ///
    /// For 0 in screen space, where the last filter pass writes the output.
    pub fn set_iterations(&self, iterations: u32) {
        assert!(
            iterations > 0 || self.0.options.position.is_some(),
            "three-rs: a screen-space denoiser needs at least one filter pass"
        );
        self.0.iterations.set(iterations);
    }

    /// `denoiseNode.autoUpdate` — whether the node filters every frame in
    /// which it is used. `true` by default.
    pub fn auto_update(&self) -> bool {
        self.0.auto_update.get()
    }

    /// `denoiseNode.autoUpdate = value`. Off, the node filters once each time
    /// [`set_texture_needs_update`](Self::set_texture_needs_update) asks.
    pub fn set_auto_update(&self, value: bool) {
        self.0.auto_update.set(value);
    }

    /// `denoiseNode.textureNeedsUpdate` — whether the node filters in the next
    /// frame in which it is used, also without auto update. Reset once it has
    /// filtered.
    pub fn texture_needs_update(&self) -> bool {
        self.0.texture_needs_update.get()
    }

    /// `denoiseNode.textureNeedsUpdate = true`.
    pub fn set_texture_needs_update(&self) {
        self.0.texture_needs_update.set(true);
    }

    /// `denoiseNode.luminancePhi.value` — how many standard deviations of the
    /// noise luminance differences may span before texels stop being averaged.
    /// 3 by default.
    pub fn luminance_phi(&self) -> &SettableValue {
        &self.0.uniforms.luminance_phi.1
    }

    /// `denoiseNode.normalPhi.value` — the exponent of the normal similarity
    /// weight. 64 by default.
    pub fn normal_phi(&self) -> &SettableValue {
        &self.0.uniforms.normal_phi.1
    }

    /// `denoiseNode.planePhi.value` — the sine of the angle to the tangent
    /// plane at which neighbors lose most of their weight. 0.2 by default.
    pub fn plane_phi(&self) -> &SettableValue {
        &self.0.uniforms.plane_phi.1
    }

    /// `denoiseNode.relativeNoise.value` — texture space without a variance:
    /// the standard deviation of the luminance of a texel over its luminance.
    /// 0.05 by default.
    pub fn relative_noise(&self) -> &SettableValue {
        &self.0.uniforms.relative_noise.1
    }

    /// `denoiseNode.maxFrames.value` — temporal: the maximum length of the
    /// history in frames. 8 by default.
    pub fn max_frames(&self) -> &SettableValue {
        &self.0.uniforms.max_frames.1
    }

    /// `denoiseNode.setSize( width, height )`. The node follows the size of
    /// its input, so a caller rarely needs this.
    pub fn set_size(&self, width: u32, height: u32) {
        self.0.set_size(width, height);
    }

    /// `denoiseNode.reset()` — forgets the history, e.g. after a camera cut.
    pub fn reset(&self) {
        self.0.uniforms.history_valid.1.set(vec![0.0]);
    }

    /// The `Denoise.temporal` material, for the dump gate.
    #[doc(hidden)]
    pub fn temporal_material(&self) -> MeshBasicNodeMaterial {
        self.0.quad(Pass::Temporal).material.clone()
    }

    /// The `Denoise.prepare` material, for the dump gate.
    #[doc(hidden)]
    pub fn prepare_material(&self) -> MeshBasicNodeMaterial {
        self.0.quad(Pass::Prepare).material.clone()
    }

    /// The material of filter pass `index`, `Denoise.filter` or
    /// `Denoise.final`, for the dump gate.
    #[doc(hidden)]
    pub fn filter_material(&self, index: u32) -> MeshBasicNodeMaterial {
        self.0.quad(self.0.filter_pass(index)).material.clone()
    }

    /// The `Denoise.resolve` material, for the dump gate.
    #[doc(hidden)]
    pub fn resolve_material(&self) -> MeshBasicNodeMaterial {
        self.0.quad(Pass::Resolve).material.clone()
    }

    /// `denoiseNode.dispose()` — drops the node, its targets and its
    /// materials. See the module docs.
    pub fn dispose(self) {}
}

impl NodeUpdate for DenoiseState {
    /// `this.updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// `DenoiseNode.updateBefore( frame )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        if !self.auto_update.get() && !self.texture_needs_update.get() {
            return true;
        }

        // The input can read this node's output as its history. Three
        // allocates a render-target texture the first time a binding reads
        // it; this renderer needs it allocated before.
        renderer.init_render_target(self.output());

        // The inputs first, to know their size.
        let depth = self.options.depth.as_ref().map(DepthTexture::id);
        for id in [Some(self.input.id()), depth].into_iter().flatten() {
            if let Some(pass) = crate::nodes::frame::texture_update(id) {
                renderer.update_before_node(&pass);
            }
        }

        // `_rendererState = RendererUtils.resetRendererState( renderer, … )`.
        let mut renderer = renderer.reset_state();

        let size = self.input.size();
        self.filter(&mut renderer, size);

        // An input that rendered while this node filtered, maybe at another
        // size: filter again.
        let after = self.input.size();
        if after != size {
            self.filter(&mut renderer, after);
        }

        renderer.set_render_target(None);
        // `RendererUtils.restoreRendererState( renderer, _rendererState )`.
        drop(renderer);
        self.texture_needs_update.set(false);
        true
    }
}

impl DenoiseState {
    /// `_getOutput()`.
    fn output(&self) -> &RenderTarget {
        self.render_target.as_ref().unwrap_or(&self.targets[0])
    }

    /// `this._targets[ i ]` of texture space, in the order in which the
    /// output is the target the last filter pass does not read: the resolve
    /// pass reads `_targets[ iterations % 2 ]` and writes the other one. The
    /// index into `self.targets`.
    fn ping_pong(&self, i: u32) -> usize {
        ((i + self.iterations.get() + 1) % 2) as usize
    }

    /// `DenoiseNode.setSize( width, height )`.
    fn set_size(&self, width: u32, height: u32) {
        if self.targets[0].size() == (width, height) {
            return;
        }
        let history = self.history_targets.iter().flatten();
        for target in self
            .targets
            .iter()
            .chain(&self.render_target)
            .chain(&self.prepare_target)
            .chain(history)
        {
            target.set_size(width, height);
        }
        self.uniforms
            .size
            .1
            .set(vec![f64::from(width), f64::from(height)]);
        self.uniforms.history_valid.1.set(vec![0.0]);
    }

    /// The pass's quad, its material built on first use as three's are.
    fn quad(&self, pass: Pass) -> Rc<QuadMesh> {
        if let Some(quad) = self.quads.borrow().get(&pass) {
            return quad.clone();
        }
        let material = match pass {
            Pass::Temporal => self.create_temporal_material(),
            Pass::Prepare => self.create_prepare_material(),
            Pass::Filter {
                source,
                last,
                direct,
            } => self.create_filter_material(source, last, direct),
            Pass::Resolve => self.create_resolve_material(),
        };
        let quad = Rc::new(QuadMesh::new(material));
        self.quads.borrow_mut().insert(pass, quad.clone());
        quad
    }

    /// Filter pass `i`: its source, and whether it writes the output and reads
    /// the history directly.
    fn filter_pass(&self, i: u32) -> Pass {
        if self.options.position.is_some() {
            return Pass::Filter {
                source: Source::Target(self.ping_pong(i)),
                last: false,
                direct: false,
            };
        }
        Pass::Filter {
            source: if i > 0 {
                Source::Target(((i - 1) % 2) as usize)
            } else if self.prepare_target.is_some() {
                Source::Prepared
            } else {
                Source::History
            },
            last: i + 1 == self.iterations.get(),
            direct: self.direct && self.alpha && i == 0,
        }
    }

    /// `_filter( renderer, width, height )` — renders the passes.
    fn filter(&self, renderer: &mut Renderer, (width, height): (u32, u32)) {
        self.set_size(width, height);
        if let Some(camera) = &self.options.camera {
            self.uniforms
                .projection_inverse
                .1
                .set(mat4_values(&camera.borrow().projection_matrix_inverse));
        }

        if self.temporal {
            self.render_temporal(renderer);
        }

        let mut render = |target: &RenderTarget, pass: Pass| {
            renderer.set_render_target(Some(target.clone()));
            renderer.render_quad(&self.quad(pass));
        };
        let step = |i: u32| {
            f64::from(match self.options.quality {
                DenoiseQuality::Fast => 3i32.pow(i),
                DenoiseQuality::Quality => 1 << i,
            })
        };
        let iterations = self.iterations.get();

        if self.options.position.is_none() {
            // The input of the first pass: the history, or the prepared input.
            if let Some(prepared) = &self.prepare_target {
                render(prepared, Pass::Prepare);
            }
            for i in 0..iterations {
                self.uniforms.step.1.set(vec![step(i)]);
                let blur = i == 0 && self.prepare_target.is_none() && !self.direct;
                self.uniforms
                    .blur_deviation
                    .1
                    .set(vec![f64::from(u8::from(blur))]);
                let target = if i + 1 == iterations {
                    self.output()
                } else {
                    &self.targets[(i % 2) as usize]
                };
                render(target, self.filter_pass(i));
            }
        } else {
            // Texture space: prepare, filter and resolve ping-pong between two
            // targets.
            render(&self.targets[self.ping_pong(0)], Pass::Prepare);
            for i in 0..iterations {
                self.uniforms.step.1.set(vec![step(i)]);
                render(&self.targets[self.ping_pong(i + 1)], self.filter_pass(i));
            }
            render(self.output(), Pass::Resolve);
        }
    }

    /// `_renderTemporal( renderer )` — swaps the histories and renders the
    /// temporal pass into the current one.
    fn render_temporal(&self, renderer: &mut Renderer) {
        let [current, previous] = self
            .history_targets
            .as_ref()
            .expect("three-rs: a temporal denoiser has a history");
        // Both are read before the first swap has drawn into them.
        renderer.init_render_target(current);
        renderer.init_render_target(previous);
        // `this._historyTargets.reverse()`.
        for (current, previous) in current.textures().iter().zip(previous.textures()) {
            current.swap_gpu(&previous);
        }

        let u = &self.uniforms;
        let camera = self
            .options
            .camera
            .as_ref()
            .expect("three-rs: screen space has a camera");
        {
            let camera = camera.borrow();
            let e = &camera.projection_matrix.elements;
            let height = u.size.1.get()[1];

            // Reflections: the texels per unit of the hit distance factor, per
            // radian.
            u.footprint_scale.1.set(vec![e[5] * height / 2.0]);

            // The jitter of the projection, e.g. of TRAA, in uv: the history
            // moves with its change.
            let (x, y) = self.jitter.get();
            let jitter = (-e[8] * 0.5, e[9] * 0.5);
            self.jitter.set(jitter);
            u.jitter_delta.1.set(vec![x - jitter.0, y - jitter.1]);

            u.camera_world
                .1
                .set(mat4_values(&RenderCamera::matrix_world(&*camera)));
        }

        renderer.set_render_target(Some(current.clone()));
        renderer.render_quad(&self.quad(Pass::Temporal));

        let camera = camera.borrow();
        u.previous_view
            .1
            .set(mat4_values(&camera.matrix_world_inverse));
        u.previous_projection
            .1
            .set(mat4_values(&camera.projection_matrix));
        u.previous_projection_inverse
            .1
            .set(mat4_values(&camera.projection_matrix_inverse));
        u.history_valid.1.set(vec![1.0]);
    }
}

// ---------------------------------------------------------------------------
// the shaders
// ---------------------------------------------------------------------------

/// The statements of a `Fn()` body or a branch, in the order three's stack
/// collects them.
#[derive(Default)]
struct Stack(Vec<NodeRef>);

impl Stack {
    /// `node.toVar()`.
    fn var(&mut self, node: NodeRef) -> NodeRef {
        let var = to_var(None, node);
        self.0.push(var.clone());
        var
    }

    /// `node.toConst()`.
    fn constant(&mut self, node: NodeRef) -> NodeRef {
        let constant = to_const(None, node);
        self.0.push(constant.clone());
        constant
    }

    fn push(&mut self, statement: NodeRef) {
        self.0.push(statement);
    }

    /// `If( condition, () => { … } )`.
    fn when(&mut self, condition: NodeRef, body: impl FnOnce(&mut Stack)) {
        let mut inner = Stack::default();
        body(&mut inner);
        self.0.push(if_then(condition, inner.0));
    }

    /// `Loop( { start: - radius, end: radius, condition: '<=', name: 'y' }, {
    /// …, name: 'x' }, ( { x, y } ) => { … } )`.
    fn window(&mut self, radius: i64, body: impl FnOnce(&mut Stack, &NodeRef, &NodeRef)) {
        let mut inner = Stack::default();
        let (start, end) = (int(-radius), int(radius));
        let outer = loop_options("y", Type::I32, start.clone(), end.clone(), "<=", |y| {
            vec![loop_options("x", Type::I32, start, end, "<=", |x| {
                body(&mut inner, x, y);
                inner.0
            })]
        });
        self.0.push(outer);
    }
}

/// `node.clamp()`.
fn clamp01(node: NodeRef) -> NodeRef {
    node.clamp(0.0, 1.0)
}

/// `coord.add( ivec2( x, y ) ).clamp( ivec2( 0 ), size.sub( 1 ) )`.
fn neighbor(coord: &NodeRef, offset: NodeRef, size: NodeRef) -> NodeRef {
    coord.add(offset).clamp(ivec2(0, 0), size.sub(1.0))
}

/// `float( 2 ).sub( abs( float( x ) ) ).mul( … y … )` — the weights of a 3x3
/// tent.
fn tent(x: &NodeRef, y: &NodeRef) -> NodeRef {
    let axis = |t: &NodeRef| float(2.0).sub(abs(t.to(Type::F32)));
    axis(x).mul(axis(y))
}

/// `signNotZero( v )`.
fn sign_not_zero(v: &NodeRef) -> NodeRef {
    let sign = |c: NodeRef| c.greater_than_equal(0.0).select(1.0, -1.0);
    vec2_join(vec![sign(v.x()), sign(v.y())])
}

/// `octEncode( n )` — the octahedral encoding of a unit normal.
fn oct_encode(n: NodeRef) -> NodeRef {
    let p = n.xy().div(abs(n.x()).add(abs(n.y())).add(abs(n.z())));
    n.z().less_than(0.0).select(
        float(1.0).sub(abs(p.swizzle("yx"))).mul(sign_not_zero(&p)),
        p,
    )
}

/// `octDecode( e )`.
fn oct_decode(s: &mut Stack, e: NodeRef) -> NodeRef {
    let n = s.var(vec3_join(vec![
        e.xy(),
        float(1.0).sub(abs(e.x())).sub(abs(e.y())),
    ]));
    let t = max(n.z().negate(), 0.0);
    for c in [n.x(), n.y()] {
        s.push(c.add_assign(c.greater_than_equal(0.0).select(t.negate(), t.clone())));
    }
    n.normalize()
}

/// `createMaterial( name, count, body )` — the material of a full-screen pass
/// with one output per attachment.
fn create_material(name: &'static str, s: Stack, outputs: Vec<NodeRef>) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = name;
    material.fragment_node = Some(if let [output] = outputs.as_slice() {
        block(s.0, output.clone())
    } else {
        let members = &MEMBERS[..outputs.len()];
        let layout = struct_type(
            "StructType0",
            members
                .iter()
                .map(|&member| StructMember::new(member, Type::Vec4))
                .collect(),
        );
        let result = block(s.0, struct_new(&layout, outputs));
        output_struct(
            members
                .iter()
                .map(|&member| struct_get(&result, &layout, member))
                .collect(),
        )
    });
    material
}

/// `_gBuffer()`'s guides of a texel of the input.
struct GBuffer {
    /// The view position, with the surface id, 0 for the background.
    position: NodeRef,
    /// The view normal, with the roughness.
    normal: NodeRef,
    uv: NodeRef,
}

/// The rays of `_rays()`: the texel, and the rays through it at a view depth
/// of 1, affine in the texel.
struct Rays {
    coord: NodeRef,
    origin: NodeRef,
    dx: NodeRef,
    dy: NodeRef,
}

impl Rays {
    /// The view position of texel `q` at view depth `z`.
    fn at(&self, q: &NodeRef, z: NodeRef) -> NodeRef {
        let steps = |axis: NodeRef, origin: NodeRef| axis.sub(origin).to(Type::F32);
        self.origin
            .add(self.dx.mul(steps(q.x(), self.coord.x())))
            .add(self.dy.mul(steps(q.y(), self.coord.y())))
            .mul(z)
    }
}

/// A tap of `spatialVariance()`: the two signals, and whether it lies on the
/// same surface.
#[derive(Clone)]
struct Tap {
    signal: NodeRef,
    same: NodeRef,
}

/// `spatialVariance( coord, surface, load )` — the variance of the noise of a
/// texel, spatially: from the second differences of the luminance and alpha of
/// the texels around it on the same surface, which do not see gradients of the
/// signal, unlike the variance of a window. `load` gives a texel's surface and
/// value.
fn spatial_variance(
    s: &mut Stack,
    coord: &NodeRef,
    size: &NodeRef,
    surface: &NodeRef,
    load: impl Fn(&mut Stack, &NodeRef) -> (NodeRef, NodeRef),
) -> NodeRef {
    // The 21 taps of a 5x5 window without its corners, each loaded once.
    let mut taps: HashMap<(i32, i32), Tap> = HashMap::new();
    let mut tap = |s: &mut Stack, x: i32, y: i32| -> Tap {
        if let Some(tap) = taps.get(&(x, y)) {
            return tap.clone();
        }
        let q = neighbor(coord, ivec2(x, y), size.to(Type::IVec2));
        let (other, value) = load(s, &q);
        let same = other
            .w()
            .equal(surface.w())
            .and(abs(other.z().sub(surface.z())).less_than(abs(surface.z()).mul(0.05).add(1e-6)));
        let tap = Tap {
            signal: s.var(vec2_join(vec![luminance(value.rgb()), value.a()])),
            same: s.var(same),
        };
        taps.insert((x, y), tap.clone());
        tap
    };

    // Sums of dl^2, da^2, count.
    let sum = s.var(vec3(0.0, 0.0, 0.0));
    for y in -1..=1 {
        for x in -1..=1 {
            let c = tap(s, x, y);
            for (dx, dy) in [(1, 0), (0, 1)] {
                let a = tap(s, x - dx, y - dy);
                let b = tap(s, x + dx, y + dy);
                s.when(c.same.and(a.same).and(b.same), |s| {
                    let d = a.signal.add(b.signal).sub(c.signal.mul(2.0));
                    s.push(sum.add_assign(vec3_join(vec![d.mul(d.clone()), float(1.0)])));
                });
            }
        }
    }

    // The second difference of independent noise has 6 times its variance.
    let variance = s.var(sum.xy().div(sum.z().mul(6.0).max(1e-6)));
    let center = tap(s, 0, 0).signal;
    s.when(sum.z().equal(0.0), |s| {
        s.push(variance.assign(center.pow2()));
    });
    variance
}

impl DenoiseState {
    fn size(&self) -> &NodeRef {
        &self.uniforms.size.0
    }

    /// `_guideUV( coord )` — screen space: the texel of the scene's depth of a
    /// texel of the input, and its uv.
    fn guide_uv(&self, coord: &NodeRef) -> (NodeRef, NodeRef) {
        let depth = self.depth_texture();
        let guide_size = to_const(
            None,
            texture_size(TextureSource::Depth(depth.clone()), int(0)).to(Type::Vec2),
        );
        let guide_coord = to_const(
            None,
            coord
                .to(Type::Vec2)
                .add(0.5)
                .mul(guide_size.clone())
                .div(self.size().clone())
                .to(Type::IVec2),
        );
        let guide_uv = to_const(None, guide_coord.to(Type::Vec2).add(0.5).div(guide_size));
        (guide_coord, guide_uv)
    }

    fn depth_texture(&self) -> &DepthTexture {
        self.options
            .depth
            .as_ref()
            .expect("three-rs: screen space has a depth")
    }

    /// `_viewPosition( coord, z, projectionMatrixInverse )` — screen space:
    /// the view position of a texel of the input from its view depth, on the
    /// ray through the texel scaled to the depth.
    fn view_position(
        &self,
        coord: &NodeRef,
        z: NodeRef,
        projection_matrix_inverse: &NodeRef,
    ) -> NodeRef {
        let (_, guide_uv) = self.guide_uv(coord);
        let ray = get_view_position(guide_uv, float(0.5), projection_matrix_inverse.clone());
        ray.mul(z.div(ray.z()))
    }

    /// `_gBuffer( coord )` — screen space: the guides of a texel of the input
    /// from the scene.
    fn g_buffer(&self, s: &mut Stack, coord: &NodeRef) -> GBuffer {
        let (guide_coord, guide_uv) = self.guide_uv(coord);
        let projection_inverse = &self.uniforms.projection_inverse.0;
        let depth = s.var(depth_texture_load(self.depth_texture(), guide_coord));
        let position =
            get_view_position(guide_uv.clone(), depth.clone(), projection_inverse.clone());
        let normal = match &self.options.normal {
            Some(DenoiseNormal::Sample(sample)) => sample(guide_uv.clone()).xyz(),
            Some(DenoiseNormal::Texture(map)) => texture_uv(map, guide_uv.clone()).xyz(),
            None => get_normal_from_depth(
                guide_uv.clone(),
                self.depth_texture(),
                projection_inverse.clone(),
            ),
        };
        let roughness = match &self.options.roughness {
            Some(roughness) => roughness(guide_uv.clone()).x(),
            None => float(1.0),
        };
        let id = is_background_depth(depth).select(0.0, 1.0);
        GBuffer {
            position: vec4_join(vec![position, id]),
            normal: vec4_join(vec![normal, roughness]),
            uv: guide_uv,
        }
    }

    /// `_packGuides( guides, historyLength, hitFactor )`.
    fn pack_guides(
        &self,
        guides: &GBuffer,
        history_length: NodeRef,
        hit_factor: NodeRef,
    ) -> [NodeRef; 2] {
        let id = guides.position.w();
        [
            vec4_join(vec![
                id.greater_than(0.0).select(guides.position.z(), 0.0),
                id.mul(256.0).add(history_length),
                float(0.0),
                float(0.0),
            ]),
            vec4_join(vec![
                oct_encode(guides.normal.xyz()),
                guides.normal.w(),
                hit_factor,
            ]),
        ]
    }

    /// `_guideDepth.load( q ).xy`.
    fn load_guide_depth(&self, q: &NodeRef) -> NodeRef {
        let (depth, _) = self
            .guides
            .as_ref()
            .expect("three-rs: screen space has guides");
        texture_load(depth, q.clone())
    }

    /// `_guideNormal.load( q )`.
    fn load_guide_normal(&self, q: &NodeRef) -> NodeRef {
        let (_, normal) = self
            .guides
            .as_ref()
            .expect("three-rs: screen space has guides");
        texture_load(normal, q.clone())
    }

    /// `_lengthAt( q )` — temporal: the history length of a texel, from its
    /// depth guide.
    fn length_at(&self, q: &NodeRef) -> NodeRef {
        let y = self.load_guide_depth(q).y();
        y.sub(floor(y.div(256.0)).mul(256.0))
    }

    /// `_rays( coord )` — screen space: the view positions of the texels
    /// around a texel from their view depth, interpolated from the rays of the
    /// texel and its neighbors instead of unprojecting each.
    fn rays(&self, s: &mut Stack, coord: &NodeRef) -> Rays {
        let ray = |x: f64, y: f64| {
            let uv = coord
                .to(Type::Vec2)
                .add(vec2(x, y))
                .div(self.size().clone());
            let r = get_view_position(uv, float(0.5), self.uniforms.projection_inverse.0.clone());
            r.div(r.z())
        };
        let origin = s.var(ray(0.5, 0.5));
        let dx = s.var(ray(1.5, 0.5).sub(origin.clone()));
        let dy = s.var(ray(0.5, 1.5).sub(origin.clone()));
        Rays {
            coord: coord.clone(),
            origin,
            dx,
            dy,
        }
    }

    /// `_texelAt( q, rays ).surface` — the position and id of a texel, in
    /// either space. `rays` is `None` in texture space.
    fn surface_at(&self, s: &mut Stack, q: &NodeRef, rays: Option<&Rays>) -> NodeRef {
        match (&self.options.position, rays) {
            (Some(position), _) => texture_load(position, q.clone()),
            (None, Some(rays)) => {
                let g = s.var(self.load_guide_depth(q).xy());
                vec4_join(vec![rays.at(q, g.x()), floor(g.y().div(256.0))])
            }
            (None, None) => unreachable!("screen space has rays"),
        }
    }

    /// `_texelAt( q ).normal()` — the normal and roughness of a texel.
    fn normal_at(&self, s: &mut Stack, q: &NodeRef) -> NodeRef {
        if self.options.position.is_some() {
            let Some(DenoiseNormal::Texture(normal)) = &self.options.normal else {
                unreachable!("texture space has a normal texture");
            };
            return vec4_join(vec![texture_load(normal, q.clone()).xyz(), float(1.0)]);
        }
        let n = self.load_guide_normal(q);
        let roughness = if self.options.roughness.is_some() {
            n.z()
        } else {
            float(1.0)
        };
        vec4_join(vec![oct_decode(s, n.xy()), roughness])
    }

    /// `value.rgb.mul( value.a.clamp() )` with the clamped alpha: radiance
    /// premultiplied by its coverage.
    fn premultiplied(value: &NodeRef) -> NodeRef {
        vec4_join(vec![
            value.rgb().mul(clamp01(value.a())),
            clamp01(value.a()),
        ])
    }

    /// `_createTemporalMaterial()` — the pass that writes the history.
    fn create_temporal_material(&self) -> MeshBasicNodeMaterial {
        let u = &self.uniforms;
        let size = self.size();
        let [current_target, previous_target] = self
            .history_targets
            .as_ref()
            .expect("three-rs: a temporal denoiser has a history");
        debug_assert_eq!(current_target.textures().len(), 4);
        let history = previous_target.textures();

        // The input, premultiplied by coverage in coverage mode, so that
        // texels without coverage add nothing.
        let load = |q: NodeRef| {
            let value = texture_load(&self.input, q);
            if self.options.coverage {
                Self::premultiplied(&value)
            } else {
                let alpha = if self.alpha { value.a() } else { float(1.0) };
                vec4_join(vec![value.rgb(), alpha])
            }
        };

        let mut stack = Stack::default();
        let s = &mut stack;
        let coord = to_const(None, screen_coordinate().xy().to(Type::IVec2));
        let uv = s.var(coord.to(Type::Vec2).add(0.5).div(size.clone()));
        let guides = self.g_buffer(s, &coord);
        let surface = s.var(guides.position.clone());
        let normal = s.var(guides.normal.clone());
        let current = s.var(load(coord.clone()));

        let result = s.var(current.clone());
        let fast = s.var(current.rgb());
        let variance = s.var(float(0.0));
        let history_length = s.var(float(1.0));

        // Reflections: the hit distance factor h / ( h + d ) with the distance
        // d of the surface, 1 for misses, accumulated like the color.
        let hit_factor = s.var(float(1.0));
        if self.specular {
            let h = self.sample_hit_distance(uv.clone());
            s.push(
                hit_factor.assign(
                    h.less_than(1e3)
                        .and(h.greater_than(0.0))
                        .select(h.div(h.add(length(surface.xyz()))), 1.0),
                ),
            );
        }
        let current_hit_factor = s.constant(hit_factor.clone());

        // The 3x3 neighborhood of the input: its range bounds the fast
        // history, its moments are the spatial variance of short histories.
        // Three drops the moments where nothing reads them.
        let moments = (!self.alpha || self.direct).then(|| (s.var(float(0.0)), s.var(float(0.0))));
        let current_min = s.var(current.clone());
        let current_max = s.var(current.clone());
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (0, 0),
        ] {
            let n = if (dx, dy) == (0, 0) {
                current.clone()
            } else {
                s.var(load(neighbor(&coord, ivec2(dx, dy), size.to(Type::IVec2))))
            };
            if let Some((m1, m2)) = &moments {
                let l = luminance(n.rgb());
                s.push(m1.add_assign(l.clone()));
                s.push(m2.add_assign(l.mul(l.clone())));
            }
            s.push(current_min.assign(current_min.min(n.clone())));
            s.push(current_max.assign(current_max.max(n)));
        }
        if let Some((m1, m2)) = &moments {
            s.push(m1.div_assign(9.0));
            s.push(m2.div_assign(9.0));
        }

        s.when(
            surface.w().greater_than(0.0).and(u.history_valid.0.clone()),
            |s| {
                // The current surface in the previous view.
                let world = u
                    .camera_world
                    .0
                    .mul(vec4_join(vec![surface.xyz(), float(1.0)]));
                let previous = s.var(u.previous_view.0.mul(world).xyz());
                let previous_normal = s.var(
                    u.previous_view
                        .0
                        .mul(
                            u.camera_world
                                .0
                                .mul(vec4_join(vec![normal.xyz(), float(0.0)])),
                        )
                        .xyz()
                        .normalize(),
                );

                // The motion of the surface, or of the reflected point for
                // glossy reflections (virtual motion).
                let velocity = self
                    .options
                    .velocity
                    .as_ref()
                    .expect("three-rs: a temporal denoiser has a velocity");
                let velocity = velocity(guides.uv.clone()).xy();
                let history_uv = s.var(
                    uv.sub(velocity.mul(vec2(0.5, -0.5)))
                        .add(u.jitter_delta.0.clone()),
                );

                if self.specular {
                    let hit_distance = s.var(self.sample_hit_distance(uv.clone()));
                    let view_direction = surface.xyz().normalize();
                    let virtual_position =
                        surface.xyz().add(view_direction.mul(hit_distance.clone()));

                    // The previous projection includes the previous jitter, so
                    // the history uv needs no jitter delta.
                    let clip = s.var(
                        u.previous_projection.0.mul(
                            u.previous_view.0.mul(
                                u.camera_world
                                    .0
                                    .mul(vec4_join(vec![virtual_position, float(1.0)])),
                            ),
                        ),
                    );
                    let virtual_uv = clip.xy().div(clip.w()).mul(vec2(0.5, -0.5)).add(0.5);
                    let smooth = clamp01(float(1.0).sub(normal.w().mul(2.0))).mul(
                        hit_distance
                            .greater_than(0.0)
                            .and(hit_distance.less_than(1e3))
                            .and(clip.w().greater_than(0.0))
                            .select(1.0, 0.0),
                    );
                    s.push(history_uv.assign(mix(history_uv.clone(), virtual_uv, smooth)));
                }

                // A bilinear filter of the history without the texels of other
                // surfaces; the range of the fast history over its taps bounds
                // the long one.
                let p = s.var(history_uv.mul(size.clone()).sub(0.5));
                let base = s.var(floor(p.clone()).to(Type::IVec2));
                let f = s.var(p.sub(floor(p.clone())));
                let tolerance = s.var(abs(previous.z()).mul(PLANE_TOLERANCE));

                let sum_color = s.var(vec4(0.0, 0.0, 0.0, 0.0));
                let sum_fast = s.var(vec4(0.0, 0.0, 0.0, 0.0));
                let sum_length = s.var(float(0.0));
                let sum_hit = self.specular.then(|| s.var(float(0.0)));
                let sum_weight = s.var(float(0.0));
                let fast_min = s.var(vec3(1e9, 1e9, 1e9));
                let fast_max = s.var(vec3(-1e9, -1e9, -1e9));

                for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let q = s.var(base.add(ivec2(x, y)));
                    let inside = q
                        .x()
                        .greater_than_equal(0)
                        .and(q.y().greater_than_equal(0))
                        .and(q.x().less_than(size.to(Type::IVec2).x()))
                        .and(q.y().less_than(size.to(Type::IVec2).y()));

                    s.when(inside, |s| {
                        let g = s.var(texture_load(&history[2], q.clone()).xy());
                        let tap_id = floor(g.y().div(256.0));
                        let tap = self.view_position(&q, g.x(), &u.previous_projection_inverse.0);
                        let tap_normal = s.var(texture_load(&history[3], q.clone()));
                        let plane = abs(dot(
                            oct_decode(s, tap_normal.xy()),
                            tap.sub(previous.clone()),
                        ));
                        let valid = tap_id
                            .equal(surface.w())
                            .and(plane.less_than(tolerance.clone()))
                            .and(
                                dot(oct_decode(s, tap_normal.xy()), previous_normal.clone())
                                    .greater_than(0.9),
                            );

                        s.when(valid, |s| {
                            let axis = |f: NodeRef, i: i32| if i == 0 { f.one_minus() } else { f };
                            let w = s.var(axis(f.x(), x).mul(axis(f.y(), y)));
                            let tap_fast = s.var(texture_load(&history[1], q.clone()));

                            s.push(
                                sum_color.add_assign(
                                    texture_load(&history[0], q.clone()).mul(w.clone()),
                                ),
                            );
                            s.push(sum_fast.add_assign(tap_fast.mul(w.clone())));
                            s.push(
                                sum_length.add_assign(g.y().sub(tap_id.mul(256.0)).mul(w.clone())),
                            );
                            if let Some(sum_hit) = &sum_hit {
                                s.push(sum_hit.add_assign(tap_normal.w().mul(w.clone())));
                            }
                            s.push(sum_weight.add_assign(w));
                            s.push(fast_min.assign(fast_min.min(tap_fast.rgb())));
                            s.push(fast_max.assign(fast_max.max(tap_fast.rgb())));
                        });
                    });
                }

                s.when(sum_weight.greater_than(0.01), |s| {
                    let previous_color = s.var(sum_color.div(sum_weight.clone()));
                    let previous_fast = s.var(sum_fast.div(sum_weight.clone()));
                    let age = s.var(min_of(
                        sum_length.div(sum_weight.clone()).add(1.0),
                        u.max_frames.0.clone(),
                    ));

                    // Color anti-lag (ReLAX): a short fast history, loosely
                    // bounded by the range of the current neighborhood, bounds
                    // the long history; where they diverge beyond the spread
                    // of the fast history, the long history is dropped.
                    let fast_age = age.min(FAST_FRAMES);
                    let range = current_max.rgb().sub(current_min.rgb());
                    s.push(fast.assign(mix(
                        current.rgb(),
                        previous_fast.rgb().clamp(
                            current_min.rgb().sub(range.clone()),
                            current_max.rgb().add(range.clone()),
                        ),
                        fast_age.sub(1.0).div(fast_age.clone()),
                    )));

                    let spread = fast_max
                        .sub(fast_min.clone())
                        .max(range)
                        .max(fast.mul(0.05))
                        .add(1e-3);
                    let excess = abs(previous_color.rgb().sub(fast.clone())).div(spread);
                    let lag =
                        s.var(max(max(excess.x(), excess.y()), excess.z()).smoothstep(1.0, 2.0));

                    s.push(age.assign(mix(age.clone(), 1.0, lag.clone())));
                    s.push(fast.assign(mix(fast.clone(), current.rgb(), lag)));

                    let minimum = fast_min.min(fast.clone()).min(current.rgb());
                    let maximum = fast_max.max(fast.clone()).max(current.rgb());
                    let alpha_range = current_max.a().sub(current_min.a());
                    let bounded = vec4_join(vec![
                        previous_color.rgb().clamp(minimum, maximum),
                        if self.alpha {
                            previous_color.a().clamp(
                                current_min.a().sub(alpha_range.clone()),
                                current_max.a().add(alpha_range),
                            )
                        } else {
                            float(1.0)
                        },
                    ]);

                    let a = s.var(float(1.0).div(age.clone()));
                    s.push(result.assign(mix(bounded, current.clone(), a.clone())));

                    // The exponential moving variance of the luminance, stable
                    // in half floats.
                    let d = luminance(current.rgb()).sub(luminance(previous_color.rgb()));
                    s.push(
                        variance.assign(
                            float(1.0)
                                .sub(a.clone())
                                .mul(previous_fast.w().add(a.mul(d.clone()).mul(d))),
                        ),
                    );
                    s.push(history_length.assign(age));

                    if let Some(sum_hit) = sum_hit {
                        s.push(hit_factor.assign(mix(
                            sum_hit.div(sum_weight.clone()),
                            current_hit_factor.clone(),
                            a,
                        )));
                    }
                });
            },
        );

        // The variance of the frames: temporal for long histories, spatial for
        // short ones (the 3x3 neighborhood).
        let frame_variance = moments.map(|(m1, m2)| {
            mix(
                max(m2.sub(m1.mul(m1.clone())), 0.0),
                variance.clone(),
                clamp01(history_length.sub(1.0).div(HISTORY_FIX - 1.0)),
            )
        });

        // Without alpha, the color is the input of the filter: the standard
        // deviation of its noise in alpha, -1 without data. With alpha, the
        // fast history has it, for the first pass of the 'fast' preset.
        if let (false, Some(frame_variance)) = (self.alpha, &frame_variance) {
            s.push(
                result.a().assign(
                    surface
                        .w()
                        .greater_than(0.0)
                        .select(sqrt(frame_variance.clone()), -1.0),
                ),
            );
        }

        let [depth, packed_normal] = self.pack_guides(
            &guides,
            surface.w().greater_than(0.0).select(history_length, 0.0),
            hit_factor,
        );
        let fast_variance = frame_variance.filter(|_| self.direct).unwrap_or(variance);
        create_material(
            "Denoise.temporal",
            stack,
            vec![
                result,
                vec4_join(vec![fast, fast_variance]),
                depth,
                packed_normal,
            ],
        )
    }

    /// `float( this.hitDistanceNode.sample( uv ) )`.
    fn sample_hit_distance(&self, uv: NodeRef) -> NodeRef {
        let hit_distance = self
            .options
            .hit_distance
            .as_ref()
            .expect("three-rs: a specular denoiser has a hit distance");
        hit_distance(uv).x()
    }

    /// `_createPrepareMaterial()` — estimates the noise of each texel and
    /// writes the input of the filter, with the guides in screen space without
    /// `temporal`.
    fn create_prepare_material(&self) -> MeshBasicNodeMaterial {
        let mut stack = Stack::default();
        let outputs = if self.temporal {
            self.prepare_history(&mut stack)
        } else if self.options.position.is_none() {
            self.prepare_screen(&mut stack)
        } else {
            vec![self.prepare_texture(&mut stack)]
        };
        create_material("Denoise.prepare", stack, outputs)
    }

    /// `prepare` of the `'quality'` preset in time with alpha: the accumulated
    /// color with the standard deviations of both signals.
    fn prepare_history(&self, s: &mut Stack) -> Vec<NodeRef> {
        let [current, _] = self
            .history_targets
            .as_ref()
            .expect("three-rs: a temporal denoiser has a history");
        let history = current.textures();
        let (accumulated, fast_history) = (&history[0], &history[1]);

        let coord = to_const(None, screen_coordinate().xy().to(Type::IVec2));
        let value = s.var(texture_load(accumulated, coord.clone()));
        let rays = self.rays(s, &coord);
        let surface = self.surface_at(s, &coord, Some(&rays));
        let surface = s.var(surface);
        let history_length = s.var(self.length_at(&coord).max(1.0));

        // Short histories: a spatial estimate of the variance of the frames,
        // the temporal variance of the luminance takes over as the history
        // grows.
        let frame_variance = spatial_variance(s, &coord, self.size(), &surface, |s, q| {
            let surface = self.surface_at(s, q, Some(&rays));
            (surface, texture_load(accumulated, q.clone()))
        })
        .mul(history_length.clone());
        let variance = vec2_join(vec![
            mix(
                frame_variance.x(),
                texture_load(fast_history, coord.clone()).w(),
                clamp01(history_length.sub(1.0).div(HISTORY_FIX - 1.0)),
            ),
            frame_variance.y(),
        ]);
        let deviation = s.var(sqrt(variance));
        let no_data = surface.w().equal(0.0);
        vec![
            vec4_join(vec![value.rgb(), no_data.select(-1.0, deviation.x())]),
            vec4_join(vec![
                value.a(),
                no_data.select(-1.0, deviation.y()),
                float(0.0),
                float(0.0),
            ]),
        ]
    }

    /// `prepare` of screen space without a history: the input, premultiplied
    /// by coverage, with the standard deviations, and the guides.
    fn prepare_screen(&self, s: &mut Stack) -> Vec<NodeRef> {
        let load_value = |q: &NodeRef| {
            let v = texture_load(&self.input, q.clone());
            if self.options.coverage {
                Self::premultiplied(&v)
            } else {
                v
            }
        };

        let coord = to_const(None, screen_coordinate().xy().to(Type::IVec2));
        let guides = self.g_buffer(s, &coord);
        let surface = s.var(guides.position.clone());
        let value = s.var(load_value(&coord));
        let variance = spatial_variance(s, &coord, self.size(), &surface, |s, q| {
            (self.g_buffer(s, q).position, load_value(q))
        });
        let variance = s.var(variance);
        let deviation = s.var(sqrt(variance));
        let no_data = surface.w().equal(0.0);

        let mut outputs = vec![vec4_join(vec![
            value.rgb(),
            no_data.select(-1.0, deviation.x()),
        ])];
        if self.alpha {
            outputs.push(vec4_join(vec![
                value.a(),
                no_data.select(-1.0, deviation.y()),
                float(0.0),
                float(0.0),
            ]));
        }
        outputs.extend(self.pack_guides(&guides, float(0.0), float(1.0)));
        outputs
    }

    /// `prepare` of texture space: the color with the standard deviation of
    /// its noise, -1 for texels without data, i.e. without a variance or, with
    /// coverage, without coverage.
    fn prepare_texture(&self, s: &mut Stack) -> NodeRef {
        let position = self
            .options
            .position
            .as_ref()
            .expect("three-rs: texture space has a position");
        let coverage = self.options.coverage;

        let coord = to_const(None, screen_coordinate().xy().to(Type::IVec2));
        let texel = s.var(texture_load(&self.input, coord.clone()));
        let value = s.var(texel.rgb());
        let uncovered = texel.a().less_than_equal(0.0);

        let Some(variance) = &self.options.variance else {
            let deviation = luminance(value.clone()).mul(self.uniforms.relative_noise.0.clone());
            let deviation = if coverage {
                uncovered.select(-1.0, deviation)
            } else {
                deviation
            };
            return vec4_join(vec![value, deviation]);
        };

        // The variance blurred over the 3x3 texels of the same surface like in
        // SVGF, so that a single lucky sample does not stop the filter.
        let id = s.var(texture_load(position, coord.clone()).w());
        let sum = s.var(vec2(0.0, 0.0));
        s.window(1, |s, x, y| {
            let q = s.var(neighbor(&coord, ivec2(x, y), self.size().to(Type::IVec2)));
            let v = s.var(texture_load(variance, q.clone()).x());
            let weight = tent(x, y);
            s.when(
                v.greater_than_equal(0.0)
                    .and(texture_load(position, q).w().equal(id)),
                |s| {
                    s.push(sum.add_assign(vec2_join(vec![v.mul(weight.clone()), weight])));
                },
            );
        });

        let no_data = texture_load(variance, coord).x().less_than(0.0);
        let no_data = if coverage {
            no_data.or(uncovered)
        } else {
            no_data
        };
        vec4_join(vec![
            value,
            no_data.select(-1.0, sqrt(sum.x().div(sum.y().max(1e-6)))),
        ])
    }

    /// The target behind `_input` and `_inputAlpha`.
    fn source(&self, source: Source) -> &RenderTarget {
        match source {
            Source::Prepared => self.prepare_target.as_ref(),
            Source::History => self.history_targets.as_ref().map(|[current, _]| current),
            Source::Target(i) => Some(&self.targets[i]),
        }
        .expect("three-rs: the filter reads a target its mode has")
    }

    /// `_createFilterMaterial( final, direct )` — filters `_input` with holes
    /// of `_step` texels. `last` is three's `final`: whether the pass writes
    /// the output. `direct`: whether it reads the history directly (the first
    /// pass of the `'fast'` preset in time with alpha), where the deviation of
    /// the luminance comes from the fast history and alpha has no edge stop of
    /// its own.
    fn create_filter_material(
        &self,
        source: Source,
        last: bool,
        direct: bool,
    ) -> MeshBasicNodeMaterial {
        let size = self.size().to(Type::IVec2);
        let source = self.source(source).textures();
        let input = &source[0];
        let alpha = self.alpha;
        // `inputAlpha.load( q )`, which a direct pass has in the input.
        let load_alpha = |q: &NodeRef, loaded: &NodeRef| {
            if direct {
                vec4_join(vec![loaded.a(), float(0.0), float(0.0), float(0.0)])
            } else {
                texture_load(&source[1], q.clone())
            }
        };

        let mut stack = Stack::default();
        let s = &mut stack;
        let coord = to_const(None, screen_coordinate().xy().to(Type::IVec2));
        let loaded = s.var(texture_load(input, coord.clone()));
        let rays = self
            .options
            .position
            .is_none()
            .then(|| self.rays(s, &coord));
        let surface = self.surface_at(s, &coord, rays.as_ref());
        let surface = s.var(surface);
        let center = if direct {
            let [current, _] = self
                .history_targets
                .as_ref()
                .expect("three-rs: a direct pass reads the history");
            let deviation = sqrt(
                texture_load(&current.textures()[1], coord.clone())
                    .w()
                    .max(0.0),
            );
            s.var(vec4_join(vec![
                loaded.rgb(),
                surface.w().greater_than(0.0).select(deviation, -1.0),
            ]))
        } else {
            loaded.clone()
        };
        let center_alpha = alpha.then(|| s.var(load_alpha(&coord, &loaded)));
        let result = s.var(center.clone());
        let result_alpha = center_alpha.as_ref().map(|a| s.var(a.clone()));

        s.when(
            surface
                .w()
                .greater_than(0.0)
                .and(center.a().greater_than_equal(0.0)),
            |s| {
                let center = FilterCenter {
                    coord: &coord,
                    size: &size,
                    input,
                    rays: rays.as_ref(),
                    surface: &surface,
                    center: &center,
                    center_alpha: center_alpha.as_ref(),
                    direct,
                };
                let sums = self.filter_taps(s, &center, &load_alpha);
                // Zero without a valid normal.
                s.when(sums.moments.x().greater_than(0.0), |s| {
                    self.filter_resolve(s, &sums, direct, &result, result_alpha.as_ref());
                });
            },
        );

        let outputs = if last {
            vec![if self.options.coverage {
                // The radiance again, the weighted mean of the radiance of the
                // texels with coverage.
                let coverage = result_alpha.expect("coverage is a second signal").x();
                vec4_join(vec![
                    coverage
                        .greater_than(1e-4)
                        .select(result.rgb().div(coverage.max(1e-4)), vec3(0.0, 0.0, 0.0)),
                    clamp01(coverage),
                ])
            } else if let Some(result_alpha) = result_alpha {
                vec4_join(vec![result.rgb(), result_alpha.x()])
            } else {
                // In time: the weight of the current frame in the history,
                // e.g. for the feedback of multi-bounce reflections.
                let weight = if self.temporal {
                    float(1.0).div(self.length_at(&coord).max(1.0))
                } else {
                    float(1.0)
                };
                vec4_join(vec![result.rgb(), weight])
            }]
        } else {
            std::iter::once(result).chain(result_alpha).collect()
        };
        let name = if last {
            "Denoise.final"
        } else {
            "Denoise.filter"
        };
        create_material(name, stack, outputs)
    }

    /// The filter's body up to the end of its loop over the taps.
    fn filter_taps(
        &self,
        s: &mut Stack,
        c: &FilterCenter,
        load_alpha: &dyn Fn(&NodeRef, &NodeRef) -> NodeRef,
    ) -> FilterSums {
        let u = &self.uniforms;
        let FilterCenter {
            coord,
            size,
            input,
            rays,
            surface,
            center,
            center_alpha,
            direct,
        } = *c;
        let step = &u.step.0;
        let roughness = self.options.roughness.is_some();
        // 'fast': a flat kernel, at strides 1 and 3 two passes tile one 9x9
        // box, where a peaked kernel would leave a grid; 'quality': the
        // weights 1/4, 1/2 and 1/4 along each axis, and a linear fit.
        let fit = self.options.quality != DenoiseQuality::Fast;
        let kernel = |t: NodeRef| {
            if fit {
                float(2.0).sub(t).div(4.0)
            } else {
                float(1.0)
            }
        };

        let normal_roughness = self.normal_at(s, coord);
        let normal_roughness = s.var(normal_roughness);
        let normal = normal_roughness.xyz();
        let center_luminance = s.var(luminance(center.rgb()));

        // SVGF: the deviation of a texel is blurred over the 3x3 texels of the
        // same surface first, where it was not yet, so that a single lucky
        // sample does not stop the filter.
        let center_deviation = s.var(center.a());
        s.when(u.blur_deviation.0.clone(), |s| {
            let sum = s.var(vec2(0.0, 0.0));
            s.window(1, |s, x, y| {
                let q = s.var(neighbor(coord, ivec2(x, y), size.clone()));
                let v = s.var(texture_load(input, q.clone()).a());
                let k = tent(x, y);
                let other = self.surface_at(s, &q, rays);
                s.when(
                    v.greater_than_equal(0.0).and(other.w().equal(surface.w())),
                    |s| {
                        s.push(sum.add_assign(vec2_join(vec![v.mul(v.clone()).mul(k.clone()), k])));
                    },
                );
            });
            s.push(center_deviation.assign(sqrt(sum.x().div(sum.y().max(1e-6)))));
        });

        let scale = |deviation: NodeRef| float(1.0).div(u.luminance_phi.0.mul(deviation).add(1e-6));
        let luminance_scale = s.var(scale(center_deviation.clone()));
        let alpha_stop = center_alpha
            .filter(|_| !direct)
            .map(|center_alpha| (center_alpha, s.var(scale(center_alpha.y()))));

        // Glossy surfaces: a narrower normal lobe, from the roughness.
        let mut normal_phi = u.normal_phi.0.clone();
        let mut lobe_footprint = None;
        if roughness {
            let a = normal_roughness.w().mul(normal_roughness.w());
            let lobe = max(atan(a.mul(1.5)), 0.02);
            normal_phi = s.var(max(
                u.normal_phi.0.clone(),
                min_of(float(1.386).div(lobe.mul(lobe.clone())), 2048.0),
            ));
            if self.specular && self.temporal {
                // The footprint of the reflection lobe on screen in texels
                // (ReBLUR, ReLAX): the tangent of the lobe angle times the hit
                // distance factor, times the texels per unit of the factor.
                let center_hit = s.var(self.load_guide_normal(coord).w());
                let footprint = s.var(
                    a.mul(1.7)
                        .mul(center_hit.clone())
                        .mul(u.footprint_scale.0.clone())
                        .max(0.5),
                );
                lobe_footprint = Some((footprint, center_hit));
            }
        }

        let zero = |s: &mut Stack| s.var(vec3(0.0, 0.0, 0.0));
        let sums = FilterSums {
            moments: zero(s),
            sum: zero(s),
            noise: zero(s),
            fit: fit.then(|| FitSums {
                spread: zero(s),
                sum_x: zero(s),
                sum_y: zero(s),
                noise_spread: zero(s),
            }),
            alpha: center_alpha.map(|_| (s.var(float(0.0)), s.var(float(0.0)))),
        };

        // The taps are loops, unrolled ones would make shaders that take
        // seconds to compile on some platforms.
        s.window(1, |s, x, y| {
            let fx = s.var(x.to(Type::F32));
            let fy = s.var(y.to(Type::F32));
            let kernel_weight = s.var(kernel(abs(fx.clone())).mul(kernel(abs(fy.clone()))));
            let q = s.var(coord.add(ivec2(x, y).mul(step.clone())));
            let inside = q
                .x()
                .greater_than_equal(0)
                .and(q.y().greater_than_equal(0))
                .and(q.x().less_than(size.x()))
                .and(q.y().less_than(size.y()));

            s.when(inside, |s| {
                let other = self.surface_at(s, &q, rays);
                let other = s.var(other);
                let tap_loaded = s.var(texture_load(input, q.clone()));
                let value = if direct {
                    vec4_join(vec![tap_loaded.rgb(), center_deviation.clone()])
                } else {
                    tap_loaded.clone()
                };

                // A tap counts if it has data and lies on the same surface,
                // e.g. the same chart.
                let counts = other
                    .w()
                    .equal(surface.w())
                    .and(value.a().greater_than_equal(0.0));
                s.when(counts, |s| {
                    let other_normal = self.normal_at(s, &q);
                    let other_normal = s.var(other_normal);
                    let offset = other.xyz().sub(surface.xyz());
                    let plane =
                        abs(dot(normal.clone(), offset.clone())).div(length(offset).add(1e-9));
                    let similarity =
                        max(dot(normal.clone(), other_normal.xyz()), 0.0).pow(normal_phi.clone());
                    let difference = s.var(
                        abs(luminance(value.rgb()).sub(center_luminance.clone()))
                            .mul(luminance_scale.clone()),
                    );

                    let value_alpha = center_alpha.map(|_| s.var(load_alpha(&q, &tap_loaded)));
                    if let (Some(value_alpha), Some((center_alpha, alpha_scale))) =
                        (&value_alpha, &alpha_stop)
                    {
                        s.push(difference.add_assign(
                            abs(value_alpha.x().sub(center_alpha.x())).mul(alpha_scale.clone()),
                        ));
                    }

                    let mut exponent = plane.div(u.plane_phi.0.clone()).add(difference);
                    if roughness {
                        exponent = exponent.add(
                            abs(other_normal.w().sub(normal_roughness.w())).mul(ROUGHNESS_PHI),
                        );
                    }
                    if let Some((footprint, center_hit)) = &lobe_footprint {
                        // Taps outside the lobe footprint and with other hit
                        // distances count less.
                        let distance =
                            vec2_join(vec![fx.clone(), fy.clone()]).mul(step.to(Type::F32));
                        exponent = exponent
                            .add(
                                dot(distance.clone(), distance)
                                    .div(footprint.mul(footprint.clone())),
                            )
                            .add(
                                abs(self.load_guide_normal(&q).w().sub(center_hit.clone()))
                                    .mul(HIT_DISTANCE_PHI),
                            );
                    }

                    let weight = s.var(
                        similarity
                            .mul(exp(exponent.negate()))
                            .mul(kernel_weight.clone()),
                    );
                    let deviation2 = s.var(weight.pow2().mul(value.a().pow2()));

                    let first_order = |w: &NodeRef| {
                        vec3_join(vec![w.clone(), w.mul(fx.clone()), w.mul(fy.clone())])
                    };
                    s.push(sums.moments.add_assign(first_order(&weight)));
                    s.push(sums.sum.add_assign(value.rgb().mul(weight.clone())));
                    s.push(sums.noise.add_assign(first_order(&deviation2)));

                    if let Some(sums) = &sums.fit {
                        let second_order = |w: &NodeRef| {
                            vec3_join(vec![
                                w.mul(fx.mul(fx.clone())),
                                w.mul(fx.mul(fy.clone())),
                                w.mul(fy.mul(fy.clone())),
                            ])
                        };
                        s.push(sums.spread.add_assign(second_order(&weight)));
                        s.push(
                            sums.sum_x
                                .add_assign(value.rgb().mul(weight.mul(fx.clone()))),
                        );
                        s.push(
                            sums.sum_y
                                .add_assign(value.rgb().mul(weight.mul(fy.clone()))),
                        );
                        s.push(sums.noise_spread.add_assign(second_order(&deviation2)));
                    }

                    if let (Some(value_alpha), Some((sum_a, noise_a))) = (&value_alpha, &sums.alpha)
                    {
                        s.push(sum_a.add_assign(weight.mul(value_alpha.x())));
                        s.push(noise_a.add_assign(weight.pow2().mul(value_alpha.y().pow2())));
                    }
                });
            });
        });
        sums
    }

    /// The filter's result from its sums.
    fn filter_resolve(
        &self,
        s: &mut Stack,
        sums: &FilterSums,
        direct: bool,
        result: &NodeRef,
        result_alpha: Option<&NodeRef>,
    ) {
        let FilterSums {
            moments,
            sum,
            noise,
            fit,
            alpha,
        } = sums;
        if let Some(FitSums {
            spread,
            sum_x,
            sum_y,
            noise_spread,
        }) = fit
        {
            // A weighted linear fit over the taps, in units of the step: the
            // first row of the inverse of the regularized normal matrix.
            let ridge = moments.x().mul(0.1);
            let (a, b, c) = (moments.x(), moments.y(), moments.z());
            let d = spread.x().add(ridge.clone());
            let e = spread.y();
            let f = spread.z().add(ridge);
            let row = s.var(vec3_join(vec![
                d.mul(f.clone()).sub(e.pow2()),
                c.mul(e.clone()).sub(b.mul(f)),
                b.mul(e).sub(c.mul(d)),
            ]));
            let determinant = a.mul(row.x()).add(b.mul(row.y())).add(c.mul(row.z()));
            s.push(row.assign(row.div(determinant)));

            let value = sum
                .mul(row.x())
                .add(sum_x.mul(row.y()))
                .add(sum_y.mul(row.z()))
                .max(0.0);
            let value_noise = row
                .x()
                .pow2()
                .mul(noise.x())
                .add(row.y().pow2().mul(noise_spread.x()))
                .add(row.z().pow2().mul(noise_spread.z()))
                .add(row.x().mul(row.y()).mul(noise.y()).mul(2.0))
                .add(row.x().mul(row.z()).mul(noise.z()).mul(2.0))
                .add(row.y().mul(row.z()).mul(noise_spread.y()).mul(2.0));

            // The noise of the fit, with independent noise of the taps.
            s.push(result.assign(vec4_join(vec![value, sqrt(value_noise.max(0.0))])));
        } else {
            s.push(result.assign(vec4_join(vec![
                sum.div(moments.x()),
                sqrt(noise.x()).div(moments.x()),
            ])));
        }

        // Alpha: the weighted mean; after a direct pass, without an edge stop.
        if let (Some(result_alpha), Some((sum_a, noise_a))) = (result_alpha, alpha) {
            let deviation = if direct {
                float(1e3)
            } else {
                sqrt(noise_a.clone()).div(moments.x())
            };
            s.push(result_alpha.assign(vec4_join(vec![
                sum_a.div(moments.x()),
                deviation,
                float(0.0),
                float(0.0),
            ])));
        }
    }

    /// `_createResolveMaterial()` — texture space: writes the output and fills
    /// the texels without data with the mean of the denoised texels within two
    /// texels. With coverage, the alpha of the output is 1 at the texels with
    /// data and 0 elsewhere.
    fn create_resolve_material(&self) -> MeshBasicNodeMaterial {
        // `_targets[ iterations % 2 ]`: whatever `iterations` is, the target
        // that is not the output.
        let input = &self.targets[1].texture();
        let size = self.size().to(Type::IVec2);
        let coverage = self.options.coverage;

        let mut stack = Stack::default();
        let s = &mut stack;
        let coord = to_const(None, screen_coordinate().xy().to(Type::IVec2));
        let center = s.var(texture_load(input, coord.clone()));
        let result = s.var(vec4_join(vec![
            center.rgb(),
            if coverage {
                center.a().greater_than_equal(0.0).select(1.0, 0.0)
            } else {
                float(1.0)
            },
        ]));

        s.when(center.a().less_than(0.0), |s| {
            let sum = s.var(vec4(0.0, 0.0, 0.0, 0.0));
            s.window(2, |s, x, y| {
                let value = s.var(texture_load(
                    input,
                    neighbor(&coord, ivec2(x, y), size.clone()),
                ));
                s.when(value.a().greater_than_equal(0.0), |s| {
                    s.push(sum.add_assign(vec4_join(vec![value.rgb(), float(1.0)])));
                });
            });
            s.when(sum.a().greater_than(0.0), |s| {
                s.push(result.assign(vec4_join(vec![
                    sum.rgb().div(sum.a()),
                    float(if coverage { 0.0 } else { 1.0 }),
                ])));
            });
        });
        create_material("Denoise.resolve", stack, vec![result])
    }
}

/// The centre texel of a filter pass, and what the taps are read with.
#[derive(Clone, Copy)]
struct FilterCenter<'a> {
    coord: &'a NodeRef,
    size: &'a NodeRef,
    input: &'a Texture,
    rays: Option<&'a Rays>,
    surface: &'a NodeRef,
    center: &'a NodeRef,
    center_alpha: Option<&'a NodeRef>,
    direct: bool,
}

/// The sums over the taps of a filter pass, with `w` a tap's weight, `s` its
/// deviation and `x`, `y` its offset in steps.
struct FilterSums {
    /// Of `w`, `w x`, `w y`.
    moments: NodeRef,
    sum: NodeRef,
    /// Of `w w s s`, times 1, `x`, `y`.
    noise: NodeRef,
    /// `'quality'`: the higher moments of the linear fit. Three drops the
    /// variables where nothing reads them.
    fit: Option<FitSums>,
    /// The second signal and its noise.
    alpha: Option<(NodeRef, NodeRef)>,
}

struct FitSums {
    /// Of `w x x`, `w x y`, `w y y`.
    spread: NodeRef,
    sum_x: NodeRef,
    sum_y: NodeRef,
    /// Of `w w s s`, times `x x`, `x y`, `y y`.
    noise_spread: NodeRef,
}
