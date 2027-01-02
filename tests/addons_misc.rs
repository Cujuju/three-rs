//! Tests for `addons::misc`: `Gyroscope`, `RollerCoaster`, `ConvexObjectBreaker`.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use three_rs::addons::misc::{
    roller_coaster_geometry, roller_coaster_lifters_geometry, roller_coaster_shadow_geometry,
    sky_geometry, trees_geometry, BreakableData, ConvexObjectBreaker, Gyroscope,
};
use three_rs::core::{BufferGeometry, Object3D};
use three_rs::extras::Curve;
use three_rs::geometries::box_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Euler, Plane, Quaternion, Vector3};
use three_rs::objects::Mesh;

struct CircleTrack;

impl Curve for CircleTrack {
    type Point = Vector3;

    fn type_name(&self) -> &'static str {
        "CircleTrack"
    }

    fn get_point(&self, t: f64) -> Vector3 {
        let angle = t * std::f64::consts::TAU;
        Vector3::new(
            angle.cos() * 20.0,
            5.0 + (angle * 2.0).sin() * 4.0,
            angle.sin() * 20.0,
        )
    }
}

#[test]
fn gyroscope_keeps_local_orientation_under_rotated_parent() {
    let parent = Object3D::default().into_node();
    {
        let mut p = parent.borrow_mut();
        p.position.set(10.0, 2.0, -3.0);
        p.quaternion
            .set_from_euler(&Euler::new(0.0, FRAC_PI_2, 0.0));
        p.scale.set(2.0, 2.0, 2.0);
    }

    let gyro = Gyroscope::new();
    {
        let mut g = gyro.borrow_mut();
        g.position.set(1.0, 0.0, 0.0);
    }
    parent.add(&gyro);
    parent.update_matrix_world(true);

    let mut pos = Vector3::ZERO;
    let mut quat = Quaternion::default();
    let mut scale = Vector3::ZERO;
    gyro.borrow()
        .matrix_world
        .decompose(&mut pos, &mut quat, &mut scale);

    // Position and scale inherit from parent; orientation stays identity (gyro's local quaternion).
    assert!((pos.x - 10.0).abs() < 1e-6);
    assert!((pos.y - 2.0).abs() < 1e-6);
    assert!((pos.z - -5.0).abs() < 1e-6);
    assert!((quat.x).abs() < 1e-6 && (quat.y).abs() < 1e-6 && (quat.z).abs() < 1e-6);
    assert!((quat.w - 1.0).abs() < 1e-6);
    assert!((scale.x - 2.0).abs() < 1e-6);
}

#[test]
fn roller_coaster_geometries_build_non_empty_attributes() {
    let track = roller_coaster_geometry(&CircleTrack, 64);
    let lifters = roller_coaster_lifters_geometry(&CircleTrack, 32);
    let shadow = roller_coaster_shadow_geometry(&CircleTrack, 32);
    let mut seed = 0.25_f64;
    let mut rng = || {
        seed = (seed * 1.7 + 0.13).fract();
        seed
    };
    let sky = sky_geometry(&mut rng);

    for geom in [&track, &lifters, &shadow, &sky] {
        let pos = geom.get_attribute("position").expect("position attribute");
        assert!(pos.count() > 0);
        assert_eq!(pos.count() % 3, 0);
    }
    assert!(track.get_attribute("normal").is_some());
    assert!(track.get_attribute("color").is_some());
    assert!(lifters.get_attribute("normal").is_some());

    let ground = Mesh::new(
        Rc::new(box_geometry(500.0, 1.0, 500.0, 1, 1, 1)),
        Some(MeshBasicNodeMaterial::default()),
    );
    ground.update_matrix_world(true);
    let trees = trees_geometry(&ground, &mut rng);
    assert!(trees.get_attribute("position").unwrap().count() > 0);
}

#[test]
fn convex_object_breaker_cuts_and_subdivides_box() {
    let breaker = ConvexObjectBreaker::default();
    let mesh = Mesh::new(Rc::new(box_geometry(4.0, 4.0, 4.0, 1, 1, 1)), None);
    let data = BreakableData {
        mass: 10.0,
        velocity: Vector3::new(1.0, 0.0, 0.0),
        angular_velocity: Vector3::ZERO,
        breakable: true,
    };
    breaker.prepare_breakable_object(&mesh, &data);
    assert_eq!(BreakableData::of(&mesh), Some(data));

    let plane = Plane::new(Vector3::new(1.0, 0.0, 0.0), 0.0);
    let pieces = breaker.cut_by_plane(&mesh, &plane).expect("cut_by_plane");
    let obj1 = pieces.object1.expect("negative piece");
    let obj2 = pieces.object2.expect("positive piece");
    assert_eq!(BreakableData::of(&obj1).unwrap().mass, 5.0);
    assert_eq!(BreakableData::of(&obj2).unwrap().mass, 5.0);

    let mut seed = 0.37_f64;
    let mut rng = || {
        seed = (seed * 1.7 + 0.19).fract();
        seed
    };
    let debris = breaker
        .subdivide_by_impact(
            &mesh,
            &Vector3::new(0.0, 0.0, 2.0),
            &Vector3::new(0.0, 0.0, 1.0),
            1,
            1,
            &mut rng,
        )
        .expect("subdivide_by_impact");
    assert!(debris.len() >= 2);

    // Unprepared mesh returns InvalidGeometry error.
    let raw = Mesh::new(Rc::new(BufferGeometry::new()), None);
    assert!(breaker.cut_by_plane(&raw, &plane).is_err());
}
