//! `three.js/examples/jsm/geometries`, `GeometryUtils` and
//! `ConvexObjectBreaker` against three.js itself, run under Node by
//! `tools/addons_geometries_reference.mjs`. Each case repeats the script's, in
//! the same order.

mod support;

use std::f64::consts::PI;
use std::rc::Rc;

use serde_json::{json, Value};
use support::oracle::{
    assert_near, assert_same, geometry, optional, random_source, random_vector, run, vector,
};
use three_rs::addons::geometries::{
    convex_geometry, decal_geometry, loft_geometry, parametric_functions, parametric_geometry,
    parametric_geometry_default, LoftGeometryOptions,
};
use three_rs::addons::geometry_utils::{
    gosper, hilbert_2d, hilbert_2d_default, hilbert_3d_default,
};
use three_rs::addons::misc::{BreakableData, ConvexObjectBreaker};
use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, sphere_geometry};
use three_rs::math::{Euler, Plane, Vector3};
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

fn ring(n: usize, z: f64, radius: f64, sign: f64) -> Vec<Vector3> {
    (0..n)
        .map(|i| {
            let angle = sign * i as f64 / n as f64 * 2.0 * PI;
            Vector3::new(radius * angle.cos(), radius * angle.sin(), z)
        })
        .collect()
}

fn lofts() -> Value {
    let options = |closed, caps| {
        let mut options = LoftGeometryOptions::default();
        options.closed = closed;
        options.cap_start = caps;
        options.cap_end = caps;
        options
    };
    let loft = |sections: &[Vec<Vector3>], closed, caps| {
        geometry(&loft_geometry(sections, &options(closed, caps)))
    };
    let tube = [
        ring(6, 0.0, 1.0, 1.0),
        ring(6, 1.0, 0.5, 1.0),
        ring(6, 2.0, 1.5, 1.0),
    ];
    let reversed = [ring(5, 0.0, 1.0, -1.0), ring(5, 1.0, 2.0, -1.0)];
    let uneven = [ring(4, 0.0, 1.0, 1.0), ring(5, 1.0, 1.0, 1.0)];
    json!({
        "closed": loft(&tube, true, false),
        "open": loft(&tube, false, false),
        "capped": loft(&tube, true, true),
        "reversed": loft(&reversed, true, true),
        "openCapped": loft(&tube, false, true),
        "single": loft(&uneven[..1], true, false),
        "uneven": loft(&uneven, true, false),
    })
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

fn block(breaker: &ConvexObjectBreaker) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(box_geometry(3.0, 2.0, 4.0, 1, 1, 1)), None);
    mesh.borrow_mut().position = Vector3::new(1.0, 2.0, -1.0);
    breaker.prepare_breakable_object(
        &mesh,
        &BreakableData {
            mass: 10.0,
            velocity: Vector3::new(1.0, 0.0, 2.0),
            angular_velocity: Vector3::new(0.0, 3.0, 0.0),
            breakable: true,
        },
    );
    mesh
}

fn piece_state(mesh: &ObjectRef) -> Value {
    let data = BreakableData::of(mesh).expect("a piece is breakable");
    let mesh = mesh.borrow();
    let q = mesh.quaternion;
    json!({
        "quaternion": [q.x, q.y, q.z, q.w],
        "mass": data.mass,
        "velocity": data.velocity.to_array(),
        "angularVelocity": data.angular_velocity.to_array(),
        "breakable": data.breakable,
    })
}

fn piece(mesh: &ObjectRef) -> Value {
    let mut result = piece_state(mesh);
    let mesh = mesh.borrow();
    result["geometry"] = geometry(mesh.geometry().expect("a piece is a mesh"));
    result["position"] = json!(mesh.position.to_array());
    result
}

fn pieces() -> Value {
    let breaker = ConvexObjectBreaker::default();
    let cut = |normal, constant| {
        let mesh = block(&breaker);
        // Identical unit quaternion inputs avoid libm tie breaks in hull face order.
        mesh.borrow_mut().quaternion.set(0.2, 0.4, 0.4, 0.8);
        let plane = Plane::new(vector3(normal).normalized(), constant);
        let output = breaker.cut_by_plane(&mesh, &plane).unwrap();
        let count = output.object1.iter().chain(&output.object2).count();
        json!({
            "count": count,
            "object1": optional(output.object1.as_ref(), piece),
            "object2": optional(output.object2.as_ref(), piece),
        })
    };
    let impact = |random: &mut dyn FnMut() -> f64| {
        let debris = breaker.subdivide_by_impact(
            &block(&breaker),
            &Vector3::new(1.3, 3.0, -0.8),
            &Vector3::new(0.0, 1.0, 0.0),
            2,
            2,
            random,
        );
        debris.unwrap()
    };
    json!({
        "cuts": [
            cut([1.0, 0.0, 0.0], -1.0),
            cut([1.0; 3], -1.5),
            cut([0.0, 1.0, 0.0], 50.0),
        ],
        // A last-bit difference in sin/cos can flip a hull diagonal and change later cuts.
        // Compare full geometry for midpoint splits and per-piece state for random splits.
        "midpoint": impact(&mut || 0.5).iter().map(piece).collect::<Value>(),
        "impacts": (12..20).map(|seed| {
            impact(&mut random_source(seed)).iter().map(piece_state).collect::<Value>()
        }).collect::<Value>(),
    })
}

// Replay the vendor's planes on Rust meshes. No vendor vertices enter the cuts.
fn replay_impacts(traces: &Value) {
    let breaker = ConvexObjectBreaker::default();
    for (i, trace) in traces.as_array().unwrap().iter().enumerate() {
        let mut slots = vec![Some(block(&breaker))];
        for cut in trace["planes"].as_array().unwrap() {
            let parent = cut[0].as_u64().unwrap() as usize;
            let mesh = slots[parent].take().expect("cut a live piece");
            let coefficients: [String; 4] = serde_json::from_value(cut[1].clone()).unwrap();
            let [x, y, z, constant] = coefficients.map(|s| s.parse::<f64>().unwrap());
            let plane = Plane::new(Vector3::new(x, y, z), constant);
            let output = breaker.cut_by_plane(&mesh, &plane).unwrap();
            slots.extend([output.object1, output.object2]);
        }
        let leaves: Vec<usize> = serde_json::from_value(trace["leaves"].clone()).unwrap();
        let actual = leaves
            .into_iter()
            .map(|slot| piece(&slots[slot].take().expect("a final piece")))
            .collect::<Value>();
        assert!(slots.iter().all(Option::is_none));
        assert_same(&actual, &trace["pieces"], &format!("replay[{i}]"));
    }
}

#[test]
fn geometry_addons_match_three_js() {
    let Some(expected) = run("addons_geometries_reference.mjs") else {
        return;
    };
    let same = |actual: Value, key: &str| assert_same(&actual, &expected[key], key);
    same(convex(), "convex");
    same(decals(), "decals");
    same(lofts(), "lofts");
    // the normals divide differences of `sin` and `cos` by a step of 1e-5,
    // which magnifies the last bit where another libm rounds it differently
    assert_near(&parametric(), &expected["parametric"], 1e-9, "parametric");
    same(parametric_function_values(), "parametricFunctions");
    same(curves(), "curves");
    same(pieces(), "pieces");
    replay_impacts(&expected["replay"]);
}
