//! `BatchedMesh`'s instance, geometry and resize API (issue #87). Expected
//! values are three.js' (5f610f5) for the same calls, run under node, except
//! where a test says the port differs.

use std::panic::{catch_unwind, AssertUnwindSafe};

use three_rs::core::{BufferAttribute, BufferGeometry, ObjectRef};
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, Matrix4, Vector4};
use three_rs::objects::{BatchCamera, BatchedMesh};
use three_rs::{PerspectiveCamera, RenderCamera};

fn cube() -> BufferGeometry {
    box_geometry(1.0, 1.0, 1.0, 1, 1, 1)
}

fn plane() -> BufferGeometry {
    plane_geometry(1.0, 1.0, 1, 1)
}

/// `new BatchedMesh( 4, 100, 200 )`, unsorted so draws come in id order.
fn new_batch() -> ObjectRef {
    let mesh = BatchedMesh::new(4, 100, 200, MeshBasicNodeMaterial::default());
    with(&mesh, |b| b.sort_objects = false);
    mesh
}

fn with<R>(mesh: &ObjectRef, f: impl FnOnce(&mut BatchedMesh) -> R) -> R {
    f(mesh.borrow_mut().payload.batched_mesh_mut().unwrap())
}

/// The message a call panics with, where three.js throws.
fn panic_message(f: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(f)).expect_err("the call should panic");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap()
}

/// `(start, count, instance id)` for each draw of the next frame, from a camera
/// that sees every instance.
fn draws(b: &mut BatchedMesh) -> Vec<(u32, u32, u32)> {
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.update_matrix_world();
    b.on_before_render(
        &Matrix4::identity(),
        &BatchCamera {
            projection_matrix: camera.projection_matrix(),
            matrix_world_inverse: camera.matrix_world_inverse(),
            matrix_world: camera.matrix_world(),
            coordinate_system: camera.coordinate_system(),
            far: camera.far,
        },
    );
    let ids = b.indirect_prefix(b.multi_draw_count());
    b.sub_draws()
        .iter()
        .zip(ids)
        .map(|(d, id)| (d.first_index, d.index_count, id))
        .collect()
}

fn set_wireframe(b: &mut BatchedMesh, wireframe: bool) {
    b.mesh.material.as_mut().unwrap().wireframe = wireframe;
}

/// `getGeometryRangeAt()`'s eight fields in three.js' order.
fn range(b: &BatchedMesh, id: usize) -> [isize; 8] {
    let r = b.geometry_range_at(id).unwrap();
    [
        r.vertex_start as isize,
        r.vertex_count as isize,
        r.reserved_vertex_count as isize,
        r.index_start,
        r.index_count as isize,
        r.reserved_index_count as isize,
        r.start as isize,
        r.count as isize,
    ]
}

fn index_values(b: &BatchedMesh, range: std::ops::Range<usize>) -> Vec<f64> {
    let index = b.geometry().index.as_ref().unwrap();
    range.map(|i| index.get_x(i)).collect()
}

/// Plane (reserving 10 vertices and 12 indices), box, plane; instances of
/// each, and a second box.
fn three_geometries(b: &mut BatchedMesh) -> [usize; 3] {
    let a = b.add_geometry_reserved(&plane(), Some(10), Some(12));
    let c = b.add_geometry(&cube());
    let d = b.add_geometry(&plane());
    for (i, geometry) in [a, c, d, c].into_iter().enumerate() {
        assert_eq!(b.add_instance(geometry), i);
    }
    [a, c, d]
}

// QUnit `Objects > BatchedMesh > setInstanceCount`.
#[test]
fn set_instance_count() {
    let mesh = BatchedMesh::new(4, 5000, 10000, MeshBasicNodeMaterial::default());
    with(&mesh, |b| {
        let geometry = b.add_geometry(&cube());
        let ids = [0; 4].map(|_| b.add_instance(geometry));
        b.delete_instance(ids[2]);
        b.delete_instance(ids[3]);

        b.set_instance_count(2);

        assert_eq!(b.instance_count(), 2);
    });
}

#[test]
fn reserved_counts_place_the_ranges() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let [a, c, d] = three_geometries(b);
        assert_eq!(range(b, a), [0, 4, 10, 0, 6, 12, 0, 6]);
        assert_eq!(range(b, c), [10, 24, 24, 12, 36, 36, 12, 36]);
        assert_eq!(range(b, d), [34, 4, 4, 48, 6, 6, 48, 6]);
        assert_eq!((b.unused_vertex_count(), b.unused_index_count()), (62, 146));
    });
}

#[test]
fn visibility_and_geometry_ids_change_the_draws() {
    let mesh = new_batch();
    with(&mesh, |b| {
        // Leaves `_visibilityChanged` as the only reason to rebuild the list.
        b.per_object_frustum_culled = false;
        let [a, _, d] = three_geometries(b);
        let all = [(0, 6, 0), (12, 36, 1), (48, 6, 2), (12, 36, 3)];
        assert_eq!(draws(b), all);

        b.set_visible_at(1, false);
        assert!(!b.visible_at(1) && b.visible_at(0));
        assert_eq!(draws(b), [(0, 6, 0), (48, 6, 2), (12, 36, 3)]);
        b.set_visible_at(1, true);

        b.set_geometry_id_at(0, d);
        assert_eq!(b.geometry_id_at(0), d);
        assert_eq!(draws(b)[0], (48, 6, 0));
        b.set_geometry_id_at(0, a);
        assert_eq!(draws(b), all);
    });
}

// `multiDrawMultiplier`: a wireframe index has two entries per corner. The list
// is rebuilt when only `wireframe` changed, which three.js skips.
#[test]
fn wireframe_doubles_the_draw_ranges() {
    let mesh = new_batch();
    with(&mesh, |b| {
        b.per_object_frustum_culled = false;
        three_geometries(b);
        let solid = draws(b);
        set_wireframe(b, true);
        assert_eq!(
            draws(b),
            [(0, 12, 0), (24, 72, 1), (96, 12, 2), (24, 72, 3)]
        );
        set_wireframe(b, false);
        assert_eq!(draws(b), solid);
    });
}

#[test]
fn colors_carry_alpha() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let [_, c, _] = three_geometries(b);
        assert_eq!(b.color_at(0).to_array(), [1.0; 3]);
        assert_eq!(b.color_alpha_at(0).to_array(), [1.0; 4]);
        assert!(
            b.batch_entry().colors.is_none(),
            "reading allocates nothing"
        );

        b.set_color_alpha_at(1, &Vector4::new(0.25, 0.5, 0.75, 0.125));
        b.set_color_at(0, &Color::new(0.5, 0.25, 0.125));
        assert_eq!(b.color_alpha_at(0).to_array(), [0.5, 0.25, 0.125, 1.0]);
        assert_eq!(b.color_alpha_at(1).to_array(), [0.25, 0.5, 0.75, 0.125]);
        assert_eq!(b.color_at(1).to_array(), [0.25, 0.5, 0.75]);

        // A `Color` leaves the alpha alone, and so does reusing the id.
        b.set_color_at(1, &Color::new(0.5, 0.5, 0.5));
        assert_eq!(b.color_alpha_at(1).to_array(), [0.5, 0.5, 0.5, 0.125]);
        b.delete_instance(1);
        assert_eq!(b.add_instance(c), 1);
        assert_eq!(b.color_alpha_at(1).to_array(), [1.0, 1.0, 1.0, 0.125]);
    });
}

#[test]
fn deleted_ids_are_reused_lowest_first() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let [a, c, d] = three_geometries(b);
        let mut moved = Matrix4::identity();
        moved.make_translation(1.0, 2.0, 3.0);
        b.set_matrix_at(1, &moved);
        b.set_visible_at(1, false);
        b.delete_instance(3);
        b.delete_instance(1);
        assert_eq!(b.instance_count(), 2);

        assert_eq!(b.add_instance(c), 1);
        assert_eq!(b.add_instance(d), 3);
        assert!(b.visible_at(1));
        assert_eq!(b.matrix_at(1).to_array(), Matrix4::identity().to_array());
        assert_eq!(
            panic_message(|| {
                b.add_instance(c);
            }),
            "THREE.BatchedMesh: Maximum item count reached."
        );

        b.delete_geometry(a);
        assert!(b.geometry_range_at(a).is_none());
        assert_eq!(b.instance_count(), 3);
        assert_eq!(draws(b), [(12, 36, 1), (48, 6, 2), (48, 6, 3)]);
        // Out of range or already deleted: ignored.
        b.delete_geometry(a).delete_geometry(9);
        assert_eq!(b.add_geometry(&plane()), a);
        assert_eq!(range(b, a)[0], 38, "a reused id is packed at the end");
    });
}

#[test]
fn rejected_edits_preserve_compacted_ranges_and_free_ids() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let deleted = b.add_geometry(&plane());
        let live = b.add_geometry(&cube());
        b.delete_geometry(deleted).optimize();
        let invalid = "THREE.BatchedMesh: Invalid geometryId 0. Geometry is either out of range or has been deleted.";
        assert_eq!(
            panic_message(|| {
                b.add_instance(deleted);
            }),
            invalid
        );
        assert_eq!(
            panic_message(|| {
                b.set_geometry_at(deleted, &plane());
            }),
            invalid
        );
        for (vertices, indices) in [(3, 6), (4, 5)] {
            assert_eq!(
                panic_message(|| {
                    b.add_geometry_reserved(&plane(), Some(vertices), Some(indices));
                }),
                "THREE.BatchedMesh: Reserved space not large enough for provided geometry."
            );
        }
        assert_eq!(b.add_instance(live), 0);
        assert_eq!(b.add_geometry(&plane()), deleted);
        assert_eq!(draws(b), [(0, 36, 0)]);
    });
}

#[test]
fn optimize_closes_the_gaps() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let [a, c, d] = three_geometries(b);
        b.delete_geometry(a);
        b.optimize();

        assert_eq!(range(b, c), [0, 24, 24, 0, 36, 36, 0, 36]);
        assert_eq!(range(b, d), [24, 4, 4, 36, 6, 6, 36, 6]);
        assert_eq!((b.unused_vertex_count(), b.unused_index_count()), (72, 158));
        #[rustfmt::skip]
        assert_eq!(index_values(b, 0..42), [
            0., 2., 1., 2., 3., 1., 4., 6., 5., 6., 7., 5., 8., 10., 9., 10., 11., 9.,
            12., 14., 13., 14., 15., 13., 16., 18., 17., 18., 19., 17.,
            20., 22., 21., 22., 23., 21., 24., 26., 25., 26., 27., 25.,
        ]);
        #[rustfmt::skip]
        assert_eq!(b.geometry().position().unwrap().array()[69..84], [
            -0.5, -0.5, -0.5, -0.5, 0.5, 0.0, 0.5, 0.5, 0.0,
            -0.5, -0.5, 0.0, 0.5, -0.5, 0.0,
        ]);
        assert_eq!(draws(b), [(0, 36, 1), (36, 6, 2), (0, 36, 3)]);

        // The reused id 0 now sits last in the buffer, so a second pass has to
        // follow buffer order, not id order.
        assert_eq!(b.add_geometry(&plane()), a);
        assert_eq!(range(b, a), [28, 4, 4, 42, 6, 6, 42, 6]);
        b.delete_geometry(c);
        b.optimize();
        assert_eq!(range(b, d), [0, 4, 4, 0, 6, 6, 0, 6]);
        assert_eq!(range(b, a), [4, 4, 4, 6, 6, 6, 6, 6]);
        assert_eq!(
            index_values(b, 0..12),
            [0., 2., 1., 2., 3., 1., 4., 6., 5., 6., 7., 5.]
        );
    });
}

#[test]
fn set_geometry_size_keeps_the_packed_data() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let [a, c, _] = three_geometries(b);
        b.delete_geometry(a);
        b.optimize();
        b.add_geometry(&plane());

        // three.js names the index maximum in the vertex message; the port
        // names the vertex maximum.
        assert_eq!(
            panic_message(|| b.set_geometry_size(31, 200)),
            "THREE.BatchedMesh: Geometry vertex values are being used outside the range 31. \
             Cannot shrink further."
        );
        assert_eq!(
            panic_message(|| b.set_geometry_size(100, 47)),
            "THREE.BatchedMesh: Geometry index values are being used outside the range 47. \
             Cannot shrink further."
        );

        let positions = b.geometry().position().unwrap().array()[..96].to_vec();
        let old_id = b.geometry().id();
        b.set_geometry_size(32, 48);
        assert_ne!(b.geometry().id(), old_id);
        assert_eq!((b.unused_vertex_count(), b.unused_index_count()), (0, 0));
        assert_eq!(*b.geometry().position().unwrap().array(), positions);

        // Past 65535 vertices the index widens to 32 bits.
        b.set_geometry_size(70000, 300);
        assert_eq!(
            (b.unused_vertex_count(), b.unused_index_count()),
            (69968, 252)
        );
        let index = b.geometry().index.as_ref().unwrap();
        assert_eq!(index.kind(), three_rs::core::ArrayKind::U32);
        assert_eq!(
            index_values(b, 42..50),
            [28., 30., 29., 30., 31., 29., 0., 0.]
        );
        assert_eq!(b.geometry().position().unwrap().array()[..96], positions);

        // Cutting off a deleted range at the end leaves nothing unused.
        b.delete_geometry(a);
        b.set_geometry_size(28, 42);
        assert_eq!((b.unused_vertex_count(), b.unused_index_count()), (0, 0));
        assert_eq!(range(b, c), [0, 24, 24, 0, 36, 36, 0, 36]);
    });

    // Before the first geometry only the limits change.
    let mesh = new_batch();
    with(&mesh, |b| {
        b.set_geometry_size(4, 6);
        b.add_geometry(&plane());
        assert_eq!((b.unused_vertex_count(), b.unused_index_count()), (0, 0));
    });
}

#[test]
fn resizing_instances_keeps_their_data() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let geometry = b.add_geometry(&cube());
        for i in 0..4 {
            let id = b.add_instance(geometry);
            let mut matrix = Matrix4::identity();
            matrix.make_translation(i as f64, 0.0, 0.0);
            b.set_matrix_at(id, &matrix);
        }
        b.set_color_alpha_at(1, &Vector4::new(0.25, 0.5, 0.75, 0.125));
        assert_eq!(
            panic_message(|| b.set_instance_count(2)),
            "THREE.BatchedMesh: Instance ids outside the range 2 are being used. \
             Cannot shrink instance count."
        );
        assert_eq!(draws(b).len(), 4);

        b.delete_instance(2).delete_instance(3);
        b.set_instance_count(2);
        assert_eq!((b.instance_count(), b.max_instance_count()), (2, 2));
        let entry = b.batch_entry();
        assert_eq!(entry.matrices.size(), (4, 4));
        assert_eq!(entry.colors.unwrap().size(), (2, 2));
        assert_eq!(draws(b).len(), 2);

        b.set_instance_count(20);
        let entry = b.batch_entry();
        assert_eq!(entry.matrices.size(), (12, 12));
        assert_eq!(entry.indirect.size(), (5, 5));
        assert_eq!(b.matrix_at(1).elements[12], 1.0);
        assert_eq!(b.color_alpha_at(1).to_array(), [0.25, 0.5, 0.75, 0.125]);
        assert_eq!(b.add_instance(geometry), 2);
        assert_eq!(b.color_alpha_at(2).to_array(), [1.0; 4]);
        assert_eq!(draws(b).len(), 3);
    });
}

#[test]
fn unindexed_batches() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let flat = plane().to_non_indexed();
        b.add_geometry(&flat);
        b.add_geometry(&flat);
        b.add_instance(1);
        assert_eq!(b.unused_vertex_count(), 88);
        // three.js reports 202: its `-1` sentinels are added up.
        assert_eq!(b.unused_index_count(), 200);
        assert_eq!(draws(b), [(6, 6, 0)]);
        set_wireframe(b, true);
        assert_eq!(draws(b), [(12, 12, 0)]);
        set_wireframe(b, false);

        b.delete_geometry(0).optimize();
        assert_eq!(range(b, 1), [0, 6, 6, -1, 0, 0, 0, 6]);
        assert_eq!(draws(b), [(0, 6, 0)]);
        assert_eq!(b.unused_index_count(), 200);
    });
}

#[test]
fn invalid_ids_and_attributes_are_refused() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let geometry = b.add_geometry(&plane());
        let id = b.add_instance(geometry);
        let deleted = b.add_instance(geometry);
        b.delete_instance(deleted);

        let instance_error = |id: usize| {
            format!(
                "THREE.BatchedMesh: Invalid instanceId {id}. \
                 Instance is either out of range or has been deleted."
            )
        };
        type Call = fn(&mut BatchedMesh, usize);
        let calls: [Call; 11] = [
            |b, i| {
                b.matrix_at(i);
            },
            |b, i| {
                b.set_matrix_at(i, &Matrix4::identity());
            },
            |b, i| {
                b.color_at(i);
            },
            |b, i| {
                b.color_alpha_at(i);
            },
            |b, i| {
                b.set_color_at(i, &Color::default());
            },
            |b, i| {
                b.set_color_alpha_at(i, &Vector4::default());
            },
            |b, i| {
                b.visible_at(i);
            },
            |b, i| {
                b.set_visible_at(i, true);
            },
            |b, i| {
                b.geometry_id_at(i);
            },
            |b, i| {
                b.set_geometry_id_at(i, 0);
            },
            |b, i| {
                b.delete_instance(i);
            },
        ];
        for bad in [deleted, 9] {
            for call in calls {
                assert_eq!(panic_message(|| call(b, bad)), instance_error(bad));
            }
        }
        assert_eq!(
            panic_message(|| {
                b.set_geometry_id_at(id, 9);
            }),
            "THREE.BatchedMesh: Invalid geometryId 9. \
             Geometry is either out of range or has been deleted."
        );

        let mut normalized = plane();
        normalized.set_attribute("uv", BufferAttribute::uint8(vec![0; 8], 2, true));
        assert_eq!(
            panic_message(|| {
                b.add_geometry(&normalized);
            }),
            "THREE.BatchedMesh: All attributes must have a consistent itemSize \
             and normalized value."
        );
    });
}

// `clone()`: three.js means to copy the texture data, but its clone still shares
// the matrices and has no colours. The port's owns both.
#[test]
fn a_clone_owns_its_data() {
    let mesh = new_batch();
    with(&mesh, |b| {
        let geometry = b.add_geometry(&plane());
        b.add_instance(geometry);
        b.add_instance(geometry);
        b.delete_instance(0);
        b.set_color_alpha_at(1, &Vector4::new(0.25, 0.5, 0.75, 0.125));
        b.set_custom_sort(Some(std::rc::Rc::new(|_, _| {})));
        draws(b);

        let mut copy = b.clone();
        assert!(copy.custom_sort.is_none());
        assert_eq!(copy.multi_draw_count(), 0);
        assert_eq!(copy.color_alpha_at(1), b.color_alpha_at(1));
        assert_eq!(draws(&mut copy), draws(b));

        let mut moved = Matrix4::identity();
        moved.make_translation(5.0, 0.0, 0.0);
        copy.set_matrix_at(1, &moved);
        copy.set_color_at(1, &Color::new(0.0, 0.0, 0.0));
        assert_eq!(copy.add_instance(geometry), 0);
        copy.delete_geometry(geometry).optimize();
        copy.add_geometry(&cube());

        assert_eq!(b.matrix_at(1).to_array(), Matrix4::identity().to_array());
        assert_eq!(b.color_alpha_at(1).to_array(), [0.25, 0.5, 0.75, 0.125]);
        assert_eq!(b.instance_count(), 1);
        assert_eq!(range(b, geometry), [0, 4, 4, 0, 6, 6, 0, 6]);
        assert_eq!(
            b.geometry().position().unwrap().array()[..3],
            [-0.5, 0.5, 0.0]
        );
    });
}

// Deleted ids must not read the old range after the packed buffers shrink.
#[test]
fn deleted_geometry_has_no_bounds() {
    with(&new_batch(), |b| {
        let id = b.add_geometry(&plane());
        b.delete_geometry(id);
        b.set_geometry_size(0, 0);
        assert!(b.bounding_box_at(id).is_none());
        assert!(b.bounding_sphere_at(id).is_none());
    });
}

#[test]
fn optimize_orders_equal_vertex_starts_by_index_start() {
    with(&new_batch(), |b| {
        let mut empty = plane();
        for (name, size) in [("position", 3), ("normal", 3), ("uv", 2)] {
            empty.set_attribute(name, BufferAttribute::new(vec![], size));
        }
        empty.set_index(&[]);
        let freed = b.add_geometry(&empty);
        let reserved = b.add_geometry_reserved(&empty, None, Some(6));
        b.delete_geometry(freed);
        let live = b.add_geometry(&plane());
        b.optimize();
        assert_eq!(b.geometry_range_at(reserved).unwrap().index_start, 0);
        assert_eq!(b.geometry_range_at(live).unwrap().index_start, 6);
        assert_eq!(index_values(b, 6..12), [0., 2., 1., 2., 3., 1.]);
    });
}

fn ordinary_triangle() -> BufferGeometry {
    let mut ordinary = BufferGeometry::new();
    ordinary.set_attribute(
        "position",
        BufferAttribute::new(vec![0., 0., 0., 2., 0., 0., 0., 2., 0.], 3),
    );
    ordinary
}

fn compressed_triangle() -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute(
        "position",
        BufferAttribute::new(vec![10., 20., -32., 14., 20., -32., 10., 26., -30.], 3),
    );
    three_rs::addons::geometry_compression_utils::compress_positions(&mut geometry).unwrap();
    geometry
}

#[test]
fn batch_snapshots_live_bounds() {
    use three_rs::core::{BoundingBox, BoundingSphere};
    use three_rs::math::{Box3, Vector3};
    with(&new_batch(), |b| {
        let geometry = ordinary_triangle();
        let min = Vector3::new(-2., -3., -4.);
        let max = Vector3::new(4., 5., 6.);
        let center = Vector3::new(1., 1., 1.);
        geometry.set_bounds(Some((
            BoundingBox { min, max },
            BoundingSphere { center, radius: 8. },
        )));
        let id = b.add_geometry(&geometry);
        geometry.set_bounds(None);
        assert_eq!(b.bounding_box_at(id), Some(Box3::new(min, max)));
        let sphere = b.bounding_sphere_at(id).unwrap();
        assert_eq!(sphere.center, center);
        assert_eq!(sphere.radius, 8.);
    });
}

#[test]
fn compressed_bounds_survive_packing_and_reset_on_ordinary_replacement() {
    use three_rs::math::{Box3, Vector3};
    with(&new_batch(), |b| {
        let id = b.add_geometry(&compressed_triangle());
        let sphere = b.bounding_sphere_at(id).unwrap();
        assert_eq!(sphere.center, Vector3::new(12., 23., -31.));
        assert_eq!(sphere.radius, 14_f64.sqrt());
        assert_eq!(
            b.bounding_box_at(id),
            Some(Box3::new(
                Vector3::new(10., 20., -32.),
                Vector3::new(14., 26., -30.)
            ))
        );

        b.set_geometry_at(id, &ordinary_triangle());
        // The first bounds query must see the edit to the packed second vertex.
        b.geometry().position().unwrap().data_mut().set(3, 4.);
        assert_eq!(
            b.bounding_box_at(id),
            Some(Box3::new(Vector3::ZERO, Vector3::new(4., 2., 0.)))
        );
        assert_eq!(
            b.bounding_sphere_at(id).unwrap().center,
            Vector3::new(2., 1., 0.)
        );
    });
}

#[test]
fn compressed_replacement_with_cleared_sphere_uses_original_center() {
    use three_rs::math::{CoordinateSystem, Frustum, Vector3};
    with(&new_batch(), |b| {
        let mut geometry = compressed_triangle();
        let id = b.add_geometry(&ordinary_triangle());
        geometry.bounding_sphere = None;
        b.set_geometry_at(id, &geometry);
        // r187 centers the sphere on the saved box but measures packed vertices.
        let sphere = b.bounding_sphere_at(id).unwrap();
        assert_eq!(sphere.center, Vector3::new(12., 23., -31.));
        assert_eq!(sphere.radius, 92686.15130643843);
        let mut projection = Matrix4::identity();
        projection.make_orthographic(
            -80001.,
            -79999.,
            27.,
            19.,
            25.,
            40.,
            CoordinateSystem::WebGl,
        );
        let mut frustum = Frustum::default();
        frustum.set_from_projection_matrix(&projection, CoordinateSystem::WebGl, false);
        assert!(frustum.intersects_sphere(&sphere));
    });
}
