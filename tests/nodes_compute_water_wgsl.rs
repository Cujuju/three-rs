//! `webgpu_compute_water`'s WGSL against three's own dump of the page
//! (`tools/dump-webgpu.mjs`, three.js r188): the three kernels and what the
//! water and the ducks read of their buffers in the vertex stage.
//!
//! The page's first frame computes nothing, so the kernels come from
//! `tools/dump-pages/compute_water.html`, the page's own text with a `render()`
//! that dispatches all three. What they do is in
//! `tests/renderer_compute_water.rs`.
//!
//! The fixtures are three's modules verbatim; `tests/wgsl/canonical.rs` says
//! what is normalised before they are compared. The vertex stage is compared
//! from `// code` on: the port shares one uniform block between both stages
//! where three writes one per stage.

use three_rs::materials::environment::Environment;
use three_rs::materials::{setup, MeshStandardNodeMaterial, SetupContext};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{ComputeFlow, NodeBuilder};
use three_rs::Texture;

#[path = "../examples/webgpu_compute_water.rs"]
#[allow(dead_code)]
mod example;

#[path = "wgsl/canonical.rs"]
mod canonical;

use canonical::{assert_same, flow};

fn water() -> example::Water {
    example::water(
        &[0.0; example::WIDTH * example::WIDTH],
        &[0.0; example::NUM_DUCKS * example::DUCK_STRIDE],
    )
}

#[track_caller]
fn assert_kernel(kernel: &ComputeFlow, three: &str) {
    let program = NodeBuilder::new().build_compute(kernel);
    assert_same(&program.wgsl, three, kernel.name.as_deref().unwrap());
}

#[test]
fn height_a_to_b_matches_three() {
    assert_kernel(
        &water().compute_height_a_to_b,
        include_str!("fixtures/webgpu_compute_water/height_a_to_b.compute.wgsl"),
    );
}

#[test]
fn height_b_to_a_matches_three() {
    assert_kernel(
        &water().compute_height_b_to_a,
        include_str!("fixtures/webgpu_compute_water/height_b_to_a.compute.wgsl"),
    );
}

#[test]
fn ducks_match_three() {
    assert_kernel(
        &water().compute_ducks,
        include_str!("fixtures/webgpu_compute_water/ducks.compute.wgsl"),
    );
}

fn vertex(material: &MeshStandardNodeMaterial, instance: Option<InstanceEntry>) -> String {
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(4, 2, None));
    let context = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        instanced: instance.is_some(),
        instance,
        ..SetupContext::default()
    };
    NodeBuilder::new()
        .build(&setup(material, &context, None))
        .vertex_wgsl
}

#[test]
fn the_waters_vertex_stage_matches_three() {
    let ours = vertex(&water().water_material(), None);
    let three = include_str!("fixtures/webgpu_compute_water/water.vertex.wgsl");
    assert_same(flow(&ours), flow(three), "the water's vertex stage");
    for buffer in ["HeightA", "HeightB"] {
        let declaration = format!("var<storage, read> {buffer} : {buffer}Struct;");
        assert!(three.contains(&declaration));
        assert!(ours.contains(&declaration), "{ours}");
    }
}

/// Not the whole stage: the port adds `positionNode` before the instance
/// matrix and three after it (`docs/nodes.md`, "`positionNode` runs before the
/// instance matrix"). The page never sets the matrices, so they are the
/// identity and the order says nothing.
#[test]
fn a_duck_reads_its_position_as_threes_does() {
    let mut material = MeshStandardNodeMaterial::standard(Default::default(), 1.0, 0.0);
    material.position_node = Some(water().duck_position());
    let instance = InstanceEntry::new(example::NUM_DUCKS, 1, false, false);
    let ours = vertex(&material, Some(instance));
    let three = include_str!("fixtures/webgpu_compute_water/duck.vertex.wgsl");
    for text in [
        "struct StructType0 {\n\tposition : vec3<f32>,\n\tvelocity : vec2<f32>\n};",
        "struct DuckInstanceDataStruct {\n\tvalue : array< StructType0 >\n};",
        "var<storage, read> DuckInstanceData : DuckInstanceDataStruct;",
        "\tpositionLocal = ( positionLocal + DuckInstanceData.value[ instanceIndex ].position );\n",
    ] {
        assert!(three.contains(text), "three: {text}");
        assert!(ours.contains(text), "{text} not in\n{ours}");
    }
}
