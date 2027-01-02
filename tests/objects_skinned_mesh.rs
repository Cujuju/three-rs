//! Port of `three.js/test/unit/src/objects/SkinnedMesh.tests.js`, plus a
//! `SkinnedMesh.raycast()` case: the ray hits where the bones put the
//! vertices, not where the geometry has them.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::{BufferAttribute, BufferGeometry, Object3D, ObjectRef, Raycaster};
use three_rs::geometries::plane_geometry;
use three_rs::math::{Frustum, Matrix4, Quaternion, Vector3, Vector4};
use three_rs::objects::{BindMode, Bone, InstancedBufferAttribute, Skeleton, SkinnedMesh};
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

/// `SkinnedMesh` overrides `updateMatrixWorld()` and not `updateWorldMatrix()`,
/// so only the first refreshes `bindMatrixInverse`.
#[test]
fn only_update_matrix_world_refreshes_the_bind_matrix_inverse() {
    let object = skinned();
    let inverse_x = |object: &ObjectRef| {
        object
            .borrow()
            .skinned_mesh()
            .unwrap()
            .bind_matrix_inverse
            .elements[12]
    };
    object.update_matrix_world(true);
    assert_eq!(inverse_x(&object), 0.0);

    object.borrow_mut().position.x = 3.0;
    object.update_world_matrix(true, true);
    assert_eq!(object.borrow().matrix_world.elements[12], 3.0);
    assert_eq!(inverse_x(&object), 0.0);

    object.update_matrix_world(false);
    assert_eq!(inverse_x(&object), -3.0);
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

/// `Skeleton.pose()` divides a bone's parent out only when `parent.isBone`: the
/// root bone takes its bind-time world matrix as its local one even under a
/// moved armature, and its child stays relative to it.
#[test]
fn pose_ignores_a_parent_that_is_not_a_bone() {
    let armature = Object3D::new_node();
    armature.borrow_mut().position.set(10.0, 0.0, 0.0);
    let (root, tip) = (Bone::new(), Bone::new());
    armature.add(&root);
    root.add(&tip);
    root.borrow_mut().position.set(1.0, 0.0, 0.0);
    tip.borrow_mut().position.set(0.0, 2.0, 0.0);
    armature.update_matrix_world(true);
    let mut skeleton = Skeleton::new(vec![root.clone(), tip.clone()], None);

    root.borrow_mut().position.set(5.0, 5.0, 5.0);
    tip.borrow_mut().position.set(5.0, 5.0, 5.0);
    skeleton.pose();

    assert_eq!(root.borrow().position, Vector3::new(11.0, 0.0, 0.0));
    assert_eq!(tip.borrow().position, Vector3::new(0.0, 2.0, 0.0));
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

/// A one-triangle mesh whose vertices are split between two bones, away from
/// the origin and scaled, so that no matrix of the chain is the identity. The
/// second bone has been moved and turned since the bind.
fn two_bones(mut geometry: BufferGeometry) -> ObjectRef {
    geometry.set_attribute(
        "skinIndex",
        BufferAttribute::new([0.0, 1.0, 0.0, 0.0].repeat(3), 4),
    );
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([0.25, 0.75, 0.0, 0.0].repeat(3), 4),
    );
    let mesh = SkinnedMesh::new(Rc::new(geometry), None);
    mesh.borrow_mut().position.set(1.0, 2.0, 3.0);
    mesh.borrow_mut().scale.set(2.0, 2.0, 2.0);
    let bones = vec![Bone::new(), Bone::new()];
    bones[1].borrow_mut().position.set(0.0, 1.0, 0.0);
    mesh.add(&bones[0]);
    bones[0].add(&bones[1]);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(bones.clone(), None)));
    SkinnedMesh::bind(&mesh, skeleton, None);

    bones[1].borrow_mut().position.set(0.0, 1.5, 0.5);
    bones[1].borrow_mut().set_rotation(0.0, 0.0, 0.5);
    mesh.update_matrix_world(true);
    mesh
}

fn assert_close<const N: usize>(got: [f64; N], expected: [f64; N], what: &str) {
    for (got, expected) in got.into_iter().zip(expected) {
        assert!(
            (got - expected).abs() < 1e-12,
            "{what}: {got} != {expected}"
        );
    }
}

/// Not in three's suite: `applyBoneTransform()` with a `Vector3`, and with a
/// `Vector4` position and direction. The expected values are three.js' own,
/// run under node over the same scene.
#[test]
fn apply_bone_transform() {
    let mesh = two_bones(triangle());
    let object = mesh.borrow();
    let skin = object.skinned_mesh().unwrap();

    let mut position = Vector3::new(1.0, 0.0, 0.0);
    skin.apply_bone_transform(1, &mut position);
    let expected = [1.2677560753709318, 0.8263822325353727, 0.375];
    assert_close(position.to_array(), expected, "Vector3");

    let mut position = Vector4::new(1.0, 0.0, 0.0, 1.0);
    skin.apply_bone_transform_vector4(1, &mut position);
    assert_close(
        [position.x, position.y, position.z, position.w],
        [expected[0], expected[1], expected[2], 1.0],
        "Vector4 position",
    );

    let mut direction = Vector4::new(1.0, 0.0, 0.0, 0.0);
    skin.apply_bone_transform_vector4(1, &mut direction);
    assert_close(
        [direction.x, direction.y, direction.z, direction.w],
        [0.9081869214177796, 0.35956915395315225, 0.0, 0.0],
        "Vector4 direction",
    );
}

/// The geometry [`two_bones`] is given.
fn triangle() -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3),
    );
    geometry
}

/// Not in three's suite: `getVertexAttribute()` morphs and then skins, the
/// normal and the tangent as directions, and a hit interpolates the results.
/// The expected values are three.js' own, run under node over the same scene.
#[test]
fn get_vertex_attribute() {
    let mut geometry = triangle();
    geometry.set_attribute("normal", BufferAttribute::new([0.0, 0.0, 1.0].repeat(3), 3));
    geometry.set_attribute(
        "tangent",
        BufferAttribute::new([1.0, 0.0, 0.0, -1.0].repeat(3), 4),
    );
    geometry.set_attribute(
        "uv",
        BufferAttribute::new(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0], 2),
    );
    geometry.morph_targets_relative = true;
    geometry.set_morph_attribute(
        "position",
        vec![BufferAttribute::new(
            vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            3,
        )],
    );
    geometry.set_morph_attribute(
        "normal",
        vec![BufferAttribute::new([1.0, 0.0, 0.0].repeat(3), 3)],
    );
    geometry.set_morph_attribute("uv", vec![BufferAttribute::new([0.5, 0.25].repeat(3), 2)]);

    let mesh = two_bones(geometry);
    {
        let object = mesh.borrow();
        let skin = object.skinned_mesh().unwrap();
        *skin.morph_target_influences.borrow_mut() = vec![0.5];

        for (name, expected) in [
            (
                "position",
                [1.2677560753709318, 0.8263822325353727, 0.875, 0.0],
            ),
            (
                "normal",
                [0.4540934607088898, 0.17978457697657613, 1.0, 0.0],
            ),
            (
                "tangent",
                [0.9081869214177796, 0.35956915395315225, 0.0, -1.0],
            ),
            ("uv", [1.25, 0.125, 0.0, 0.0]),
        ] {
            let v = skin.get_vertex_attribute(name, 1).unwrap();
            assert_close([v.x, v.y, v.z, v.w], expected, name);
        }
        assert!(skin.get_vertex_attribute("uv1", 1).is_none());
    }

    let raycaster = Raycaster::new(
        Vector3::new(2.084883486216056, 3.7787968740783953, 20.0),
        Vector3::new(0.0, 0.0, -1.0),
        0.0,
        f64::INFINITY,
    );
    let hits = raycaster.intersect_object(&mesh, false);
    assert_eq!(hits.len(), 1);
    assert_close([hits[0].distance], [15.91666666666667], "distance");
    let uv = hits[0].uv.unwrap();
    assert_close([uv.x, uv.y], [7.0 / 12.0, 11.0 / 24.0], "uv");
    assert_close(
        hits[0].normal.unwrap().to_array(),
        [0.4540934607088898, 0.17978457697657613, 1.0],
        "normal",
    );
}

/// `skin.isInstancedMesh = true; skin.instanceMatrix = …; skin.count = n;`,
/// which is how `webgpu_skinning_instancing` makes one skin many: the renderer
/// asks a `SkinnedMesh` for its matrices as an `InstancedMesh`.
#[test]
fn instance_matrix_makes_a_skin_an_instanced_mesh() {
    let object = skinned();
    {
        let node = object.borrow();
        assert!(!node.payload.is_instanced_mesh());
        assert!(node.payload.instance_matrix().is_none());
    }

    {
        let mut node = object.borrow_mut();
        let skin = node.payload.skinned_mesh_mut().unwrap();
        skin.instance_matrix = Some(InstancedBufferAttribute::new(vec![0.0; 3 * 16], 16));
        skin.mesh.count = Some(3);
    }
    let node = object.borrow();
    assert!(node.is_skinned_mesh(), "it is still a skin");
    assert!(node.payload.is_instanced_mesh());
    assert_eq!(node.payload.instance_matrix().unwrap().count(), 3);
}

// `computeBoundingBox()`, `computeBoundingSphere()` and the first
// `Frustum.intersectsObject()`: a two-bone skin with blended weights and a
// morph target, bound outside the frustum and posed into it. Expected values
// are three.js r188's for the same scene, run under node.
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
    camera.object.position.set(0.0, 0.0, 20.0);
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
