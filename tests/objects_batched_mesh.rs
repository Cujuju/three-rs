//! CPU-side gates for `BatchedMesh` and `webgpu_mesh_batch`. The expected
//! values are three.js r188's own `BatchedMesh` for the page's scene, run under
//! node with the grader's seeded `Math.random()`; the draw counts are also the
//! ones `tools/dump-webgpu.mjs webgpu_mesh_batch` records in the browser. None
//! of this touches the GPU: it is the data the node system and the backend read.

use three_rs::geometries::box_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, Matrix4};
use three_rs::objects::{BatchCamera, BatchedMesh, SubDraw};
use three_rs::{OrthographicCamera, RenderCamera};

#[path = "../examples/webgpu_mesh_batch.rs"]
#[allow(dead_code)] // the example's own `main()` is unused here
mod webgpu_mesh_batch;

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "{what}: {actual} != {expected}"
    );
}

#[test]
fn batched_mesh_matches_threes_state() {
    let (_scene, mut camera, mut controls, mesh, rotation_speeds, ids) = webgpu_mesh_batch::build();
    webgpu_mesh_batch::animate_meshes(&mesh, &ids, &rotation_speeds);
    // The page's `animate()` turns the camera with `controls.update()` before it
    // renders, so the frame this gates is rendered from the rotated pose.
    controls.update(&mut camera, None);

    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();

    // `_initMatricesTexture` / `_initIndirectTexture` / `_initColorsTexture`
    // for `maxInstanceCount = 512`.
    let entry = batched.batch_entry(0);
    assert_eq!(entry.matrices.size(), (48, 48), "matrices texture");
    assert_eq!(entry.indirect.size(), (23, 23), "indirect texture");
    assert_eq!(
        entry.colors.as_ref().unwrap().size(),
        (23, 23),
        "colours texture"
    );

    // The three geometries' packed index ranges: cone, box, sphere.
    for (id, start, count) in [(0, 0, 192), (1, 192, 36), (2, 228, 672)] {
        let range = batched.geometry_range_at(id).unwrap();
        assert_eq!((range.start, range.count), (start, count), "range {id}");
    }

    // Instance 0's matrix after one `animateMeshes()` step.
    #[rustfmt::skip]
    let expected: [f64; 16] = [
        -0.234797, -0.567249, -0.560997, 0.0,
        0.468118, -0.571494, 0.381940, 0.0,
        -0.646030, -0.207945, 0.480649, 0.0,
        -17.287525, 4.505560, -15.949388, 1.0,
    ];
    let matrix = batched.matrix_at(ids[0]);
    for (i, want) in expected.iter().enumerate() {
        assert_close(matrix.elements[i], *want, &format!("matrix[{i}]"));
    }

    // `setColorAt` writes linear rgb; `Color.toArray` writes only rgb, so the
    // alpha stays at the texture's init fill of 1 — reproduced deliberately.
    let colors = entry.colors.as_ref().unwrap();
    let texel = |i: usize| {
        colors.with_f32(|data| {
            [
                data[i * 4],
                data[i * 4 + 1],
                data[i * 4 + 2],
                data[i * 4 + 3],
            ]
        })
    };
    for (i, want) in [
        (0usize, [0.205079f32, 0.361307, 0.012983, 1.0]),
        (1, [0.715693, 0.597202, 0.004777, 1.0]),
    ] {
        let got = texel(i);
        for c in 0..4 {
            assert_close(got[c] as f64, want[c] as f64, &format!("colour {i}[{c}]"));
        }
    }

    // `_updateDrawParameters()`: the per-instance frustum cull keeps 425 of the
    // 512 instances, and the custom radix sort puts them in this order.
    camera.update_matrix_world();
    let batch_camera = BatchCamera {
        projection_matrix: camera.projection_matrix(),
        matrix_world_inverse: camera.matrix_world_inverse(),
        matrix_world: camera.matrix_world(),
        coordinate_system: camera.coordinate_system(),
        reversed_depth: false,
        far: camera.far,
        sub_cameras: Vec::new(),
    };
    let update = |batched: &mut BatchedMesh| {
        batched.update_draw_parameters(&Matrix4::identity(), &batch_camera, false, false, 0);
        (batched.multi_draw_count(), batched.sub_draws())
    };
    let triangles = |draws: &[SubDraw]| -> u32 {
        draws
            .iter()
            .map(|d| d.index_count * d.instance_count / 3)
            .sum()
    };
    let sorted = [2, 6, 378, 251, 45, 435, 443, 476, 371, 260, 19, 248];

    let (visible, draws) = update(batched);
    assert_eq!(visible, 425, "visible instances");
    assert_eq!(batched.indirect_prefix(12), sorted, "sorted instance ids");
    assert_eq!(draws.len(), 274, "drawIndexed() calls");
    assert_eq!(triangles(&draws), 41476);
    assert_eq!(
        runs(&draws[..6]),
        [
            (228, 672, 1, 0),
            (0, 192, 2, 1),
            (228, 672, 1, 3),
            (0, 192, 2, 4),
            (228, 672, 4, 6),
            (192, 36, 1, 10),
        ]
    );

    // The default sort agrees with the page's.
    batched.set_custom_sort(None);
    let (visible, default_draws) = update(batched);
    assert_eq!((visible, default_draws), (425, draws));
    assert_eq!(batched.indirect_prefix(12), sorted);

    // Unsorted, the three geometries take turns and little merges.
    batched.sort_objects = false;
    let (visible, draws) = update(batched);
    assert_eq!((visible, draws.len(), triangles(&draws)), (425, 418, 41476));
    assert_eq!(
        batched.indirect_prefix(12),
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13]
    );
}

/// `( start, count, instanceCount, firstInstance )` per draw.
fn runs(draws: &[SubDraw]) -> Vec<(u32, u32, u32, u32)> {
    draws
        .iter()
        .map(|d| {
            (
                d.first_index,
                d.index_count,
                d.instance_count,
                d.first_instance,
            )
        })
        .collect()
}

/// Three unit cubes at `x = -2, 0, 2`.
fn three_cubes() -> three_rs::ObjectRef {
    let mesh = BatchedMesh::new(3, 100, 100, MeshBasicNodeMaterial::default());
    {
        let mut object = mesh.borrow_mut();
        let batched = object.payload.batched_mesh_mut().unwrap();
        let cube = batched.add_geometry(&box_geometry(1.0, 1.0, 1.0, 1, 1, 1));
        for i in 0..3 {
            let id = batched.add_instance(cube);
            let mut matrix = Matrix4::identity();
            matrix.make_translation(2.0 * i as f64 - 2.0, 0.0, 0.0);
            batched.set_matrix_at(id, &matrix);
        }
    }
    mesh
}

fn ortho(left: f64, right: f64) -> BatchCamera {
    let mut camera = OrthographicCamera::new(left, right, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.set(0.0, 0.0, 5.0);
    camera.update_matrix_world();
    BatchCamera {
        projection_matrix: camera.projection_matrix(),
        matrix_world_inverse: camera.matrix_world_inverse(),
        matrix_world: camera.matrix_world(),
        coordinate_system: camera.coordinate_system(),
        reversed_depth: false,
        far: 10.0,
        sub_cameras: Vec::new(),
    }
}

fn first_id(texture: &three_rs::textures::DataTexture) -> u32 {
    texture.with_u32(|data| data[0])
}

// `getIndirectTexture( batchMesh, callDepth )`: a nested render's order does
// not overwrite the outer one's, unless there is only one order.
#[test]
fn each_call_depth_has_its_own_indirect_table() {
    let mesh = three_cubes();
    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();
    let world = Matrix4::identity();

    batched.update_draw_parameters(&world, &ortho(1.0, 3.0), false, false, 0);
    batched.update_draw_parameters(&world, &ortho(-3.0, -1.0), false, false, 1);
    let (outer, nested) = (batched.batch_entry(0), batched.batch_entry(1));
    assert_ne!(outer.indirect.id(), nested.indirect.id());
    assert_eq!(outer.matrices.id(), nested.matrices.id());
    assert_eq!(
        (first_id(&outer.indirect), first_id(&nested.indirect)),
        (2, 0)
    );

    batched.sort_objects = false;
    batched.per_object_frustum_culled = false;
    assert_eq!(
        batched.batch_entry(1).indirect.id(),
        batched.batch_entry(0).indirect.id()
    );
}

// The wireframe index is two indices per triangle edge.
#[test]
fn wireframe_doubles_the_draws() {
    let mesh = three_cubes();
    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();
    let world = Matrix4::identity();
    batched.update_draw_parameters(&world, &ortho(-3.0, 3.0), false, false, 0);
    assert_eq!(runs(&batched.sub_draws()), [(0, 36, 3, 0)]);
    batched.update_draw_parameters(&world, &ortho(-3.0, 3.0), false, true, 0);
    assert_eq!(runs(&batched.sub_draws()), [(0, 72, 3, 0)]);
    // Nothing in view, nothing drawn.
    batched.update_draw_parameters(&world, &ortho(10.0, 12.0), false, false, 0);
    assert_eq!(batched.sub_draws(), []);
}

// `BatchedMesh.copy()`: no texture or geometry is shared with the source.
#[test]
fn a_clone_is_independent() {
    let mesh = three_cubes();
    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();
    batched.set_color_at(0, &Color::new(1.0, 0.0, 0.0));
    let mut copy = batched.clone();
    assert!(!std::rc::Rc::ptr_eq(batched.geometry(), copy.geometry()));

    copy.set_matrix_at(0, &Matrix4::identity());
    copy.set_color_at(0, &Color::new(0.0, 1.0, 0.0));
    assert_eq!(batched.matrix_at(0).elements[12], -2.0);
    let red = |b: &mut BatchedMesh| b.batch_entry(0).colors.unwrap().with_f32(|data| data[0]);
    assert_eq!((red(batched), red(&mut copy)), (1.0, 0.0));
}

// `BatchedMesh.raycast()`: one `Mesh.raycast()` per instance over its
// geometry's range, tagged with the `batchId`. Expected values are three.js'
// for the same batch, run under node.
#[test]
fn raycast() {
    use three_rs::core::Raycaster;
    use three_rs::geometries::plane_geometry;
    use three_rs::math::Vector3;

    let mesh = BatchedMesh::new(3, 100, 100, MeshBasicNodeMaterial::default());
    {
        let mut object = mesh.borrow_mut();
        let batched = object.payload.batched_mesh_mut().unwrap();
        let cube = batched.add_geometry(&box_geometry(1.0, 1.0, 1.0, 1, 1, 1));
        let plane = batched.add_geometry(&plane_geometry(1.0, 1.0, 1, 1));
        let ids = [
            batched.add_instance(cube),
            batched.add_instance(plane),
            batched.add_instance(cube),
        ];
        for (i, id) in ids.into_iter().enumerate() {
            let mut matrix = Matrix4::identity();
            matrix.make_translation(2.0 * i as f64 - 2.0, 0.0, 0.0);
            batched.set_matrix_at(id, &matrix);
        }
    }
    mesh.update_matrix_world(false);

    for (x, batch_id, distance, face_index, face) in [
        (2.0, 2, 4.5, 8, (16, 18, 17)),
        (0.0, 1, 5.0, 12, (24, 26, 25)),
        (-2.0, 0, 4.5, 8, (16, 18, 17)),
    ] {
        let raycaster = Raycaster::new(
            Vector3::new(x, 0.1, 5.0),
            Vector3::new(0.0, 0.0, -1.0),
            0.0,
            f64::INFINITY,
        );
        let hits = raycaster.intersect_object(&mesh, false);
        assert_eq!(hits.len(), 1, "x = {x}");
        let hit = &hits[0];
        assert_eq!(hit.batch_id, Some(batch_id));
        assert_eq!(hit.distance, distance);
        assert_eq!(hit.face_index, Some(face_index));
        let f = hit.face.unwrap();
        assert_eq!((f.a, f.b, f.c), face);
        let uv = hit.uv.unwrap();
        assert!((uv.x - 0.5).abs() < 1e-12 && (uv.y - 0.6).abs() < 1e-12);
    }
}

/// Two geometries whose own vertices sit far from the origin, for the bounds
/// tests: a 1x2x3 box at x = -50 and a 2x1 plane at y = 40.
fn off_origin_batch() -> (three_rs::core::ObjectRef, usize, usize) {
    use three_rs::geometries::plane_geometry;

    let mesh = BatchedMesh::new(4, 100, 200, MeshBasicNodeMaterial::default());
    let mut cube = box_geometry(1.0, 2.0, 3.0, 1, 1, 1);
    cube.translate(-50.0, 0.0, 0.0);
    let mut plane = plane_geometry(2.0, 1.0, 1, 1);
    plane.translate(0.0, 40.0, 0.0);
    let (cube, plane) = {
        let mut object = mesh.borrow_mut();
        let batched = object.payload.batched_mesh_mut().unwrap();
        (batched.add_geometry(&cube), batched.add_geometry(&plane))
    };
    (mesh, cube, plane)
}

fn translation(x: f64, y: f64, z: f64) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix.make_translation(x, y, z);
    matrix
}

// `computeBoundingBox()` / `computeBoundingSphere()`. Expected values are
// three.js r188's for the same batch, run under node.
#[test]
fn compute_bounds_union_the_instances() {
    use three_rs::math::{Quaternion, Vector3};

    let (mesh, cube, plane) = off_origin_batch();
    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();
    assert!(batched.bounding_box.is_none() && batched.bounding_sphere.is_none());

    batched.compute_bounding_box();
    batched.compute_bounding_sphere();
    assert!(batched.bounding_box.unwrap().is_empty());
    assert!(batched.bounding_sphere.unwrap().is_empty());

    let ids = [
        batched.add_instance(cube),
        batched.add_instance(plane),
        batched.add_instance(cube),
    ];
    batched.set_matrix_at(ids[0], &translation(50.0, 0.0, 0.0));
    batched.set_matrix_at(ids[1], &translation(3.0, -40.0, 1.0));
    let mut quarter_turn = Quaternion::default();
    quarter_turn.set_from_axis_angle(&Vector3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2);
    let mut matrix = Matrix4::identity();
    matrix.compose(
        &Vector3::new(0.0, -100.0, 0.0),
        &quarter_turn,
        &Vector3::new(2.0, 2.0, 2.0),
    );
    batched.set_matrix_at(ids[2], &matrix);
    assert!(
        batched.bounding_sphere.unwrap().is_empty(),
        "instance edits leave the computed bounds alone"
    );

    batched.compute_bounding_box();
    batched.compute_bounding_sphere();

    let bounding_box = batched.bounding_box.unwrap();
    let sphere = batched.bounding_sphere.unwrap();
    for (actual, expected, what) in [
        (bounding_box.min.x, -2.000000000000022, "min.x"),
        (bounding_box.min.y, -201.0, "min.y"),
        (bounding_box.min.z, -3.0, "min.z"),
        (bounding_box.max.x, 4.0, "max.x"),
        (bounding_box.max.y, 1.0, "max.y"),
        (bounding_box.max.z, 3.0, "max.z"),
        (sphere.center.x, 0.5695558858725681, "center.x"),
        (sphere.center.y, -100.33303756572299, "center.y"),
        (sphere.center.z, 0.18985196195752643, "center.z"),
        (sphere.radius, 103.41042801504133, "radius"),
    ] {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{what}: {actual} != {expected}"
        );
    }
}

// `Frustum.intersectsObject()` computes a missing `boundingSphere`, keeps it,
// and never falls back to the packed geometry's.
#[test]
fn frustum_culls_by_the_instance_bounds() {
    use three_rs::math::{Frustum, Vector3};
    use three_rs::OrthographicCamera;

    let mut camera = OrthographicCamera::new(-5.0, 5.0, 5.0, -5.0, 0.1, 100.0);
    camera.object.position = Vector3::new(0.0, 0.0, 10.0);
    camera.update_matrix_world();
    let mut proj_screen = Matrix4::identity();
    proj_screen.multiply_matrices(&camera.projection_matrix, &camera.matrix_world_inverse);
    let mut frustum = Frustum::default();
    frustum.set_from_projection_matrix(&proj_screen, camera.coordinate_system, false);

    // Sized to the one cube, so the packed geometry has no spare vertices at
    // the origin and its own sphere is at x = -50, out of view.
    let mesh = BatchedMesh::new(1, 24, 36, MeshBasicNodeMaterial::default());
    let mut cube = box_geometry(1.0, 2.0, 3.0, 1, 1, 1);
    cube.translate(-50.0, 0.0, 0.0);
    let cube = {
        let mut object = mesh.borrow_mut();
        object
            .payload
            .batched_mesh_mut()
            .unwrap()
            .add_geometry(&cube)
    };
    let move_to = |x: f64| {
        let mut object = mesh.borrow_mut();
        let batched = object.payload.batched_mesh_mut().unwrap();
        batched.set_matrix_at(0, &translation(x, 0.0, 0.0));
    };
    {
        let mut object = mesh.borrow_mut();
        let batched = object.payload.batched_mesh_mut().unwrap();
        assert_eq!(batched.add_instance(cube), 0);
    }
    mesh.update_matrix_world(true);

    move_to(50.0);
    assert!(frustum.intersects_object(&mesh), "translated into view");
    move_to(500.0);
    assert!(frustum.intersects_object(&mesh), "the sphere is cached");
    {
        let mut object = mesh.borrow_mut();
        let batched = object.payload.batched_mesh_mut().unwrap();
        batched.compute_bounding_sphere();
    }
    assert!(!frustum.intersects_object(&mesh), "recomputed out of view");
}

// `setGeometryAt()` keeps the bounding sphere the added geometry carries.
#[test]
fn an_explicit_geometry_sphere_is_kept() {
    use three_rs::core::BoundingSphere;
    use three_rs::math::Vector3;

    let mut geometry = box_geometry(1.0, 1.0, 1.0, 1, 1, 1);
    geometry.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(1.0, 2.0, 3.0),
        radius: 7.0,
    });
    let mesh = BatchedMesh::new(1, 100, 200, MeshBasicNodeMaterial::default());
    let mut object = mesh.borrow_mut();
    let batched = object.payload.batched_mesh_mut().unwrap();
    let id = batched.add_geometry(&geometry);
    let sphere = batched.bounding_sphere_at(id).unwrap();
    assert_eq!(sphere.center, Vector3::new(1.0, 2.0, 3.0));
    assert_eq!(sphere.radius, 7.0);
}
