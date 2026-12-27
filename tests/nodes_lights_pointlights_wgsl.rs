//! `webgpu_lights_pointlights`' displacement against three.js r188's own dump
//! of the page (`tests/fixtures/nodes_lights/`, copied verbatim from
//! `tools/dump-webgpu.mjs` output).
//!
//! The page's rung is `#[ignore]`d, as three fails its own reference for it,
//! so this and the picture's comparison with three's frame are what hold it.

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::uniform_object;
use three_rs::nodes::{NodeBuilder, Type};
use three_rs::{Color, MeshPhongNodeMaterial};

#[path = "../examples/webgpu_lights_pointlights.rs"]
#[allow(dead_code)]
mod webgpu_lights_pointlights;

/// The statements that write `positionLocal` and the vars its displacement
/// reads, without the builders' counters.
fn displacement(wgsl: &str) -> Vec<String> {
    let start = wgsl.find("positionLocal = position;").expect("a position");
    let end = wgsl[start..].find("normalLocal = ").expect("a normal") + start;
    wgsl[start..end]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut out = String::new();
            let mut rest = line;
            while let Some(at) = ["nodeUniform", "nodeVar"]
                .iter()
                .filter_map(|name| rest.find(name).map(|at| at + name.len()))
                .min()
            {
                out.push_str(&rest[..at]);
                rest = rest[at..].trim_start_matches(|c: char| c.is_ascii_digit());
            }
            out + rest
        })
        .collect()
}

#[test]
fn the_displacement_matches_three() {
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    material.position_node = Some(webgpu_lights_pointlights::position_node(
        [0, 1].map(|_| uniform_object(Type::Vec3, |_| vec![0.0; 3])),
    ));
    let ctx = SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            ies_map: None,
            probe_grid: None,
            index: 0,
            projection: None,
            kind: LightKind::Point,
            shadow_map: None,
        }],
        ..SetupContext::default()
    };
    let ours = NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .vertex_wgsl;
    let three = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/nodes_lights/webgpu_lights_pointlights_m02_vertex.wgsl"
    ))
    .unwrap();
    let three = displacement(&three);
    assert_eq!(three.len(), 4, "{three:#?}");
    assert_eq!(displacement(&ours), three, "\n{ours}");
}
