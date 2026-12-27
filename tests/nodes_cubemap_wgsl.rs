//! The WGSL gate for the cube-map pages: what the node system generates for a
//! page's own graph, against three.js' own dumps of the page at r188, verbatim
//! output of `tools/dump-webgpu.mjs`.
//!
//! - `tests/fixtures/webgpu_cubemap_adjustments/background.fragment.wgsl`
//!   (`m08`) and `sphere.fragment.wgsl` (`m10`): the page's
//!   `getEnvironmentNode()` as `scene.backgroundNode` and as
//!   `scene.environmentNode`.
//! - `tests/fixtures/webgpu_materials_envmaps_groundprojected/skybox.fragment.wgsl`
//!   (`m14`): `getGroundProjectedNormal()` as the direction of the skybox's
//!   cube map.
//!
//! A stretch of `main()` is compared as if it were a function body
//! (`tests/wgsl/functions.rs`): every local that takes one value is replaced
//! by that value and every function by its text, on both sides, so what is
//! left is the arithmetic and the named variables, statement by statement.
//! `nodeUniformN` is renumbered by first appearance within the stretch, and
//! three's `NORMAL_normalView`, the sub-build's name for a normal no map
//! touches, is written into the `normalView` that copies it (`docs/nodes.md`
//! §8, "`NORMAL_normalView` with no normal map").

#[path = "wgsl/functions.rs"]
#[allow(dead_code)] // `missing` is for a module of functions
mod functions;
#[path = "../examples/webgpu_cubemap_adjustments.rs"]
#[allow(dead_code)] // only the page's graph is built here
mod webgpu_cubemap_adjustments;

use std::collections::HashMap;

use three_rs::addons::grounded_skybox::get_ground_projected_normal;
use three_rs::materials::environment::Environment;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext, Side};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{cube_texture, float};
use three_rs::nodes::NodeBuilder;
use three_rs::{Background, Color, CubeRenderTarget, Texture, TextureType};

/// `nodeUniformN` renumbered by order of first appearance.
fn renumber_uniforms(text: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut parts = text.split("nodeUniform");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        let next = seen.len();
        let n = *seen.entry(digits.clone()).or_insert(next);
        out.push_str(&format!("nodeUniform{n}{}", &part[digits.len()..]));
    }
    out
}

/// The two statements three spends on an unmapped normal as the port's one.
fn one_normal_view(three: &str) -> String {
    let (before, rest) = three
        .split_once("\tNORMAL_normalView = ")
        .expect("three's NORMAL sub-build");
    let (value, after) = rest.split_once('\n').expect("a statement");
    let copy = "normalView = NORMAL_normalView;";
    assert!(after.trim_start().starts_with(copy));
    format!(
        "{before}{}",
        after.replacen(copy, &format!("normalView = {value}"), 1)
    )
}

/// `main()` of `wgsl` from the first statement starting with `from` through
/// the last one starting with `to`, in canonical form.
fn stretch(wgsl: &str, from: &str, to: &str) -> String {
    let main = wgsl.find("@fragment").expect("a fragment entry point");
    let lines: Vec<&str> = wgsl[main..].lines().collect();
    let first = lines
        .iter()
        .position(|line| line.trim_start().starts_with(from))
        .unwrap_or_else(|| panic!("no statement starts {from:?} in\n{wgsl}"));
    let last = lines
        .iter()
        .rposition(|line| line.trim_start().starts_with(to))
        .unwrap_or_else(|| panic!("no statement starts {to:?} in\n{wgsl}"));
    let module = format!(
        "{}\nfn stretch ( ) {{\n{}\n}}\n",
        &wgsl[..main],
        lines[first..=last].join("\n")
    );
    functions::functions(&module, renumber_uniforms)
        .pop()
        .expect("the stretch")
        .text
}

#[track_caller]
fn assert_same(ours: &str, three: &str, from: &str, to: &str) {
    let (a, b) = (stretch(ours, from, to), stretch(three, from, to));
    assert!(
        a == b,
        "the port's WGSL differs from three.js r188\n--- port ---\n{a}\n--- three ---\n{b}\n\n{ours}"
    );
}

/// The type of every member of `struct name`, sorted, with the name of those
/// that have one: the two builders number and order the rest differently
/// (`docs/nodes.md` §8).
fn members(wgsl: &str, name: &str) -> Vec<String> {
    let body = wgsl
        .split_once(&format!("struct {name} {{"))
        .and_then(|(_, rest)| rest.split_once('}'))
        .unwrap_or_else(|| panic!("no struct {name}"))
        .0;
    let mut out: Vec<String> = body
        .split(',')
        .map(|member| {
            let (member, ty) = member.trim().split_once(" : ").expect("name : type");
            let member = member.trim_end_matches(|c: char| c.is_ascii_digit());
            format!("{member} : {ty}")
        })
        .collect();
    out.sort();
    out
}

/// The skybox material three's `Background.js` makes for `node`.
fn background_fragment(node: Background) -> String {
    let Background::Node(node) = node else {
        panic!("a node background");
    };
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_node = Some(three_rs::materials::background_vertex_node());
    material.side = Side::Back;
    material.depth_test = false;
    material.depth_write = false;
    material.color_node = Some(three_rs::materials::background_node_color_node(node));
    NodeBuilder::new()
        .build(&setup(&material, &SetupContext::default(), None))
        .fragment_wgsl
}

fn equirect_pmrem() -> PmremEnvironment {
    PmremEnvironment::from_equirectangular(&Texture::new(4, 2, Some(vec![0; 32])))
}

/// `scene.backgroundNode`: both cubes along `positionWorldDirection` at
/// `blurNode`, blended by `positionLocal.y`, with `normalWorld` flipped by the
/// skybox's `BackSide` and all seven of the page's values in the render group.
#[test]
fn adjustments_background_matches_three() {
    let maps = [equirect_pmrem(), equirect_pmrem()];
    let (_, background, _) = webgpu_cubemap_adjustments::environment(&maps);
    let ours = background_fragment(background);
    let three = include_str!("fixtures/webgpu_cubemap_adjustments/background.fragment.wgsl");
    assert_same(
        &ours,
        &one_normal_view(three),
        "positionWorldDirection = ",
        "DiffuseColor = ",
    );
    assert_eq!(
        members(&ours, "renderStruct"),
        members(three, "renderStruct")
    );
}

/// `scene.environmentNode` on the page's metal spheres: radiance at the
/// roughness and irradiance at 1, both along `reflectVector`.
#[test]
fn adjustments_environment_matches_three() {
    let maps = [equirect_pmrem(), equirect_pmrem()];
    let (environment, _, _) = webgpu_cubemap_adjustments::environment(&maps);
    let material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 1.0);
    let ctx = SetupContext {
        environment: Some(Environment::Node(environment)),
        ..SetupContext::default()
    };
    let ours = NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl;
    let three = include_str!("fixtures/webgpu_cubemap_adjustments/sphere.fragment.wgsl");
    assert_same(&ours, three, "reflectVector = ", "irradiance = ");
    assert_eq!(
        members(&ours, "renderStruct"),
        members(three, "renderStruct")
    );
}

/// `cubeTexture( cubeMap, getGroundProjectedNormal( float( 100 ), float( 15 ) ) )`:
/// the sphere's exit, then the ground disk below it inside its two `If`s.
#[test]
fn ground_projected_normal_matches_three() {
    let cube = CubeRenderTarget::new(8, TextureType::HalfFloat).unwrap();
    let mut material = MeshBasicNodeMaterial::new();
    material.side = Side::Double;
    material.color_node = Some(cube_texture(
        &cube.texture,
        get_ground_projected_normal(float(100.0), float(15.0)),
    ));
    let ours = NodeBuilder::new()
        .build(&setup(&material, &SetupContext::default(), None))
        .fragment_wgsl;
    let three =
        include_str!("fixtures/webgpu_materials_envmaps_groundprojected/skybox.fragment.wgsl");
    // Nothing is inlined here: `camPos` is a var of which only `y` is written
    // after its declaration, so its value cannot stand for it. The two agree
    // line for line but for `const`, three's word for a `toConst()` whose
    // value is constant.
    let verbatim = |wgsl: &str| {
        let main = wgsl.find("@fragment").expect("a fragment entry point");
        let from = main + wgsl[main..].find("let nodeConst0 = ").expect("the ray");
        let to = from + wgsl[from..].find("DiffuseColor = ").expect("the colour");
        renumber_uniforms(&wgsl[from..to].replace("const nodeConst", "let nodeConst"))
    };
    assert_eq!(verbatim(&ours), verbatim(three));
}
