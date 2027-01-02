//! `MarchingCubes`, `ShadowMesh` and `GroundedSkybox` against three.js, with
//! `tools/addons_objects_reference.mjs` as the oracle.

mod support;

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::LazyLock;

use serde_json::{json, Map, Value};
use support::oracle::{assert_near, assert_same, random_source, run};
use three_rs::addons::objects::{GroundedSkybox, MarchingCubes, ShadowMesh};
use three_rs::core::Index;
use three_rs::geometries::box_geometry_default;
use three_rs::materials::{MeshBasicNodeMaterial, StencilFunc, StencilOp};
use three_rs::math::{Color, Plane, Vector3, Vector4};
use three_rs::objects::Mesh;
use three_rs::textures::Texture;

static ORACLE: LazyLock<Value> = LazyLock::new(|| run("addons_objects_reference.mjs"));

/// One `f32` step, for what `sin` and `cos` of another libm went into.
const LIBM_TOLERANCE: f64 = f32::EPSILON as f64;

/// `surface( cubes )`.
fn surface(cubes: &MarchingCubes) -> Value {
    let object = cubes.node.borrow();
    let geometry = object.geometry().unwrap();
    let (index, index_bytes) = match geometry.index.as_ref().unwrap() {
        Index::U16(index) => (json!(index), 2),
        Index::U32(index) => (json!(index), 4),
    };
    assert_eq!(
        geometry.draw_range.count,
        Some(index.as_array().unwrap().len())
    );
    let vertices = index
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize + 1)
        .max()
        .unwrap_or(0);
    let arrays: Map<String, Value> = ["position", "normal", "uv", "color"]
        .into_iter()
        .filter_map(|name| {
            let attribute = geometry.get_attribute(name)?;
            let length = vertices * attribute.item_size;
            Some((name.into(), json!(attribute.array()[..length].to_vec())))
        })
        .collect();
    let radius = geometry.bounding_sphere.as_ref().unwrap().radius;
    json!({ "index": index, "indexBytes": index_bytes, "arrays": arrays, "radius": radius })
}

#[test]
fn marching_cubes_surfaces_match_three() {
    let material = MeshBasicNodeMaterial::new;
    let mut results = Vec::new();
    let mut record = |cubes: &mut MarchingCubes| {
        cubes.update();
        results.push(surface(cubes));
    };

    let mut cubes = MarchingCubes::new(20, material(), true, true, 30000);
    record(&mut cubes);
    let mut random = random_source(3);
    for i in 0..6 {
        let color = (i % 2 == 1).then(|| Color::new(random(), random(), random()));
        let (x, y, z) = (random(), random(), random());
        cubes.add_ball(x, y, z, 0.3 + random(), 12.0, color.as_ref());
    }
    record(&mut cubes);
    let red = Color::new(1.0, 0.0, 0.0);
    cubes.add_ball(0.5, 0.45, 0.55, -0.4, 12.0, Some(&red));
    cubes.add_ball(0.5, 0.5, 0.5, 0.0, 12.0, None);
    cubes.add_ball(0.5, 0.5, 0.5, 1.0, 0.0, None);
    cubes.add_ball(4.0, 4.0, 4.0, 0.5, 12.0, None);
    cubes.add_plane_x(2.0, 12.0);
    cubes.add_plane_y(3.0, 10.0);
    cubes.add_plane_z(1.0, 12.0);
    cubes.add_plane_z(-1.0, 12.0);
    record(&mut cubes);
    cubes.blur(0.4);
    record(&mut cubes);
    cubes.blur(1.0);
    cubes.isolation = 40.0;
    record(&mut cubes);
    let field = json!(cubes.field);
    cubes.reset();
    record(&mut cubes);

    cubes.init(24);
    for z in 0..24 {
        for y in 0..24 {
            for x in 0..24 {
                cubes.set_cell(x, y, z, (random() * 80.0) as f32);
            }
        }
    }
    record(&mut cubes);
    cubes.init(3);
    cubes.add_ball(0.5, 0.5, 0.5, 1.0, 1.0, None);
    record(&mut cubes);

    for count in [50, 1] {
        let mut small = MarchingCubes::new(16, material(), false, false, count);
        small.add_ball(0.5, 0.5, 0.5, 1.0, 12.0, None);
        record(&mut small);
    }

    let expected = &ORACLE["marchingCubes"];
    for (i, result) in results.iter().enumerate() {
        assert_same(result, &expected["results"][i], &format!("surface {i}"));
    }
    assert_eq!(results.len(), expected["results"].as_array().unwrap().len());
    assert_same(&field, &expected["field"], "field");
}

#[test]
fn shadow_mesh_matches_three() {
    let mesh = Mesh::new(
        Rc::new(box_geometry_default()),
        MeshBasicNodeMaterial::new(),
    );
    {
        let mut mesh = mesh.borrow_mut();
        mesh.position.set(1.0, 2.0, 3.0);
        mesh.set_rotation(0.0, FRAC_PI_2, 0.0);
        mesh.scale.set(2.0, 1.0, 1.0);
    }
    mesh.update_matrix_world(true);
    let shadow = ShadowMesh::new(&mesh).expect("the mesh has a geometry");
    shadow.update(
        &Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.25),
        &Vector4::new(4.0, 10.0, -2.0, 1.0),
    );

    let object = shadow.node.borrow();
    let material = object.material().unwrap();
    let actual = json!({
        "matrix": object.matrix.elements,
        "material": [
            material.opacity,
            material.transparent,
            material.depth_write,
            material.stencil_write,
            material.stencil_func == StencilFunc::Equal,
            material.stencil_ref,
            material.stencil_z_pass == StencilOp::Increment,
        ],
        "culled": object.frustum_culled,
        "autoUpdate": object.matrix_auto_update,
    });
    assert_same(&actual, &ORACLE["shadowMesh"], "shadowMesh");
}

#[test]
fn grounded_skybox_matches_three() {
    let map = Texture::new(2, 2, Some(vec![255; 16]));
    let skybox = GroundedSkybox::new(map, 15.0, 100.0, 16).expect("positive sizes");
    let object = skybox.borrow();
    let actual = json!({
        "position": object.geometry().unwrap().position().unwrap().array().to_vec(),
        "depthWrite": object.material().unwrap().depth_write,
    });
    assert_near(
        &actual,
        &ORACLE["groundedSkybox"],
        LIBM_TOLERANCE,
        "groundedSkybox",
    );
}
