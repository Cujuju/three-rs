//! `webgpu_tsl_vfx_linkedparticles`'s WGSL against three's own dump
//! (`tools/dump-webgpu.mjs`, three.js r188): the three kernels, and both stages
//! of the particles, the links and the background.
//!
//! The fixtures are three's modules verbatim; `tests/wgsl/canonical.rs` says
//! what is normalised before they are compared.

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::ObjectRef;

#[path = "wgsl/canonical.rs"]
mod canonical;
#[path = "../examples/webgpu_tsl_vfx_linkedparticles.rs"]
#[allow(dead_code)]
mod example;

use canonical::{assert_same, flow};
use example::LinkedParticles;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!(
            "fixtures/webgpu_tsl_vfx_linkedparticles/",
            $name,
            ".wgsl"
        ))
    };
}

fn build(object: &ObjectRef, context: SetupContext) -> NodeProgram {
    let object = object.borrow();
    let geometry = object.geometry().unwrap();
    let context = SetupContext {
        geometry_attributes: geometry.attribute_descs(),
        geometry_missing_normal: geometry.normal().is_none(),
        ..context
    };
    NodeBuilder::new().build(&setup(object.material().unwrap(), &context, None))
}

/// The page's one light.
fn point_light() -> Vec<LightDesc> {
    vec![LightDesc {
        color_node: None,
        ies_map: None,
        projection: None,
        probe_grid: None,
        index: 0,
        kind: LightKind::Point,
        shadow_map: None,
    }]
}

/// The numbers of the vertex attributes, which three counts over the whole
/// module, in the order `main` reads them.
fn attributes(wgsl: &str) -> String {
    let mut parts = wgsl.split("nodeAttribute");
    let mut out = parts.next().unwrap().to_string();
    let mut seen = Vec::new();
    for part in parts {
        let digits = part.len() - part.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (number, rest) = part.split_at(digits);
        let index = seen.iter().position(|&n| n == number).unwrap_or(seen.len());
        if index == seen.len() {
            seen.push(number);
        }
        out += &format!("nodeAttribute{index}{rest}");
    }
    out
}

#[test]
fn initialize_matches_three() {
    let program = NodeBuilder::new().build_compute(&LinkedParticles::new().initialize);
    assert_same(&program.wgsl, fixture!("initialize.compute"), "Initialize");
}

#[test]
fn update_matches_three() {
    let program = NodeBuilder::new().build_compute(&LinkedParticles::new().update);
    // `linkColor` is a call read in a loop: three declares it where it is
    // evaluated, in a block, and the port with the other vars
    let three = fixture!("update.compute").replace("var nodeVar17 : vec3<f32> = ", "nodeVar17 = ");
    assert_same(flow(&program.wgsl), flow(&three), "Update");
}

#[test]
fn spawn_matches_three() {
    let program = NodeBuilder::new().build_compute(&LinkedParticles::new().spawn);
    assert_same(
        flow(&program.wgsl),
        flow(fixture!("spawn.compute")),
        "Spawn",
    );
    assert_eq!(program.dispatch, [1, 1, 1]);
}

#[test]
fn the_particles_match_three() {
    let context = SetupContext {
        instanced: true,
        instance: Some(InstanceEntry::new(example::NB_PARTICLES, 1, false, false)),
        ..SetupContext::default()
    };
    let program = build(&LinkedParticles::new().particle_mesh, context);
    // three transforms by the instance matrix, then overwrites the result with
    // `positionNode`; the port does it the other way round (docs/nodes.md §8),
    // which is the same thing for this mesh's identity matrices
    let (three, at) = (fixture!("particles.vertex"), "\tpositionLocal = ");
    let mut lines: Vec<_> = three.lines().collect();
    let instance = lines
        .iter()
        .position(|line| line.starts_with(at) && line.contains("mat4x4"))
        .unwrap();
    let position = (instance + 1..lines.len())
        .find(|&line| lines[line].starts_with(at))
        .unwrap();
    lines.swap(instance, position);
    assert_same(
        &attributes(flow(&program.vertex_wgsl)),
        &attributes(flow(&lines.join("\n"))),
        "the particles' vertex stage",
    );
    assert_same(
        flow(&program.fragment_wgsl),
        flow(fixture!("particles.fragment")),
        "the particles' fragment stage",
    );
}

/// The fragment stage down to the lighting, which is every standard material's
/// and has its own fixtures.
#[test]
fn the_background_matches_three() {
    let context = SetupContext {
        lights: point_light(),
        ..SetupContext::default()
    };
    let program = build(&example::background_mesh(), context);
    assert_same(
        flow(&program.vertex_wgsl),
        flow(fixture!("background.vertex")),
        "the background's vertex stage",
    );
    let surface = |wgsl: &str| -> String {
        let (surface, _) = flow(wgsl).split_once("\tpositionViewDirection = ").unwrap();
        surface.to_string()
    };
    assert_same(
        &surface(&program.fragment_wgsl),
        &surface(fixture!("background.fragment")),
        "the background's fragment stage",
    );
}

#[test]
fn the_links_match_three() {
    let context = SetupContext {
        lights: point_light(),
        vertex_color_size: 4,
        ..SetupContext::default()
    };
    let program = build(&LinkedParticles::new().links_mesh, context);
    assert_same(
        &attributes(flow(&program.vertex_wgsl)),
        &attributes(flow(fixture!("links.vertex"))),
        "the links' vertex stage",
    );
    // in a scene with a light three takes a basic material through
    // `BasicLightingModel`, which adds one times the diffuse colour to zeroes;
    // the port writes the diffuse colour
    let three = flow(fixture!("links.fragment"));
    let (color, lighting) = three.split_once("\tdirectDiffuse = ").unwrap();
    let (_, result) = lighting.split_once("\t// result").unwrap();
    let three = format!("{color}\t// result{result}").replace("outgoingLight", "DiffuseColor.xyz");
    assert_same(
        flow(&program.fragment_wgsl),
        &three,
        "the links' fragment stage",
    );
}
