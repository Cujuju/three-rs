//! Port of `three.js/examples/jsm/tsl/display/TRAANode.js` — temporal
//! reprojection anti-aliasing. The helpers it shares with `TAAUNode`
//! (`examples/jsm/tsl/utils/TAAUtils.js`) live in `taa_utils.rs`, and what both
//! keep of the previous frame (`examples/jsm/utils/Reprojection.js`) in
//! `reprojection.rs`.
//!
//! Every frame the camera is jittered by a sub-pixel Halton offset, the scene
//! is rendered once, and a resolve quad blends the new frame into a history
//! texture reprojected along the scene's `velocity` attachment. Over a few
//! frames the jitter averages into an anti-aliased image.
//!
//! Three's node is a `TempNode` with `updateBeforeType = FRAME`; so is this
//! one ([`TraaState`] implements [`NodeUpdate`] and is registered as the
//! updater of the resolve texture, the way `passTexture( this, … )` makes it
//! one in three). The jitter is the part that cannot live in the node itself:
//! three installs it as `OnBeforeRenderPipeline` / `OnAfterRenderPipeline`
//! callbacks from `setup()`, guarded by `renderPipelineState.viewOffsetOwner`
//! so a pipeline with two TRAA nodes jitters once. The port has no
//! `setup()`-time access to the pipeline, so [`TraaNode::attach`] does the
//! same with [`RenderPipeline::on_before_render`] and the same guard. Three's
//! callbacks only exist from the first frame's build on, so that frame is
//! unjittered; so is this one's.
//!
//! **Where the previous frame lives.** Two kinds of "previous":
//!
//! - the velocity attachment's previous matrices belong to the global
//!   `velocity` node (#163), which TRAA only tells to ignore the jitter
//!   ([`Renderer::set_velocity_projection_matrix`]);
//! - TRAA's own: the depth and the camera's matrices, which `Reprojection`
//!   stores at the bottom of [`TraaState::update_before`], after the resolve
//!   has read the previous ones, and the history colour.
//!
//! **History and resolve swap.** Three exchanges the two render targets at the
//! top of every update, so the last resolve becomes the history without a
//! copy, and points its two texture nodes at them. A texture node here binds
//! its texture when the graph is built, so the port exchanges the GPU textures
//! behind the two handles instead.
//!
//! **Order within a frame.** Three's `TRAANode.setup()` builds the depth,
//! velocity and beauty nodes before itself, so the scene pass is earlier in
//! the frame's update-before list and has rendered by the time TRAA's
//! `updateBefore()` runs (three's own command dump: scene pass, then the
//! history restart copy, the resolve, and the depth copy). The port
//! asks for what fills each input at the top of `update_before()`, in that
//! order; the frame guard makes a pass's own later reach a no-op. The order
//! shows when the depth is a pre pass's: it has rendered, shadow maps
//! included, before the scene pass begins.
//!
//! Not ported: an orthographic camera (`viewZToOrthographicDepth`), a
//! logarithmic or reversed depth buffer, a beauty node that is an `RTTNode`
//! rather than a pass attachment, and a `velocity` other than the global one
//! (`builder.context.velocity`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::{TextureSource, Type};
use crate::nodes::tsl::{
    all, block, call, float, int, ivec2, length, max, mix, safe_half_float, shader_fn, struct_get,
    texture_load, texture_size, texture_uv, to_const, to_var, uv,
};
use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType};
use crate::objects::QuadMesh;
use crate::renderer::{RenderPipeline, RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{DepthTexture, Texture, TextureFilter, TextureType};

use super::reprojection::{Reprojection, Uniform};
use super::taa_utils::{
    clip_aabb, current_depth_struct, flicker_reduction, sample_current_depth, Jitter,
};

/// `TRAANode.depthThreshold`: how far the current depth may sit in front of
/// the reprojected one before the history counts as disoccluded.
const DEPTH_THRESHOLD: f64 = 0.0005;
/// `TRAANode.edgeDepthDiff`: a 3×3 depth range wider than this is an edge,
/// where disocclusion is not trusted.
const EDGE_DEPTH_DIFF: f64 = 0.001;
/// `TRAANode.maxVelocityLength`, in pixels: the motion at which the current
/// frame's weight saturates.
const MAX_VELOCITY_LENGTH: f64 = 128.0;

/// `traa( beautyNode, depthNode, velocityNode, camera )`.
///
/// As with the other display nodes, the inputs are the textures three's
/// `convertToTexture()` / `getTextureNode()` would hand over: the scene pass's
/// `output` attachment, its depth texture and its `velocity` attachment. The
/// depth can be a pre pass's. The velocity's pass must have an MRT with
/// `velocity` on it, and the camera must be the passes'.
pub fn traa(
    beauty: &Texture,
    depth: &DepthTexture,
    velocity: &Texture,
    camera: Rc<RefCell<PerspectiveCamera>>,
) -> TraaNode {
    TraaNode::new(beauty, depth, velocity, camera)
}

/// `TRAANode` — see the module docs.
pub struct TraaNode(Rc<TraaState>);

/// The node's state, shared with the renderer's update-before registry.
pub(crate) struct TraaState {
    /// The depth, velocity and beauty textures, in the order `setup()` builds
    /// their nodes, and so the order what fills them runs in.
    inputs: [usize; 3],
    /// `this.beautyNode`'s texture.
    beauty: Texture,
    /// `this.depthNode.value`, a pass's depth attachment.
    depth: DepthTexture,
    /// `this.camera`.
    camera: Rc<RefCell<PerspectiveCamera>>,
    /// `this._historyRenderTarget`.
    history: RenderTarget,
    /// `this._resolveRenderTarget`.
    resolve: RenderTarget,
    /// `_quadMesh` with `this._resolveMaterial`, rebuilt when
    /// `useSubpixelCorrection` changes.
    quad: RefCell<QuadMesh>,
    /// `this.useSubpixelCorrection`.
    use_subpixel_correction: Cell<bool>,
    /// `this._textureNode` — `passTexture( this, resolve.texture )`.
    node: NodeRef,
    /// `this._jitterIndex`, `this._originalProjectionMatrix` and
    /// `this._viewOffsetEnabled`.
    jitter: Jitter,
    /// `this._cameraNearFar`.
    near_far: Uniform,
    /// `this._reprojection`.
    reprojection: Reprojection,
}

impl TraaNode {
    /// `new TRAANode( beautyNode, depthNode, velocityNode, camera )`, with
    /// the material `setup()` gives it.
    pub fn new(
        beauty: &Texture,
        depth: &DepthTexture,
        velocity: &Texture,
        camera: Rc<RefCell<PerspectiveCamera>>,
    ) -> Self {
        let options = || RenderTargetOptions {
            texture_type: TextureType::HalfFloat,
            samples: 0,
            depth_buffer: false,
            min_filter: TextureFilter::Linear,
            mag_filter: TextureFilter::Linear,
        };
        // `new RenderTarget( 1, 1, { depthBuffer: false, type: HalfFloatType
        // } )`, twice. Both are a history in turn, and so a restart's copy
        // destination.
        let history = RenderTarget::new_with_options(1, 1, options())
            .expect("three-rs: the TRAA history target is a colour type");
        history.set_texture_name(0, "TRAA / History");
        history.set_copy_destination();
        let resolve = RenderTarget::new_with_options(1, 1, options())
            .expect("three-rs: the TRAA resolve target is a colour type");
        resolve.set_texture_name(0, "TRAA / Resolve");
        resolve.set_copy_destination();

        let near_far = Uniform::new(Type::Vec2, vec![0.0, 0.0]);
        let reprojection = Reprojection::new(depth, velocity, camera.clone());
        let material = resolve_material(&ResolveInputs {
            beauty,
            depth,
            history: &history.texture(),
            reprojection: &reprojection,
            near_far: &near_far.node,
            use_subpixel_correction: true,
        });

        let node = to_var(None, texture_uv(&resolve.texture(), uv()));

        let state = Rc::new(TraaState {
            inputs: [depth.id(), velocity.id(), beauty.id()],
            beauty: beauty.clone(),
            depth: depth.clone(),
            camera,
            history,
            resolve,
            quad: RefCell::new(QuadMesh::new(material)),
            use_subpixel_correction: Cell::new(true),
            node,
            jitter: Jitter::new(),
            near_far,
            reprojection,
        });
        register_texture_update(state.resolve.texture().id(), &state);
        Self(state)
    }

    /// `traaNode.getTextureNode()` — the resolved frame, for the graph
    /// downstream (usually the pipeline's `outputNode`).
    pub fn node(&self) -> NodeRef {
        self.0.node.clone()
    }

    /// The `TRAA / Resolve` quad material, for `examples/dump_wgsl.rs` and the
    /// dump gate.
    #[doc(hidden)]
    pub fn quad_material(&self) -> MeshBasicNodeMaterial {
        self.0.quad.borrow().material.clone()
    }

    /// `traaNode.useSubpixelCorrection = value` — whether the minimum
    /// weight of the current frame rises with how sub-pixel the velocity
    /// is. On by default; `webgpu_postprocessing_ao` turns it off. Three
    /// reads the flag in `setup()`, so the resolve shader is rebuilt here.
    pub fn set_use_subpixel_correction(&self, on: bool) {
        let state = &self.0;
        if state.use_subpixel_correction.replace(on) == on {
            return;
        }
        state.quad.borrow_mut().material = resolve_material(&ResolveInputs {
            beauty: &state.beauty,
            depth: &state.depth,
            history: &state.history.texture(),
            reprojection: &state.reprojection,
            near_far: &state.near_far.node,
            use_subpixel_correction: on,
        });
    }

    /// The `OnBeforeRenderPipeline` / `OnAfterRenderPipeline` half of
    /// `TRAANode.setup()`: jitter the camera before the pipeline renders,
    /// clear the jitter after. Call once, on the pipeline whose output this
    /// node feeds. The first frame stays unjittered, as three's does.
    ///
    /// Three's `viewOffsetOwner` guard is kept: when the pipeline already has
    /// an owner (a second TRAA node), nothing is installed and that node's
    /// jitter serves both.
    pub fn attach(&self, pipeline: &mut RenderPipeline) {
        if !pipeline.claim_view_offset() {
            return;
        }
        let before = self.0.clone();
        pipeline.on_before_render(Box::new(move |renderer: &mut Renderer| {
            if before.jitter.skip_first_frame() {
                return;
            }
            let (width, height) = renderer.drawing_buffer_size();
            let mut camera = before.camera.borrow_mut();
            before
                .jitter
                .set_view_offset(renderer, &mut camera, width, height);
        }));
        let after = self.0.clone();
        pipeline.on_after_render(Box::new(move |renderer: &mut Renderer| {
            let mut camera = after.camera.borrow_mut();
            after.jitter.clear_view_offset(renderer, &mut camera);
        }));
    }
}

impl TraaState {
    /// `TRAANode.setSize( width, height )`.
    fn set_size(&self, width: u32, height: u32) {
        self.history.set_size(width, height);
        self.resolve.set_size(width, height);
    }
}

impl NodeUpdate for TraaState {
    /// `this.updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// `TRAANode.updateBefore( frame )`.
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

        // Keep the TRAA in sync with the dimensions of the beauty node.
        let (width, height) = self.beauty.size();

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
            // Seed the history with the beauty buffer, or the frames after a
            // resize fade in from the black the history was cleared with.
            renderer.copy_render_texture(&self.beauty, &self.history.texture());
        }

        // Resolve.
        renderer.set_render_target(Some(self.resolve.clone()));
        renderer.render_quad(&self.quad.borrow());
        renderer.set_render_target(None);

        // Store the depth and camera matrices for the next frame.
        self.reprojection.update(&mut renderer);

        // `RendererUtils.restoreRendererState( renderer, _rendererState )`.
        drop(renderer);
        true
    }
}

/// `this._resolveMaterial` with `setup()`'s `fragmentNode`.
fn resolve_material(inputs: &ResolveInputs) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = "TRAA / Resolve";
    material.fragment_node = Some(resolve_node(inputs));
    material
}

/// What `resolve()` closes over.
struct ResolveInputs<'a> {
    beauty: &'a Texture,
    depth: &'a DepthTexture,
    history: &'a Texture,
    reprojection: &'a Reprojection,
    near_far: &'a NodeRef,
    use_subpixel_correction: bool,
}

/// `TRAANode.setup()`'s `resolve` `Fn()`, the resolve material's
/// `fragmentNode`.
fn resolve_node(inputs: &ResolveInputs) -> NodeRef {
    let uv_node = uv();
    // Assumes all the buffers share the same size.
    let texture_size = texture_size(TextureSource::Texture2D(inputs.beauty.clone()), int(0));
    let position_texel = uv_node.mul(texture_size.clone());

    // Sample the closest and farthest depths in the current buffer.
    let layout = current_depth_struct();
    let current_depth = sample_current_depth(inputs.depth, &position_texel, &layout);
    let closest_depth = struct_get(&current_depth, &layout, "closestDepth");
    let closest_position_texel = struct_get(&current_depth, &layout, "closestPositionTexel");
    let farthest_depth = struct_get(&current_depth, &layout, "farthestDepth");

    // Sample the previous depth.
    let history_uv = to_const(
        None,
        inputs
            .reprojection
            .get_history_uv(&uv_node, closest_position_texel),
    );
    let previous_depth = inputs
        .reprojection
        .get_previous_depth(&history_uv, inputs.near_far);

    // The history is valid when the UV is in range and there is no
    // disocclusion, except on edges.
    let is_valid_uv =
        all(history_uv.greater_than_equal(0.0)).and(all(history_uv.less_than_equal(1.0)));
    let is_edge = farthest_depth
        .sub(closest_depth.clone())
        .greater_than(EDGE_DEPTH_DIFF);
    let is_disocclusion = closest_depth
        .sub(previous_depth)
        .greater_than(DEPTH_THRESHOLD);
    let has_valid_history = is_valid_uv.and(is_edge.or(is_disocclusion.not()));

    // Sample the current and previous colours, sanitized since a NaN or
    // infinite value would never leave the history.
    let current_color = safe_half_float(texture_uv(inputs.beauty, uv_node.clone()));
    let history_color = safe_half_float(texture_uv(inputs.history, history_uv.clone()));

    // Increase the weight towards the current frame under motion.
    let motion_factor = length(uv_node.sub(history_uv.clone()).mul(texture_size.clone()))
        .div(MAX_VELOCITY_LENGTH)
        .saturate();
    // A minimum weight.
    let current_weight = to_var(None, float(0.05));
    let mut statements = vec![history_uv.clone(), current_weight.clone()];
    if inputs.use_subpixel_correction {
        // `useSubpixelCorrection`: raise the minimum weight towards the
        // current frame the more sub-pixel the velocity is.
        statements.push(
            current_weight.add_assign(
                call(
                    &subpixel_correction(),
                    vec![uv_node.sub(history_uv), texture_size],
                )
                .mul(0.25),
            ),
        );
    }
    statements.push(current_weight.assign(has_valid_history.select(
        current_weight.add(motion_factor.clone()).saturate(),
        float(1.0),
    )));

    // Neighbourhood clipping, by variance. A reasonable gamma range is
    // [0.75, 2].
    let variance_gamma = mix(0.5, 1.0, motion_factor.one_minus().pow2());
    let clipped_history_color = variance_clipping(
        inputs.beauty,
        &position_texel,
        &current_color,
        &history_color,
        variance_gamma,
    );

    // Flicker reduction, by luminance weighting.
    block(
        statements,
        flicker_reduction(&current_color, &clipped_history_color, &current_weight),
    )
}

/// The `varianceClipping` `Fn()`: the mean and standard deviation of the 3×3
/// neighbourhood, scaled by `gamma`, and the history clipped to that box. The
/// taps go through `safeHalfFloat()` so a NaN, negative or infinite value cannot
/// spread, and are clamped to the image.
fn variance_clipping(
    beauty: &Texture,
    position_texel: &NodeRef,
    current_color: &NodeRef,
    history_color: &NodeRef,
    gamma: NodeRef,
) -> NodeRef {
    const OFFSETS: [(i64, i64); 8] = [
        (-1, -1),
        (-1, 1),
        (1, -1),
        (1, 1),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, 0),
    ];
    let moment1 = to_var(None, current_color.clone());
    let moment2 = to_var(None, current_color.pow2());
    let max_texel = to_const(
        None,
        texture_size(TextureSource::Texture2D(beauty.clone()), int(0))
            .to(Type::IVec2)
            .sub(1.0),
    );
    let mut statements = vec![moment1.clone(), moment2.clone(), max_texel.clone()];
    for (x, y) in OFFSETS {
        let neighbor_texel = position_texel
            .to(Type::IVec2)
            .add(ivec2(int(x), int(y)))
            .clamp(ivec2(int(0), int(0)), max_texel.clone());
        let neighbor = safe_half_float(texture_load(beauty, neighbor_texel));
        statements.push(moment1.add_assign(neighbor.clone()));
        statements.push(moment2.add_assign(neighbor.pow2()));
    }

    let n = float((OFFSETS.len() + 1) as f64);
    let mean = moment1.div(n.clone());
    let variance = moment2.div(n).sub(mean.pow2()).max(0.0).sqrt().mul(gamma);
    let min_color = mean.sub(variance.clone());
    let max_color = mean.add(variance);

    block(
        statements,
        call(
            &clip_aabb(),
            vec![
                mean.clamp(min_color.clone(), max_color.clone()),
                history_color.clone(),
                min_color,
                max_color,
            ],
        ),
    )
}

/// The `subpixelCorrection` `Fn()`, with its layout: how sub-pixel the
/// velocity is, in [0, 1].
fn subpixel_correction() -> Rc<crate::nodes::node::FnDef> {
    shader_fn(
        Some("subpixelCorrection"),
        vec![("velocityUV", Type::Vec2), ("textureSize", Type::IVec2)],
        Type::F32,
        |args| {
            let velocity_texel = args[0].mul(args[1].to(Type::Vec2));
            let phase = velocity_texel.fract().abs();
            let weight = max(phase.clone(), phase.one_minus());
            weight.x().mul(weight.y()).one_minus().div(0.75)
        },
    )
}
