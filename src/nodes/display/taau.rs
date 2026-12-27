//! Port of `three.js/examples/jsm/tsl/display/TAAUNode.js` — temporal
//! anti-aliased upsampling.
//!
//! The scene is rendered at a reduced resolution (the page uses
//! `setResolutionScale( 0.5 )`) and resolved to the drawing buffer's size.
//! Each output pixel reconstructs the current frame from the 3×3 input
//! texels around its closest jittered input sample — FSR 2's Lanczos2
//! approximation, `( 1 - d² ) ( 1 - d² / 4 )³`, scaled to output pixels while
//! the history is valid — and blends that into a history reprojected along the
//! scene's `velocity` attachment, clipped to the same nine taps' variance. A
//! "lock" term keeps thin, high contrast features from being clipped away. The
//! helpers it shares with `TRAANode` (`examples/jsm/tsl/utils/TAAUtils.js`)
//! live in `taa_utils.rs`, and what both keep of the previous frame
//! (`examples/jsm/utils/Reprojection.js`) in `reprojection.rs`.
//!
//! Like [`TraaNode`](super::TraaNode), the node is a `TempNode` with
//! `updateBeforeType = FRAME`: [`TaauState`] implements [`NodeUpdate`] and is
//! registered as the updater of the resolve texture. The jitter is installed
//! on the pipeline by [`TaauNode::attach`]. The first frame is unjittered, as
//! three's is, since three only registers the callbacks while that frame is
//! being built; the e2e harness grades exactly that frame.
//!
//! **History and resolve swap.** As for TRAA, three exchanges the two render
//! targets at the top of every update and the port exchanges the GPU textures
//! behind the two handles.
//!
//! **Order within a frame.** As for TRAA, the port asks for what fills
//! the depth, the velocity and the beauty, in that order, at the top of
//! `update_before()`; three's `setup()` builds those nodes before itself.
//!
//! Not ported: an orthographic camera, a logarithmic or reversed depth
//! buffer, a beauty node that is an `RTTNode` rather than a pass attachment,
//! and a `velocity` other than the global one.

use std::cell::RefCell;
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::{TextureSource, Type};
use crate::nodes::tsl::{
    all, block, call, float, int, ivec2, length, luminance, mix, safe_half_float, smoothstep,
    struct_get, texture_load, texture_size, texture_uv, to_const, to_var, uv, vec2, vec4,
};
use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType};
use crate::objects::QuadMesh;
use crate::renderer::{RenderPipeline, RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{DepthTexture, Texture, TextureFilter, TextureType};

use super::reprojection::{Reprojection, Uniform};
use super::taa_utils::{
    clip_aabb, current_depth_struct, flicker_reduction, sample_current_depth, Jitter,
};

/// `TAAUNode.depthThreshold`: how far the current depth may sit in front of
/// the reprojected one before the history counts as disoccluded.
const DEPTH_THRESHOLD: f64 = 0.0005;
/// `TAAUNode.edgeDepthDiff`: a 3×3 depth range wider than this is an edge,
/// where disocclusion is not trusted.
const EDGE_DEPTH_DIFF: f64 = 0.001;
/// `TAAUNode.maxVelocityLength`, in input pixels: the motion at which the
/// current frame's weight saturates.
const MAX_VELOCITY_LENGTH: f64 = 128.0;
/// `TAAUNode.currentFrameWeight`: the current frame's minimum weight, lower
/// than TRAA's 0.05 because one input frame covers less of the output grid.
const CURRENT_FRAME_WEIGHT: f64 = 0.025;
/// The reconstruction's 3×3 taps around the closest input texel, in three's
/// order: the centre first, which seeds the colour bounds.
const TAP_OFFSETS: [(i64, i64); 9] = [
    (0, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// `taau( beautyNode, depthNode, velocityNode, camera )`.
///
/// As with [`traa`](super::traa), the inputs are the textures three's
/// `convertToTexture()` hands over unchanged for a pass attachment: the
/// scene pass's `output` attachment, its depth texture and its `velocity`
/// attachment. The pass must have an MRT with `velocity` on it, the camera
/// must be the pass's, and the pass is normally rendered at a reduced
/// resolution scale — the node's output is always the drawing buffer's size.
pub fn taau(
    beauty: &Texture,
    depth: &DepthTexture,
    velocity: &Texture,
    camera: Rc<RefCell<PerspectiveCamera>>,
) -> TaauNode {
    TaauNode::new(beauty, depth, velocity, camera)
}

/// `TAAUNode` — see the module docs.
pub struct TaauNode(Rc<TaauState>);

/// The node's state, shared with the renderer's update-before registry and
/// the pipeline hooks.
pub(crate) struct TaauState {
    /// The depth, velocity and beauty textures, in the order `setup()` builds
    /// their nodes, and so the order what fills them runs in.
    inputs: [usize; 3],
    /// `this.beautyNode`'s texture.
    beauty: Texture,
    /// `this.camera`.
    camera: Rc<RefCell<PerspectiveCamera>>,
    /// `this._historyRenderTarget`, output-sized.
    history: RenderTarget,
    /// `this._resolveRenderTarget`, output-sized.
    resolve: RenderTarget,
    /// `_quadMesh` with `this._seedMaterial`.
    seed_quad: QuadMesh,
    /// `_quadMesh` with `this._resolveMaterial`.
    resolve_quad: QuadMesh,
    /// `this._textureNode` — `passTexture( this, resolve.texture )`.
    node: NodeRef,
    /// `this._jitterIndex`, `this._originalProjectionMatrix` and
    /// `this._viewOffsetEnabled`.
    jitter: Jitter,
    /// `this._jitterOffset`, in input pixels.
    jitter_offset: Uniform,
    /// `this._cameraNearFar`.
    near_far: Uniform,
    /// `this._reprojection`.
    reprojection: Reprojection,
}

impl TaauNode {
    /// `new TAAUNode( beautyNode, depthNode, velocityNode, camera )`, with
    /// the two materials `setup()` gives it.
    pub fn new(
        beauty: &Texture,
        depth: &DepthTexture,
        velocity: &Texture,
        camera: Rc<RefCell<PerspectiveCamera>>,
    ) -> Self {
        // `new RenderTarget( 1, 1, { depthBuffer: false, type: HalfFloatType
        // } )`.
        let target = |name: &str| {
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
            .expect("three-rs: a TAAU target is a colour type");
            target.set_texture_name(0, name);
            target
        };
        let history = target("TAAU / History");
        let resolve = target("TAAU / Resolve");

        let jitter_offset = Uniform::new(Type::Vec2, vec![0.0, 0.0]);
        let near_far = Uniform::new(Type::Vec2, vec![0.0, 0.0]);
        let reprojection = Reprojection::new(depth, velocity, camera.clone());

        let resolve_material = resolve_material(&ResolveInputs {
            beauty,
            depth,
            history: &history.texture(),
            reprojection: &reprojection,
            jitter: &jitter_offset.node,
            near_far: &near_far.node,
        });

        let node = to_var(None, texture_uv(&resolve.texture(), uv()));

        let state = Rc::new(TaauState {
            inputs: [depth.id(), velocity.id(), beauty.id()],
            beauty: beauty.clone(),
            camera,
            history,
            resolve,
            seed_quad: QuadMesh::new(seed_material(beauty)),
            resolve_quad: QuadMesh::new(resolve_material),
            node,
            jitter: Jitter::new(),
            jitter_offset,
            near_far,
            reprojection,
        });
        register_texture_update(state.resolve.texture().id(), &state);
        Self(state)
    }

    /// `taauNode.getTextureNode()` — the resolved, output-sized frame, for
    /// the graph downstream.
    pub fn node(&self) -> NodeRef {
        self.0.node.clone()
    }

    /// `this._resolveRenderTarget.texture` — what [`node`](Self::node)
    /// samples, for an effect that wants the texture itself, as the page's
    /// `sharpen( taauNode.getTextureNode() )` does.
    pub fn texture(&self) -> Texture {
        self.0.resolve.texture()
    }

    /// The `TAAU.resolve` quad material, for `examples/dump_wgsl.rs` and the
    /// dump gate.
    #[doc(hidden)]
    pub fn quad_material(&self) -> MeshBasicNodeMaterial {
        self.0.resolve_quad.material.clone()
    }

    /// The `TAAU.seed` quad material, for the dump gate.
    #[doc(hidden)]
    pub fn seed_material(&self) -> MeshBasicNodeMaterial {
        self.0.seed_quad.material.clone()
    }

    /// The `OnBeforeRenderPipeline` / `OnAfterRenderPipeline` half of
    /// `TAAUNode.setup()`: jitter the camera by a sub-pixel of the *input*
    /// resolution before the pipeline renders, clear the jitter after. Call
    /// once, on the pipeline whose output this node feeds. The first frame
    /// stays unjittered, as three's does.
    ///
    /// Three's `viewOffsetOwner` guard is kept: when the pipeline already has
    /// an owner, nothing is installed.
    pub fn attach(&self, pipeline: &mut RenderPipeline) {
        if !pipeline.claim_view_offset() {
            return;
        }
        let before = self.0.clone();
        pipeline.on_before_render(Box::new(move |renderer: &mut Renderer| {
            if before.jitter.skip_first_frame() {
                return;
            }
            // `beautyRenderTarget.texture.width / height`.
            let (width, height) = before.beauty.size();
            let mut camera = before.camera.borrow_mut();
            let (jitter_x, jitter_y) =
                before
                    .jitter
                    .set_view_offset(renderer, &mut camera, width, height);
            before.jitter_offset.value.set(vec![jitter_x, jitter_y]);
        }));
        let after = self.0.clone();
        pipeline.on_after_render(Box::new(move |renderer: &mut Renderer| {
            let mut camera = after.camera.borrow_mut();
            after.jitter.clear_view_offset(renderer, &mut camera);
        }));
    }
}

impl TaauState {
    /// `TAAUNode.setSize( outputWidth, outputHeight )`.
    fn set_size(&self, width: u32, height: u32) {
        self.history.set_size(width, height);
        self.resolve.set_size(width, height);
    }
}

impl NodeUpdate for TaauState {
    /// `this.updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// `TAAUNode.updateBefore( frame )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        // What fills the inputs first, in the order `setup()` builds them —
        // see the module docs.
        for input in self.inputs {
            if let Some(pass) = crate::nodes::frame::texture_update(input) {
                renderer.update_before_node(&pass);
            }
        }

        {
            let camera = self.camera.borrow();
            self.near_far.value.set(vec![camera.near, camera.far]);
        }
        self.reprojection.sync_camera();

        // The output dimensions are the drawing buffer's.
        let (width, height) = renderer.drawing_buffer_size();

        // `_rendererState = RendererUtils.resetRendererState( renderer, … )`.
        let mut renderer = renderer.reset_state();

        let needs_restart =
            self.reprojection.needs_history_reset() || self.history.size() != (width, height);
        self.set_size(width, height);

        // Make sure everything the resolve binds is allocated: a resize drops
        // the targets' GPU textures.
        renderer.init_render_target(&self.history);
        renderer.init_render_target(&self.resolve);
        self.reprojection.init(&mut renderer);

        // Swap history and resolve — see the module docs.
        self.history.texture().swap_gpu(&self.resolve.texture());

        // Every time the dimensions change the history needs fresh data.
        if needs_restart {
            // Seed the history with a bilinear upscale of the current beauty
            // buffer, or the first frames after a resize fade in from black.
            renderer.set_render_target(Some(self.history.clone()));
            renderer.render_quad(&self.seed_quad);
            renderer.set_render_target(None);
        }

        // Resolve.
        renderer.set_render_target(Some(self.resolve.clone()));
        renderer.render_quad(&self.resolve_quad);
        renderer.set_render_target(None);

        // Store the depth and camera matrices for the next frame.
        self.reprojection.update(&mut renderer);

        // `RendererUtils.restoreRendererState( renderer, _rendererState )`.
        drop(renderer);
        true
    }
}

/// `this._seedMaterial`: the beauty buffer sampled bilinearly at output UVs.
fn seed_material(beauty: &Texture) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = "TAAU.seed";
    material.fragment_node = Some(texture_uv(beauty, uv()));
    material
}

/// `this._resolveMaterial` with `setup()`'s `fragmentNode`.
fn resolve_material(inputs: &ResolveInputs) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = "TAAU.resolve";
    material.fragment_node = Some(resolve_node(inputs));
    material
}

/// What `setup()`'s `resolve` `Fn()` closes over.
struct ResolveInputs<'a> {
    beauty: &'a Texture,
    depth: &'a DepthTexture,
    history: &'a Texture,
    reprojection: &'a Reprojection,
    jitter: &'a NodeRef,
    near_far: &'a NodeRef,
}

/// `vec2( 0.5 ).add( this._jitterOffset )` — where in its texel an input
/// sample was rendered. Three builds a fresh node at each use, so each is
/// spelled out in place.
fn sample_center(jitter: &NodeRef) -> NodeRef {
    vec2(0.5, 0.5).add(jitter.clone())
}

/// What the nine taps gather, and the statements that gather it.
struct Reconstruction {
    statements: Vec<NodeRef>,
    sum_color: NodeRef,
    sum_weight: NodeRef,
    moment1: NodeRef,
    moment2: NodeRef,
    center_color: NodeRef,
    sample_min: NodeRef,
    sample_max: NodeRef,
}

/// The 9-tap Lanczos2 reconstruction of the current frame, gathering the
/// moments for the variance clip and the colour bounds for the deringing on
/// the way.
#[inline(never)]
fn reconstruct(
    beauty: &Texture,
    p_in: &NodeRef,
    closest_tap: &NodeRef,
    jitter: &NodeRef,
    kernel_scale: &NodeRef,
) -> Reconstruction {
    let sum_color = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let sum_weight = to_var(None, float(0.0));
    let moment1 = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let moment2 = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let mut statements = vec![
        sum_color.clone(),
        sum_weight.clone(),
        moment1.clone(),
        moment2.clone(),
        kernel_scale.clone(),
    ];
    let mut bounds: Option<(NodeRef, NodeRef, NodeRef)> = None;
    for (x, y) in TAP_OFFSETS {
        let tap = to_const(None, closest_tap.add(ivec2(int(x), int(y))));
        // The tap keeps its position for the weight, the read is clamped to
        // the image.
        let texel = tap.clamp(
            ivec2(int(0), int(0)),
            texture_size(TextureSource::Texture2D(beauty.clone()), int(0))
                .to(Type::IVec2)
                .sub(1.0),
        );
        // `safeHalfFloat()` keeps NaN, negative and infinite values from
        // spreading.
        let c = to_const(None, safe_half_float(texture_load(beauty, texel)));
        let tap_center = tap.to(Type::Vec2).add(sample_center(jitter));
        let delta = to_const(None, p_in.sub(tap_center).mul(kernel_scale.clone()));
        let d2 = to_const(None, delta.dot(delta.clone()));
        // FSR 2's `Lanczos2ApproxSq`, factored as ( 1 - d² ) ( 1 - d² / 4 )³.
        let taper = to_const(None, d2.mul(0.25).one_minus().max(0.0));
        let w = to_const(None, d2.one_minus().mul(taper.pow2()).mul(taper.clone()));

        statements.extend([
            tap,
            c.clone(),
            delta,
            d2,
            taper,
            w.clone(),
            sum_color.add_assign(c.mul(w.clone())),
            sum_weight.add_assign(w),
            moment1.add_assign(c.clone()),
            moment2.add_assign(c.pow2()),
        ]);
        bounds = Some(match bounds {
            None => (c.clone(), c.clone(), c),
            Some((center, low, high)) => (center, low.min(c.clone()), high.max(c)),
        });
    }
    let (center_color, sample_min, sample_max) = bounds.expect("three-rs: nine taps");
    Reconstruction {
        statements,
        sum_color,
        sum_weight,
        moment1,
        moment2,
        center_color,
        sample_min,
        sample_max,
    }
}

/// `setup()`'s `resolve` `Fn()`, the resolve material's `fragmentNode`.
#[inline(never)]
fn resolve_node(inputs: &ResolveInputs) -> NodeRef {
    let uv_node = uv();
    // `vec2( this.beautyNode.size() )`. Three's builder declares it once, as
    // `let`, because several expressions read it; the port's has to be told,
    // here and wherever `to_const` stands for no `toConst()` of three's.
    let input_size_f = to_const(
        None,
        texture_size(TextureSource::Texture2D(inputs.beauty.clone()), int(0)).to(Type::Vec2),
    );

    // The output pixel's centre in input-pixel coordinates. The input
    // sample at texel ( m, n ) was rendered at ( m + 0.5 + jitter ), so the
    // closest tap is the rounded difference.
    let p_in = to_const(None, uv_node.mul(input_size_f.clone()));
    let closest_tap_f = to_const(None, p_in.sub(sample_center(inputs.jitter)).round());
    let closest_tap = to_const(None, closest_tap_f.to(Type::IVec2));

    // Depth dilation around the closest input tap.
    let layout = current_depth_struct();
    let current_depth = sample_current_depth(inputs.depth, &closest_tap_f, &layout);
    let closest_depth = struct_get(&current_depth, &layout, "closestDepth");
    let closest_position_texel = struct_get(&current_depth, &layout, "closestPositionTexel");
    let farthest_depth = struct_get(&current_depth, &layout, "farthestDepth");

    // Reproject with the velocity at the dilated depth tap.
    let history_uv = to_const(
        None,
        inputs
            .reprojection
            .get_history_uv(&uv_node, closest_position_texel),
    );
    let previous_depth = to_const(
        None,
        inputs
            .reprojection
            .get_previous_depth(&history_uv, inputs.near_far),
    );

    // History validity.
    let is_valid_uv = to_const(
        None,
        all(history_uv.greater_than_equal(0.0)).and(all(history_uv.less_than_equal(1.0))),
    );
    let is_edge = farthest_depth
        .sub(closest_depth.clone())
        .greater_than(EDGE_DEPTH_DIFF);
    let is_disocclusion = closest_depth
        .sub(previous_depth.clone())
        .greater_than(DEPTH_THRESHOLD);
    let has_valid_history = to_const(None, is_valid_uv.and(is_edge.or(is_disocclusion.not())));

    // Size the kernel in output pixels while the history is valid (FSR 2).
    let kernel_scale = to_const(
        None,
        has_valid_history.select(
            texture_size(TextureSource::Texture2D(inputs.history.clone()), int(0))
                .to(Type::Vec2)
                .div(input_size_f.clone())
                .min(1.99),
            vec2(1.0, 1.0),
        ),
    );

    let taps = reconstruct(
        inputs.beauty,
        &p_in,
        &closest_tap,
        inputs.jitter,
        &kernel_scale,
    );
    // Before the taps, what they and both branches of the selects below read.
    let mut statements = vec![
        input_size_f.clone(),
        p_in,
        closest_tap_f,
        history_uv.clone(),
        is_valid_uv.clone(),
        previous_depth.clone(),
        has_valid_history.clone(),
        closest_tap,
    ];
    statements.extend(taps.statements);

    // Negative lobes can cancel the central lobe. Fall back to the closest
    // sample for motion blending and bound ringing by the local colour range.
    let has_coverage = to_const(None, taps.sum_weight.greater_than(1e-5));
    let filtered = taps
        .sum_color
        .div(taps.sum_weight.max(1e-5))
        .clamp(taps.sample_min, taps.sample_max);
    let current_color = has_coverage.select(filtered, taps.center_color);

    // Variance clipping with the moments just gathered.
    let n = float(TAP_OFFSETS.len() as f64);
    let mean = to_const(None, taps.moment1.div(n.clone()));
    let motion_factor = length(uv_node.sub(history_uv.clone()).mul(input_size_f))
        .div(MAX_VELOCITY_LENGTH)
        .saturate();
    let variance_gamma = mix(0.5, 1.0, motion_factor.one_minus().pow2());
    let variance = taps
        .moment2
        .div(n)
        .sub(mean.pow2())
        .max(0.0)
        .sqrt()
        .mul(variance_gamma);
    let min_color = mean.sub(variance.clone());
    let max_color = mean.add(variance);

    let history_color = safe_half_float(texture_uv(inputs.history, history_uv));
    let clipped_history_color = call(
        &clip_aabb(),
        vec![
            mean.clamp(min_color.clone(), max_color.clone()),
            history_color.clone(),
            min_color,
            max_color,
        ],
    );

    // The lock: thin, high-contrast features keep their history, gated by a
    // two-sided depth change, since new geometry appearing closer makes the
    // history stale too.
    let current_luma = luminance(current_color.rgb());
    let mean_luma = to_const(None, luminance(mean.rgb()));
    let thin_feature = smoothstep(
        0.0,
        0.2,
        current_luma
            .sub(mean_luma.clone())
            .abs()
            .div(mean_luma.clone()),
    );
    let is_depth_changed = closest_depth
        .sub(previous_depth)
        .abs()
        .greater_than(DEPTH_THRESHOLD);
    let can_lock = is_valid_uv.and(is_depth_changed.not());
    let lock = can_lock.select(thin_feature, float(0.0));
    let locked_history_color = to_const(None, mix(clipped_history_color, history_color, lock));

    // Scale the coverage by the pixel area ratio and reject nonpositive sums.
    let sample_weight = has_coverage.select(
        taps.sum_weight.mul(kernel_scale.x().mul(kernel_scale.y())),
        float(0.0),
    );
    // The current frame's weight: a low baseline, biased towards the current
    // frame under motion, and all of it without a valid history.
    let current_weight = to_var(None, sample_weight.mul(CURRENT_FRAME_WEIGHT));
    statements.extend([
        mean,
        mean_luma,
        has_coverage,
        current_weight.clone(),
        current_weight.assign(
            has_valid_history.select(current_weight.add(motion_factor).saturate(), float(1.0)),
        ),
    ]);

    block(
        statements,
        flicker_reduction(&current_color, &locked_history_color, &current_weight),
    )
}
