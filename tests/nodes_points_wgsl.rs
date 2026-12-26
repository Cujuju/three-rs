//! WGSL comparison tests for `PointsNodeMaterial`'s `size` and
//! `sizeAttenuation` (`setupVertex` and `setupVertexSprite`) against verbatim
//! `WGSLNodeBuilder` dumps from three.js at 5f610f5 (`tests/fixtures/points_size/`).
//! To regenerate them, run `node tools/dump-webgpu.mjs points_size --html
//! tools/dump-pages/points_size.html`; the page names each fixture.
//!
//! No GPU: compares generated WGSL and uniform layouts directly.
//!
//! Normalisation covers only the pre-existing r187 vs port divergences listed
//! in `docs/nodes.md` §8:
//! - `VERTEX_v_modelViewProjection` vs `v_modelViewProjection` and
//!   three's `let` constants where the port has vars;
//! - `nodeUniformN` numbering (renumbered by order of first appearance within
//!   the expression) and `renderStruct` / `objectStruct` member ordering.
//!
//! Everything else — operator structure, `render.*` vs `object.*` group
//! placement, scalar `f32` vs `vec2<f32>` promotion, `scale / ( - v_positionView.z )`,
//! `viewport.zw / vec2<f32>( 2.0 )`, and `mvp.w` compensation — is compared
//! verbatim.

use std::collections::HashMap;

use three_rs::materials::{setup, PointsNodeMaterial, SetupContext};
use three_rs::nodes::tsl::{float, vec2};
use three_rs::nodes::{BindingDesc, NodeBuilder, NodeProgram, UniformSource};

fn renumber_uniforms(wgsl: &str) -> String {
    let prefix = "nodeUniform";
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut result = String::with_capacity(wgsl.len());
    let mut rest = wgsl;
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
    result
}

/// Extracts the sorted multiset of `(name_or_anonymous, type)` members of a
/// named uniform struct (`renderStruct` or `objectStruct`).
fn struct_member_types(wgsl: &str, struct_name: &str) -> Vec<String> {
    let header = format!("struct {struct_name} {{");
    let start = wgsl
        .find(&header)
        .unwrap_or_else(|| panic!("missing {header} in:\n{wgsl}"))
        + header.len();
    let end = start + wgsl[start..].find("};").expect("closing struct");
    let mut members: Vec<String> = wgsl[start..end]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let line = line.trim_end_matches(',');
            let (name, ty) = line.split_once(" : ").expect("member : type");
            let key = if name.starts_with("nodeUniform") {
                "nodeUniform"
            } else {
                name
            };
            format!("{key} : {ty}")
        })
        .collect();
    members.sort();
    members
}

/// The right-hand side assigned to `name` in the shader, with or without `let`.
fn definition<'a>(wgsl: &'a str, name: &str) -> &'a str {
    let assignment = format!("{name} = ");
    wgsl.lines()
        .map(str::trim)
        .map(|line| line.strip_prefix("let ").unwrap_or(line))
        .find_map(|line| line.strip_prefix(&assignment))
        .unwrap_or_else(|| panic!("missing definition for `{name}` in:\n{wgsl}"))
        .trim_end_matches(';')
}

/// The first `nodeVarN` or `nodeConstN` in `expr`, with its `VERTEX_` prefix.
fn temporary(expr: &str) -> Option<&str> {
    expr.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .find(|word| {
            let word = word.strip_prefix("VERTEX_").unwrap_or(word);
            word.starts_with("nodeVar") || word.starts_with("nodeConst")
        })
}

/// The expression written to `varyings.builtinClipSpace`, with temporaries
/// inlined: three.js writes some as `let` constants where the port has vars.
fn clip_space_expr(wgsl: &str) -> String {
    let mut expr = definition(wgsl, "varyings.builtinClipSpace").to_string();
    while let Some(name) = temporary(&expr).map(str::to_string) {
        let start = expr.find(&name).expect("the name came from the expression");
        expr = format!(
            "{}{}{}",
            &expr[..start],
            definition(wgsl, &name),
            &expr[start + name.len()..]
        );
    }
    renumber_uniforms(&expr.replace("VERTEX_v_modelViewProjection", "v_modelViewProjection"))
}

fn build_points(material: &PointsNodeMaterial, points: bool, orthographic: bool) -> NodeProgram {
    let ctx = SetupContext {
        points,
        orthographic,
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(material, &ctx, None))
}

fn has_uniform(program: &NodeProgram, group_idx: usize, source: UniformSource) -> bool {
    program.groups.get(group_idx).is_some_and(|group| {
        group.iter().any(|binding| match binding {
            BindingDesc::Uniforms { members, .. } => members.iter().any(|m| m.source == source),
            _ => false,
        })
    })
}

#[track_caller]
fn assert_matches_fixture(program: &NodeProgram, fixture: &str, what: &str) {
    assert_eq!(
        struct_member_types(&program.vertex_wgsl, "renderStruct"),
        struct_member_types(fixture, "renderStruct"),
        "{what}: renderStruct members differ\nport:\n{}\nthree:\n{fixture}",
        program.vertex_wgsl
    );
    assert_eq!(
        struct_member_types(&program.vertex_wgsl, "objectStruct"),
        struct_member_types(fixture, "objectStruct"),
        "{what}: objectStruct members differ\nport:\n{}\nthree:\n{fixture}",
        program.vertex_wgsl
    );
    assert_eq!(
        clip_space_expr(&program.vertex_wgsl),
        clip_space_expr(fixture),
        "{what}: clip-space expression differs\nport:\n{}\nthree:\n{fixture}",
        program.vertex_wgsl
    );
}

#[test]
fn sprite_size_attenuated_perspective_matches_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.size_attenuation = true;
    let program = build_points(&mat, false, false);
    assert_matches_fixture(
        &program,
        include_str!("fixtures/points_size/sprite_size_attenuated.vert.wgsl"),
        "sprite_size_attenuated",
    );
    assert!(has_uniform(&program, 0, UniformSource::ScreenDpr));
    assert!(has_uniform(&program, 0, UniformSource::PointSizeScale));
    assert!(has_uniform(&program, 0, UniformSource::Viewport));
    assert!(has_uniform(&program, 1, UniformSource::MaterialPointSize));
}

#[test]
fn sprite_size_unattenuated_perspective_matches_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.size_attenuation = false;
    let program = build_points(&mat, false, false);
    assert_matches_fixture(
        &program,
        include_str!("fixtures/points_size/sprite_size_unattenuated.vert.wgsl"),
        "sprite_size_unattenuated",
    );
    assert!(has_uniform(&program, 0, UniformSource::ScreenDpr));
    assert!(!has_uniform(&program, 0, UniformSource::PointSizeScale));
    assert!(has_uniform(&program, 0, UniformSource::Viewport));
    assert!(has_uniform(&program, 1, UniformSource::MaterialPointSize));
}

#[test]
fn sprite_size_orthographic_omits_attenuation_matching_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.size_attenuation = true;
    let program = build_points(&mat, false, true);
    assert_matches_fixture(
        &program,
        include_str!("fixtures/points_size/sprite_size_ortho.vert.wgsl"),
        "sprite_size_ortho",
    );
    assert!(!has_uniform(&program, 0, UniformSource::PointSizeScale));
    assert!(has_uniform(&program, 1, UniformSource::MaterialPointSize));
}

#[test]
fn sprite_size_and_scale_node_attenuated_matches_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.size_attenuation = true;
    mat.scale_node = Some(float(2.5));
    let program = build_points(&mat, false, false);
    assert_matches_fixture(
        &program,
        include_str!("fixtures/points_size/sprite_size_scale_attenuated.vert.wgsl"),
        "sprite_size_scale_attenuated",
    );
}

#[test]
fn sprite_size_node_overrides_size_and_attenuates_matching_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.size_node = Some(float(4.0));
    mat.scale_node = Some(float(2.5));
    mat.size_attenuation = true;
    let program = build_points(&mat, false, false);
    assert_matches_fixture(
        &program,
        include_str!("fixtures/points_size/sprite_sizenode_attenuated.vert.wgsl"),
        "sprite_sizenode_attenuated",
    );
    assert!(!has_uniform(&program, 1, UniformSource::MaterialPointSize));
    assert!(has_uniform(&program, 0, UniformSource::PointSizeScale));
}

#[test]
fn sprite_rotation_node_and_uneven_scale_match_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.scale_node = Some(vec2(2.0, 3.0));
    mat.rotation_node = Some(float(0.5));
    assert_matches_fixture(
        &build_points(&mat, false, false),
        include_str!("fixtures/points_size/sprite_size_rotation_scale.vert.wgsl"),
        "sprite_size_rotation_scale",
    );
}

#[test]
fn points_primitive_skips_sprite_sizing_matching_three() {
    let mut mat = PointsNodeMaterial::points();
    mat.size = 10.0;
    mat.size_attenuation = true;
    let program = build_points(&mat, true, false);
    assert_matches_fixture(
        &program,
        include_str!("fixtures/points_size/points_primitive.vert.wgsl"),
        "points_primitive",
    );
    assert!(!has_uniform(&program, 0, UniformSource::PointSizeScale));
    assert!(!has_uniform(&program, 1, UniformSource::MaterialPointSize));
}
