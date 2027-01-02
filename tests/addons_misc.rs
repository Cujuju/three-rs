//! `Gyroscope`, `RollerCoaster` and `ConvexObjectBreaker` against three.js,
//! with `tools/addons_misc_reference.mjs` as the oracle.

mod support;

use std::f64::consts::TAU;
use std::rc::Rc;
use std::sync::LazyLock;

use serde_json::{json, Map, Value};
use support::oracle::{assert_near, optional, random_source, run};
use three_rs::addons::misc::{
    roller_coaster_geometry, roller_coaster_lifters_geometry, roller_coaster_shadow_geometry,
    sky_geometry, trees_geometry, BreakableData, ConvexObjectBreaker, Gyroscope,
};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::extras::Curve;
use three_rs::geometries::box_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Plane, Vector3};
use three_rs::objects::{Group, Mesh};

static ORACLE: LazyLock<Value> = LazyLock::new(|| run("addons_misc_reference.mjs"));

/// `sin`, `cos` and `atan2` of another libm, on coordinates up to 400.
const LIBM_TOLERANCE: f64 = 1e-6;

struct Track;

impl Curve for Track {
    type Point = Vector3;

    fn type_name(&self) -> &'static str {
        "Track"
    }

    fn get_point(&self, t: f64) -> Vector3 {
        let angle = t * TAU;
        Vector3::new(
            angle.cos() * 20.0,
            8.0 + (angle * 2.0).sin() * 4.0,
            angle.sin() * 30.0,
        )
    }
}

fn arrays(geometry: &BufferGeometry) -> Map<String, Value> {
    geometry
        .attributes()
        .map(|(name, attribute)| (name.to_string(), json!(attribute.array().to_vec())))
        .collect()
}

fn piece(object: &ObjectRef) -> Value {
    let data = BreakableData::of(object).expect("a piece is prepared");
    let object = object.borrow();
    let mut piece = arrays(object.geometry().unwrap());
    let q = object.quaternion;
    piece.insert("at".into(), json!(object.position.to_array()));
    piece.insert("quaternion".into(), json!([q.x, q.y, q.z, q.w]));
    piece.insert("mass".into(), json!(data.mass));
    piece.insert("velocity".into(), json!(data.velocity.to_array()));
    piece.insert(
        "angularVelocity".into(),
        json!(data.angular_velocity.to_array()),
    );
    piece.insert("breakable".into(), json!(data.breakable));
    Value::Object(piece)
}

#[test]
fn a_gyroscope_keeps_its_orientation_as_in_three() {
    let parent = Group::new();
    {
        let mut parent = parent.borrow_mut();
        parent.position.set(10.0, 2.0, -3.0);
        parent.set_rotation(0.25, 0.5, 0.75);
        parent.scale.set(2.0, 2.0, 2.0);
    }
    let gyroscope = Gyroscope::new();
    gyroscope.borrow_mut().position.set(1.0, 2.0, 3.0);
    gyroscope.borrow_mut().set_rotation(0.5, 0.0, 0.0);
    parent.add(&gyroscope);
    let child = Group::new();
    child.borrow_mut().position.set(0.0, 1.0, 0.0);
    gyroscope.add(&child);

    let worlds = || [&gyroscope, &child].map(|object| object.borrow().matrix_world.elements);
    parent.update_matrix_world(false);
    let first = worlds();
    parent.borrow_mut().set_rotation(0.0, 1.0, 0.0);
    parent.update_matrix_world(false);
    assert_near(
        &json!([first, worlds()]),
        &ORACLE["gyroscope"],
        LIBM_TOLERANCE,
        "gyroscope",
    );
}

/// One test, as the oracle draws all its random numbers from one sequence.
#[test]
fn roller_coasters_and_broken_objects_match_three() {
    let mut random = random_source(5);

    let ground = Mesh::new(
        Rc::new(box_geometry(300.0, 1.0, 300.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    ground.update_matrix_world(true);
    let actual = json!({
        "track": arrays(&roller_coaster_geometry(&Track, 40)),
        "lifters": arrays(&roller_coaster_lifters_geometry(&Track, 20)),
        "shadow": arrays(&roller_coaster_shadow_geometry(&Track, 20)),
        "sky": arrays(&sky_geometry(&mut random)),
        "trees": arrays(&trees_geometry(&ground, &mut random)),
    });
    assert_near(
        &actual,
        &ORACLE["rollerCoaster"],
        LIBM_TOLERANCE,
        "rollerCoaster",
    );

    let mesh = Mesh::new(
        Rc::new(box_geometry(4.0, 3.0, 2.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    mesh.borrow_mut().position.set(1.0, 2.0, 3.0);
    mesh.borrow_mut().set_rotation(0.0, 0.5, 0.0);
    let breaker = ConvexObjectBreaker::default();
    breaker.prepare_breakable_object(
        &mesh,
        &BreakableData {
            mass: 10.0,
            velocity: Vector3::new(1.0, 2.0, 3.0),
            angular_velocity: Vector3::new(4.0, 5.0, 6.0),
            breakable: true,
        },
    );
    let mut normal = Vector3::new(1.0, 0.5, 0.0);
    let cut = Plane::new(*normal.normalize(), -2.0);
    let cut = breaker.cut_by_plane(&mesh, &cut).unwrap();
    let missed = Plane::new(Vector3::new(1.0, 0.0, 0.0), 50.0);
    let missed = breaker.cut_by_plane(&mesh, &missed).unwrap();
    let debris = breaker
        .subdivide_by_impact(
            &mesh,
            &Vector3::new(1.0, 2.0, 4.0),
            &Vector3::new(0.0, 0.0, 1.0),
            2,
            2,
            &mut random,
        )
        .unwrap();
    let pieces =
        |pieces: [Option<ObjectRef>; 2]| pieces.map(|object| optional(object.as_ref(), piece));
    let actual = json!({
        "cut": pieces([cut.object1, cut.object2]),
        "missed": pieces([missed.object1, missed.object2]),
        "debris": debris.iter().map(piece).collect::<Vec<_>>(),
    });
    assert_near(&actual, &ORACLE["breaker"], LIBM_TOLERANCE, "breaker");
}

#[test]
fn an_unprepared_object_cannot_be_cut() {
    let mesh = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), None);
    let plane = Plane::new(Vector3::new(1.0, 0.0, 0.0), 0.0);
    assert!(ConvexObjectBreaker::default()
        .cut_by_plane(&mesh, &plane)
        .is_err());
}
