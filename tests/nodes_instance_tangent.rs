//! `InstancedMesh` and `BatchedMesh` on a geometry with a `tangent` attribute:
//! the instance matrix turns `tangentLocal` as it does the position, against
//! three.js r188's own WGSL.
//!
//! `tests/fixtures/instance_tangent/{instanced,batched}.vertex.wgsl` are the
//! vertex shaders `tools/dump-webgpu.mjs --html` dumps for `probe.html` there.
//!
//! No GPU: this reads the generated WGSL.

use three_rs::geometries::plane_geometry;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::{float, normal_world, tangent_world, vec4_join, InstanceEntry};
use three_rs::nodes::{NodeBuilder, NodeProgram, NodeRef};
use three_rs::objects::BatchedMesh;

fn program(node: NodeRef, ctx: SetupContext) -> NodeProgram {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![node, float(1.0)]));
    NodeBuilder::new().build(&setup(&material, &ctx, None))
}

fn batched(has_tangent_attribute: bool) -> SetupContext {
    let mesh = BatchedMesh::new(2, 16, 16, MeshBasicNodeMaterial::new());
    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();
    let id = batched.add_geometry(&plane_geometry(1.0, 1.0, 1, 1));
    batched.add_instance(id);
    SetupContext {
        batch: Some(batched.batch_entry(0)),
        has_tangent_attribute,
        ..SetupContext::default()
    }
}

fn instanced(has_tangent_attribute: bool) -> SetupContext {
    SetupContext {
        instance: Some(InstanceEntry::new(2, 4, false, false)),
        has_tangent_attribute,
        ..SetupContext::default()
    }
}

/// The statements of `main` that write the tangent. The left operand of the
/// instance transform is reduced to `m3`: three spells the matrix' three
/// columns out in place, the port reads the variable the normal shares.
fn tangent_statements(wgsl: &str) -> Vec<String> {
    let main = &wgsl[wgsl.find("fn main").expect("no main")..];
    main.lines()
        .map(str::trim)
        .filter(|line| line.starts_with("tangentLocal =") || line.starts_with("v_tangentView ="))
        .map(|line| {
            match line
                .strip_prefix("tangentLocal = ( ")
                .and_then(|rest| rest.strip_suffix(" * tangentLocal );"))
            {
                Some(_) => "tangentLocal = ( m3 * tangentLocal );".to_string(),
                None => line.to_string(),
            }
        })
        .collect()
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/instance_tangent/{name}.vertex.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn the_instance_matrix_turns_the_tangent() {
    for (name, ctx) in [("instanced", instanced(true)), ("batched", batched(true))] {
        let theirs = tangent_statements(&fixture(name));
        assert_eq!(theirs.len(), 3, "{name}: {theirs:?}");
        let program = program(tangent_world(), ctx);
        assert_eq!(
            tangent_statements(&program.vertex_wgsl),
            theirs,
            "{name}:\n{}",
            program.vertex_wgsl
        );
    }
}

/// Without the attribute there is nothing to turn: `tangentLocal` keeps the
/// default three writes for it.
#[test]
fn no_attribute_no_transform() {
    for ctx in [instanced(false), batched(false)] {
        let program = program(normal_world(), ctx);
        assert!(
            !program.vertex_wgsl.contains("tangent"),
            "{}",
            program.vertex_wgsl
        );
    }
}
