//! Tests for `VertexNormalsHelper` and `VertexTangentsHelper`.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use three_rs::addons::helpers::{VertexNormalsHelper, VertexTangentsHelper};
use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::geometries::box_geometry;
use three_rs::math::{Color, Euler};
use three_rs::objects::Mesh;

#[test]
fn vertex_normals_helper_transforms_with_object() {
    let mesh = Mesh::new(Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1)), None);
    let helper =
        VertexNormalsHelper::new(&mesh, 0.5, Color::from_hex(0xff0000)).expect("box has normals");
    assert_eq!(helper.node.borrow().object_type, "VertexNormalsHelper");

    let pos_count = mesh
        .borrow()
        .geometry()
        .unwrap()
        .position()
        .unwrap()
        .count();
    let line_pos = helper
        .node
        .borrow()
        .geometry()
        .unwrap()
        .position()
        .unwrap()
        .clone();
    assert_eq!(line_pos.count(), pos_count * 2);

    // Move and rotate mesh, then update helper.
    {
        let mut m = mesh.borrow_mut();
        m.position.set(10.0, 0.0, 0.0);
        m.quaternion
            .set_from_euler(&Euler::new(0.0, FRAC_PI_2, 0.0));
    }
    helper.update();

    let updated = helper
        .node
        .borrow()
        .geometry()
        .unwrap()
        .position()
        .unwrap()
        .clone();
    // First vertex of box_geometry(+x face) has normal (+1, 0, 0); rotated +90 deg around Y -> (0, 0, -1).
    let start = updated.get_vector3(0);
    let end = updated.get_vector3(1);
    let mut dir = end;
    dir.sub(&start);
    assert!((dir.length() - 0.5).abs() < 1e-5);
    assert!(dir.x.abs() < 1e-5);
    assert!(dir.y.abs() < 1e-5);
    assert!((dir.z - -0.5).abs() < 1e-5);
}

#[test]
fn vertex_tangents_helper_builds_and_errors_without_tangent() {
    let mut geom = box_geometry(2.0, 2.0, 2.0, 1, 1, 1);
    let mesh_no_tan = Mesh::new(Rc::new(geom.clone()), None);
    assert!(VertexTangentsHelper::new(&mesh_no_tan, 1.0, Color::from_hex(0x00ffff)).is_err());

    let n = geom.position().unwrap().count();
    let mut tangents = Vec::with_capacity(n * 4);
    for _ in 0..n {
        tangents.extend_from_slice(&[1.0_f32, 0.0, 0.0, 1.0]);
    }
    geom.set_attribute("tangent", BufferAttribute::new(tangents, 4));
    let mesh = Mesh::new(Rc::new(geom), None);
    let helper = VertexTangentsHelper::new(&mesh, 2.0, Color::from_hex(0x00ffff))
        .expect("mesh has tangents");
    assert_eq!(helper.node.borrow().object_type, "VertexTangentsHelper");

    let line_pos = helper
        .node
        .borrow()
        .geometry()
        .unwrap()
        .position()
        .unwrap()
        .clone();
    assert_eq!(line_pos.count(), n * 2);
    let start = line_pos.get_vector3(0);
    let end = line_pos.get_vector3(1);
    assert!((end.x - start.x - 2.0).abs() < 1e-5);
    assert!((end.y - start.y).abs() < 1e-5);
    assert!((end.z - start.z).abs() < 1e-5);

    // Empty geometry without normal attribute returns Err for VertexNormalsHelper.
    let empty = Mesh::new(Rc::new(BufferGeometry::new()), None);
    assert!(VertexNormalsHelper::new(&empty, 1.0, Color::from_hex(0xff0000)).is_err());
}
