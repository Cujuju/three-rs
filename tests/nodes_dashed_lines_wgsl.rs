//! Generated WGSL comparison against three.js at 5f610f5 for thin
//! (`LineDashedNodeMaterial`) and wide (`Line2NodeMaterial { dashed: true }`)
//! dashed lines.
//!
//! Fixtures in `tests/fixtures/dashed_lines/` are verbatim `WGSLNodeBuilder`
//! output from the vendored three.js `src/` at 5f610f5 (no Puppeteer Chrome is
//! available on the Windows host where these were generated; note that for the
//! `worldUnits` pair a dump from `build/` inlines two expressions differently
//! from `src/`). To regenerate from a browser dump:
//!
//! ```text
//! node tools/dump-webgpu.mjs dashed_lines \
//!   --html tools/dump-pages/dashed_lines.html \
//!   --out target/dumps/dashed_lines
//! ```
//!
//! Covered fixtures:
//!
//! - `line_dashed.*`: `LineDashedNodeMaterial` with `dashOffset = 0`;
//! - `line_dashed_offset.frag.wgsl`: `LineDashedNodeMaterial` with
//!   `dashOffset = 1.5`;
//! - `line2_dashed_screen.*`: `Line2NodeMaterial` dashed, screen space,
//!   `alphaToCoverage = false`, `dashOffset = 0`;
//! - `line2_dashed_screen_a2c.*`: `Line2NodeMaterial` dashed, screen space,
//!   `alphaToCoverage = true` (with MSAA), `dashOffset = 1.5`;
//! - `line2_dashed_world.*`: `Line2NodeMaterial` dashed, `worldUnits = true`,
//!   `alphaToCoverage = true`, `dashOffset = 0`;
//! - `line2_dashed_world_offset.*`: `Line2NodeMaterial` dashed,
//!   `worldUnits = true`, `alphaToCoverage = false`, `dashOffset = 1.5`.
//!
//! Each test compares the full fragment `main` body, the vertex entry-point
//! input signature, and selected vertex lines (the `lineDistance` varying,
//! `distanceStart` / `distanceEnd` trims, and `world*` varying writes). As in
//! `tests/nodes_line2_world_units.rs`, `canonical` folds r187's
//! `let nodeConstN` and the port's `nodeVarN` into one `tmpN` namespace and
//! renumbers `nodeUniformN` / `nodeVaryingN` / `tmpN` / `fnN` by first
//! appearance. No GPU is required.

use std::collections::HashMap;
use std::rc::Rc;

use three_rs::addons::lines::{Line2, LineGeometry};
use three_rs::core::BufferGeometry;
use three_rs::materials::{
    setup, Line2NodeMaterial, LineBasicNodeMaterial, LineDashedNodeMaterial, SetupContext,
};
use three_rs::math::{Color, Vector3};
use three_rs::nodes::tsl::float;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::objects::Line;

const LINE_DASHED_VERT: &str = include_str!("fixtures/dashed_lines/line_dashed.vert.wgsl");
const LINE_DASHED_FRAG: &str = include_str!("fixtures/dashed_lines/line_dashed.frag.wgsl");
const LINE_DASHED_OFFSET_FRAG: &str =
    include_str!("fixtures/dashed_lines/line_dashed_offset.frag.wgsl");

const LINE2_SCREEN_VERT: &str = include_str!("fixtures/dashed_lines/line2_dashed_screen.vert.wgsl");
const LINE2_SCREEN_FRAG: &str = include_str!("fixtures/dashed_lines/line2_dashed_screen.frag.wgsl");
const LINE2_SCREEN_A2C_VERT: &str =
    include_str!("fixtures/dashed_lines/line2_dashed_screen_a2c.vert.wgsl");
const LINE2_SCREEN_A2C_FRAG: &str =
    include_str!("fixtures/dashed_lines/line2_dashed_screen_a2c.frag.wgsl");
const LINE2_WORLD_VERT: &str = include_str!("fixtures/dashed_lines/line2_dashed_world.vert.wgsl");
const LINE2_WORLD_FRAG: &str = include_str!("fixtures/dashed_lines/line2_dashed_world.frag.wgsl");
const LINE2_WORLD_OFFSET_VERT: &str =
    include_str!("fixtures/dashed_lines/line2_dashed_world_offset.vert.wgsl");
const LINE2_WORLD_OFFSET_FRAG: &str =
    include_str!("fixtures/dashed_lines/line2_dashed_world_offset.frag.wgsl");

fn thin_program(material: &LineDashedNodeMaterial) -> NodeProgram {
    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(&[Vector3::ZERO, Vector3::new(10.0, 0.0, 0.0)]);
    let line = Line::new(Rc::new(geometry), material.clone());
    Line::compute_line_distances(&line);
    let attrs = line.borrow().payload.geometry().unwrap().attribute_descs();
    let flow = setup(
        material,
        &SetupContext {
            geometry_attributes: attrs,
            ..SetupContext::default()
        },
        None,
    );
    NodeBuilder::new().build(&flow)
}

fn wide_program(material: &Line2NodeMaterial) -> NodeProgram {
    let mut geometry = LineGeometry::new();
    geometry.set_positions(&[0.0, 0.0, 0.0, 10.0, 0.0, 0.0]);
    let line = Line2::new(&geometry, material.clone());
    Line2::compute_line_distances(&line);
    let attrs = line.borrow().payload.geometry().unwrap().attribute_descs();
    let flow = setup(
        material,
        &SetupContext {
            geometry_attributes: attrs,
            ..SetupContext::default()
        },
        None,
    );
    NodeBuilder::new().build(&flow)
}

/// Fold `nodeConstN` / `nodeVarN` into one `tmpN` namespace, renumber every
/// counter by first appearance, drop `let`, and drop blank lines.
fn canonical(lines: &[&str]) -> Vec<String> {
    let mut out = lines
        .iter()
        .map(|line| line.trim_end())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("nodeVarying", "VARYING")
        .replace("nodeConst", "tmp9999")
        .replace("nodeVar", "tmp")
        .replace("VARYING", "nodeVarying")
        .replace("let ", "");
    for prefix in ["nodeUniform", "nodeVarying", "tmp", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                result.push_str(prefix);
                rest = after;
                continue;
            }
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            result.push_str(&format!("{prefix}{n}"));
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out.lines().map(str::to_string).collect()
}

/// The lines between `start` (exclusive) and the next line equal to `}`.
fn section<'a>(wgsl: &'a str, start: &str) -> Vec<&'a str> {
    wgsl.lines()
        .skip_while(|line| !line.starts_with(start))
        .skip(1)
        .take_while(|line| *line != "}")
        .collect()
}

fn main_signature(wgsl: &str) -> String {
    let start = wgsl.find("fn main(").expect("main entry point");
    let end = start + wgsl[start..].find('{').expect("main body");
    wgsl[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[track_caller]
fn assert_lines(port: Vec<String>, three: Vec<String>, what: &str) {
    if port == three {
        return;
    }
    let mut report = String::new();
    for (i, (a, b)) in port.iter().zip(&three).enumerate() {
        if a != b {
            report.push_str(&format!(
                "line {}:\n  port : {a:?}\n  three: {b:?}\n",
                i + 1
            ));
        }
    }
    report.push_str(&format!(
        "lines: port {} three {}\n",
        port.len(),
        three.len()
    ));
    panic!("{what} differs from three.js\n{report}");
}

#[test]
fn thin_line_dashed_matches_three_without_offset() {
    let material = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    let program = thin_program(&material);

    assert_lines(
        canonical(&section(&program.fragment_wgsl, "fn main(")),
        canonical(&section(LINE_DASHED_FRAG, "fn main(")),
        "LineDashedNodeMaterial (dashOffset=0) fragment main",
    );
    assert!(
        program.fragment_wgsl.contains("fn tsl_mod_float("),
        "missing tsl_mod_float helper"
    );

    // Vertex varying write matches three's `( lineDistance * object.nodeUniformN )`.
    let varying_write = |wgsl: &str| -> Vec<String> {
        let lines: Vec<&str> = wgsl
            .lines()
            .filter(|line| line.trim_start().starts_with("varyings.nodeVarying"))
            .collect();
        canonical(&lines)
    };
    assert_lines(
        varying_write(&program.vertex_wgsl),
        varying_write(LINE_DASHED_VERT),
        "LineDashedNodeMaterial vertex lineDistance varying",
    );

    // Vertex inputs include both `position` and `lineDistance`.
    assert!(program.vertex_wgsl.contains("lineDistance : f32"));
    assert!(program.vertex_wgsl.contains("position : vec3<f32>"));
}

#[test]
fn thin_line_dashed_matches_three_with_offset() {
    let mut material = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    material.dash_offset = 1.5;
    let program = thin_program(&material);

    assert_lines(
        canonical(&section(&program.fragment_wgsl, "fn main(")),
        canonical(&section(LINE_DASHED_OFFSET_FRAG, "fn main(")),
        "LineDashedNodeMaterial (dashOffset=1.5) fragment main",
    );
}

#[test]
fn thin_line_dashed_node_overrides_replace_uniforms() {
    let mut material = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    material.dash_size_node = Some(float(2.5));
    material.gap_size_node = Some(float(1.25));
    material.dash_scale_node = Some(float(3.0));
    material.offset_node = Some(float(0.75));
    let program = thin_program(&material);

    assert!(
        program.fragment_wgsl.contains("dashSize = 2.5;"),
        "{}",
        program.fragment_wgsl
    );
    assert!(
        program.fragment_wgsl.contains("gapSize = 1.25;"),
        "{}",
        program.fragment_wgsl
    );
    assert!(
        program.fragment_wgsl.contains("+ 0.75"),
        "{}",
        program.fragment_wgsl
    );
    assert!(
        program.vertex_wgsl.contains("( lineDistance * 3.0 )"),
        "{}",
        program.vertex_wgsl
    );
}

#[test]
fn wide_line_dashed_screen_space_matches_three() {
    let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    material.linewidth = 5.0;
    material.dashed = true;
    material.world_units = false;
    material.alpha_to_coverage = false;
    let program = wide_program(&material);

    assert_lines(
        canonical(&section(&program.fragment_wgsl, "fn main(")),
        canonical(&section(LINE2_SCREEN_FRAG, "fn main(")),
        "Line2 dashed screen-space a2c=false fragment main",
    );
    assert_eq!(
        main_signature(&program.vertex_wgsl),
        main_signature(LINE2_SCREEN_VERT)
    );

    // Distance trim + lineDistance write in vertex stage.
    let dash_writes = |wgsl: &str| -> Vec<String> {
        let lines: Vec<&str> = wgsl
            .lines()
            .filter(|line| {
                let t = line.trim_start();
                t.starts_with("distanceStart =")
                    || t.starts_with("distanceEnd =")
                    || t.starts_with("varyings.lineDistance =")
            })
            .collect();
        canonical(&lines)
    };
    assert_lines(
        dash_writes(&program.vertex_wgsl),
        dash_writes(LINE2_SCREEN_VERT),
        "Line2 dashed screen-space vertex distance writes",
    );
}

#[test]
fn wide_line_dashed_screen_space_a2c_with_offset_matches_three() {
    let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    material.linewidth = 5.0;
    material.dashed = true;
    material.world_units = false;
    material.alpha_to_coverage = true;
    material.dash_offset = 1.5;
    let program = wide_program(&material);

    assert_lines(
        canonical(&section(&program.fragment_wgsl, "fn main(")),
        canonical(&section(LINE2_SCREEN_A2C_FRAG, "fn main(")),
        "Line2 dashed screen-space a2c=true offset=1.5 fragment main",
    );
    assert_eq!(
        main_signature(&program.vertex_wgsl),
        main_signature(LINE2_SCREEN_A2C_VERT)
    );
    assert!(
        program
            .vertex_wgsl
            .contains("varyings.lineDistance = ( nodeVar")
            && program.vertex_wgsl.contains("+ object.nodeUniform"),
        "expected uniform dashOffset in vertex shader:\n{}",
        program.vertex_wgsl
    );
}

#[test]
fn wide_line_dashed_world_units_matches_three() {
    let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    material.linewidth = 1.0;
    material.dashed = true;
    material.world_units = true;
    material.alpha_to_coverage = true;
    let program = wide_program(&material);

    assert_lines(
        canonical(&section(&program.fragment_wgsl, "fn main(")),
        canonical(&section(LINE2_WORLD_FRAG, "fn main(")),
        "Line2 dashed world-units a2c=true offset=0 fragment main",
    );
    assert_eq!(
        main_signature(&program.vertex_wgsl),
        main_signature(LINE2_WORLD_VERT)
    );

    // With dashes on in world units, endcaps are not extended: only two
    // writes to `varyings.worldPos` (base + height offset), vs five undashed.
    let world_writes = |wgsl: &str| -> Vec<String> {
        let lines: Vec<&str> = wgsl
            .lines()
            .filter(|line| line.trim_start().starts_with("varyings.world"))
            .collect();
        canonical(&lines)
    };
    let port = world_writes(&program.vertex_wgsl);
    assert_eq!(port.len(), 4, "{}", program.vertex_wgsl);
    assert_lines(
        port,
        world_writes(LINE2_WORLD_VERT),
        "Line2 dashed world-units vertex world* writes",
    );

    // With alpha_to_coverage = false and dash_offset = 1.5, world-units
    // fragment stays identical (no norm coverage test when dashed) and vertex
    // adds the uniform dashOffset.
    let mut offset_mat = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    offset_mat.linewidth = 1.0;
    offset_mat.dashed = true;
    offset_mat.world_units = true;
    offset_mat.alpha_to_coverage = false;
    offset_mat.dash_offset = 1.5;
    let offset_program = wide_program(&offset_mat);
    assert_lines(
        canonical(&section(&offset_program.fragment_wgsl, "fn main(")),
        canonical(&section(LINE2_WORLD_OFFSET_FRAG, "fn main(")),
        "Line2 dashed world-units a2c=false offset=1.5 fragment main",
    );
    assert_eq!(
        main_signature(&offset_program.vertex_wgsl),
        main_signature(LINE2_WORLD_OFFSET_VERT)
    );
    assert!(
        offset_program.vertex_wgsl.contains("+ object.nodeUniform"),
        "expected uniform dashOffset in world-units vertex shader:\n{}",
        offset_program.vertex_wgsl
    );
}

#[test]
fn wide_line_dashed_node_overrides_replace_uniforms() {
    let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    material.dashed = true;
    material.dash_size_node = Some(float(2.5));
    material.gap_size_node = Some(float(1.25));
    material.dash_scale_node = Some(float(3.0));
    material.offset_node = Some(float(0.75));
    let program = wide_program(&material);

    assert!(
        program.fragment_wgsl.contains("dashSize = 2.5;"),
        "{}",
        program.fragment_wgsl
    );
    assert!(
        program.fragment_wgsl.contains("gapSize = 1.25;"),
        "{}",
        program.fragment_wgsl
    );
    assert!(
        program.vertex_wgsl.contains("( 3.0 * distanceStart )"),
        "{}",
        program.vertex_wgsl
    );
    assert!(
        program.vertex_wgsl.contains("+ 0.75"),
        "{}",
        program.vertex_wgsl
    );
}

/// Undashed thin and wide lines must not emit any dash state, distance
/// attributes, or `tsl_mod_float` helper.
#[test]
fn undashed_lines_emit_no_dash_code() {
    let basic = LineBasicNodeMaterial::line(Color::from_hex(0xffffff));
    let basic_program = thin_program(&basic);
    for shader in [&basic_program.vertex_wgsl, &basic_program.fragment_wgsl] {
        assert!(!shader.contains("lineDistance"), "{shader}");
        assert!(!shader.contains("dashSize"), "{shader}");
        assert!(!shader.contains("gapSize"), "{shader}");
        assert!(!shader.contains("tsl_mod_float"), "{shader}");
    }

    for world_units in [false, true] {
        let mut wide = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
        wide.world_units = world_units;
        wide.dashed = false;
        let program = wide_program(&wide);
        for shader in [&program.vertex_wgsl, &program.fragment_wgsl] {
            assert!(!shader.contains("instanceDistanceStart"), "{shader}");
            assert!(!shader.contains("instanceDistanceEnd"), "{shader}");
            assert!(!shader.contains("lineDistance"), "{shader}");
            assert!(!shader.contains("dashSize"), "{shader}");
            assert!(!shader.contains("gapSize"), "{shader}");
            assert!(!shader.contains("tsl_mod_float"), "{shader}");
        }
    }
}
