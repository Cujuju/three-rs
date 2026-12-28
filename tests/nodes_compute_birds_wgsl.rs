//! `webgpu_compute_birds`' WGSL against three's own dump of the page
//! (`tools/dump-webgpu.mjs`, three.js r188): both kernels, the bird's vertex
//! and fragment stages and the sky's.
//!
//! The graded frame runs the kernels with `deltaTime` at 0, so it says very
//! little about them; the shader text is checked here and the arithmetic in
//! `tests/renderer_compute_birds.rs`.
//!
//! The fixtures are three's modules verbatim; `tests/wgsl/canonical.rs` says
//! what is normalised before they are compared. The render stages are compared
//! from `// code` on: the port shares one uniform block between both stages
//! where three writes one per stage.

use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::{Color, Fog, MeshBasicNodeMaterial, SceneFog};

#[path = "../examples/webgpu_compute_birds.rs"]
#[allow(dead_code)]
mod example;

#[path = "wgsl/canonical.rs"]
mod canonical;

use canonical::{assert_same, flow};

fn flock() -> example::Flock {
    let zeros = vec![0.0; example::BIRDS * 3];
    example::Flock::new(&zeros, &zeros)
}

/// The material under the page's fog.
fn build(material: &MeshBasicNodeMaterial, instance: Option<InstanceEntry>) -> NodeProgram {
    let fog: SceneFog = Fog::new(Color::from_hex(0xffffff), 700.0, 3000.0).into();
    let context = SetupContext {
        instanced: instance.is_some(),
        instance,
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(material, &context, Some(&fog.node())))
}

fn build_bird() -> NodeProgram {
    build(
        &flock().bird_material(),
        Some(InstanceEntry::new(example::BIRDS, 1, false, false)),
    )
}

#[test]
fn birds_velocity_matches_three() {
    let program = NodeBuilder::new().build_compute(&flock().compute_velocity);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_birds/velocity.compute.wgsl"),
        "Birds Velocity",
    );
    assert_eq!(program.dispatch, [128, 1, 1]);
}

#[test]
fn birds_position_matches_three() {
    let program = NodeBuilder::new().build_compute(&flock().compute_position);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_birds/position.compute.wgsl"),
        "Birds Position",
    );
    assert_eq!(program.dispatch, [128, 1, 1]);
}

#[test]
fn bird_vertex_matches_three() {
    assert_same(
        flow(&build_bird().vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/bird.vertex.wgsl"
        )),
        "the bird's vertex stage",
    );
}

/// The fog needs `positionView`, which a material with a `vertexNode` gets
/// back from the interpolated clip-space position.
#[test]
fn bird_fragment_matches_three() {
    let fragment = build_bird().fragment_wgsl;
    assert!(
        fragment.contains("fn main( @location( 0 ) v_clipSpace : vec4<f32> ) -> OutputStruct {"),
        "{fragment}"
    );
    assert_same(
        flow(&fragment),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/bird.fragment.wgsl"
        )),
        "the bird's fragment stage",
    );
}

#[test]
fn sky_matches_three() {
    let program = build(&example::sky_material(), None);
    assert_same(
        flow(&program.vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/sky.vertex.wgsl"
        )),
        "the sky's vertex stage",
    );
    assert_same(
        flow(&program.fragment_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/sky.fragment.wgsl"
        )),
        "the sky's fragment stage",
    );
}
