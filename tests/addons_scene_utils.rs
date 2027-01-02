//! `SceneUtils`, `SceneOptimizer`, `ColorUtils` and `GeometryCompressionUtils`
//! against three.js, with `tools/addons_scene_utils_reference.mjs` as the
//! oracle.

mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::LazyLock;

use serde_json::{json, Map, Value};
use support::oracle::{
    assert_near, assert_same, attribute, geometry, random_source, random_vector, run,
};
use three_rs::addons::color_utils::set_kelvin;
use three_rs::addons::geometry_compression_utils::{
    compress_normals, compress_positions, compress_uvs, NormalEncoding,
};
use three_rs::addons::scene_optimizer::SceneOptimizer;
use three_rs::addons::scene_utils::{
    create_meshes_from_instanced_mesh, create_meshes_from_multi_material_mesh,
    create_multi_material_object, reduce_vertices, sort_instanced_mesh,
};
use three_rs::core::{BufferAttribute, BufferGeometry, InterleavedBuffer, ObjectRef, TypedArray};
use three_rs::geometries::{box_geometry, box_geometry_default, sphere_geometry};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, Matrix4};
use three_rs::objects::{Bone, Group, InstancedMesh, Mesh, Points, Skeleton, SkinnedMesh};
use three_rs::Scene;

static ORACLE: LazyLock<Value> = LazyLock::new(|| run("addons_scene_utils_reference.mjs"));

/// `sin`, `cos` and `ln` of another libm.
const LIBM_TOLERANCE: f64 = 1e-6;
const COUNT: usize = 5;

fn material() -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial::new()
}

/// `instanced()`.
fn instanced() -> ObjectRef {
    let mut geometry = box_geometry_default();
    let plain = (0..COUNT * 2).map(|i| i as f32).collect();
    geometry.set_attribute("plain", BufferAttribute::new_instanced(plain, 2));
    let packed: Vec<u8> = (0..COUNT * 4).map(|i| (i * 10) as u8).collect();
    geometry.set_attribute(
        "packed",
        BufferAttribute::from_typed_instanced(TypedArray::from(packed), 4, true),
    );
    let shared: Vec<f32> = (0..COUNT * 5).map(|i| (100 + i) as f32).collect();
    let shared = Rc::new(InterleavedBuffer::new_instanced(shared, 5, 1));
    for (name, item_size, offset) in [("first", 3, 0), ("second", 1, 4)] {
        let view = BufferAttribute::interleaved(shared.clone(), item_size, offset, false);
        geometry.set_attribute(name, view);
    }

    let node = InstancedMesh::new(Rc::new(geometry), material(), COUNT);
    {
        let mut object = node.borrow_mut();
        object.name = "instances".into();
        object.position.set(1.0, 2.0, 3.0);
        object.set_rotation(0.5, 0.0, 0.0);
        let mesh = object.payload.instanced_mesh_mut().unwrap();
        let mut random = random_source(7);
        for i in 0..COUNT {
            let at = random_vector(&mut random, 10.0);
            let mut matrix = Matrix4::identity();
            matrix.make_translation(at.x, at.y, at.z);
            mesh.set_matrix_at(i, &matrix);
            mesh.set_color_at(i, &Color::new(random(), random(), random()));
            mesh.set_morph_at(i, &[random(), random()]);
        }
    }
    node
}

/// Every child's world matrix.
fn worlds(group: &ObjectRef) -> Value {
    group.update_matrix_world(true);
    let children = group.children();
    json!(children
        .iter()
        .map(|child| child.borrow().matrix_world.elements)
        .collect::<Vec<_>>())
}

#[test]
fn sort_instanced_mesh_matches_three() {
    let node = instanced();
    let compare = |a: usize, b: usize| {
        let object = node.borrow();
        let mesh = object.payload.instanced_mesh().unwrap();
        let x = |i| mesh.matrix_at(i).elements[12];
        x(a).total_cmp(&x(b))
    };
    sort_instanced_mesh(&node, compare).unwrap();

    let object = node.borrow();
    let mesh = object.payload.instanced_mesh().unwrap();
    let values = |name: &str| {
        let data = mesh.mesh.geometry.get_attribute(name).unwrap().data();
        (0..data.len()).map(|i| data.get(i)).collect::<Vec<_>>()
    };
    let morphs: Vec<_> = (0..COUNT).map(|i| mesh.get_morph_at(i).unwrap()).collect();
    let actual = json!({
        "matrices": mesh.instance_matrix.array(),
        "colors": mesh.instance_color.as_ref().unwrap().array(),
        "morphs": morphs,
        "plain": values("plain"),
        "packed": values("packed"),
        "shared": values("first"),
    });
    assert_same(&actual, &ORACLE["sorted"], "sorted");
}

#[test]
fn instanced_and_multi_material_meshes_split_as_in_three() {
    let expanded = create_meshes_from_instanced_mesh(&instanced()).unwrap();
    assert_near(
        &worlds(&expanded),
        &ORACLE["expanded"],
        LIBM_TOLERANCE,
        "expanded",
    );

    let mut source = box_geometry(1.0, 2.0, 3.0, 1, 1, 1);
    let colors: Vec<u8> = (0..72).map(|i| i * 3).collect();
    let colors = BufferAttribute::from_typed(TypedArray::from(colors), 3, true);
    source.set_attribute("color", colors);
    for (i, group) in source.groups.iter_mut().enumerate() {
        group.material_index = i % 3;
    }
    let materials = (0..3)
        .map(|i| MeshBasicNodeMaterial {
            opacity: f64::from(i) / 4.0,
            ..material()
        })
        .collect::<Vec<_>>();
    let mesh = Mesh::with_materials(Rc::new(source), materials);
    mesh.borrow_mut().position.set(4.0, 5.0, 6.0);
    let group = create_meshes_from_multi_material_mesh(&mesh);
    let children = group.children();
    let geometries: Vec<Value> = children
        .iter()
        .map(|child| geometry(child.borrow().geometry().unwrap()))
        .collect();
    let opacities: Vec<f64> = children
        .iter()
        .map(|child| child.borrow().material().unwrap().opacity)
        .collect();
    let actual = json!({
        "worlds": worlds(&group),
        "geometries": geometries,
        "opacities": opacities,
    });
    assert_same(&actual, &ORACLE["multiMaterial"], "multiMaterial");
}

#[test]
fn a_multi_material_object_shares_its_geometry() {
    let geometry = Rc::new(box_geometry_default());
    let group = create_multi_material_object(&geometry, [material(), material()]);
    let children = group.children();
    assert_eq!(children.len(), 2);
    for child in children {
        assert!(Rc::ptr_eq(child.borrow().geometry().unwrap(), &geometry));
    }
}

#[test]
fn reduce_vertices_matches_three() {
    let root = Group::new();
    root.borrow_mut().position.set(3.0, 0.0, 0.0);
    root.borrow_mut().scale.set(2.0, 2.0, 2.0);

    let mut morphed = box_geometry_default();
    let target = (0..72).map(|i| (f64::from(i) / 10.0) as f32).collect();
    morphed.set_morph_attribute("position", vec![BufferAttribute::new(target, 3)]);
    let mesh = Mesh::new(Rc::new(morphed), material());
    mesh.borrow_mut()
        .mesh_mut()
        .unwrap()
        .morph_target_influences[0] = 0.5;
    mesh.borrow_mut().set_rotation(0.25, 0.0, 0.0);
    root.add(&mesh);

    let points = Points::new(Rc::new(box_geometry_default()), material());
    points.borrow_mut().position.set(0.0, 7.0, 0.0);
    root.add(&points);

    let mut skin = box_geometry_default();
    let indices = TypedArray::from(vec![0u16; 24 * 4]);
    skin.set_attribute("skinIndex", BufferAttribute::from_typed(indices, 4, false));
    let weights = (0..24 * 4).map(|i| f32::from(i % 4 == 0)).collect();
    skin.set_attribute("skinWeight", BufferAttribute::new(weights, 4));
    let skinned = SkinnedMesh::new(Rc::new(skin), material());
    let bone = Bone::new();
    skinned.add(&bone);
    skinned.borrow_mut().position.set(0.0, 0.0, 9.0);
    root.add(&skinned);
    root.update_matrix_world(true);
    let skeleton = Skeleton::new(vec![bone.clone()], None);
    SkinnedMesh::bind(&skinned, Rc::new(RefCell::new(skeleton)), None);
    bone.borrow_mut().position.set(0.0, 1.0, 0.0);

    let hidden = Mesh::new(Rc::new(box_geometry_default()), material());
    hidden.borrow_mut().visible = false;
    root.add(&hidden);

    let vertices = reduce_vertices(
        &root,
        |mut vertices, v| {
            vertices.push(v.to_array());
            vertices
        },
        Vec::new(),
    );
    assert_near(
        &json!(vertices),
        &ORACLE["reduced"],
        LIBM_TOLERANCE,
        "reduced",
    );
}

/// `tree( object )`, a batch under its own type.
fn tree(object: &ObjectRef) -> Value {
    let children: Vec<Value> = object.children().iter().map(tree).collect();
    let object = object.borrow();
    let object_type = match object.object_type {
        // three.js leaves `type` at `Mesh`.
        "BatchedMesh" => "Mesh",
        other => other,
    };
    json!([object.name, object_type, children])
}

#[test]
fn the_scene_optimizer_batches_as_three_does() {
    let scene = Scene::new();
    let standard = |color, roughness| MeshBasicNodeMaterial::standard(color, roughness, 0.0);
    let red = || standard(Color::from_hex(0xff0000), 0.5);
    let blue = || standard(Color::from_hex(0x0000ff), 0.5);
    let moved = Group::new();
    moved.borrow_mut().position.set(1.0, 2.0, 3.0);
    scene.add(&moved);
    let emptied = Group::new();
    scene.add(&emptied);
    let add = |parent: &ObjectRef, geometry, material, x: f64| {
        let mesh = Mesh::new(Rc::new(geometry), material);
        mesh.borrow_mut().name = format!("mesh{x}");
        mesh.borrow_mut().position.x = x;
        parent.add(&mesh);
    };
    add(&moved, box_geometry_default(), red(), 1.0);
    add(&emptied, box_geometry_default(), blue(), 2.0);
    add(&emptied, sphere_geometry(1.0, 8, 4), blue(), 3.0);
    let other = standard(Color::from_hex(0xffffff), 0.25);
    add(&scene.node, box_geometry_default(), other, 4.0);
    SceneOptimizer::new(&scene.node).to_batched_mesh().unwrap();

    let node = moved.children()[0].clone();
    let object = node.borrow();
    let batch = object.payload.batched_mesh().unwrap();
    let matrices: Vec<_> = (0..batch.instance_count())
        .map(|i| batch.matrix_at(i).elements)
        .collect();
    let actual = json!({
        "tree": tree(&scene.node),
        "instances": batch.instance_count(),
        "vertices": batch.geometry().position().unwrap().count(),
        "indices": batch.geometry().index.as_ref().unwrap().count(),
        "matrices": matrices,
        "color": batch.mesh.material.as_ref().unwrap().color.to_array(),
    });
    assert_same(&actual, &ORACLE["optimized"], "optimized");
}

#[test]
fn set_kelvin_matches_three() {
    let kelvins = [
        500.0, 1000.0, 1900.0, 3200.0, 6500.0, 6600.0, 6700.0, 10000.0, 50000.0,
    ];
    let colors = kelvins.map(|kelvin| {
        let mut color = Color::new(0.0, 0.0, 0.0);
        set_kelvin(&mut color, kelvin).to_array()
    });
    assert_near(&json!(colors), &ORACLE["kelvin"], LIBM_TOLERANCE, "kelvin");
}

#[test]
fn compression_matches_three() {
    let mut random = random_source(11);
    let mut normals: Vec<f32> = (0..200)
        .flat_map(|_| {
            random_vector(&mut random, 2.0)
                .normalize()
                .to_array()
                .map(|c| c as f32)
        })
        .collect();
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            normals.extend((0..3).map(|i| if i == axis { sign } else { 0.0 }));
        }
    }

    let mut actual = Map::new();
    for (name, encoding) in [
        ("DEFAULT", NormalEncoding::Default),
        ("OCT1Byte", NormalEncoding::Oct1Byte),
        ("OCT2Byte", NormalEncoding::Oct2Byte),
        ("ANGLES", NormalEncoding::Angles),
    ] {
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("normal", BufferAttribute::new(normals.clone(), 3));
        compress_normals(&mut geometry, encoding).unwrap();
        compress_normals(&mut geometry, NormalEncoding::Default).unwrap();
        actual.insert(
            name.into(),
            attribute(geometry.get_attribute("normal").unwrap()),
        );
    }

    let mut sphere = sphere_geometry(2.0, 12, 8);
    compress_positions(&mut sphere).unwrap();
    compress_uvs(&mut sphere).unwrap();
    let mut flat = box_geometry(1.0, 0.0, 1.0, 1, 1, 1);
    for v in flat.get_attribute_mut("uv").unwrap().array_mut().iter_mut() {
        *v = *v * 3.0 - 0.5;
    }
    compress_positions(&mut flat).unwrap();
    compress_uvs(&mut flat).unwrap();
    for (name, geometry, source) in [
        ("position", &sphere, "position"),
        ("uv", &sphere, "uv"),
        ("flatPosition", &flat, "position"),
        ("wideUv", &flat, "uv"),
    ] {
        actual.insert(
            name.into(),
            attribute(geometry.get_attribute(source).unwrap()),
        );
    }
    actual.insert(
        "radius".into(),
        json!(sphere.bounding_sphere.unwrap().radius),
    );
    assert_near(
        &Value::Object(actual),
        &ORACLE["compressed"],
        LIBM_TOLERANCE,
        "compressed",
    );
}
