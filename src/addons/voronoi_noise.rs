//! Port of `three.js/examples/jsm/tsl/math/voronoiNoise.js` — animated
//! Voronoi noise in TSL, after <https://www.shadertoy.com/view/MslGD8>.
//!
//! The four functions are `Fn`s with a layout at module scope, so each is one
//! WGSL `fn` however often a program calls it. `tests/nodes_voronoi_wgsl.rs`
//! checks them against three's own dump of `webgpu_backdrop_water`.

use std::rc::Rc;

use crate::nodes::node::{FnDef, Lazy, NodeRef, Type};
use crate::nodes::tsl::{
    block, call, dot, float, fract, int, loop_options, shader_fn, to_const, to_var, two_pi, vec2,
    vec2_join, vec3, vec3_join,
};

/// `hash2d( p )` — a pseudo-random `vec2` in `[ 0, 1 ]` from the coordinate.
pub fn hash2d(p: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(None, vec![("p", Type::Vec2)], Type::Vec2, |args| {
                let p = &args[0];
                fract(
                    vec2_join(vec![
                        dot(p.clone(), vec2(127.1, 311.7)),
                        dot(p.clone(), vec2(269.5, 183.3)),
                    ])
                    .sin()
                    .mul(18.5453),
                )
            })
        })
    });
    call(&def, vec![p.into()])
}

/// `voronoi2d( p, time )` — the squared distance to the closest feature
/// point, roughly in `[ 0, 1 ]`. The points orbit inside their cells as `time`
/// runs, so the pattern morphs.
pub fn voronoi2d(p: impl Into<NodeRef>, time: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                None,
                vec![("p", Type::Vec2), ("time", Type::F32)],
                Type::F32,
                |args| {
                    let (p, time) = (&args[0], &args[1]);
                    let n = to_const(None, p.floor());
                    let f = to_const(None, p.fract());
                    let min_dist = to_var(None, float(8.0));

                    let cells = loop_options("x", Type::I32, int(-1), int(1), "<=", |x| {
                        vec![loop_options("y", Type::I32, int(-1), int(1), "<=", |y| {
                            let g = to_const(None, vec2_join(vec![x.to_float(), y.to_float()]));
                            let o = to_const(None, hash2d(n.add(g.clone())));
                            vec![closest(&min_dist, g, &f, time, o)]
                        })]
                    });

                    block(vec![min_dist.clone(), cells], min_dist)
                },
            )
        })
    });
    call(&def, vec![p.into(), time.into()])
}

/// `hash3d( p )` — a pseudo-random `vec3` in `[ 0, 1 ]` from the coordinate.
pub fn hash3d(p: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(None, vec![("p", Type::Vec3)], Type::Vec3, |args| {
                let p = &args[0];
                fract(
                    vec3_join(vec![
                        dot(p.clone(), vec3(127.1, 311.7, 74.7)),
                        dot(p.clone(), vec3(269.5, 183.3, 246.1)),
                        dot(p.clone(), vec3(113.5, 271.9, 124.6)),
                    ])
                    .sin()
                    .mul(18.5453),
                )
            })
        })
    });
    call(&def, vec![p.into()])
}

/// `voronoi3d( p, time )` — [`voronoi2d`] over a volume, for surfaces no 2D
/// projection covers without stretching. It visits 27 cells instead of 9.
pub fn voronoi3d(p: impl Into<NodeRef>, time: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(
                None,
                vec![("p", Type::Vec3), ("time", Type::F32)],
                Type::F32,
                |args| {
                    let (p, time) = (&args[0], &args[1]);
                    let n = to_const(None, p.floor());
                    let f = to_const(None, p.fract());
                    let min_dist = to_var(None, float(8.0));

                    let cells = loop_options("x", Type::I32, int(-1), int(1), "<=", |x| {
                        vec![loop_options("y", Type::I32, int(-1), int(1), "<=", |y| {
                            vec![loop_options("z", Type::I32, int(-1), int(1), "<=", |z| {
                                let g = to_const(
                                    None,
                                    vec3_join(vec![x.to_float(), y.to_float(), z.to_float()]),
                                );
                                let o = to_const(None, hash3d(n.add(g.clone())));
                                vec![closest(&min_dist, g, &f, time, o)]
                            })]
                        })]
                    });

                    block(vec![min_dist.clone(), cells], min_dist)
                },
            )
        })
    });
    call(&def, vec![p.into(), time.into()])
}

/// The two loop bodies' last lines: `r`, from the fragment to the cell's
/// moving feature point, and `minDist.assign( min( minDist, dot( r, r ) ) )`.
fn closest(min_dist: &NodeRef, g: NodeRef, f: &NodeRef, time: &NodeRef, o: NodeRef) -> NodeRef {
    let r = g
        .sub(f.clone())
        .add(time.add(o.mul(two_pi())).sin().mul(0.5).add(0.5));
    min_dist.assign(min_dist.min(dot(r.clone(), r)))
}
