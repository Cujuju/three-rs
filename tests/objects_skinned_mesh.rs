//! Port of `three.js/test/unit/src/objects/SkinnedMesh.tests.js`, plus a
//! `SkinnedMesh.raycast()` case: the ray hits where the bones put the
//! vertices, not where the geometry has them.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::{BufferAttribute, Object3D, Raycaster};
use three_rs::geometries::plane_geometry;
use three_rs::math::{Frustum, Matrix4, Quaternion, Vector3};
use three_rs::objects::{BindMode, Bone, Skeleton, SkinnedMesh};
use three_rs::OrthographicCamera;

fn skinned() -> three_rs::core::ObjectRef {
    SkinnedMesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), None)
}

#[test]
fn extending() {
    let object = skinned();
    assert!(object.borrow().is_mesh(), "SkinnedMesh extends from Mesh");
    object.add(&Object3D::new_node());
    assert_eq!(object.children().len(), 1);
}

#[test]
fn instancing() {
    assert!(
        skinned().borrow().is_skinned_mesh(),
        "Can instantiate a SkinnedMesh."
    );
}

#[test]
fn type_name() {
    assert_eq!(
        skinned().borrow().object_type,
        "SkinnedMesh",
        "SkinnedMesh.type should be SkinnedMesh"
    );
}

#[test]
fn bind_mode() {
    let object = skinned();
    let object = object.borrow();
    assert_eq!(
        object.skinned_mesh().unwrap().bind_mode,
        BindMode::Attached,
        "SkinnedMesh.bindMode should be AttachedBindMode"
    );
}

#[test]
fn is_skinned_mesh() {
    assert!(
        skinned().borrow().is_skinned_mesh(),
        "SkinnedMesh.isSkinnedMesh should be true"
    );
}

#[test]
fn raycast_follows_the_bones() {
    let mut geometry = plane_geometry(1.0, 1.0, 1, 1);
    let count = geometry.position().unwrap().count();
    geometry.set_attribute("skinIndex", BufferAttribute::new(vec![0.0; count * 4], 4));
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(count), 4),
    );
    let mesh = SkinnedMesh::new(Rc::new(geometry), None);
    let bone = Bone::new();
    mesh.add(&bone);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone.clone()], None)));
    SkinnedMesh::bind(&mesh, skeleton, None);

    bone.borrow_mut().position.x = 3.0;
    mesh.update_matrix_world(true);

    let raycaster = Raycaster::new(
        Vector3::new(3.25, 0.25, 5.0),
        Vector3::new(0.0, 0.0, -1.0),
        0.0,
        f64::INFINITY,
    );
    let hits = raycaster.intersect_object(&mesh, false);
    assert_eq!(hits.len(), 2, "both triangles meet at the hit point");
    assert!((hits[0].distance - 5.0).abs() < 1e-12);
    assert!((hits[0].point.x - 3.25).abs() < 1e-12);

    let at_rest = Raycaster::new(
        Vector3::new(0.25, 0.25, 5.0),
        Vector3::new(0.0, 0.0, -1.0),
        0.0,
        f64::INFINITY,
    );
    assert!(
        at_rest.intersect_object(&mesh, false).is_empty(),
        "nothing is left at rest"
    );
}

// `computeBoundingBox()`, `computeBoundingSphere()` and the first
// `Frustum.intersectsObject()`: a two-bone skin with blended weights and a
// morph target, bound outside the frustum and posed into it. Expected values
// are three.js' (5f610f5) for the same scene, run under node.
#[test]
fn first_cull_uses_the_posed_bounds() {
    let mut geometry = plane_geometry(2.0, 2.0, 1, 1);
    geometry.set_attribute(
        "skinIndex",
        BufferAttribute::new([0.0, 1.0, 0.0, 0.0].repeat(4), 4),
    );
    #[rustfmt::skip]
    let weights = vec![
        1.0, 0.0, 0.0, 0.0,
        0.5, 0.5, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.25, 0.75, 0.0, 0.0,
    ];
    geometry.set_attribute("skinWeight", BufferAttribute::new(weights, 4));
    #[rustfmt::skip]
    let morph = vec![
        0.0, 0.0, 4.0,
        0.0, 0.0, 0.0,
        0.0, 0.0, 0.0,
        0.0, -6.0, 0.0,
    ];
    geometry.set_morph_attribute("position", vec![BufferAttribute::new(morph, 3)]);
    geometry.morph_targets_relative = true;

    let mesh = SkinnedMesh::new(Rc::new(geometry), None);
    {
        let mut object = mesh.borrow_mut();
        object.position.set(-100.0, 0.0, 0.0);
        object.scale.set(2.0, 2.0, 2.0);
    }
    let (root, tip) = (Bone::new(), Bone::new());
    mesh.add(&root);
    root.add(&tip);
    tip.borrow_mut().position.y = 1.0;
    let skeleton = Skeleton::new(vec![root.clone(), tip.clone()], None);
    SkinnedMesh::bind(&mesh, Rc::new(RefCell::new(skeleton)), None);

    let mut camera = OrthographicCamera::new(-10.0, 10.0, 10.0, -10.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 20.0);
    camera.update_matrix_world();
    let mut proj_screen = Matrix4::identity();
    proj_screen.multiply_matrices(&camera.projection_matrix, &camera.matrix_world_inverse);
    let mut frustum = Frustum::default();
    frustum.set_from_projection_matrix(&proj_screen, camera.coordinate_system, false);

    root.borrow_mut().position.x = 50.0;
    let mut quarter_turn = Quaternion::default();
    quarter_turn.set_from_axis_angle(&Vector3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2);
    tip.borrow_mut().quaternion = quarter_turn;
    {
        let object = mesh.borrow();
        let skin = object.skinned_mesh().unwrap();
        *skin.morph_target_influences.borrow_mut() = vec![0.5];
        assert!(skin.bounding_sphere.is_none());
    }
    mesh.update_matrix_world(true);

    assert!(frustum.intersects_object(&mesh), "posed into view");
    let sphere = mesh
        .borrow()
        .skinned_mesh()
        .unwrap()
        .bounding_sphere
        .expect("the first cull stores the sphere");
    let bounding_box = {
        let mut object = mesh.borrow_mut();
        let skin = object.payload.skinned_mesh_mut().unwrap();
        skin.compute_bounding_box();
        skin.bounding_box.unwrap()
    };
    for (actual, expected, what) in [
        (sphere.center.x, 51.194564935683275, "center.x"),
        (sphere.center.y, 0.8183349733067558, "center.y"),
        (sphere.center.z, 0.5625896493163794, "center.z"),
        (sphere.radius, 2.8789425435124523, "radius"),
        (bounding_box.min.x, 49.0, "min.x"),
        (bounding_box.min.y, 0.0, "min.y"),
        (bounding_box.min.z, 0.0, "min.z"),
        (bounding_box.max.x, 54.0, "max.x"),
        (bounding_box.max.y, 1.5, "max.y"),
        (bounding_box.max.z, 2.0, "max.z"),
    ] {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{what}: {actual} != {expected}"
        );
    }

    root.borrow_mut().position.x = 500.0;
    mesh.update_matrix_world(true);
    assert!(frustum.intersects_object(&mesh), "the sphere is cached");
    mesh.borrow_mut()
        .payload
        .skinned_mesh_mut()
        .unwrap()
        .compute_bounding_sphere();
    assert!(!frustum.intersects_object(&mesh), "recomputed out of view");
}
