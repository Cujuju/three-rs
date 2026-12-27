//! The CPU side of `SeamStitchGenerator` and `LightMapper` against three's own,
//! on the scenes of `tools/baking_reference.mjs`: the seams, the least-squares
//! system around them, and the charts of the guides, bit for bit.

use std::f64::consts::PI;
use std::rc::Rc;

use serde_json::Value;
use three_rs::addons::lighting::compute_charts;
use three_rs::addons::utils::{unwrap_uvs, SeamStitchGenerator, UnwrapUvsOptions};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::geometries::{
    box_geometry, box_geometry_default, plane_geometry, sphere_geometry, torus_geometry,
};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::objects::{Group, Mesh};

fn mesh(geometry: BufferGeometry) -> ObjectRef {
    Mesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new())
}

fn unwrap(object: &ObjectRef, resolution: u32, padding: f64) {
    let options = UnwrapUvsOptions {
        resolution,
        padding,
        ..Default::default()
    };
    unwrap_uvs(object, &options).expect("the scene has an atlas");
}

fn reference(name: &str) -> Value {
    let cases: Value =
        serde_json::from_str(include_str!("fixtures/baking_reference.json")).unwrap();
    let cases = cases.as_array().unwrap();
    cases
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no reference for {name}"))
        .clone()
}

/// `digest()` of the reference script, with the first words compared first: a
/// hash that differs says nothing about where.
#[track_caller]
fn assert_digest(words: &[u32], expected: &Value, what: &str) {
    let first: Vec<u64> = words.iter().take(24).map(|&w| w.into()).collect();
    let expected_first: Vec<u64> = expected["first"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_u64().unwrap())
        .collect();
    assert_eq!(first, expected_first, "{what}: the first words");
    assert_eq!(
        words.len() as u64,
        expected["length"].as_u64().unwrap(),
        "{what}: the length"
    );
    let hash = words.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &word| {
        (hash ^ u64::from(word)).wrapping_mul(0x0100_0000_01b3)
    });
    assert_eq!(
        format!("{hash:x}"),
        expected["hash"].as_str().unwrap(),
        "{what}: the hash"
    );
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|v| v.to_bits()).collect()
}

#[track_caller]
fn check(name: &str, object: &ObjectRef, channel: usize) -> SeamStitchGenerator {
    let expected = reference(name);
    let mut generator = SeamStitchGenerator::new();
    generator.channel = channel;
    generator.set_geometry(object);
    assert_digest(
        &bits(generator.seams()),
        &expected["seams"],
        &format!("{name}: seams"),
    );

    for expected in expected["systems"].as_array().unwrap() {
        let size = |key: &str| expected[key].as_u64().unwrap() as u32;
        let (width, height) = (size("width"), size("height"));
        let system = generator.system(width, height);
        let corners: Vec<u32> = system.corners.iter().map(|&c| c as u32).collect();
        for (key, words) in [
            ("texels", system.texels),
            ("ranges", system.ranges),
            ("entries", system.entries),
            ("corners", corners),
            ("fractions", bits(&system.fractions)),
            ("weights", bits(&system.weights)),
        ] {
            assert_digest(
                &words,
                &expected[key],
                &format!("{name}: {key} at {width}x{height}"),
            );
        }
    }

    // The charts of the light mapper's guides are those of `uv1`.
    let mut charts = expected["charts"].as_array().unwrap().iter();
    object.traverse(&mut |object| {
        if let Some(mesh) = object.borrow().mesh() {
            if mesh.geometry.get_attribute("uv1").is_none() {
                return;
            }
            let expected = charts.next().expect("charts of every mesh");
            let (array, count) = compute_charts(&mesh.geometry);
            assert_eq!(count as u64, expected["count"], "{name}: the charts");
            assert_digest(&bits(&array), &expected["array"], &format!("{name}: chart"));
        }
    });
    assert!(charts.next().is_none(), "{name}: a mesh for all charts");
    generator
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
    unwrap(&room, 1024, 3.0);
    let generator = check("cornell box", &room, 1);

    // The meshes one by one are the same atlas.
    let mut from_meshes = SeamStitchGenerator::new();
    from_meshes.set_geometry_meshes(&room.children());
    assert_eq!(from_meshes.seams(), generator.seams());
}

/// A turned and unevenly scaled parent, a mirrored child.
#[test]
fn nested_transforms_match_three() {
    let nested = Group::new();
    {
        let mut nested = nested.borrow_mut();
        nested.set_rotation(0.5, 0.3, 0.2);
        nested.scale.set(2.0, 0.7, 1.3);
    }
    let torus = mesh(torus_geometry(1.0, 0.4, 8, 20));
    let ball = mesh(sphere_geometry(1.0, 16, 8));
    {
        let mut ball = ball.borrow_mut();
        ball.position.set(3.0, 0.0, 0.0);
        ball.scale.set(-1.0, 1.0, 2.0);
    }
    nested.add(&torus);
    nested.add(&ball);
    unwrap(&nested, 256, 2.0);
    check("nested", &nested, 1);
}

/// Channel 0, whose seam is at the border: texels outside the map are -1.
#[test]
fn a_border_seam_matches_three() {
    let sphere = mesh(sphere_geometry(1.0, 32, 16));
    let generator = check("own uv", &sphere, 0);
    assert!(generator.system(64, 32).corners.contains(&-1));
}

/// Without normals every edge between two charts is a seam.
#[test]
fn a_geometry_without_index_or_normals_matches_three() {
    let object = mesh(box_geometry_default().to_non_indexed());
    unwrap(&object, 64, 2.0);
    {
        let mut object = object.borrow_mut();
        let mesh = object.mesh_mut().unwrap();
        let mut geometry = (*mesh.geometry).clone();
        geometry.index = None;
        geometry.delete_attribute("normal");
        mesh.geometry = Rc::new(geometry);
    }
    check("without normals", &object, 1);
}

#[test]
fn a_plane_has_nothing_to_stitch() {
    let plane = mesh(plane_geometry(1.0, 1.0, 2, 2));
    unwrap(&plane, 64, 4.0);
    let generator = check("plane", &plane, 1);
    assert!(generator.seams().is_empty());
}
