//! Unit and API tests for `BatchedMesh` editing, deletion, optimization,
//! resizing, visibility, colour/alpha, and editing while geometry is shared.

use std::rc::Rc;

use three_rs::core::BufferGeometry;
use three_rs::geometries::box_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, Matrix4, Vector3, Vector4};
use three_rs::objects::BatchedMesh;

fn make_box(size: f64) -> BufferGeometry {
    box_geometry(size, size, size, 1, 1, 1)
}

#[test]
fn add_delete_optimize_and_reuse_ids() {
    let g0 = make_box(1.0);
    let g1 = make_box(2.0);
    let g2 = make_box(3.0);
    let v = g0.position().unwrap().count();
    let idx = g0.index.as_ref().unwrap().count();

    let node = BatchedMesh::new(8, v * 3, idx * 3, MeshBasicNodeMaterial::new());
    let mut obj = node.borrow_mut();
    let batch = obj.payload.batched_mesh_mut().unwrap();

    let id0 = batch.add_geometry(&g0);
    let id1 = batch.add_geometry(&g1);
    assert_eq!((id0, id1), (0, 1));
    assert_eq!(batch.unused_vertex_count(), v);
    assert_eq!(batch.unused_index_count(), idx);

    let inst0 = batch.add_instance(id0);
    let inst1 = batch.add_instance(id1);
    assert_eq!(batch.instance_count(), 2);

    // Deleting geometry 0 deletes its instances and frees id 0.
    batch.delete_geometry(id0);
    assert_eq!(batch.instance_count(), 1);
    assert!(batch.geometry_range_at(id0).is_none());
    assert!(batch.bounding_box_at(id0).is_none());
    assert!(batch.bounding_sphere_at(id0).is_none());

    // Optimize compacts id 1 down to start 0 and reclaims id 0's space.
    batch.optimize();
    assert_eq!(batch.geometry_range_at(id1).unwrap().vertex_start, 0);
    assert_eq!(batch.unused_vertex_count(), v * 2);
    assert_eq!(batch.unused_index_count(), idx * 2);

    // Reuses lowest freed geometry id (0) and instance id (0).
    let id2 = batch.add_geometry(&g2);
    assert_eq!(id2, 0);
    let inst2 = batch.add_instance(id2);
    assert_eq!(inst2, inst0);
    assert_eq!(batch.geometry_id_at(inst1), id1);
    assert_eq!(batch.geometry_id_at(inst2), id2);
}

#[test]
fn visibility_geometry_id_color_and_alpha() {
    let g0 = make_box(1.0);
    let g1 = make_box(2.0);
    let v = g0.position().unwrap().count();
    let idx = g0.index.as_ref().unwrap().count();

    let node = BatchedMesh::new(4, v * 2, idx * 2, MeshBasicNodeMaterial::new());
    let mut obj = node.borrow_mut();
    let batch = obj.payload.batched_mesh_mut().unwrap();

    let id0 = batch.add_geometry(&g0);
    let id1 = batch.add_geometry(&g1);
    let inst = batch.add_instance(id0);

    assert!(batch.visible_at(inst));
    batch.set_visible_at(inst, false);
    assert!(!batch.visible_at(inst));

    batch.set_geometry_id_at(inst, id1);
    assert_eq!(batch.geometry_id_at(inst), id1);

    // Default colour/alpha before colors_texture exists is white (1, 1, 1, 1).
    assert_eq!(batch.color_alpha_at(inst), Vector4::new(1.0, 1.0, 1.0, 1.0));

    batch.set_color_alpha_at(inst, &Vector4::new(0.25, 0.5, 0.75, 0.4));
    let rgba = batch.color_alpha_at(inst);
    assert!((rgba.x - 0.25).abs() < 1e-6);
    assert!((rgba.y - 0.5).abs() < 1e-6);
    assert!((rgba.z - 0.75).abs() < 1e-6);
    assert!((rgba.w - 0.4).abs() < 1e-6);

    // set_color_at preserves existing alpha.
    batch.set_color_at(inst, &Color::new(1.0, 0.0, 0.0));
    let rgba2 = batch.color_alpha_at(inst);
    assert!((rgba2.x - 1.0).abs() < 1e-6);
    assert!((rgba2.w - 0.4).abs() < 1e-6);
    let rgb = batch.color_at(inst);
    assert!((rgb.r - 1.0).abs() < 1e-6);
}

#[test]
fn resize_instances_and_geometry_and_shared_geometry_does_not_panic() {
    let g0 = make_box(1.0);
    let g1 = make_box(2.0);
    let v = g0.position().unwrap().count();
    let idx = g0.index.as_ref().unwrap().count();

    let node = BatchedMesh::new(2, v * 2, idx * 2, MeshBasicNodeMaterial::new());
    let mut obj = node.borrow_mut();
    let batch = obj.payload.batched_mesh_mut().unwrap();

    // Hold a clone of the batch's Rc<BufferGeometry> to simulate a shared
    // handle held by the renderer after a render.
    let shared_before = batch.geometry().clone();
    let id0 = batch.add_geometry(&g0);
    assert!(!Rc::ptr_eq(&shared_before, batch.geometry()));

    // Hold another clone, then add_geometry / set_geometry_at / optimize must not panic.
    let shared_after_first = batch.geometry().clone();
    let id1 = batch.add_geometry(&g1);
    assert!(!Rc::ptr_eq(&shared_after_first, batch.geometry()));

    let i0 = batch.add_instance(id0);
    let mut m = Matrix4::identity();
    m.make_translation(5.0, 0.0, 0.0);
    batch.set_matrix_at(i0, &m);
    batch.set_color_alpha_at(i0, &Vector4::new(0.2, 0.4, 0.6, 0.8));

    // Grow instance count and verify matrix + colour survive.
    batch.set_instance_count(8);
    assert_eq!(batch.max_instance_count(), 8);
    let mut pos = Vector3::ZERO;
    pos.set_from_matrix_position(&batch.matrix_at(i0));
    assert!((pos.x - 5.0).abs() < 1e-5);
    assert!((batch.color_alpha_at(i0).w - 0.8).abs() < 1e-5);

    // Grow geometry size and verify bounds survive.
    batch.set_geometry_size(v * 4, idx * 4);
    assert_eq!(batch.unused_vertex_count(), v * 2);
    batch.compute_bounding_sphere();
    let sphere = batch.bounding_sphere.expect("computed bounding sphere");
    assert!((sphere.center.x - 5.0).abs() < 1e-4);
    assert!(sphere.radius > 0.5);

    let _ = id1;
}
