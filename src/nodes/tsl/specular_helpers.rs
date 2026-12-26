//! Port of `examples/jsm/tsl/utils/SpecularHelpers.js`: what `SSRNode`'s
//! stochastic mode and `RecurrentDenoiseNode` share — the GGX sample of a
//! reflected ray, by a bounded-VNDF sampler, the specular dominant factor for
//! parallax-corrected ray lengths, and the ray length that stands for a miss.
//!
//! Every function keeps three's `Fn` shape: the ones three gives a layout
//! (`SampleGGXVNDF`, `getSpecularDominantFactor`) are real WGSL functions here
//! too, and the plain `Fn` (`ggxReflectionSample`) is a Rust function that
//! inlines its body, `toVar()`s included, at every call, as three's does. The
//! WGSL is gated by `SSRNode`'s (`docs/nodes.md` §85).

use std::rc::Rc;

use super::{
    block, call, dot, float, if_then, log, max, orthonormal_basis, reflect, shader_fn, sqrt,
    to_const, to_var, vec3_join,
};
use crate::nodes::node::{FnDef, Lazy, NodeRef, Type};

/// `ENV_RAY_LENGTH` — the sentinel ray length the SSR pass writes for an
/// environment miss (no screen-space hit), far above any real hit distance so
/// one magnitude test separates misses from hits.
pub const ENV_RAY_LENGTH: f64 = 1e4;

/// `ENV_RAY_LENGTH_THRESHOLD` — above this a ray length is an environment
/// miss ([`ENV_RAY_LENGTH`]), below it a real hit; an order of magnitude under
/// the sentinel, so fp16 storage and bilinear blending do not misclassify it.
pub const ENV_RAY_LENGTH_THRESHOLD: f64 = 1e3;

/// `SampleGGXVNDF( V, ax, ay, r1, r2 )` — the bounded-VNDF sampler (Eto &
/// Tokuyoshi 2023, spherical-cap form), with its layout: a real WGSL `fn`.
#[inline(never)]
fn sample_ggx_vndf(v: NodeRef, ax: NodeRef, ay: NodeRef, r1: NodeRef, r2: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                Some("SampleGGXVNDF"),
                vec![
                    ("V", Type::Vec3),
                    ("ax", Type::F32),
                    ("ay", Type::F32),
                    ("r1", Type::F32),
                    ("r2", Type::F32),
                ],
                Type::Vec3,
                sample_ggx_vndf_body,
            )
        })
    });
    call(&def, vec![v, ax, ay, r1, r2])
}

/// The body of [`sample_ggx_vndf`].
#[inline(never)]
fn sample_ggx_vndf_body(args: &[NodeRef]) -> NodeRef {
    let (v, ax, ay, r1, r2) = (
        args[0].clone(),
        args[1].clone(),
        args[2].clone(),
        args[3].clone(),
        args[4].clone(),
    );
    // Warp the view direction to the hemisphere configuration.
    let wi_std = to_var(
        None,
        vec3_join(vec![ax.mul(v.x()), ay.mul(v.y()), v.z()]).normalize(),
    );
    // Isotropic bound on the spherical cap.
    let a = to_var(None, ax.min(ay.clone()));
    let s = to_var(None, float(1.0).add(v.xy().length()));
    let a2 = to_var(None, a.mul(a.clone()));
    let s2 = to_var(None, s.mul(s.clone()));
    let k = to_var(
        None,
        a2.one_minus()
            .mul(s2.clone())
            .div(s2.add(a2.mul(v.z()).mul(v.z()))),
    );
    let b = to_var(None, wi_std.z().mul(k.clone()));
    // Sample the bounded spherical cap.
    let phi = to_var(None, float(std::f64::consts::TAU).mul(r1));
    let z = to_var(
        None,
        r2.one_minus().mul(float(1.0).add(b.clone())).sub(b.clone()),
    );
    let sin_theta = to_var(
        None,
        sqrt(max(float(0.0), float(1.0).sub(z.mul(z.clone())))),
    );
    let c = to_var(
        None,
        vec3_join(vec![
            sin_theta.mul(phi.cos()),
            sin_theta.mul(phi.sin()),
            z.clone(),
        ]),
    );
    // Microfacet normal in the standard configuration, warped back.
    let wm_std = to_var(None, c.add(wi_std.clone()));
    let ne = to_var(
        None,
        vec3_join(vec![
            ax.mul(wm_std.x()),
            ay.mul(wm_std.y()),
            max(float(0.0), wm_std.z()),
        ])
        .normalize(),
    );
    block(
        vec![
            wi_std,
            a,
            s,
            a2,
            s2,
            k,
            b,
            phi,
            z,
            sin_theta,
            c,
            wm_std,
            ne.clone(),
        ],
        ne,
    )
}

/// `getSpecularDominantFactor( NoV, roughness )` — the specular dominant
/// factor for parallax-corrected ray lengths, from NRD's REBLUR. Three gives
/// it a layout, so it is a real WGSL `fn`.
pub fn get_specular_dominant_factor(no_v: NodeRef, roughness: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                Some("getSpecularDominantFactor"),
                vec![("NoV", Type::F32), ("roughness", Type::F32)],
                Type::F32,
                |args| {
                    let (no_v, roughness) = (args[0].clone(), args[1].clone());
                    let a =
                        float(0.298475).mul(log(float(39.4115).sub(float(39.0029).mul(roughness))));
                    let f = float(1.0)
                        .sub(no_v)
                        .pow(float(10.8649))
                        .mul(float(1.0).sub(a.clone()))
                        .add(a);
                    f.clamp(float(0.0), float(1.0))
                },
            )
        })
    });
    call(&def, vec![no_v, roughness])
}

/// `ggxReflectionSample( N, V, roughness, Xi )` — importance-samples the
/// GGX/VNDF specular lobe for one pixel: `N` and `V` are the unit view-space
/// normal and surface-to-camera direction, `roughness` the perceptual
/// roughness in [0, 1], and `Xi.xy` the random numbers. Returns the reflected
/// view-space direction, a `vec3`. A plain `Fn` in three, so its body inlines
/// at the call.
#[inline(never)]
pub fn ggx_reflection_sample(n: NodeRef, v: NodeRef, roughness: NodeRef, xi: NodeRef) -> NodeRef {
    // GGX alpha (r², clamped away from a degenerate lobe).
    let a = to_var(None, roughness.mul(roughness.clone()).max(float(0.001)));

    // TBN from the view-space normal.
    let tbn = to_const(None, orthonormal_basis(n.clone()));
    let t = tbn.element(0);
    let b = tbn.element(1);

    // V in the local frame (N = +Z), and a VNDF sample there.
    let v_local = to_var(
        None,
        vec3_join(vec![
            dot(t.clone(), v.clone()),
            dot(b.clone(), v.clone()),
            dot(n.clone(), v.clone()),
        ]),
    );
    let h_local = to_var(
        None,
        sample_ggx_vndf(v_local.clone(), a.clone(), a.clone(), xi.x(), xi.y()),
    );
    let flip = if_then(
        h_local.z().less_than(float(0.0)),
        vec![h_local.assign(h_local.negate())],
    );

    // H back to view space, and V reflected around it.
    let h = t
        .mul(h_local.x())
        .add(b.mul(h_local.y()))
        .add(n.mul(h_local.z()))
        .normalize();

    block(
        vec![a, tbn, v_local, h_local, flip],
        reflect(v.negate(), h).normalize(),
    )
}
