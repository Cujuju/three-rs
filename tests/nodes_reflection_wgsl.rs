//! The WGSL gate for the `webgpu_reflection*` pages: what the example's own materials
//! generate against three.js' dumps of the pages at r188, verbatim output of
//! `tools/dump-webgpu.mjs`:
//!
//! - `tests/fixtures/webgpu_reflection/tree_shadow.vertex.wgsl` — `m02`, the
//!   shadow material carrying the tree's `positionNode`;
//! - `tree.vertex.wgsl` / `tree.fragment.wgsl` — `m04` / `m05`;
//! - `floor.vertex.wgsl` / `floor.fragment.wgsl` — `m07` / `m08`.
//!
//! And for `webgpu_reflection_blurred`, in the directory of that name:
//!
//! - `background.fragment.wgsl` — `m01`;
//! - `floor.vertex.wgsl` / `floor.fragment.wgsl` — `m07` / `m08`.
//!
//! For `webgpu_reflection_roughness`, `floor.vertex.wgsl` /
//! `floor.fragment.wgsl` are `m13` / `m14`.
//!
//! [`canonical`] is the only thing between the two texts, and every rule in it
//! is a divergence listed in `docs/nodes.md` §8:
//!
//! - empty lines;
//! - the numbers of `nodeUniformN`, `nodeVarN`, `nodeVaryingN` and
//!   `nodeAttributeN`, renumbered on both sides by order of first appearance;
//! - three's `let nodeConstN = …`, a value read more than once, against the
//!   port's `nodeVarN = …`;
//! - three's `var nodeVarN : T = …` in the flow, for a `toVar()` that is
//!   assigned again, against the port's module-level var;
//! - the layout functions' `fnN`, renumbered the same way;
//! - the port's parenthesised `( 1.0 - nodeVarN.x )` in `screenUV.flipX()`;
//! - three's `VERTEX_` sub-build of the projected position;
//! - `normalViewGeometry`, one shared var that the port names after the
//!   sub-build layer that asked for it first;
//! - `NORMAL_normalView`, which the port assigns to `normalView` directly;
//! - `textureDimensions()`, one var for each texture in three and one for each
//!   read in the port;
//! - `v_positionView`, a varying only where something downstream reads it.

#[path = "../examples/webgpu_reflection.rs"]
#[allow(dead_code)]
mod webgpu_reflection;

#[path = "../examples/webgpu_reflection_blurred.rs"]
#[allow(dead_code)]
mod webgpu_reflection_blurred;

#[path = "../examples/webgpu_reflection_roughness.rs"]
#[allow(dead_code)]
mod webgpu_reflection_roughness;

use std::collections::HashMap;

use three_rs::lights::{LightKind, ShadowMapType};
use three_rs::materials::environment::Environment;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{
    background_node_color_node, setup, shadow_material_for, MeshBasicNodeMaterial, SetupContext,
    Side,
};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::uniform_settable;
use three_rs::nodes::{NodeBuilder, NodeProgram, Type};
use three_rs::textures::DepthTexture;
use three_rs::Texture;

const THREE_TREE_SHADOW: &str = include_str!("fixtures/webgpu_reflection/tree_shadow.vertex.wgsl");
const THREE_TREE_VERTEX: &str = include_str!("fixtures/webgpu_reflection/tree.vertex.wgsl");
const THREE_TREE_FRAGMENT: &str = include_str!("fixtures/webgpu_reflection/tree.fragment.wgsl");
const THREE_FLOOR_VERTEX: &str = include_str!("fixtures/webgpu_reflection/floor.vertex.wgsl");
const THREE_FLOOR_FRAGMENT: &str = include_str!("fixtures/webgpu_reflection/floor.fragment.wgsl");

const THREE_BLURRED_BACKGROUND: &str =
    include_str!("fixtures/webgpu_reflection_blurred/background.fragment.wgsl");
const THREE_BLURRED_FLOOR_VERTEX: &str =
    include_str!("fixtures/webgpu_reflection_blurred/floor.vertex.wgsl");
const THREE_BLURRED_FLOOR_FRAGMENT: &str =
    include_str!("fixtures/webgpu_reflection_blurred/floor.fragment.wgsl");
const THREE_ROUGHNESS_FLOOR_VERTEX: &str =
    include_str!("fixtures/webgpu_reflection_roughness/floor.vertex.wgsl");
const THREE_ROUGHNESS_FLOOR_FRAGMENT: &str =
    include_str!("fixtures/webgpu_reflection_roughness/floor.fragment.wgsl");

/// Apply the rules in the module comment.
fn canonical(wgsl: &str) -> String {
    let mut out: String = wgsl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| match line.split_once(" = ") {
            // `var nodeVar0 : f32 = …` is `nodeVar0 = …`.
            Some((left, value)) if left.trim_start().starts_with("var nodeVar") => {
                let name = left.trim_start()[4..].split(' ').next().unwrap();
                format!("\t{name} = {value}")
            }
            _ => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("let nodeConst", "nodeConst")
        // Out of `nodeVarN`'s numbering, so the two cannot collide.
        .replace("nodeConst", "nodeVar9000")
        .replace("VERTEX_", "")
        .replace("NORMAL_normalViewGeometry", "normalViewGeometry")
        .replace("\tNORMAL_normalView = ", "\tnormalView = ")
        .replace("\tnormalView = NORMAL_normalView;\n", "")
        .replace("varyings.v_positionView ", "v_positionView ")
        .replace("varyings.v_positionView,", "v_positionView,")
        .replace(
            "vec2<f32>( ( 1.0 - nodeVar2.x ), ",
            "vec2<f32>( 1.0 - nodeVar2.x, ",
        )
        .replace(
            "vec2<f32>( ( 1.0 - nodeVar0.x ), ",
            "vec2<f32>( 1.0 - nodeVar0.x, ",
        );

    // One name for every var that holds a texture's size.
    while let Some(at) = out.find(" = textureDimensions(") {
        let start = out[..at].rfind('\t').map_or(0, |tab| tab + 1);
        let name = out[start..at].to_string();
        if name == "textureSize" {
            // Already renamed: hide it from the search.
            out.replace_range(at..at + 3, " := ");
            continue;
        }
        // With the space after it: `nodeVar1` is a prefix of `nodeVar10`.
        out = out.replace(&format!("{name} "), "textureSize ");
    }

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in [
        "nodeUniform",
        "nodeVarying",
        "nodeAttribute",
        "nodeVar",
        "fn",
    ] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            result.push_str(prefix);
            if !digits.is_empty() {
                let next = seen.len();
                result.push_str(&seen.entry(digits.clone()).or_insert(next).to_string());
            }
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// The lines of `wgsl` from `// flow` up to and including the first one after
/// it starting with `to`.
fn flow(wgsl: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start() == "// flow")
        .expect("a flow section");
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.trim_start().starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} in\n{wgsl}"));
    lines[start..=end].join("\n")
}

/// [`flow`]'s lines in no order, for what the two emit in different ones.
fn line_set(wgsl: &str, to: &str) -> Vec<String> {
    let text = canonical(&flow(wgsl, to));
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    lines.sort();
    lines
}

#[track_caller]
fn assert_same(generated: &str, three: &str, to: &str) {
    let (port, three) = (canonical(&flow(generated, to)), canonical(&flow(three, to)));
    let mut report = String::new();
    for (i, (left, right)) in port.lines().zip(three.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left}\n  three: {right}\n",
                i + 1
            ));
        }
    }
    let (a, b) = (port.lines().count(), three.lines().count());
    assert!(
        report.is_empty() && a == b,
        "generated WGSL differs from three.js r188 (port {a} lines, three {b})\n{report}"
    );
}

/// The page's lights: `sunLight`, whose shadow map the material samples when
/// `shadow` is set, and `backLight`.
fn build(material: &MeshBasicNodeMaterial, shadow: bool) -> NodeProgram {
    let light = |index, shadow_map| LightDesc {
        projection: None,
        probe_grid: None,
        ies_map: None,
        color_node: None,
        index,
        kind: LightKind::Directional,
        shadow_map,
    };
    let ctx = SetupContext {
        lights: vec![
            light(0, shadow.then(|| ShadowMap::Planar(DepthTexture::new()))),
            light(1, None),
        ],
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(material, &ctx, None))
}

fn tree_material() -> MeshBasicNodeMaterial {
    let effector = || uniform_settable(Type::F32, vec![-0.2]).0;
    let tree = webgpu_reflection::create_tree_mesh(effector(), effector());
    let object = tree.borrow();
    object.mesh().unwrap().material.clone().unwrap()
}

/// `createTreeMesh()`'s `positionNode`, and the varyings its colour and
/// emissive graphs read the instance attributes through.
#[test]
fn tree_vertex_matches_three() {
    assert_same(
        &build(&tree_material(), true).vertex_wgsl,
        THREE_TREE_VERTEX,
        "varyings.builtinClipSpace",
    );
}

/// The square-edge colour and the two effectors' emissive, up to where the
/// lighting starts.
#[test]
fn tree_fragment_matches_three() {
    assert_same(
        &build(&tree_material(), true).fragment_wgsl,
        THREE_TREE_FRAGMENT,
        "EmissiveColor = ",
    );
}

/// `Renderer.renderObject()` gives the shadow pass' override material the
/// caster's `positionNode`: without it all the instances draw one box.
#[test]
fn the_tree_casts_the_shadow_of_its_position_node() {
    let material = shadow_material_for(&tree_material(), ShadowMapType::Pcf);
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    assert_same(
        &program.vertex_wgsl,
        THREE_TREE_SHADOW,
        "varyings.builtinClipSpace",
    );
}

/// The floor: the checkerboard, the reflector sampled at `screenUV.flipX()`
/// plus the normal map's offset, and the tangent frame, down to the perturbed
/// normal. The lights and the shadow filter after it are the renderer's own
/// (`tests/nodes_shadow_filters.rs`).
#[test]
fn floor_matches_three() {
    // The maps' contents never reach the WGSL; only their being filterable
    // 2-D textures does.
    let map = || Texture::new(4, 4, Some(vec![0; 64]));
    let (_reflection, material) = webgpu_reflection::create_floor_material(&map(), map());
    let program = build(&material, true);
    // Nothing of the floor's own in the vertex stage: the varyings, which the
    // port assigns in another order (`v_positionWorld` first), so the lines
    // are compared as a set.
    assert_eq!(
        line_set(&program.vertex_wgsl, "varyings.builtinClipSpace"),
        line_set(THREE_FLOOR_VERTEX, "varyings.builtinClipSpace")
    );
    // Without the shadow: with it the port copies `shadowPositionWorld` ahead
    // of the tangent frame, where three does so after it.
    assert_same(
        &build(&material, false).fragment_wgsl,
        THREE_FLOOR_FRAGMENT,
        "normalView = normalize",
    );
}

/// `webgpu_reflection_blurred`'s floor: the rings, the reflection, forty
/// premultiplied taps of its colour masked by its depth, the composite, and
/// the hemisphere and point lights, whose colour is the rings again.
#[test]
fn blurred_floor_matches_three() {
    let circle = webgpu_reflection_blurred::animated_circle();
    let uniform = |value| uniform_settable(Type::F32, vec![value]).0;
    let (_reflection, material) =
        webgpu_reflection_blurred::create_floor_material(&circle, &uniform(0.9), &uniform(0.2));
    let light = |index, kind, color_node| LightDesc {
        projection: None,
        probe_grid: None,
        ies_map: None,
        color_node,
        index,
        kind,
        shadow_map: None,
    };
    let ctx = SetupContext {
        lights: vec![
            light(0, LightKind::Hemisphere, None),
            light(1, LightKind::Point, Some(circle.mul(50.0).into())),
        ],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    assert_eq!(
        line_set(&program.vertex_wgsl, "varyings.builtinClipSpace"),
        line_set(THREE_BLURRED_FLOOR_VERTEX, "varyings.builtinClipSpace")
    );
    assert_same(
        &program.fragment_wgsl,
        THREE_BLURRED_FLOOR_FRAGMENT,
        "EmissiveColor = ",
    );
    // The lighting: the port zeroes each accumulator just ahead of its first
    // use, three all of them at the top.
    assert_eq!(
        line_set(&program.fragment_wgsl, "return output"),
        line_set(THREE_BLURRED_FLOOR_FRAGMENT, "return output")
    );
}

/// The background is built inside the skybox's `BackSide` material, so its
/// `normalWorld` is negated and the blue is below the horizon.
#[test]
fn blurred_background_matches_three() {
    let mut material = MeshBasicNodeMaterial::new();
    material.side = Side::Back;
    material.color_node = Some(background_node_color_node(
        webgpu_reflection_blurred::background_node(),
    ));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    assert_same(
        &program.fragment_wgsl,
        THREE_BLURRED_BACKGROUND,
        "DiffuseColor.w = ( DiffuseColor.w",
    );
}

/// `webgpu_reflection_roughness`' floor: `textureBicubic()` of the reflection
/// at the Perlin map's roughness, over the reflector's own mip chain, and the
/// physical material's set-up down to its emissive term. The environment after
/// it is the renderer's own.
#[test]
fn roughness_floor_matches_three() {
    let perlin = Texture::new(4, 4, Some(vec![0; 64]));
    let (_reflection, material) = webgpu_reflection_roughness::create_floor_material(&perlin);
    // Only that the page has one reaches the WGSL.
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(4, 2, None));
    let ctx = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    assert_eq!(
        line_set(&program.vertex_wgsl, "varyings.builtinClipSpace"),
        line_set(THREE_ROUGHNESS_FLOOR_VERTEX, "varyings.builtinClipSpace")
    );
    // `screenUV.flipX()` has a const of its own in three; the port writes it out
    // where it is read, which is once.
    let flipped = "vec2<f32>( 1.0 - nodeVar0.x, nodeVar0.y )";
    let declaration = format!("let nodeConst0 = {flipped};");
    let (before, after) = THREE_ROUGHNESS_FLOOR_FRAGMENT
        .split_once(&declaration)
        .expect("three's const for screenUV.flipX()");
    assert_eq!(after.matches("nodeConst0,").count(), 1);
    let three = format!(
        "{before}{}",
        after.replace("nodeConst0,", &format!("{flipped},"))
    );
    assert_same(&program.fragment_wgsl, &three, "EmissiveColor = ");
}
