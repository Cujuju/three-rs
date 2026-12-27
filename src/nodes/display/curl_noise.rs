//! Port of `three.js/examples/jsm/tsl/math/curlNoise.js`: `permute`,
//! `snoise`, `snoiseVec3` and `curlNoise`.
//!
//! A `tsl/math` addon, kept here with [`bayer16`](super::bayer16) and the
//! others that have no `tsl/math` module of their own in the port.
//!
//! This is not `mx_noise_float`: it is the simplex noise of the webgl-noise
//! family, remapped so that [`snoise`] returns `0.5` where the raw noise is
//! zero.

use std::rc::Rc;

use crate::nodes::node::{FnDef, Lazy, Type};
use crate::nodes::tsl::{
    abs, block, call, dot, float, inverse_sqrt, max, min_of, shader_fn, step, to_const, to_var,
    vec2, vec3, vec3_join, vec4, vec4_join,
};
use crate::nodes::NodeRef;

/// `mod( x, y )`: `x - y * floor( x / y )`, whatever the type of `x`.
fn modulo(x: NodeRef, y: f64) -> NodeRef {
    x.modulo(float(y).to(x.ty()))
}

/// `permute( x )` — the permutation polynomial `( 34 x² + x ) mod 289`, over
/// each component of a `vec4`.
pub fn permute(x: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static DEF: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = DEF.with(|def| {
        def.get(|| {
            shader_fn(None, vec![("x", Type::Vec4)], Type::Vec4, |args| {
                let x = &args[0];
                modulo(x.mul(x.clone()).mul(34.0).add(x), 289.0)
            })
        })
    });
    call(&def, vec![x.into()])
}

/// `snoise( v )` — 3-D simplex noise at a `vec3`, as a `float` around `0.5`.
pub fn snoise(v: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static DEF: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = DEF.with(|def| {
        def.get(|| {
            shader_fn(None, vec![("v", Type::Vec3)], Type::F32, |args| {
                snoise_body(&args[0])
            })
        })
    });
    call(&def, vec![v.into()])
}

fn snoise_body(v: &NodeRef) -> NodeRef {
    let c = to_const(None, float(1.0).to(Type::Vec2).div(vec2(6.0, 3.0)));
    // A swizzle wider than its vector pads it first: `vec3( C, 0 ).yyy`.
    let c3 = vec3_join(vec![c.clone(), float(0.0)]);
    let d = vec4(0.0, 0.5, 1.0, 2.0);

    let i = to_var(None, v.add(dot(v.clone(), c3.swizzle("yyy"))).floor());
    // `i.assign( mod( i, 289 ) )` comes after `x0` in the source, but `x0` is
    // a constant that nothing has read by then, so three evaluates it with
    // the wrapped cell too.
    let wrap = i.assign(modulo(i.clone(), 289.0));

    let x0 = to_const(
        None,
        v.sub(i.clone()).add(dot(i.clone(), c3.swizzle("xxx"))),
    );
    let g = to_const(None, step(x0.swizzle("yzx"), x0.clone()));
    let l = float(1.0).to(Type::Vec3).sub(g.clone());
    let i1 = to_const(None, min_of(g.clone(), l.swizzle("zxy")));
    let i2 = to_const(None, max(g, l.swizzle("zxy")));
    let x1 = to_const(None, x0.sub(i1.clone()).add(c.x()));
    let x2 = to_const(None, x0.sub(i2.clone()).add(c.y()));
    let x3 = to_const(None, x0.sub(d.swizzle("yyy")));

    let corners = |a: NodeRef, b: NodeRef| vec4_join(vec![float(0.0), a, b, float(1.0)]);
    let p = permute(i.z().to(Type::Vec4).add(corners(i1.z(), i2.z())));
    let p = permute(p.add(i.y()).add(corners(i1.y(), i2.y())));
    let p = to_const(None, permute(p.add(i.x()).add(corners(i1.x(), i2.x()))));

    let ns = to_const(
        None,
        float(0.142857142857)
            .to(Type::Vec3)
            .mul(d.swizzle("wyz"))
            .sub(d.swizzle("xzx")),
    );
    let ns_y = vec4_join(vec![ns.clone(), float(1.0)]).swizzle("yyyy");
    let vec4s = |x: f64| float(x).to(Type::Vec4);
    let j = to_const(
        None,
        p.sub(vec4s(49.0).mul(p.mul(ns.z()).mul(ns.z()).floor())),
    );
    let x_ = to_const(None, j.mul(ns.z()).floor());
    let x = to_const(None, x_.mul(ns.x()).add(ns_y.clone()));
    let y = to_const(
        None,
        j.sub(vec4s(7.0).mul(x_)).floor().mul(ns.x()).add(ns_y),
    );
    let h = to_const(None, vec4s(1.0).sub(abs(x.clone())).sub(abs(y.clone())));
    let b0 = to_const(None, vec4_join(vec![x.xy(), y.xy()]));
    let b1 = to_const(None, vec4_join(vec![x.swizzle("zw"), y.swizzle("zw")]));
    let sh = to_const(None, step(h.clone(), vec4(0.0, 0.0, 0.0, 0.0)).negate());
    let gradient = |b: &NodeRef, sh: NodeRef| {
        let signs = b.floor().mul(2.0).add(1.0).swizzle("xzyw");
        to_const(None, b.swizzle("xzyw").add(signs.mul(sh)))
    };
    let a0 = gradient(&b0, sh.swizzle("xxyy"));
    let a1 = gradient(&b1, sh.swizzle("zzww"));

    let corner = |xy: NodeRef, z: NodeRef| to_var(None, vec3_join(vec![xy, z]));
    let gradients = [
        corner(a0.xy(), h.x()),
        corner(a0.swizzle("zw"), h.y()),
        corner(a1.xy(), h.z()),
        corner(a1.swizzle("zw"), h.w()),
    ];
    let offsets = [&x0, &x1, &x2, &x3];
    let norm = to_const(
        None,
        inverse_sqrt(vec4_join(
            gradients
                .iter()
                .map(|p| dot(p.clone(), p.clone()))
                .collect(),
        )),
    );

    let mut statements = vec![i, wrap];
    statements.extend(gradients.iter().cloned());
    for (p, norm) in gradients
        .iter()
        .zip([norm.x(), norm.y(), norm.z(), norm.w()])
    {
        statements.push(p.mul_assign(norm));
    }

    let falloff = vec4_join(offsets.iter().map(|&x| dot(x.clone(), x.clone())).collect());
    let m = to_const(None, max(vec4s(0.6).sub(falloff), 0.0));
    let weights = vec4_join(
        gradients
            .iter()
            .zip(offsets)
            .map(|(p, x)| dot(p.clone(), x.clone()))
            .collect(),
    );
    let sum = dot(m.mul(m.clone()).mul(m), weights);
    block(statements, float(0.5).add(float(12.0).mul(sum)))
}

/// `snoiseVec3( x )` — three [`snoise`]s, of scattered positions. Only the
/// middle one is remapped to `[ -1, 1 ]`; the outer two remap the *position*
/// instead, as three has them.
pub fn snoise_vec3(x: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static DEF: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = DEF.with(|def| {
        def.get(|| {
            shader_fn(None, vec![("x", Type::Vec3)], Type::Vec3, |args| {
                let x = &args[0];
                vec3_join(vec![
                    snoise(x.mul(2.0).sub(1.0)),
                    snoise(vec3_join(vec![
                        x.y().sub(19.1),
                        x.z().add(33.4),
                        x.x().add(47.2),
                    ]))
                    .mul(2.0)
                    .sub(1.0),
                    snoise(
                        vec3_join(vec![x.z().add(74.2), x.x().sub(124.5), x.y().add(99.4)])
                            .mul(2.0)
                            .sub(1.0),
                    ),
                ])
            })
        })
    });
    call(&def, vec![x.into()])
}

/// `curlNoise( p )` — the curl of [`snoise_vec3`] by central differences a
/// tenth apart: a divergence-free `vec3` field.
pub fn curl_noise(p: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static DEF: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = DEF.with(|def| {
        def.get(|| {
            shader_fn(None, vec![("p", Type::Vec3)], Type::Vec3, |args| {
                let p = &args[0];
                let e = 0.1;
                let [(x0, x1), (y0, y1), (z0, z1)] =
                    [vec3(e, 0.0, 0.0), vec3(0.0, e, 0.0), vec3(0.0, 0.0, e)].map(|d| {
                        (
                            to_const(None, snoise_vec3(p.sub(d.clone()))),
                            to_const(None, snoise_vec3(p.add(d))),
                        )
                    });
                let x = y1.z().sub(y0.z()).sub(z1.y()).add(z0.y());
                let y = z1.x().sub(z0.x()).sub(x1.z()).add(x0.z());
                let z = x1.y().sub(x0.y()).sub(y1.x()).add(y0.x());
                let divisor = float(1.0).div(float(2.0).mul(e));
                vec3_join(vec![x, y, z]).mul(divisor)
            })
        })
    });
    call(&def, vec![p.into()])
}
