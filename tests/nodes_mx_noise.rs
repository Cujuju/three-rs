//! The MaterialX noise chain, against three.js r188's own dumped WGSL.
//!
//! `tests/fixtures/rung7/m07_ShadowMaterial.frag.wgsl` carries the twelve
//! `fn`s of the `mx_fractal_noise_float` chain and
//! `m09_phong_ground.frag.wgsl` the fourteen of the `vec3` chain. Both are
//! three's own dumps of `webgpu_shadowmap`'s shadow and ground programs
//! (`node tools/dump-webgpu.mjs webgpu_shadowmap`), kept whole so the
//! surrounding program stays readable. Each `fn` the port emits has to be one
//! of the dump's, matched by its text (`tests/wgsl/functions.rs`), and the
//! call of the outermost has to be written as three writes it.

use three_rs::nodes::materialx::{mx_fractal_noise_float, mx_fractal_noise_vec3};
use three_rs::nodes::tsl::{float, position_local, to_varying, vec4};
use three_rs::nodes::{MaterialFlow, NodeBuilder, NodeRef};

#[path = "wgsl/functions.rs"]
mod functions;
use functions::{functions, missing};

const DUMPS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rung7");

fn fragment_wgsl(noise: NodeRef) -> String {
    // `positionLocal` reaches the fragment stage as a varying, exactly as the
    // dumped `main( @location( 0 ) positionLocal : vec3<f32> )` shows.
    let mut flow = MaterialFlow::new(vec4(0.0, 0.0, 0.0, 1.0), vec4(0.0, 0.0, 0.0, 1.0));
    flow.fragment_statements = vec![three_rs::nodes::tsl::discard_if(
        noise.greater_than(float(0.0)),
    )];
    NodeBuilder::new().build(&flow).fragment_wgsl
}

fn position() -> NodeRef {
    to_varying(Some("positionLocal"), position_local())
}

/// `wgsl` has exactly `count` functions and `dump` has each; the last, the
/// fractal noise itself, is called as `before`, its name, `after`.
fn check(wgsl: &str, dump: &str, count: usize, before: &str, after: &str) {
    let path = format!("{DUMPS}/{dump}");
    let three = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let ours = functions(wgsl, str::to_string);
    let theirs = functions(&three, str::to_string);
    let failures = missing(&ours, &theirs);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(ours.len(), count, "the functions of the chain:\n{wgsl}");

    let noise = ours.last().expect("a function");
    let call = format!("{before}{}{after}", noise.name);
    assert!(wgsl.contains(&call), "no {call:?} in\n{wgsl}");
}

#[test]
fn fractal_noise_float_matches_three() {
    let wgsl = fragment_wgsl(mx_fractal_noise_float(
        position().mul(float(0.1)),
        3,
        2.0,
        0.5,
        1.0,
    ));
    check(
        &wgsl,
        "m07_ShadowMaterial.frag.wgsl",
        12,
        "( ! ( ( ",
        "( ( positionLocal * vec3<f32>( 0.1 ) ), 3, 2.0, 0.5 ) * 1.0 ) > 0.0 ) )",
    );
}

#[test]
fn fractal_noise_vec3_matches_three() {
    let noise = mx_fractal_noise_vec3(position().mul(float(2.0)), 3, 2.0, 0.5, 1.0);
    let wgsl = fragment_wgsl(noise.x());
    check(
        &wgsl,
        "m09_phong_ground.frag.wgsl",
        14,
        "( ",
        "( ( positionLocal * vec3<f32>( 2.0 ) ), 3, 2.0, 0.5 ) * vec3<f32>( 1.0 ) )",
    );
}
