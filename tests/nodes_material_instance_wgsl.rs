//! `webgpu_materials_node_instance`'s shared node material against the WGSL
//! three.js r188 compiled for the page.
//!
//! `tests/fixtures/webgpu_materials_node_instance/` holds `m13` and `m14` of
//! `tools/dump-webgpu.mjs webgpu_materials_node_instance`, the spheres. The
//! stages are compared by what they compute ([`values::computation`]): the
//! port's lighting model caches and orders its statements in its own way, and
//! holds the wave in a var because both stages read it, where three counts
//! uses in each stage.

use std::cell::RefCell;
use std::rc::Rc;

#[path = "wgsl/values.rs"]
mod values;
#[path = "../examples/webgpu_materials_node_instance.rs"]
#[allow(dead_code)] // only `create_node_material()` is called here
mod webgpu_materials_node_instance;

use three_rs::materials::environment::{Environment, PmremHandle};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::uniform;
use three_rs::nodes::{NodeBuilder, NodeProgram, Type, UniformGroup, UniformSource};
use three_rs::textures::CubeTexture;
use three_rs::{MeshStandardNodeMaterial, NodeMaterialInstance};
use values::{assert_same, computation};
use webgpu_materials_node_instance::create_node_material;

const VERTEX: &str = include_str!("fixtures/webgpu_materials_node_instance/spheres.vertex.wgsl");
const FRAGMENT: &str =
    include_str!("fixtures/webgpu_materials_node_instance/spheres.fragment.wgsl");

/// A material under `scene.environment`, without a renderer: the shader takes
/// only the binding from it.
fn build(material: &MeshStandardNodeMaterial) -> NodeProgram {
    let max_lod = uniform(
        UniformSource::Settable(SettableValue::new(vec![4.0])),
        Type::F32,
        UniformGroup::Object,
        None,
    );
    let context = SetupContext {
        environment: Some(Environment::Pmrem(PmremHandle {
            texture: CubeTexture::new(Vec::new()),
            max_lod,
        })),
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(material, &context, None))
}

#[test]
fn vertex_matches_three() {
    let outputs = [
        "varyings.v_normalViewGeometry",
        "varyings.v_positionViewDirection",
        "varyings.builtinClipSpace",
    ];
    assert_same(
        &computation(&build(&create_node_material()).vertex_wgsl, &outputs, &[]),
        &computation(VERTEX, &outputs, &[]),
    );
}

#[test]
fn fragment_matches_three() {
    let outputs = ["DiffuseColor", "EmissiveColor", "output.color"];
    assert_same(
        &computation(&build(&create_node_material()).fragment_wgsl, &outputs, &[]),
        &computation(FRAGMENT, &outputs, &[]),
    );
}

/// An instance builds its node material's text.
#[test]
fn an_instance_builds_the_same_text() {
    let node_material = Rc::new(RefCell::new(create_node_material()));
    let instance = build(&NodeMaterialInstance::instance(&node_material));
    let shared = build(&node_material.borrow());
    assert_eq!(instance.vertex_wgsl, shared.vertex_wgsl);
    assert_eq!(instance.fragment_wgsl, shared.fragment_wgsl);
}
