//! Tests for `MarchingCubes`, `ShadowMesh`, and `GroundedSkybox`.

use std::rc::Rc;

use three_rs::addons::objects::{GroundedSkybox, MarchingCubes, ShadowMesh};
use three_rs::geometries::box_geometry_default;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, Plane, Vector3, Vector4};
use three_rs::objects::Mesh;
use three_rs::textures::Texture;

#[test]
fn marching_cubes_extracts_isosurface_for_ball() {
    let mut mc = MarchingCubes::new(12, MeshBasicNodeMaterial::new(), true, true, 10_000);
    mc.reset();
    mc.add_ball(0.5, 0.5, 0.5, 0.5, 12.0, Some(&Color::new(1.0, 0.2, 0.3)));
    mc.update();

    assert!(mc.count() > 0 && mc.count().is_multiple_of(3));
    let obj = mc.node.borrow();
    let geom = obj.geometry().expect("marching cubes geometry");
    assert!(geom.get_attribute("uv").is_some());
    assert!(geom.get_attribute("color").is_some());
}

#[test]
fn shadow_mesh_projects_mesh_onto_plane() {
    let mesh = Mesh::new(
        Rc::new(box_geometry_default()),
        MeshBasicNodeMaterial::new(),
    );
    mesh.borrow_mut().position.set(0.0, 2.0, 0.0);
    mesh.update_matrix_world(true);

    let shadow = ShadowMesh::new(&mesh).expect("shadow mesh");
    let ground = Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0);
    let light = Vector4::new(0.0, 10.0, 0.0, 1.0);
    shadow.update(&ground, &light);

    // Every projected corner of the cube lies on y == 0.
    let m = shadow.node.borrow().matrix;
    let mut p = Vector3::new(0.5, 0.5, 0.5);
    p.apply_matrix4(&m);
    assert!(p.y.abs() < 1e-6, "projected y={}", p.y);
}

#[test]
fn grounded_skybox_flattens_lower_hemisphere() {
    let tex = Texture::new(2, 2, Some(vec![255; 16]));
    let skybox = GroundedSkybox::new(tex, 15.0, 100.0, 16).expect("grounded skybox");
    let obj = skybox.borrow();
    let geom = obj.geometry().expect("skybox geometry");
    let pos = geom.position().expect("position attribute");
    let mut min_y = f64::INFINITY;
    for i in 0..pos.count() {
        min_y = min_y.min(pos.get_y(i));
    }
    // Lower hemisphere is flattened to y = -height (-15.0).
    assert!((min_y - (-15.0)).abs() < 1e-4, "min_y={min_y}");
}
