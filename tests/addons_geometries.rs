//! `three.js/examples/jsm/geometries` and `GeometryUtils` against three.js
//! itself, run under Node by `tools/addons_geometries_reference.mjs`. Each case repeats the script's,
//! in the same order.

mod support;

use std::rc::Rc;

use serde_json::{json, Value};
use support::oracle::{
    assert_near, assert_same, geometry, random_source, random_vector, run, vector,
};
use three_rs::addons::geometries::{
    convex_geometry, decal_geometry, parametric_functions, parametric_geometry,
    parametric_geometry_default,
};
use three_rs::addons::geometry_utils::{
    gosper, hilbert_2d, hilbert_2d_default, hilbert_3d_default,
};
use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, sphere_geometry};
use three_rs::math::{Euler, Vector3};
use three_rs::objects::Mesh;

fn euler([x, y, z]: [f64; 3]) -> Euler {
    Euler::new(x, y, z)
}

fn vector3([x, y, z]: [f64; 3]) -> Vector3 {
    Vector3::new(x, y, z)
}

fn convex() -> Value {
    let random = &mut random_source(11);
    [4, 20, 100]
        .map(|n| {
            let points: Vec<Vector3> = (0..n).map(|_| random_vector(random, 2.0)).collect();
            geometry(&convex_geometry(&points))
        })
        .into_iter()
        .collect()
}

fn decals() -> Value {
    let sphere = Mesh::new(Rc::new(sphere_geometry(1.0, 16, 12)), None);
    {
        let mut sphere = sphere.borrow_mut();
        sphere.position = vector3([0.5, 0.0, -0.25]);
        sphere.set_rotation(0.3, 0.2, 0.1);
        sphere.scale = vector3([1.0, 2.0, 1.0]);
    }
    let mut bare = box_geometry(2.0, 2.0, 2.0, 2, 2, 2).to_non_indexed();
    bare.delete_attribute("normal");
    let bare = Mesh::new(Rc::new(bare), None);
    for mesh in [&sphere, &bare] {
        mesh.update_matrix_world(false);
    }

    let at = |mesh: &ObjectRef, position, rotation, size| {
        geometry(&decal_geometry(
            mesh,
            &vector3(position),
            &euler(rotation),
            &vector3(size),
        ))
    };
    json!([
        at(&sphere, [1.5, 0.0, 0.0], [0.0, 1.2, 0.4], [0.8, 0.6, 1.0]),
        at(&sphere, [0.5, 0.0, 0.0], [0.0; 3], [10.0; 3]),
        at(&bare, [0.0, 1.0, 0.0], [-1.5, 0.0, 0.3], [1.0, 1.5, 0.5]),
        at(&bare, [9.0; 3], [0.0; 3], [1.0; 3]),
    ])
}

const FUNCTIONS: [fn(f64, f64) -> Vector3; 4] = [
    parametric_functions::klein,
    parametric_functions::plane,
    parametric_functions::mobius,
    parametric_functions::mobius3d,
];

fn parametric() -> Value {
    std::iter::once(geometry(&parametric_geometry_default()))
        .chain(FUNCTIONS.map(|f| geometry(&parametric_geometry(f, 7, 5))))
        .collect()
}

fn parametric_function_values() -> Value {
    let values = |f: fn(f64, f64) -> Vector3| -> Value {
        (0..36)
            .map(|i| vector(&f((i % 6) as f64 / 5.0, (i / 6) as f64 / 5.0)))
            .collect()
    };
    FUNCTIONS.map(values).into_iter().collect()
}

fn curves() -> Value {
    let vectors = |points: Vec<Vector3>| -> Value { points.iter().map(vector).collect() };
    let center = Vector3::new(1.0, 2.0, 3.0);
    let gosper: Vec<f64> = gosper(2.5).iter().flat_map(Vector3::to_array).collect();
    json!({
        "hilbert2D": vectors(hilbert_2d_default(Vector3::default(), 10.0, 1)),
        "hilbert2DDeep": vectors(hilbert_2d(center, 5.0, 3, [1, 2, 3, 0])),
        "hilbert3D": vectors(hilbert_3d_default(center, 5.0, 2)),
        "gosper": gosper,
    })
}

#[test]
fn geometry_addons_match_three_js() {
    let expected = run("addons_geometries_reference.mjs");
    let same = |actual: Value, key: &str| assert_same(&actual, &expected[key], key);
    same(convex(), "convex");
    same(decals(), "decals");
    // the normals divide differences of `sin` and `cos` by a step of 1e-5,
    // which magnifies the last bit where another libm rounds it differently
    assert_near(&parametric(), &expected["parametric"], 1e-9, "parametric");
    same(parametric_function_values(), "parametricFunctions");
    same(curves(), "curves");
}
