//! `webgpu_compute_particles_fluid`'s WGSL against three's own dump of the
//! page (`tools/dump-webgpu.mjs`, three.js r188): the four kernels and the
//! particle's vertex stage.
//!
//! The graded frame is one step of `1e-5` s, which says very little about the
//! kernels; the shader text is checked here and what it does in
//! `tests/renderer_compute_particles_fluid.rs`.
//!
//! The fixtures are three's modules verbatim; `tests/wgsl/canonical.rs` says
//! what is normalised before they are compared. The vertex stage is compared
//! from `// code` on: the port shares one uniform block between both stages
//! where three writes one per stage. The fragment stage is any standard
//! material's under an environment, and nothing of this page's.

use three_rs::materials::environment::Environment;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::{ComputeFlow, NodeBuilder};
use three_rs::Texture;

#[path = "../examples/webgpu_compute_particles_fluid.rs"]
#[allow(dead_code)]
mod example;

#[path = "wgsl/canonical.rs"]
mod canonical;

use canonical::{assert_same, flow};

fn fluid() -> example::Fluid {
    example::fluid(&[0.0; example::PARTICLE_STRUCT_SIZE])
}

#[track_caller]
fn assert_kernel(kernel: &ComputeFlow, three: &str, dispatch: [u32; 3]) {
    let program = NodeBuilder::new().build_compute(kernel);
    assert_same(&program.wgsl, three, kernel.name.as_deref().unwrap());
    assert_eq!(program.dispatch, dispatch);
}

#[test]
fn particle_to_grid_transfer_matches_three() {
    assert_kernel(
        &fluid().p2g1,
        include_str!("fixtures/webgpu_compute_particles_fluid/p2g_transfer.compute.wgsl"),
        [512, 1, 1],
    );
}

#[test]
fn particle_to_grid_stress_matches_three() {
    assert_kernel(
        &fluid().p2g2,
        include_str!("fixtures/webgpu_compute_particles_fluid/p2g_stress.compute.wgsl"),
        [512, 1, 1],
    );
}

#[test]
fn update_grid_matches_three() {
    assert_kernel(
        &fluid().update_grid,
        include_str!("fixtures/webgpu_compute_particles_fluid/update_grid.compute.wgsl"),
        [4096, 1, 1],
    );
}

#[test]
fn grid_to_particle_matches_three() {
    assert_kernel(
        &fluid().g2p,
        include_str!("fixtures/webgpu_compute_particles_fluid/grid_to_particle.compute.wgsl"),
        [512, 1, 1],
    );
}

/// The struct is declared in the vertex stage alone, and the mesh reads it at
/// its instance.
#[test]
fn particle_matches_three() {
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(4, 2, None));
    let context = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        instanced: true,
        ..SetupContext::default()
    };
    let material = example::material(&fluid());
    let program = NodeBuilder::new().build(&setup(&material, &context, None));
    let three = include_str!("fixtures/webgpu_compute_particles_fluid/particle.vertex.wgsl");
    let structs = "struct StructType0 {\n\tposition : vec3<f32>,\n\tvelocity : vec3<f32>,\n\tC : mat3x3<f32>\n};";
    assert!(three.contains(structs));
    assert!(
        program.vertex_wgsl.contains(structs),
        "{}",
        program.vertex_wgsl
    );
    assert!(!program.fragment_wgsl.contains("StructType0"));
    assert_same(
        flow(&program.vertex_wgsl),
        flow(three),
        "the particle's vertex stage",
    );
}
