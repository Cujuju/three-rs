//! Tests for `SceneUtils`, `SceneOptimizer`, `ColorUtils`, and
//! `GeometryCompressionUtils`.

use std::rc::Rc;

use three_rs::addons::color_utils::set_kelvin;
use three_rs::addons::geometry_compression_utils::{
    compress_normals, compress_positions, compress_uvs, NormalEncoding,
};
use three_rs::addons::scene_optimizer::SceneOptimizer;
use three_rs::addons::scene_utils::{
    create_meshes_from_instanced_mesh, create_multi_material_object, reduce_vertices,
    sort_instanced_mesh,
};
use three_rs::core::ArrayKind;
use three_rs::geometries::box_geometry_default;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, Matrix4};
use three_rs::objects::{Group, InstancedMesh, Mesh};

#[test]
fn color_from_temperature_matches_expected_kelvin_points() {
    let mut warm = Color::new(0.0, 0.0, 0.0);
    set_kelvin(&mut warm, 2000.0);
    let mut neutral = Color::new(0.0, 0.0, 0.0);
    set_kelvin(&mut neutral, 6500.0);
    let mut cool = Color::new(0.0, 0.0, 0.0);
    set_kelvin(&mut cool, 15000.0);
    assert!(warm.r > warm.b);
    assert!(neutral.r > 0.9 && neutral.g > 0.9 && neutral.b > 0.9);
    assert!(cool.b > cool.r);
}

#[test]
fn geometry_compression_packs_normals_positions_and_uvs() {
    let mut g = box_geometry_default();
    compress_normals(&mut g, NormalEncoding::Oct1Byte).unwrap();
    assert_eq!(g.get_attribute("normal").unwrap().kind(), ArrayKind::I8);
    assert_eq!(g.get_attribute("normal").unwrap().item_size, 2);

    compress_positions(&mut g).unwrap();
    assert_eq!(g.get_attribute("position").unwrap().kind(), ArrayKind::U16);

    compress_uvs(&mut g).unwrap();
    assert_eq!(g.get_attribute("uv").unwrap().kind(), ArrayKind::U16);
}

#[test]
fn scene_utils_multi_material_reduce_and_instanced_helpers() {
    let g = Rc::new(box_geometry_default());
    let group = create_multi_material_object(
        &g,
        [
            MeshBasicNodeMaterial::new(),
            MeshBasicNodeMaterial::standard(Color::new(1.0, 0.0, 0.0), 0.5, 0.0),
        ],
    );
    assert_eq!(group.children().len(), 2);

    let sum = reduce_vertices(&group, |acc, v| acc + v.length(), 0.0);
    assert!(sum > 0.0);

    let inst = InstancedMesh::new(g.clone(), MeshBasicNodeMaterial::new(), 2);
    {
        let mut o = inst.borrow_mut();
        let im = o.payload.instanced_mesh_mut().unwrap();
        let mut m0 = Matrix4::identity();
        m0.make_translation(10.0, 0.0, 0.0);
        let mut m1 = Matrix4::identity();
        m1.make_translation(1.0, 0.0, 0.0);
        im.set_matrix_at(0, &m0);
        im.set_matrix_at(1, &m1);
    }
    sort_instanced_mesh(&inst, |a, b| a.cmp(&b).reverse()).unwrap();
    let expanded = create_meshes_from_instanced_mesh(&inst).unwrap();
    assert_eq!(expanded.children().len(), 2);
}

#[test]
fn scene_optimizer_batches_matching_meshes() {
    let root = Group::new();
    let g = Rc::new(box_geometry_default());
    let m1 = Mesh::new(
        g.clone(),
        MeshBasicNodeMaterial::standard(Color::new(1.0, 0.0, 0.0), 0.5, 0.0),
    );
    let m2 = Mesh::new(
        g,
        MeshBasicNodeMaterial::standard(Color::new(0.0, 1.0, 0.0), 0.5, 0.0),
    );
    root.add(&m1);
    root.add(&m2);

    let optimizer = SceneOptimizer::new(&root);
    optimizer.to_batched_mesh().unwrap();
    let batched_count = root
        .children()
        .iter()
        .filter(|c| c.borrow().payload.is_batched_mesh())
        .count();
    assert_eq!(batched_count, 1);
}
