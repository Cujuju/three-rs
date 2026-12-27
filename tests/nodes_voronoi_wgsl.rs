//! `voronoiNoise.js`, against three.js r188's own dumped WGSL.
//!
//! `tests/fixtures/webgpu_backdrop_water/water.fragment.wgsl` is `m12` of
//! `node tools/dump-webgpu.mjs webgpu_backdrop_water` and holds `hash2d` and
//! `voronoi2d`; `floor.fragment.wgsl` is `m10` and holds `hash3d` and
//! `voronoi3d`. Each `fn` the port emits has to be one of the dump's, matched
//! by its text (`tests/wgsl/functions.rs`).

use three_rs::addons::voronoi_noise::{voronoi2d, voronoi3d};
use three_rs::nodes::tsl::{discard_if, float, position_local, to_varying, vec4};
use three_rs::nodes::{MaterialFlow, NodeBuilder, NodeRef};

#[path = "wgsl/functions.rs"]
mod functions;
use functions::{functions, missing};

const THREE_WATER: &str = include_str!("fixtures/webgpu_backdrop_water/water.fragment.wgsl");
const THREE_FLOOR: &str = include_str!("fixtures/webgpu_backdrop_water/floor.fragment.wgsl");

fn position() -> NodeRef {
    to_varying(Some("positionLocal"), position_local())
}

/// A program that reads `noise` has the hash and the noise, once each, and
/// both are three's.
#[track_caller]
fn check(noise: NodeRef, three: &str) {
    let mut flow = MaterialFlow::new(vec4(0.0, 0.0, 0.0, 1.0), vec4(0.0, 0.0, 0.0, 1.0));
    flow.fragment_statements = vec![discard_if(noise.greater_than(float(0.0)))];
    let wgsl = NodeBuilder::new().build(&flow).fragment_wgsl;

    let ours = functions(&wgsl, str::to_string);
    let theirs = functions(three, str::to_string);
    let failures = missing(&ours, &theirs);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(ours.len(), 2, "the hash and the noise:\n{wgsl}");
}

/// Two calls, as the page's two water layers make, share one function.
#[test]
fn voronoi2d_matches_three() {
    let uv = position().xz();
    let layers = voronoi2d(uv.mul(6.0), float(0.8)).mul(voronoi2d(uv.mul(3.0), float(0.8)));
    check(layers, THREE_WATER);
}

#[test]
fn voronoi3d_matches_three() {
    check(voronoi3d(position().mul(6.0), float(0.8)), THREE_FLOOR);
}
