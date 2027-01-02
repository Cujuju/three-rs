//! `FrustumArray` against three.js itself: `tools/math_core_reference.mjs`
//! puts a point, sphere, box, mesh and sprite at ten positions around two
//! cameras looking away from each other and records every test's answer.

use std::rc::Rc;

use serde_json::Value;
use three_rs::cameras::{ArrayCamera, PerspectiveCamera};
use three_rs::geometries::sphere_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Box3, CoordinateSystem, FrustumArray, Matrix4, Sphere, Vector3};
use three_rs::objects::{InstancedMesh, Mesh, Sprite};

fn cameras() -> ArrayCamera {
    let cameras = [0.0, std::f64::consts::PI].map(|angle| {
        let mut camera = PerspectiveCamera::new(60.0, 1.5, 1.0, 50.0);
        camera.coordinate_system = CoordinateSystem::WebGl;
        camera.update_projection_matrix();
        camera.node.borrow_mut().set_rotation(0.0, angle, 0.0);
        camera.update_matrix_world();
        camera
    });
    ArrayCamera::new(cameras.into())
}

#[test]
fn every_test_matches_three() {
    let text = include_str!("fixtures/math_core/three_r188.json");
    let fixture: Value = serde_json::from_str(text).unwrap();
    let cases = fixture["frustum_array"].as_array().unwrap();
    assert_eq!(cases.len(), 10);

    let mut array = FrustumArray::new();
    array.set_from_array_camera(&cameras());
    let geometry = Rc::new(sphere_geometry(1.0, 32, 16));

    for case in cases {
        let p: Vec<f64> = case["position"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let position = Vector3::new(p[0], p[1], p[2]);
        let place = |node: three_rs::core::ObjectRef| {
            node.borrow_mut().position = position;
            node.update_matrix_world(false);
            node
        };
        let mesh = place(Mesh::new(geometry.clone(), MeshBasicNodeMaterial::new()));
        let sprite = place(Sprite::new(None));
        let mut bounds = Box3::default();
        bounds.set_from_center_and_size(&position, &Vector3::new(2.0, 2.0, 2.0));

        let expect = |key: &str| case[key].as_bool().unwrap();
        assert_eq!(array.contains_point(&position), expect("point"), "{p:?}");
        assert_eq!(
            array.intersects_sphere(&Sphere::new(position, 1.0)),
            expect("sphere"),
            "{p:?}"
        );
        assert_eq!(array.intersects_box(&bounds), expect("box"), "{p:?}");
        assert_eq!(array.intersects_object(&mesh), expect("object"), "{p:?}");
        assert_eq!(array.intersects_sprite(&sprite), expect("sprite"), "{p:?}");
    }
}

/// `copy()` / `clone()` hold their own frustums, and a smaller array camera
/// leaves none of the previous one's behind (`_count`).
#[test]
fn copies_are_independent_and_the_count_shrinks() {
    let mut both = cameras();
    let ahead = Vector3::new(0.0, 0.0, -10.0);
    let behind = Vector3::new(0.0, 0.0, 10.0);

    let mut array = FrustumArray::new();
    assert!(
        !array.contains_point(&ahead),
        "an empty array holds nothing"
    );
    array.set_from_array_camera(&both);
    let clone = array.clone();
    let mut copy = FrustumArray::new();
    copy.copy(&array);

    both.cameras.truncate(1);
    array.set_from_array_camera(&both);
    assert!(array.contains_point(&ahead));
    assert!(!array.contains_point(&behind));
    assert!(array.get_frustum(0).unwrap().contains_point(&ahead));
    assert!(array.get_frustum(1).is_none());
    assert!(clone.contains_point(&behind));
    assert!(copy.contains_point(&behind));
}

#[test]
fn computes_missing_instance_bounds() {
    let mut array = FrustumArray::new();
    array.set_from_array_camera(&cameras());
    let mesh = InstancedMesh::new(
        Rc::new(sphere_geometry(0.25, 8, 8)),
        MeshBasicNodeMaterial::new(),
        1,
    );
    let mut transform = Matrix4::identity();
    transform.make_translation(0.0, 0.0, -10.0);
    mesh.borrow_mut().set_matrix_at(0, &transform);
    assert!(array.intersects_object(&mesh));
}
