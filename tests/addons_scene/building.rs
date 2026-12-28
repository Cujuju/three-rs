//! `SceneUtils`, `ColorUtils`, `mergeGroups` and the vertex helpers.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::buffer_geometry_utils::merge_groups;
use three_rs::addons::color_utils::set_kelvin;
use three_rs::addons::helpers::{VertexNormalsHelper, VertexTangentsHelper};
use three_rs::addons::scene_utils::{
    create_meshes_from_instanced_mesh, create_meshes_from_multi_material_mesh,
    create_multi_material_object, reduce_vertices, sort_instanced_mesh,
    traverse_ancestors_generator, traverse_generator, traverse_visible_generator,
};
use three_rs::core::{BufferAttribute, TypedArray};
use three_rs::geometries::{box_geometry, box_geometry_default, sphere_geometry};
use three_rs::materials::{LineBasicNodeMaterial, MeshBasicNodeMaterial};
use three_rs::objects::{Bone, Group, InstancedMesh, Line, Mesh, Scene, Skeleton, SkinnedMesh};
use three_rs::{BufferGeometry, Color, Matrix4, Object3D, ObjectRef, Quaternion, Vector3};

use crate::{assert_attributes, assert_close, assert_tree, reference, EXACT, F32, F64};

/// The material order `mergeGroups()` has to sort.
const MATERIAL_INDICES: [usize; 6] = [2, 0, 1, 0, 2, 0];

fn material(hex: u32) -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial {
        color: Color::from_hex(hex),
        ..MeshBasicNodeMaterial::new()
    }
}

fn named(name: &str, node: ObjectRef) -> ObjectRef {
    node.borrow_mut().name = name.into();
    node
}

fn shuffled_box() -> BufferGeometry {
    let mut geometry = box_geometry(1.0, 2.0, 3.0, 1, 1, 1);
    for (group, material_index) in geometry.groups.iter_mut().zip(MATERIAL_INDICES) {
        group.material_index = material_index;
    }
    geometry
}

#[test]
fn merge_groups_matches_three_js() {
    let Some(expected) = reference("mergeGroups") else {
        return;
    };
    let mut non_indexed = BufferGeometry::new();
    non_indexed.set_attribute("position", BufferAttribute::new(vec![0.0; 27], 3));
    non_indexed.add_group(0, 3, 1);
    non_indexed.add_group(6, 3, 0);
    non_indexed.add_group(3, 3, 1);

    for (i, mut geometry) in [shuffled_box(), non_indexed].into_iter().enumerate() {
        merge_groups(&mut geometry);
        let index = geometry.index.as_ref().expect("an index");
        let index = (0..index.count()).map(|i| index.get_x(i));
        assert_close("index", index, &expected[i]["index"], EXACT);
        let groups = geometry
            .groups
            .iter()
            .flat_map(|g| [g.start, g.count, g.material_index].map(|n| n as f64));
        assert_close("groups", groups, &expected[i]["groups"], EXACT);
    }
}

#[test]
fn merge_groups_leaves_a_geometry_without_groups() {
    let mut geometry = box_geometry_default();
    geometry.clear_groups();
    let index = geometry.index.as_ref().expect("an index").count();
    merge_groups(&mut geometry);
    assert!(geometry.groups.is_empty());
    assert_eq!(geometry.index.as_ref().expect("an index").count(), index);
}

#[test]
fn meshes_from_an_instanced_mesh_match_three_js() {
    let Some(expected) = reference("fromInstanced") else {
        return;
    };
    let mesh = InstancedMesh::new(Rc::new(box_geometry_default()), material(0x336699), 3);
    {
        let mut object = mesh.borrow_mut();
        object.name = "instanced".into();
        object.position.set(1.0, 2.0, 3.0);
        object.set_rotation(0.1, 0.2, 0.3);
        let instanced = object.payload.instanced_mesh_mut().expect("instanced");
        for i in 0..3 {
            let n = i as f64;
            let mut quaternion = Quaternion::default();
            quaternion.set_from_axis_angle(&Vector3::new(0.0, 1.0, 0.0), n);
            let mut matrix = Matrix4::identity();
            matrix.compose(
                &Vector3::new(n, -n, 2.0 * n),
                &quaternion,
                &Vector3::new(1.0, 1.0 + n, 2.0),
            );
            instanced.set_matrix_at(i, &matrix);
        }
    }
    let child = named("child", Group::new());
    child.add(&Object3D::new_node());
    mesh.add(&child);

    let group = create_meshes_from_instanced_mesh(&mesh).expect("an instanced mesh");
    assert_tree("group", &group, expected);
    assert_eq!(mesh.children().len(), 1, "the source keeps its children");

    let plain = Mesh::new(Rc::new(box_geometry_default()), material(0));
    assert!(create_meshes_from_instanced_mesh(&plain).is_err());
}

#[test]
fn meshes_from_a_multi_material_mesh_match_three_js() {
    let Some(expected) = reference("fromMultiMaterial") else {
        return;
    };
    let geometry = Rc::new(shuffled_box());
    let materials = [0xff0000, 0x00ff00, 0x0000ff].map(material);
    let mesh = named(
        "multi",
        Mesh::with_materials(geometry.clone(), materials.to_vec()),
    );
    mesh.borrow_mut().position.set(1.0, 2.0, 3.0);
    mesh.update_matrix_world(false);

    let object = create_meshes_from_multi_material_mesh(&mesh);
    assert_tree("object", &object, &expected["tree"]);
    for (i, child) in object.children().iter().enumerate() {
        let child = child.borrow();
        let geometry = child.geometry().expect("a geometry");
        assert!(geometry.index.is_none());
        assert_attributes("child", geometry, &expected["geometries"][i], EXACT);
    }

    let object = create_multi_material_object(&geometry, materials);
    let expected = reference("multiMaterialObject").expect("the same reference");
    assert_tree("multi-material object", &object, expected);
    for child in object.children() {
        assert!(Rc::ptr_eq(
            child.borrow().geometry().expect("a geometry"),
            &geometry
        ));
    }
}

#[test]
fn reduce_vertices_matches_three_js() {
    let Some(expected) = reference("reduceVertices") else {
        return;
    };
    let scene = Scene::new();
    scene.node.borrow_mut().position.set(0.0, 1.0, 0.0);

    let mut morphed = box_geometry(1.0, 2.0, 3.0, 1, 1, 1);
    let target: Vec<f32> = morphed
        .position()
        .expect("positions")
        .array()
        .iter()
        .enumerate()
        .map(|(i, &v)| (f64::from(v) + i as f64 * 0.1) as f32)
        .collect();
    morphed.set_morph_attribute("position", vec![BufferAttribute::new(target, 3)]);
    let mesh = Mesh::new(Rc::new(morphed), material(0));
    {
        let mut object = mesh.borrow_mut();
        object.set_rotation(0.0, 0.7, 0.0);
        object.mesh_mut().expect("a mesh").morph_target_influences[0] = 0.5;
    }
    scene.add(&mesh);

    let mut points = BufferGeometry::new();
    points.set_from_points(&[Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0)]);
    let line = Line::new(
        Rc::new(points),
        LineBasicNodeMaterial::line(Color::from_hex(0)),
    );
    line.borrow_mut().scale.set(2.0, 2.0, 2.0);
    mesh.add(&line);

    let hidden = Mesh::new(
        Rc::new(box_geometry(100.0, 100.0, 100.0, 1, 1, 1)),
        material(0),
    );
    hidden.borrow_mut().visible = false;
    hidden.add(&Mesh::new(Rc::new(box_geometry_default()), material(0)));
    scene.add(&hidden);

    let mut skin = box_geometry_default();
    let count = skin.position().expect("positions").count();
    skin.set_attribute(
        "skinIndex",
        BufferAttribute::from_typed(TypedArray::U16([0, 1, 0, 0].repeat(count)), 4, false),
    );
    skin.set_attribute(
        "skinWeight",
        BufferAttribute::new([0.25, 0.75, 0.0, 0.0].repeat(count), 4),
    );
    let bones = [Bone::new(), Bone::new()];
    bones[0].add(&bones[1]);
    let skinned = SkinnedMesh::new(Rc::new(skin), material(0));
    skinned.add(&bones[0]);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(bones.to_vec(), None)));
    SkinnedMesh::bind(&skinned, skeleton, None);
    bones[1].borrow_mut().position.set(0.0, 2.0, 0.0);
    bones[1].borrow_mut().set_rotation(0.0, 0.0, 0.5);
    skinned.borrow_mut().position.x = 3.0;
    scene.add(&skinned);

    let vertices = || {
        reduce_vertices(
            &scene.node,
            |mut list: Vec<f64>, v| {
                list.extend(v.to_array());
                list
            },
            Vec::new(),
        )
    };
    assert_close("before rendering", vertices(), &expected[0], F64);
    scene.node.update_matrix_world(false);
    assert_close("after rendering", vertices(), &expected[1], F64);
}

#[test]
fn sort_instanced_mesh_matches_three_js() {
    let Some(expected) = reference("sortInstanced") else {
        return;
    };
    let keys = [3, 1, 2, 1];
    let mut geometry = box_geometry_default();
    let weights = (0..8).map(|i| i as f32).collect();
    geometry.set_attribute("weight", BufferAttribute::new_instanced(weights, 2));
    let mesh = InstancedMesh::new(Rc::new(geometry), material(0), keys.len());
    {
        let mut object = mesh.borrow_mut();
        let instanced = object.payload.instanced_mesh_mut().expect("instanced");
        for (i, key) in keys.into_iter().enumerate() {
            let (n, key) = (i as f64, f64::from(key));
            let mut matrix = Matrix4::identity();
            matrix.set_position(key, n, 0.0);
            instanced.set_matrix_at(i, &matrix);
            instanced.set_color_at(i, &Color::new(key / 4.0, n / 4.0, 0.0));
        }
    }

    sort_instanced_mesh(&mesh, |a, b| keys[a].cmp(&keys[b])).expect("an instanced mesh");

    let object = mesh.borrow();
    let instanced = object.payload.instanced_mesh().expect("instanced");
    let floats = |array: &[f32]| array.iter().copied().map(f64::from).collect::<Vec<_>>();
    let matrix = floats(instanced.instance_matrix.array());
    assert_close("matrix", matrix, &expected["matrix"], EXACT);
    let color = floats(instanced.instance_color.as_ref().expect("colours").array());
    assert_close("color", color, &expected["color"], EXACT);
    let weight = instanced.mesh.geometry.get_attribute("weight");
    let weight = floats(&weight.expect("weights").array());
    assert_close("weight", weight, &expected["weight"], EXACT);
}

#[test]
fn generators_match_three_js() {
    let Some(expected) = reference("generators") else {
        return;
    };
    let node = |name, parent: Option<&ObjectRef>| {
        let node = named(name, Object3D::new_node());
        if let Some(parent) = parent {
            parent.add(&node);
        }
        node
    };
    let root = node("root", None);
    let a = node("a", Some(&root));
    let b = node("b", Some(&root));
    let a1 = node("a1", Some(&a));
    node("a2", Some(&a));
    let a11 = node("a11", Some(&a1));
    node("b1", Some(&b));
    a1.borrow_mut().visible = false;

    let names = |objects: &mut dyn Iterator<Item = ObjectRef>| -> Vec<String> {
        objects.map(|object| object.borrow().name.clone()).collect()
    };
    assert_eq!(
        serde_json::json!(names(&mut traverse_generator(&root))),
        expected["all"]
    );
    assert_eq!(
        serde_json::json!(names(&mut traverse_visible_generator(&root))),
        expected["visible"]
    );
    assert_eq!(
        serde_json::json!(names(&mut traverse_ancestors_generator(&a11))),
        expected["ancestors"]
    );
}

#[test]
fn set_kelvin_matches_three_js() {
    let Some(expected) = reference("kelvin") else {
        return;
    };
    for case in expected.as_array().expect("a list of cases") {
        let kelvin = case[0].as_f64().expect("a temperature");
        let mut color = Color::new(0.0, 0.0, 0.0);
        set_kelvin(&mut color, kelvin);
        let actual = std::iter::once(kelvin).chain(color.to_array());
        assert_close(&format!("{kelvin} K"), actual, case, F64);
    }
}

#[test]
fn vertex_helpers_match_three_js() {
    let Some(expected) = reference("vertexHelpers") else {
        return;
    };
    let mut geometry = sphere_geometry(1.0, 5, 4);
    let count = geometry.position().expect("positions").count();
    let tangents = [0.6, 0.0, 0.8, 1.0].repeat(count);
    geometry.set_attribute("tangent", BufferAttribute::new(tangents, 4));
    let mesh = Mesh::new(Rc::new(geometry), material(0));
    mesh.borrow_mut().position.set(1.0, 2.0, 3.0);
    mesh.borrow_mut().scale.set(1.0, 2.0, 3.0);

    let color = Color::from_hex(0xff0000);
    let normals = VertexNormalsHelper::new(&mesh, 0.5, color).expect("normals");
    let tangents = VertexTangentsHelper::new(&mesh, 0.25, color).expect("tangents");
    let check = |stage: usize| {
        for (i, node) in [&normals.node, &tangents.node].into_iter().enumerate() {
            let node = node.borrow();
            let position = node.geometry().and_then(|g| g.position());
            let position = position.expect("positions").array();
            let position = position.iter().copied().map(f64::from);
            let label = format!("stage {stage}, helper {i}");
            assert_close(&label, position, &expected[stage][i], F32);
        }
    };
    check(0);
    mesh.borrow_mut().set_rotation(0.0, 0.0, 1.0);
    normals.update();
    tangents.update();
    check(1);

    assert!(VertexNormalsHelper::new(&Group::new(), 1.0, color).is_err());
}
