//! `ShadowMesh`, `GroundedSkybox`, `MarchingCubes`, `Gyroscope`,
//! `RollerCoaster` and the environments.

use std::f64::consts::PI;
use std::rc::Rc;

use serde_json::Value;
use three_rs::addons::misc::{
    roller_coaster_geometry, roller_coaster_lifters_geometry, roller_coaster_shadow_geometry,
    sky_geometry, trees_geometry, Gyroscope,
};
use three_rs::addons::objects::{GroundedSkybox, MarchingCubes, ShadowMesh};
use three_rs::core::{BufferAttribute, TypedArray, Usage};
use three_rs::environments::{ColorEnvironment, DebugEnvironment};
use three_rs::extras::CatmullRomCurve3;
use three_rs::geometries::{box_geometry_default, plane_geometry};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial, Side, StencilFunc, StencilOp};
use three_rs::math::{ColorSpace, Plane, Vector4};
use three_rs::objects::Mesh;
use three_rs::textures::Texture;
use three_rs::{Color, Object3D, ObjectRef, Vector3};

use crate::{assert_attributes, assert_close, assert_tree, reference, EXACT, F32, F64};

fn texture() -> Texture {
    Texture::new(1, 1, None)
}

#[test]
fn shadow_mesh_matches_three_js() {
    let Some(expected) = reference("shadowMesh") else {
        return;
    };
    let geometry = Rc::new(box_geometry_default());
    let mesh = Mesh::new(geometry.clone(), MeshBasicNodeMaterial::new());
    mesh.borrow_mut().position.set(1.0, 2.0, 3.0);
    mesh.borrow_mut().set_rotation(0.1, 0.2, 0.3);
    mesh.update_matrix_world(false);

    let shadow = ShadowMesh::new(&mesh).expect("a mesh");
    let mut normal = Vector3::new(0.1, 1.0, 0.2);
    normal.normalize();
    let plane = Plane::new(normal, 0.01);
    for (i, w) in [1.0, 0.001].into_iter().enumerate() {
        shadow.update(&plane, &Vector4::new(5.0, 10.0, 2.0, w));
        let matrix = shadow.node.borrow().matrix.elements;
        assert_close(&format!("w = {w}"), matrix, &expected[i], F64);
    }
    let node = shadow.node.borrow();
    assert!(Rc::ptr_eq(node.geometry().expect("a geometry"), &geometry));
    let material = node.material().expect("a material");
    assert_eq!(material.color.get_hex(ColorSpace::Srgb), 0);
    assert_eq!((material.opacity, material.transparent), (0.6, true));
    assert_eq!(
        (material.depth_write, material.stencil_write),
        (false, true)
    );
    assert_eq!(material.stencil_func, StencilFunc::Equal);
    assert_eq!(material.stencil_z_pass, StencilOp::Increment);
    assert!(ShadowMesh::new(&Object3D::new_node()).is_err());
}

#[test]
fn grounded_skybox_matches_three_js() {
    let Some(expected) = reference("groundedSkybox") else {
        return;
    };
    let skybox = GroundedSkybox::new(texture(), 15.0, 100.0, 8).expect("valid sizes");
    let skybox = skybox.borrow();
    let geometry = skybox.geometry().expect("a geometry");
    assert_attributes("skybox", geometry, expected, F32);
    for (height, radius, resolution) in [(0.0, 1.0, 1), (1.0, 0.0, 1), (1.0, 1.0, 0)] {
        assert!(GroundedSkybox::new(texture(), height, radius, resolution).is_err());
    }
}

#[test]
fn gyroscope_matches_three_js() {
    let Some(expected) = reference("gyroscope") else {
        return;
    };
    let root = Object3D::new_node();
    {
        let mut root = root.borrow_mut();
        root.position.set(1.0, 2.0, 3.0);
        root.set_rotation(0.4, 0.5, 0.6);
        root.scale.set(2.0, 3.0, 4.0);
    }
    let gyroscope = Gyroscope::new();
    gyroscope.borrow_mut().position.set(4.0, 5.0, 6.0);
    gyroscope.borrow_mut().set_rotation(0.3, 0.0, 0.0);
    root.add(&gyroscope);
    let child = Object3D::new_node();
    child.borrow_mut().position.set(7.0, 8.0, 9.0);
    gyroscope.add(&child);

    root.update_matrix_world(false);
    assert_tree("first", &root, &expected[0]);
    root.borrow_mut().set_rotation(0.4, 2.0, 0.6);
    root.update_matrix_world(false);
    assert_tree("turned", &root, &expected[1]);

    let orphan = Gyroscope::new();
    orphan.borrow_mut().position.x = 5.0;
    orphan.update_matrix_world(false);
    assert_tree("orphan", &orphan, &expected[2]);
}

fn assert_environment(root: &ObjectRef, expected: &Value) {
    root.update_matrix_world(false);
    assert_tree("environment", root, &expected["tree"]);

    let mut meshes = expected["meshes"].as_array().expect("meshes").iter();
    let mut lights = expected["lights"].as_array().expect("lights").iter();
    for child in root.children() {
        let child = child.borrow();
        if let Some(light) = child.payload.light() {
            let actual = [
                f64::from(light.light.color.get_hex(ColorSpace::Srgb)),
                light.light.intensity,
                light.distance,
                light.decay,
            ];
            assert_close("light", actual, lights.next().expect("a light"), EXACT);
            continue;
        }
        let expected = meshes.next().expect("a mesh");
        let material = child.material().expect("a material");
        let kind = match expected["type"].as_str() {
            Some("MeshBasicMaterial") => MaterialKind::Basic,
            Some("MeshLambertMaterial") => MaterialKind::Lambert,
            _ => MaterialKind::Standard,
        };
        assert_eq!(material.kind, kind);
        let side = match material.side {
            Side::Front => 0,
            Side::Back => 1,
            Side::Double => 2,
        };
        assert_eq!(side, expected["side"]);
        assert_eq!(
            material.emissive.get_hex(ColorSpace::Srgb),
            expected["emissive"]
        );
        for (name, value) in [
            ("emissiveIntensity", material.emissive_intensity),
            ("roughness", material.roughness),
            ("metalness", material.metalness),
        ] {
            assert_close(name, [value], &expected[name], EXACT);
        }
        let geometry = child.geometry().expect("a geometry");
        assert_attributes("mesh", geometry, &expected["attributes"], F32);
    }
    assert!(meshes.next().is_none() && lights.next().is_none());
}

#[test]
fn environments_match_three_js() {
    let Some(expected) = reference("environments") else {
        return;
    };
    let color = ColorEnvironment::new(Color::from_hex(0x336699));
    assert_environment(&color.node, &expected[0]);
    assert_environment(&DebugEnvironment::new().node, &expected[1]);
}

/// The reference's `seededRandom()`, past the draws three.js spends on a uuid.
fn random(expected: &Value) -> impl FnMut() -> f64 {
    let mut seed = 1_u64;
    let mut next = move || {
        seed = seed * 16807 % 2147483647;
        seed as f64 / 2147483647.0
    };
    for _ in 0..expected["uuidDraws"].as_u64().expect("a count") {
        next();
    }
    next
}

/// A random geometry's reference without the `uuidDraws` beside it.
fn only_attributes(expected: &Value) -> Value {
    let mut expected = expected.clone();
    expected
        .as_object_mut()
        .expect("attributes")
        .remove("uuidDraws");
    expected
}

#[test]
fn roller_coaster_matches_three_js() {
    let Some(expected) = reference("rollerCoaster") else {
        return;
    };
    let points = [
        [20.0, 4.0, 0.0],
        [10.0, 18.0, 15.0],
        [-15.0, 6.0, 12.0],
        [-18.0, 12.0, -10.0],
        [5.0, 3.0, -20.0],
    ];
    let mut curve = CatmullRomCurve3::new(points.map(|[x, y, z]| Vector3::new(x, y, z)).to_vec());
    curve.closed = true;

    let track = roller_coaster_geometry(&curve, 30);
    assert_attributes("track", &track, &expected["track"], F32);
    let lifters = roller_coaster_lifters_geometry(&curve, 20);
    assert_attributes("lifters", &lifters, &expected["lifters"], F32);
    let shadow = roller_coaster_shadow_geometry(&curve, 30);
    assert_attributes("shadow", &shadow, &expected["shadow"], F32);

    let sky = sky_geometry(random(&expected["sky"]));
    assert_attributes("sky", &sky, &only_attributes(&expected["sky"]), F32);

    let mut ground = plane_geometry(300.0, 300.0, 4, 4);
    ground.rotate_x(-PI / 2.0).translate(0.0, 1.0, 0.0);
    let landscape = Mesh::new(Rc::new(ground), MeshBasicNodeMaterial::new());
    landscape.borrow_mut().set_rotation(0.0, 0.0, 0.1);
    landscape.update_matrix_world(false);
    let bare = trees_geometry(&Object3D::new_node(), || 0.5);
    assert!(bare.has_attribute("color"), "even without trees");
    let trees = trees_geometry(&landscape, random(&expected["trees"]));
    assert_attributes("trees", &trees, &only_attributes(&expected["trees"]), F32);
}

fn assert_cubes(label: &str, cubes: &MarchingCubes, expected: &Value) {
    let floats = |array: &[f32]| array.iter().copied().map(f64::from).collect::<Vec<_>>();
    assert_close(label, floats(&cubes.field), &expected["field"], EXACT);
    assert_close(label, floats(&cubes.palette), &expected["palette"], EXACT);
    assert_eq!(cubes.count() as u64, expected["count"], "{label}: count");
    let node = cubes.node.borrow();
    let geometry = node.geometry().expect("a geometry");
    assert!(geometry
        .attributes()
        .all(|(_, a)| a.usage == Usage::DynamicDraw));
    let range = geometry.draw_range.get();
    let range = [range.start, range.count.expect("a count")].map(|n| n as f64);
    assert_close(label, range, &expected["drawRange"], EXACT);
    assert_attributes(label, geometry, &expected["attributes"], EXACT);
}

#[test]
fn marching_cubes_match_three_js() {
    let Some(expected) = reference("marchingCubes") else {
        return;
    };
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let mut cubes = MarchingCubes::new(14, material, true, true, 1000);
    cubes.add_ball(0.5, 0.55, 0.45, 1.2, 12.0, None);
    cubes.add_ball(0.3, 0.4, 0.6, 0.6, 12.0, Some(&Color::new(1.0, 0.0, 0.5)));
    cubes.add_ball(0.6, 0.6, 0.5, -0.2, 12.0, None);
    cubes.add_plane_x(2.0, 12.0);
    cubes.add_plane_y(2.0, 12.0);
    cubes.add_plane_z(1.0, 12.0);
    cubes.set_cell(5, 6, 7, 500.0);
    assert_eq!(cubes.get_cell(5, 6, 7), 500.0);
    cubes.update();
    assert_cubes("balls and planes", &cubes, &expected[0]);
    // Whoever shares the geometry, such as a `ShadowMesh`, sees each update.
    let shadow = ShadowMesh::new(&cubes.node).expect("a mesh");

    cubes.reset();
    cubes.isolation = 40.0;
    cubes.add_ball(0.5, 0.5, 0.5, 1.0, 10.0, None);
    cubes.blur(0.5);
    cubes.update();
    assert_cubes("blurred", &cubes, &expected[1]);
    cubes.init(16);
    cubes.update();
    assert_eq!(cubes.count(), 0);
    assert!(Rc::ptr_eq(
        shadow.node.borrow().geometry().expect("a geometry"),
        cubes.node.borrow().geometry().expect("a geometry"),
    ));

    let mut material = MeshBasicNodeMaterial::new();
    material.flat_shading = true;
    let mut flat = MarchingCubes::new(14, material, false, false, 20);
    flat.add_ball(0.5, 0.5, 0.5, 1.2, 12.0, None);
    flat.update();
    assert_cubes("flat, overflowing", &flat, &expected[2]);

    // Without `enable_colors`, a `color` attribute is the caller's own.
    let caller_colors = vec![7; 6];
    {
        let mut node = flat.node.borrow_mut();
        let mesh = node.mesh_mut().expect("a mesh");
        let geometry = Rc::get_mut(&mut mesh.geometry).expect("the only user");
        geometry.set_attribute(
            "color",
            BufferAttribute::uint8(caller_colors.clone(), 3, true),
        );
    }
    flat.init(14);
    flat.add_ball(0.5, 0.5, 0.5, 1.2, 12.0, None);
    flat.update();
    assert!(flat.count() > 0);
    let node = flat.node.borrow();
    let geometry = node.geometry().expect("a geometry");
    let color = geometry.get_attribute("color").expect("a color");
    assert_eq!(*color.data(), TypedArray::from(caller_colors));
}

#[test]
fn marching_cubes_respects_replaced_outputs_until_init() {
    const TRIANGLES: usize = 20;
    for (uvs, colors) in [(true, false), (false, true), (true, true)] {
        let mut cubes =
            MarchingCubes::new(14, MeshBasicNodeMaterial::new(), uvs, colors, TRIANGLES);
        let enabled = [("uv", 2, uvs), ("color", 3, colors)];
        let replacements = || enabled.into_iter().filter(|&(_, _, on)| on);
        {
            let mut node = cubes.node.borrow_mut();
            let geometry = Rc::get_mut(&mut node.mesh_mut().unwrap().geometry).unwrap();
            for (name, size, _) in replacements() {
                geometry.set_attribute(name, BufferAttribute::uint8(vec![7; size], size, true));
            }
        }
        let shadow = ShadowMesh::new(&cubes.node).unwrap();
        cubes.add_ball(0.5, 0.5, 0.5, 1.2, 12.0, None);
        cubes.update();
        assert!(cubes.count() > 0);
        for (name, size, _) in replacements() {
            let node = cubes.node.borrow();
            let attr = node.geometry().unwrap().get_attribute(name).unwrap();
            assert_eq!(*attr.data(), TypedArray::from(vec![7u8; size]));
            assert_eq!(attr.version(), 1);
        }
        cubes.init(14);
        for (name, size, _) in replacements() {
            let node = shadow.node.borrow();
            let attr = node.geometry().unwrap().get_attribute(name).unwrap();
            assert_eq!(attr.usage, Usage::DynamicDraw);
            assert_eq!(attr.item_size, size);
            assert_eq!(*attr.array(), vec![0.0; TRIANGLES * 3 * size]);
        }
    }
}

#[test]
fn marching_cubes_survives_copy_on_write_and_direct_replacement() {
    const TRIANGLES: usize = 1000;
    let mut cubes = MarchingCubes::new(14, MeshBasicNodeMaterial::new(), true, true, TRIANGLES);
    let shadow = ShadowMesh::new(&cubes.node).unwrap();
    {
        let mut node = cubes.node.borrow_mut();
        let geometry = Rc::make_mut(&mut node.mesh_mut().unwrap().geometry);
        *geometry.get_attribute_mut("uv").unwrap() = BufferAttribute::uint8(vec![7; 2], 2, true);
    }
    cubes.add_ball(0.5, 0.5, 0.5, 1.2, 12.0, None);
    cubes.update();
    assert!(cubes.count() > 0);
    {
        let node = cubes.node.borrow();
        let geometry = node.geometry().unwrap();
        assert_eq!(geometry.draw_range.get().count, Some(cubes.count()));
        assert_eq!(
            *geometry.uv().unwrap().data(),
            TypedArray::from(vec![7u8; 2])
        );
        assert!(!Rc::ptr_eq(
            geometry,
            shadow.node.borrow().geometry().unwrap()
        ));
    }
    cubes.init(14);
    let node = cubes.node.borrow();
    let geometry = node.geometry().unwrap();
    assert_eq!(geometry.uv().unwrap().array().len(), TRIANGLES * 3 * 2);
}

#[test]
fn marching_cubes_does_not_write_into_copied_arrays() {
    const TRIANGLES: usize = 1000;
    let mut cubes = MarchingCubes::new(14, MeshBasicNodeMaterial::new(), true, true, TRIANGLES);
    let colors = vec![7.0; TRIANGLES * 3 * 3];
    {
        let mut node = cubes.node.borrow_mut();
        let geometry = Rc::get_mut(&mut node.mesh_mut().unwrap().geometry).unwrap();
        geometry
            .get_attribute_mut("uv")
            .unwrap()
            .copy(&BufferAttribute::new(vec![7.0; 3], 3));
        geometry
            .get_attribute_mut("color")
            .unwrap()
            .copy(&BufferAttribute::new(colors.clone(), 3));
    }
    cubes.add_ball(0.5, 0.5, 0.5, 1.2, 12.0, None);
    cubes.update();
    {
        let node = cubes.node.borrow();
        let geometry = node.geometry().unwrap();
        assert_eq!(*geometry.uv().unwrap().array(), vec![7.0; 3]);
        assert_eq!(*geometry.get_attribute("color").unwrap().array(), colors);
    }
    cubes.init(14);
    let node = cubes.node.borrow();
    let geometry = node.geometry().unwrap();
    assert_eq!(geometry.uv().unwrap().item_size, 2);
    assert_eq!(geometry.uv().unwrap().count(), TRIANGLES * 3);
}
