//! Port of `three.js/examples/jsm/tsl/utils/traceLinear.js` — a linear
//! screen-space ray march against a depth buffer, the traversal under
//! [`sss`](super::sss()).
//!
//! The ray runs from `origin` to `end`, both `vec3( uv, projected depth )`.
//! A straight line in view space is a straight line there too, so a sample is
//! `origin + ( end - origin ) * s`. The march takes `steps` samples at the
//! parameters `parameter( i )`, stops at the first outside the screen, and
//! hits at the first where the ray is behind the depth buffer and
//! `accept_hit` agrees. With `refine`, a hit whose previous sample was in
//! front of the surface is then bisected eight times towards that sample.
//!
//! Upstream's function appends to the calling `Fn()`'s stack. Here it returns
//! those statements in [`TraceLinear::statements`], for the caller's
//! [`block`](crate::nodes::tsl::block), beside the nodes upstream returns.
//!
//! A variable is declared for each of the hit's values, as upstream, and the
//! node builder drops the ones nothing reads. The assignments have to be there
//! even so: the analysis counts what a block nested in a loop reads before it
//! knows the block's own statements are dead, which is why three's WGSL keeps
//! the previous sample's parameter in a march that is not refined.
//!
//! `projectionDepth( raw, near, far )` is the raw depth itself: it only
//! converts a logarithmic depth buffer, which none of the port's
//! post-processing nodes do.

use crate::nodes::tsl::{
    boolean, break_loop, float, if_else, if_then, int, is_depth_in_front, loop_n,
    pass_depth_texture_uv, to_const, to_var, vec2,
};
use crate::nodes::NodeRef;
use crate::textures::DepthTexture;

/// `traceLinear`'s bisection step count.
const REFINE_STEPS: i64 = 8;

/// A sample of the ray, as the predicates of [`TraceLinearOptions`] see it.
pub struct TraceSample {
    /// The sample's screen uv.
    pub uv: NodeRef,
    /// The sample's ray parameter, `0` at `origin` and `1` at `end`.
    pub parameter: NodeRef,
    /// The depth buffer's value at `uv`.
    pub depth: NodeRef,
    /// The parameter of the sample before, passed only during the march and
    /// only with [`TraceLinearOptions::refine`]: such a hit is refined, so it
    /// may be accepted with a wider tolerance.
    pub last_parameter: Option<NodeRef>,
}

/// `traceLinear( depthNode, origin, end, options )`'s `options`.
pub struct TraceLinearOptions<'a> {
    /// The number of samples, an `int`.
    pub steps: NodeRef,
    /// The ray parameter of a sample, from its index as a `float`.
    pub parameter: &'a dyn Fn(NodeRef) -> NodeRef,
    /// Whether a sample behind the depth buffer is a hit. With `refine` it is
    /// asked again of the refined hit. Upstream's default is `true`.
    pub accept_hit: &'a dyn Fn(TraceSample) -> NodeRef,
    /// `None` is `refine: false`. `Some` is `refine: true` with this
    /// `refineHit`, whether the ray can hit the surface it is behind at a
    /// bisection sample, by default `true` upstream.
    pub refine: Option<&'a dyn Fn(TraceSample) -> NodeRef>,
}

/// What [`trace_linear`] returns.
pub struct TraceLinear {
    /// The march, for the caller's block, ahead of any read of the rest.
    pub statements: Vec<NodeRef>,
    /// Whether the ray hit, a `bool`.
    pub hit: NodeRef,
    /// The hit's screen uv.
    pub uv: NodeRef,
    /// The depth buffer's raw value at the hit.
    pub depth: NodeRef,
    /// The hit's ray parameter.
    pub parameter: NodeRef,
}

/// `traceLinear( depthNode, origin, end, options )` — see the module docs.
/// `origin` and `end` are `vec3`s the caller has made variables or constants
/// of, since each is read several times.
pub fn trace_linear(
    depth: &DepthTexture,
    origin: &NodeRef,
    end: &NodeRef,
    options: &TraceLinearOptions,
) -> TraceLinear {
    let refine = options.refine.is_some();
    let sample_depth = |uv: NodeRef| pass_depth_texture_uv(depth, uv);

    let delta = to_const(None, end.sub(origin.clone()));

    let hit = to_var(None, boolean(false));
    let hit_uv = to_var(None, vec2(0.0, 0.0));
    let hit_depth = to_var(None, float(0.0));
    let hit_s = to_var(None, float(0.0));
    let hit_previous_s = to_var(None, float(0.0));
    let hit_previous_in_front = to_var(None, boolean(false));

    let previous_s = to_var(None, float(0.0));
    let previous_in_front = to_var(None, boolean(true));

    let uv_at = |s: &NodeRef| origin.xy().add(delta.xy().mul(s.clone()));
    let in_front_at = |s: &NodeRef, raw: &NodeRef| {
        is_depth_in_front(origin.z().add(delta.z().mul(s.clone())), raw.clone())
    };

    let march = loop_n("i", options.steps.clone(), |i| {
        let s = to_const(None, (options.parameter)(i.to_float()));
        let sample_uv = to_const(None, uv_at(&s));

        let off_screen = if_then(
            s.greater_than(1.0)
                .or(sample_uv.less_than(vec2(0.0, 0.0)).any())
                .or(sample_uv.greater_than(vec2(1.0, 1.0)).any()),
            vec![break_loop()],
        );

        let raw = to_const(None, sample_depth(sample_uv.clone()));
        let in_front = to_const(None, in_front_at(&s, &raw));

        let last_s = to_const(None, previous_s.clone());
        let last_in_front = to_const(None, previous_in_front.clone());

        let accepted = (options.accept_hit)(TraceSample {
            uv: sample_uv.clone(),
            parameter: s.clone(),
            depth: raw.clone(),
            last_parameter: refine.then(|| last_s.clone()),
        });

        let on_hit = vec![
            hit.assign(boolean(true)),
            hit_uv.assign(sample_uv.clone()),
            hit_depth.assign(raw.clone()),
            hit_s.assign(s.clone()),
            hit_previous_s.assign(last_s.clone()),
            hit_previous_in_front.assign(last_in_front.clone()),
            break_loop(),
        ];

        vec![
            s.clone(),
            sample_uv,
            off_screen,
            raw,
            in_front.clone(),
            last_s,
            last_in_front,
            previous_s.assign(s),
            previous_in_front.assign(in_front.clone()),
            if_then(in_front.not().and(accepted), on_hit),
        ]
    });

    let mut statements = vec![
        delta.clone(),
        hit.clone(),
        hit_uv.clone(),
        hit_depth.clone(),
        hit_s.clone(),
        hit_previous_s.clone(),
        hit_previous_in_front.clone(),
        previous_s,
        previous_in_front,
        march,
    ];

    if let Some(refine_hit) = options.refine {
        let bisect = loop_n("i", int(REFINE_STEPS), |_| {
            let s = to_const(None, hit_previous_s.add(hit_s.clone()).mul(0.5));
            let sample_uv = to_const(None, uv_at(&s));
            let raw = to_const(None, sample_depth(sample_uv.clone()));
            let behind = in_front_at(&s, &raw).not().and(refine_hit(TraceSample {
                uv: sample_uv.clone(),
                parameter: s.clone(),
                depth: raw.clone(),
                last_parameter: None,
            }));
            vec![
                s.clone(),
                sample_uv,
                raw,
                if_else(
                    behind,
                    vec![hit_s.assign(s.clone())],
                    vec![hit_previous_s.assign(s)],
                ),
            ]
        });
        statements.push(if_then(
            hit.and(hit_previous_in_front.clone()),
            vec![
                bisect,
                hit_uv.assign(uv_at(&hit_s)),
                hit_depth.assign(sample_depth(hit_uv.clone())),
            ],
        ));
        statements.push(if_then(
            hit.clone(),
            vec![hit.assign((options.accept_hit)(TraceSample {
                uv: hit_uv.clone(),
                parameter: hit_s.clone(),
                depth: hit_depth.clone(),
                last_parameter: None,
            }))],
        ));
    }

    TraceLinear {
        statements,
        hit,
        uv: hit_uv,
        depth: hit_depth,
        parameter: hit_s,
    }
}
