//! `unwrapUVs()` against three's own, on the scenes of
//! `tools/unwrap_uvs_reference.mjs`, and the parts of three's
//! `test/unit/addons/utils/unwrapUVs.tests.js` that need no reference.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;
use std::f64::consts::PI;
use three_rs::addons::utils::{unwrap_uvs, UnwrapMode, UnwrapUvsOptions, UnwrapUvsResult};
use three_rs::core::{BufferAttribute, BufferGeometry, ObjectRef, TypedArray};
use three_rs::geometries::{
    box_geometry, box_geometry_default, cylinder_geometry_full, plane_geometry, sphere_geometry,
    torus_geometry,
};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::objects::{Bone, Group, InstancedMesh, Mesh, Skeleton, SkinnedMesh};

fn mesh(geometry: BufferGeometry) -> ObjectRef {
    Mesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new())
}

fn group(children: &[ObjectRef]) -> ObjectRef {
    let group = Group::new();
    for child in children {
        group.add(child);
    }
    group
}

fn triangles(positions: &[f32], index: Option<&[u32]>) -> ObjectRef {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions.to_vec(), 3));
    if let Some(index) = index {
        geometry.set_index(index);
    }
    mesh(geometry)
}

fn geometry_of(mesh: &ObjectRef) -> Rc<BufferGeometry> {
    mesh.borrow().mesh().unwrap().geometry.clone()
}

fn words(attribute: &BufferAttribute) -> Vec<u32> {
    match &*attribute.data() {
        TypedArray::F32(a) => a.iter().map(|v| v.to_bits()).collect(),
        _ => panic!("the UVs are not Float32"),
    }
}

fn reference(name: &str) -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/unwrap_uvs.json"
    );
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    cases
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no reference for {name}"))
        .clone()
}

fn numbers(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect()
}

/// Everything three returns and writes, bit for bit.
fn check(name: &str, object: &ObjectRef, options: UnwrapUvsOptions) -> Option<UnwrapUvsResult> {
    let expected = reference(name);
    let result = unwrap_uvs(object, &options);
    let Some(result) = result else {
        assert!(
            expected.get("result").is_some_and(Value::is_null),
            "{name}: the port found no atlas, three did"
        );
        return None;
    };
    assert!(expected.get("result").is_none(), "{name}: three finds none");

    let meshes = expected["meshes"].as_array().unwrap();
    assert_eq!(result.meshes.len(), meshes.len(), "{name}: meshes");
    for (i, (actual, expected)) in result.meshes.iter().zip(meshes).enumerate() {
        let geometry = geometry_of(&actual.mesh);
        let as_f64 = |values: &[u32]| values.iter().map(|&v| f64::from(v)).collect::<Vec<_>>();
        let face_charts: Vec<f64> = actual.face_charts.iter().map(|&v| f64::from(v)).collect();
        assert_eq!(
            face_charts,
            numbers(&expected["faceCharts"]),
            "{name}: mesh {i}'s face charts"
        );
        assert_eq!(
            as_f64(&actual.source_vertices),
            numbers(&expected["source"]),
            "{name}: mesh {i}'s source vertices"
        );
        let index = geometry.index.as_ref().unwrap();
        let index: Vec<f64> = (0..index.count()).map(|i| index.get_x(i) as f64).collect();
        assert_eq!(
            index,
            numbers(&expected["index"]),
            "{name}: mesh {i}'s index"
        );
        let uv = words(geometry.get_attribute(&options.attribute).unwrap());
        assert_eq!(
            as_f64(&uv),
            numbers(&expected["uv"]),
            "{name}: mesh {i}'s UVs"
        );
    }

    let charts: Vec<f64> = result
        .charts
        .iter()
        .flat_map(|c| [c.x, c.y, c.width, c.height])
        .collect();
    let expected_charts: Vec<f64> = expected["charts"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(numbers)
        .collect();
    assert_eq!(charts, expected_charts, "{name}: charts");
    assert_eq!(
        result.texels_per_unit,
        expected["density"]
            .as_str()
            .unwrap()
            .parse::<f64>()
            .unwrap(),
        "{name}: density"
    );
    let warnings = &result.warnings;
    assert_eq!(
        [
            warnings.excluded_faces,
            warnings.tiny_faces,
            warnings.single_triangle_charts
        ]
        .map(|count| count as f64)
        .to_vec(),
        numbers(&expected["warnings"]),
        "{name}: warnings"
    );
    Some(result)
}

fn lightmap() -> UnwrapUvsOptions {
    UnwrapUvsOptions::default()
}

fn normal() -> UnwrapUvsOptions {
    UnwrapUvsOptions {
        mode: UnwrapMode::Normal,
        ..lightmap()
    }
}

fn input(options: UnwrapUvsOptions) -> UnwrapUvsOptions {
    UnwrapUvsOptions {
        use_input_uvs: true,
        ..options
    }
}

fn density(texels_per_unit: f64) -> UnwrapUvsOptions {
    UnwrapUvsOptions {
        texels_per_unit,
        ..lightmap()
    }
}

/// `webgpu_baking_lightmap`'s room, with the page's options.
#[test]
fn the_cornell_box_matches_three() {
    let room = Group::new();
    let add = |geometry: BufferGeometry, position: [f64; 3], rotation: [f64; 3]| {
        let object = mesh(geometry);
        {
            let mut object = object.borrow_mut();
            object.position.set(position[0], position[1], position[2]);
            object.set_rotation(rotation[0], rotation[1], rotation[2]);
        }
        room.add(&object);
    };
    let plane = |height: f64| plane_geometry(6.0, height, 1, 1);
    add(plane(6.0), [0.0; 3], [-PI / 2.0, 0.0, 0.0]);
    add(plane(6.0), [0.0, 5.0, 0.0], [PI / 2.0, 0.0, 0.0]);
    add(plane(5.0), [0.0, 2.5, -3.0], [0.0; 3]);
    add(plane(5.0), [0.0, 2.5, 3.0], [0.0, PI, 0.0]);
    add(plane(5.0), [-3.0, 2.5, 0.0], [0.0, PI / 2.0, 0.0]);
    add(plane(5.0), [3.0, 2.5, 0.0], [0.0, -PI / 2.0, 0.0]);
    add(
        box_geometry(1.2, 2.5, 1.2, 1, 1, 1),
        [-0.8, 1.25, -0.8],
        [0.0, PI / 8.0, 0.0],
    );
    add(sphere_geometry(0.65, 32, 32), [1.0, 0.65, 0.5], [0.0; 3]);

    let options = UnwrapUvsOptions {
        padding: 3.0,
        ..lightmap()
    };
    check("cornell box", &room, options);
}

#[test]
fn world_scales_match_three() {
    let nested = Group::new();
    nested.borrow_mut().set_rotation(0.5, 0.3, 0.2);
    nested.borrow_mut().scale.set(2.0, 0.7, 1.3);
    let geometry = Rc::new(box_geometry_default());
    for i in 0..3 {
        let object = Mesh::new(geometry.clone(), MeshBasicNodeMaterial::new());
        {
            let mut object = object.borrow_mut();
            let i = f64::from(i);
            object.position.set(i * 3.0, 0.0, 0.0);
            object
                .scale
                .set(if i == 0.0 { -1.0 } else { i + 1.0 }, 1.0, 2.0);
            object.set_rotation(0.0, 0.0, i * 0.2);
        }
        nested.add(&object);
    }
    check("nested", &group(&[nested]), lightmap());

    let planes = [0.5, 1.0, 4.0].map(|scale| {
        let object = mesh(plane_geometry(1.0, 1.0, 4, 4));
        object.borrow_mut().scale.set(scale, scale * 2.0, 1.0);
        object
    });
    let options = UnwrapUvsOptions {
        resolution: 512,
        ..density(16.0)
    };
    check("fixed density", &group(&planes), options);
}

#[test]
fn curved_surfaces_match_three() {
    let torus = || mesh(torus_geometry(1.0, 0.4, 8, 20));
    check("torus lightmap", &torus(), lightmap());
    check(
        "sphere normal",
        &mesh(sphere_geometry(1.0, 16, 8)),
        normal(),
    );
    check("torus normal", &torus(), normal());
}

#[test]
fn authored_uvs_match_three() {
    let torus = mesh(torus_geometry(1.0, 0.4, 8, 20));
    check("torus input", &torus, input(normal()));
    let cylinder = cylinder_geometry_full(1.0, 1.0, 6.4, 32, 1, true, 0.0, PI * 2.0);
    check("cylinder input", &mesh(cylinder), input(normal()));
    check(
        "box input",
        &mesh(box_geometry_default()),
        input(lightmap()),
    );

    let mut stretched = plane_geometry(1.0, 1.0, 8, 8);
    let uv = stretched.uv().unwrap();
    let uv = (0..uv.count())
        .flat_map(|i| [uv.get_x(i) as f32 * 10.0, uv.get_y(i) as f32])
        .collect();
    stretched.set_attribute("uv", BufferAttribute::new(uv, 2));
    check("reprojected input", &mesh(stretched), input(lightmap()));
}

#[test]
fn odd_topology_matches_three() {
    let boxed = box_geometry_default().to_non_indexed();
    check("non-indexed", &mesh(boxed), lightmap());
    let planes = [0; 3].map(|_| mesh(plane_geometry(1.0, 1.0, 1, 1)));
    check("three planes", &group(&planes), lightmap());
    check("empty", &Group::new(), lightmap());
    check(
        "nonmanifold",
        &triangles(
            &[
                0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0,
            ],
            Some(&[0, 1, 2, 1, 0, 3, 1, 0, 4, 0, 0, 0]),
        ),
        lightmap(),
    );
    check(
        "ignored shared vertices",
        &triangles(
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 1e-8, 0.0],
            Some(&[0, 1, 2, 0, 1, 3]),
        ),
        lightmap(),
    );
}

#[test]
fn a_full_atlas_matches_three() {
    let boxes = || group(&[mesh(box_geometry_default()), mesh(box_geometry_default())]);

    let scene = boxes();
    let children = scene.borrow().children.clone();
    let before: Vec<_> = children.iter().map(geometry_of).collect();
    let options = UnwrapUvsOptions {
        resolution: 16,
        padding: 7.0,
        ..lightmap()
    };
    assert!(check("overflow", &scene, options).is_none());
    for (child, before) in children.iter().zip(&before) {
        assert!(Rc::ptr_eq(&geometry_of(child), before));
    }

    check("too dense", &boxes(), density(100000.0));
}

#[test]
fn faces_lost_to_f32_match_three() {
    let sliver = triangles(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5, 2e-5, 0.0], None);
    let scene = group(&[mesh(plane_geometry(1.0, 1.0, 1, 1)), sliver]);
    check("subtexel", &scene, density(0.001));
    let plane = mesh(plane_geometry(1.0, 1.0, 2, 2));
    check(
        "split and repacked",
        &plane,
        density(0.0000013182567385564074),
    );
}

/// Two materials meet inside a plane that a morph target and a bone bend.
#[test]
fn a_posed_skin_matches_three() {
    let mut geometry = plane_geometry(2.0, 2.0, 4, 4);
    geometry.add_group(0, 48, 0);
    geometry.add_group(48, usize::MAX, 1);
    let position = geometry.position().unwrap();
    let count = position.count();
    let morph = (0..count)
        .flat_map(|i| [0.0, 0.0, position.get_x(i).powi(2) as f32])
        .collect();
    geometry.set_morph_attribute("position", vec![BufferAttribute::new(morph, 3)]);
    geometry.morph_targets_relative = true;
    let skin_index = [0.0, 1.0, 0.0, 0.0].repeat(count);
    geometry.set_attribute("skinIndex", BufferAttribute::new(skin_index, 4));
    let skin_weight = [0.75, 0.25, 0.0, 0.0].repeat(count);
    geometry.set_attribute("skinWeight", BufferAttribute::new(skin_weight, 4));

    let skinned = SkinnedMesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new());
    let bones = vec![Bone::new(), Bone::new()];
    skinned.add(&bones[0]);
    bones[0].add(&bones[1]);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(bones.clone(), None)));
    SkinnedMesh::bind(&skinned, skeleton, None);
    *skinned
        .borrow()
        .skinned_mesh()
        .unwrap()
        .morph_target_influences
        .borrow_mut() = vec![0.5];
    bones[1].borrow_mut().scale.set(3.0, 1.0, 1.0);

    let result = check("posed", &skinned, lightmap()).unwrap();
    let after = geometry_of(&skinned);
    assert_eq!(after.groups.len(), 2);
    let (_, morphs) = after.morph_attributes().next().unwrap();
    assert_eq!(morphs[0].count(), result.meshes[0].source_vertices.len());
    // the skin moved with its vertices
    assert_eq!(after.get_attribute("skinWeight").unwrap().get_x(0), 0.75);
}

/// Writing `uv` drops the tangents that followed the old ones, and the draw
/// range stays.
#[test]
fn overwriting_uv_drops_the_tangents() {
    let mut geometry = box_geometry_default();
    let count = geometry.position().unwrap().count();
    geometry.set_attribute(
        "tangent",
        BufferAttribute::new([1.0, 0.0, 0.0, 1.0].repeat(count), 4),
    );
    geometry.draw_range.start = 3;
    geometry.draw_range.count = Some(12);
    let object = mesh(geometry);

    unwrap_uvs(&object, &lightmap()).unwrap();
    let unwrapped = geometry_of(&object);
    assert!(unwrapped.get_attribute("tangent").is_some());
    assert!(unwrapped.get_attribute("uv1").is_some());
    assert_eq!(unwrapped.draw_range.start, 3);
    assert_eq!(unwrapped.draw_range.count, Some(12));

    let options = UnwrapUvsOptions {
        attribute: "uv".to_string(),
        ..lightmap()
    };
    unwrap_uvs(&object, &options).unwrap();
    assert!(geometry_of(&object).get_attribute("tangent").is_none());
}

#[test]
fn instanced_meshes_are_skipped() {
    let geometry = Rc::new(box_geometry_default());
    let instanced = InstancedMesh::new(geometry, MeshBasicNodeMaterial::new(), 2);
    let scene = group(&[instanced, mesh(box_geometry_default())]);
    let result = unwrap_uvs(&scene, &lightmap()).unwrap();
    assert_eq!(result.meshes.len(), 1);
}
