//! The WGSL gate for what an `ArrayCamera` changes in `ClippingNode` and in
//! `lightViewPosition()`, against three.js' own dumps at r188 (verbatim
//! output of `tools/dump-webgpu.mjs` on a page of the port's own,
//! `tools/dump-pages/array_camera_clipping.html`):
//!
//! - `tests/fixtures/array_camera_clipping/`, dumped with `clip-distances`
//!   hidden from three: `clipping()` (`m01`), `clippingAlpha()` (`m03`), and a
//!   Phong material under a point light (`m05`);
//! - `tests/fixtures/array_camera_clipping_hardware/`, the same page dumped
//!   as `array_camera_clipping_hardware`: `hardwareClipping()` (`m00`).
//!
//! Only the statements that read the clipping position or the light's are
//! compared. [`canonical`] is applied to both sides, and is what the builders
//! are known to differ in (`docs/nodes.md` §8 and §40.4):
//!
//! - blank lines, and the numbers of uniforms and variables, renumbered by
//!   first appearance;
//! - a plane array's name, `NodeBuffer_N` or `nodeUniformN`;
//! - r188's local copy of a varying read more than once
//!   (`var nodeVar0 : vec3<f32> = v_positionView;`), put back in its readers;
//! - `varyings.v_cameraIndex` read back in the vertex stage, where the port
//!   may read a private of the same value.

use std::collections::HashMap;
use std::rc::Rc;

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::builder::with_alpha_to_coverage_samples;
use three_rs::nodes::clipping::ClippingContext;
use three_rs::nodes::{NodeBuilder, NodeProgram};

const DISCARD: &str = include_str!("fixtures/array_camera_clipping/m01_fragment_fragment.wgsl");
const ALPHA: &str = include_str!("fixtures/array_camera_clipping/m03_fragment_fragment.wgsl");
const LIT: &str = include_str!("fixtures/array_camera_clipping/m05_fragment_fragment.wgsl");
const HARDWARE: &str =
    include_str!("fixtures/array_camera_clipping_hardware/m00_vertex_vertex.wgsl");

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

/// Put r188's local copy of `v_positionView` back in its readers.
fn inline_position_view(wgsl: &str) -> String {
    let copy = wgsl.lines().find_map(|line| {
        let (name, value) = line
            .trim()
            .strip_prefix("var ")?
            .strip_suffix(";")?
            .split_once(" : vec3<f32> = ")?;
        value
            .ends_with("v_positionView")
            .then_some((line, name, value))
    });
    let Some((copy, name, value)) = copy else {
        return wgsl.to_string();
    };
    wgsl.lines()
        .filter(|line| *line != copy)
        .map(|line| {
            line.replace(&format!("{name},"), &format!("{value},"))
                .replace(&format!("{name} )"), &format!("{value} )"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The statements from the line starting with `from` through the first one
/// after it starting with `to`, with the rules in the module comment applied.
fn canonical(wgsl: &str, from: &str, to: &str) -> String {
    let wgsl = inline_position_view(wgsl).replace("varyings.v_cameraIndex", "v_cameraIndex");
    let lines: Vec<&str> = wgsl.lines().filter(|l| !l.trim().is_empty()).collect();
    let find = |after: usize, what: &str| {
        lines[after..]
            .iter()
            .position(|l| l.trim_start().starts_with(what))
            .map(|at| after + at)
            .unwrap_or_else(|| panic!("no line starting {what:?} in\n{wgsl}"))
    };
    let start = find(0, from);
    let end = find(start, to);
    let section = lines[start..=end]
        .join("\n")
        .replace("object.nodeUniform", "object.member")
        .replace("NodeBuffer_", "planes")
        .replace("nodeUniform", "planes");
    ["object.member", "planes", "nodeVar", "nodeConst"]
        .iter()
        .fold(section, |section, prefix| renumber(&section, prefix))
}

/// `material` built for an `ArrayCamera` of two under one union plane and
/// `intersection` intersection planes.
fn build(
    material: &MeshBasicNodeMaterial,
    intersection: usize,
    hardware: bool,
    lights: Vec<LightDesc>,
) -> NodeProgram {
    let context = SetupContext {
        array_cameras: 2,
        clipping: Some(Rc::new(ClippingContext::new(
            vec![[0.0; 4]],
            vec![[0.0; 4]; intersection],
            hardware,
        ))),
        lights,
        ..SetupContext::default()
    };
    with_alpha_to_coverage_samples(material.alpha_to_coverage, || {
        NodeBuilder::new()
            .with_array_cameras(2)
            .build(&setup(material, &context, None))
    })
}

fn sphere(alpha_to_coverage: bool) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff8040);
    material.alpha_to_coverage = alpha_to_coverage;
    material
}

/// `struct cameraWorldMatricesStruct`'s two lines and its `var<uniform>`.
fn assert_declares_world_matrices(wgsl: &str) {
    for line in [
        "struct cameraWorldMatricesStruct {\n\tvalue : array< mat4x4<f32>, 2 >\n};",
        "var<uniform> cameraWorldMatrices : cameraWorldMatricesStruct;",
    ] {
        assert!(wgsl.contains(line), "no {line:?} in\n{wgsl}");
    }
}

#[test]
fn clipping_tests_world_space_positions() {
    let port = build(&sphere(false), 2, false, Vec::new()).fragment_wgsl;
    let section = |wgsl| canonical(wgsl, "// flow", "DiffuseColor.w = 1.0;");
    assert_eq!(section(&port), section(DISCARD));
    assert_declares_world_matrices(&port);
    assert_declares_world_matrices(DISCARD);
}

#[test]
fn clipping_alpha_tests_world_space_positions() {
    let port = build(&sphere(true), 2, false, Vec::new()).fragment_wgsl;
    let section = |wgsl| canonical(wgsl, "// flow", "if ( ( DiffuseColor.w == 0.0 ) )");
    assert_eq!(section(&port), section(ALPHA));
}

#[test]
fn hardware_clipping_tests_world_space_positions() {
    let port = build(&sphere(false), 2, true, Vec::new()).vertex_wgsl;
    let section = |wgsl| canonical(wgsl, "for ( var i", "varyings.hw_clip_distances");
    assert_eq!(section(&port), section(HARDWARE));
    assert_declares_world_matrices(&port);
    assert_declares_world_matrices(HARDWARE);
}

/// `lightViewPosition( light )` is the light's world position through the
/// sub-camera's view matrix. three's statement is the first that reads
/// `cameraViewMatrices` in the fragment stage.
#[test]
fn a_point_lights_view_position_is_per_sub_camera() {
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x8080ff));
    let light = LightDesc {
        color_node: None,
        index: 0,
        projection: None,
        kind: LightKind::Point,
        ies_map: None,
        shadow_map: None,
        probe_grid: None,
    };
    let port = build(&material, 0, false, vec![light]).fragment_wgsl;
    let to_light = |wgsl: &str| {
        let wgsl = inline_position_view(wgsl);
        let line = wgsl
            .lines()
            .find(|l| l.contains("cameraViewMatrices.value["))
            .unwrap_or_else(|| panic!("no cameraViewMatrices read in\n{wgsl}"));
        let (_, value) = line.split_once(" = ").unwrap();
        renumber(value, "render.nodeUniform")
    };
    let three = to_light(LIT);
    assert_eq!(three, "( ( cameraViewMatrices.value[ v_cameraIndex ] * vec4<f32>( render.nodeUniform0, 1.0 ) ).xyz - v_positionView );");
    assert_eq!(to_light(&port), three);
}
