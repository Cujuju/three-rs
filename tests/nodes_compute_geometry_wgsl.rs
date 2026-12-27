//! `webgpu_compute_geometry`'s WGSL against three's own dump of the page
//! (`tools/dump-webgpu.mjs`, three.js r188): both kernels, the head's two
//! stages and the background's fragment stage.
//!
//! The graded frame has no pointer, so its image says nothing about the
//! `pinch` arm; the shader text is checked here and the arithmetic in
//! `tests/renderer_compute_geometry.rs`.
//!
//! The fixtures are three's modules verbatim; `tests/wgsl/canonical.rs` says
//! what is normalised before they are compared.

use std::rc::Rc;

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::materials::{background_node_color_node, setup, SetupContext};
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::{Mesh, MeshBasicNodeMaterial, ObjectRef};

#[path = "wgsl/canonical.rs"]
mod canonical;
#[path = "../examples/webgpu_compute_geometry.rs"]
#[allow(dead_code)]
mod example;

use canonical::{assert_same, flow};

/// The dispatch size is not in the text, so any vertex count will do.
fn mesh() -> ObjectRef {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vec![0.0; 390], 3));
    geometry.set_attribute("normal", BufferAttribute::new(vec![0.0; 390], 3));
    Mesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new())
}

fn build(mesh: &ObjectRef) -> NodeProgram {
    let mesh = mesh.borrow();
    let context = SetupContext {
        geometry_attributes: mesh.geometry().unwrap().attribute_descs(),
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(mesh.material().unwrap(), &context, None))
}

#[test]
fn both_kernels_match_three() {
    let update = example::Jelly::default().kernels(&mesh()).update;
    let program = NodeBuilder::new().build_compute(&update);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_geometry/update.compute.wgsl"),
        "Jelly / Update",
    );
    assert_eq!(program.dispatch, [3, 1, 1]);

    let init = update.on_init.expect("onInit");
    let program = NodeBuilder::new().build_compute(&init);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_geometry/initialize.compute.wgsl"),
        "Jelly / Initialize",
    );
    assert_eq!(program.dispatch, [3, 1, 1]);
}

#[test]
fn the_head_matches_three() {
    let mesh = mesh();
    example::apply_material(&example::Jelly::default(), &mesh);
    let program = build(&mesh);
    assert_same(
        flow(&program.vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_geometry/jelly.vertex.wgsl"
        )),
        "the head's vertex stage",
    );
    assert!(
        program.vertex_wgsl.contains("storagePosition : vec3<f32>"),
        "{}",
        program.vertex_wgsl
    );
    assert_same(
        flow(&program.fragment_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_geometry/jelly.fragment.wgsl"
        )),
        "the head's fragment stage",
    );
}

/// `geometryNode` is dispatched, not drawn: the shaders are the ones the
/// material has without it. `tests/renderer_compute_geometry.rs` counts the
/// dispatches.
#[test]
fn a_kernel_as_geometry_node_adds_no_code() {
    let mesh = mesh();
    example::apply_material(&example::Jelly::default(), &mesh);
    let with = build(&mesh);
    mesh.borrow_mut()
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .geometry_node = None;
    let without = build(&mesh);
    assert_eq!(with.vertex_wgsl, without.vertex_wgsl);
    assert_eq!(with.fragment_wgsl, without.fragment_wgsl);
}

#[test]
fn the_background_matches_three() {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(background_node_color_node(example::background_node()));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    assert_same(
        flow(&program.fragment_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_geometry/background.fragment.wgsl"
        )),
        "the background's fragment stage",
    );
}
