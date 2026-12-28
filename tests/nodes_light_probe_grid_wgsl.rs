//! The WGSL gate for `LightProbeGridNode`, against three.js' own dumps at r188
//! of `webgpu_baking_lightprobes` and `webgpu_lightprobes` (verbatim output of
//! `tools/dump-webgpu.mjs`, in `tests/fixtures/<page>/`).
//!
//! Compared are whole runs of statements, [`canonical`]ized on both sides:
//! blank lines and indentation dropped, the numbers of uniforms and temporaries
//! renumbered by first appearance, and a temporary three.js r188 declares as
//! `let nodeConstN` taken for the `nodeVarN` the port assigns
//! (`docs/nodes.md` §8), and [`is_accumulator_start`].

use std::collections::HashMap;

use three_rs::addons::lighting::LightProbeGrid;
use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::NodeBuilder;

const LAMBERT: &str = include_str!("fixtures/webgpu_baking_lightprobes/m04_fragment_fragment.wgsl");

/// Renumber every `{prefix}N` in `wgsl` by order of first appearance.
fn renumber(wgsl: &str, prefix: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut parts = wgsl.split(prefix);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        out.push_str(prefix);
        if !digits.is_empty() {
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            out.push_str(&n.to_string());
        }
        out.push_str(&part[digits.len()..]);
    }
    out
}

/// `LightingContextNode`'s accumulators start where three.js declares them all
/// and where the port first uses each.
fn is_accumulator_start(line: &str) -> bool {
    line == "ambientOcclusion = 1.0;"
        || line
            .strip_suffix(" = vec3<f32>( 0.0, 0.0, 0.0 );")
            .is_some_and(|name| {
                ["irradiance", "indirectDiffuse", "indirectSpecular"].contains(&name)
            })
}

/// The statements from the first line starting with `from` through the first
/// one after it starting with `to`.
fn canonical(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !is_accumulator_start(l))
        .collect();
    let find = |after: usize, what: &str| {
        lines[after..]
            .iter()
            .position(|l| l.starts_with(what))
            .map(|at| after + at)
            .unwrap_or_else(|| panic!("no line starting {what:?} in\n{wgsl}"))
    };
    let start = find(0, from);
    let end = find(start, to);
    let section = lines[start..=end]
        .join("\n")
        .replace("let nodeConst", "nodeConst")
        .replace("nodeConst", "nodeVar9999");
    renumber(&renumber(&section, "nodeUniform"), "nodeVar")
}

fn grid() -> LightProbeGrid {
    LightProbeGrid::with_resolution(3.0, 3.0, 3.0, (16, 16, 16)).unwrap()
}

fn lit_by(grids: &[&LightProbeGrid]) -> String {
    let lights = grids
        .iter()
        .enumerate()
        .map(|(index, grid)| LightDesc {
            color_node: None,
            ies_map: None,
            projection: None,
            index,
            kind: LightKind::ProbeGrid,
            shadow_map: None,
            probe_grid: Some(grid.node()),
        })
        .collect();
    let context = SetupContext {
        lights,
        ..SetupContext::default()
    };
    let material = MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff));
    NodeBuilder::new()
        .build(&setup(&material, &context, None))
        .fragment_wgsl
}

/// Everything a Lambert material does with a grid, from the bounds test to the
/// one add to `irradiance`.
#[test]
fn a_grid_lights_a_lambert_material_as_three_does() {
    let port = lit_by(&[&grid()]);
    let section = |wgsl| canonical(wgsl, "normalWorld =", "indirectDiffuse = ( vec4");
    assert_eq!(section(&port), section(LAMBERT));
    let accumulators = |wgsl| canonical(wgsl, "lightProbeIrradiance =", "lightProbePriority =");
    assert_eq!(accumulators(&port), accumulators(LAMBERT));
}

/// Two grids share the accumulators, and are added to `irradiance` once.
#[test]
fn two_grids_are_added_once() {
    let port = lit_by(&[&grid(), &grid()]);
    let count = |what: &str| port.matches(what).count();
    assert_eq!(count("lightProbePriority = ( - 1000000.0 );"), 1, "{port}");
    assert_eq!(count(">= lightProbePriority )"), 2, "{port}");
    assert_eq!(
        count("irradiance = ( irradiance + lightProbeIrradiance );"),
        1,
        "{port}"
    );
    assert_eq!(count("texture_3d<f32>;"), 2, "{port}");
}

/// `Math.max( 1, Math.round( width ) )`, and the probes at the cell centers.
#[test]
fn the_default_resolution_is_one_probe_per_unit() {
    let grid = LightProbeGrid::new(2.5, 0.2, 4.4).unwrap();
    assert_eq!(grid.resolution(), (3, 1, 4));
    grid.object().borrow_mut().position.y = 5.0;
    grid.update_bounding_box();
    assert_eq!(grid.bounding_box().min.y, 4.9);
    let probe = grid.get_probe_position(1, 0, 0);
    assert!((probe.x - 0.0).abs() < 1e-12);
    assert_eq!(probe.y, 5.0);
    assert!((probe.z + 1.65).abs() < 1e-12);
    assert_eq!(grid.texture().size(), (3, 1, 7 * 6));
}
