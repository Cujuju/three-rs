//! Port of `three.js/test/unit/src/objects/LOD.tests.js`, and `update()` and
//! `raycast()` against what three itself printed
//! (`tools/math_core_reference.mjs`).

use std::rc::Rc;

use serde_json::Value;
use three_rs::cameras::PerspectiveCamera;
use three_rs::core::{Object3D, ObjectRef, Raycaster};
use three_rs::geometries::box_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::Vector3;
use three_rs::objects::{Lod, Mesh};

fn object() -> ObjectRef {
    Object3D::default().into_node()
}

fn levels(lod: &ObjectRef) -> usize {
    lod.borrow().payload.lod().unwrap().levels().len()
}

fn object_for(lod: &ObjectRef, distance: f64) -> Option<ObjectRef> {
    let object = lod.borrow();
    object.payload.lod().unwrap().object_for_distance(distance)
}

#[test]
fn defaults() {
    let lod = Lod::new();
    assert_eq!(lod.borrow().object_type, "LOD");
    assert!(lod.borrow().payload.is_lod());
    assert_eq!(levels(&lod), 0);
    assert!(lod.borrow().payload.lod().unwrap().auto_update);
}

#[test]
fn copy() {
    let (lod1, lod2) = (Lod::new(), Lod::new());
    for distance in [5.0, 25.0, 50.0] {
        Lod::add_level(&lod1, &object(), distance, 0.0);
    }
    lod1.borrow_mut().payload.lod_mut().unwrap().auto_update = false;
    lod1.borrow_mut().position.x = 7.0;

    Lod::copy(&lod2, &lod1);

    assert!(!lod2.borrow().payload.lod().unwrap().auto_update);
    assert_eq!(levels(&lod2), 3);
    assert_eq!(lod2.children().len(), 3);
    assert_eq!(lod2.borrow().position.x, 7.0);
    let (original, copied) = (
        object_for(&lod1, 0.0).unwrap(),
        object_for(&lod2, 0.0).unwrap(),
    );
    assert!(
        !ObjectRef::ptr_eq(&original, &copied),
        "the levels are clones"
    );
    assert_eq!(levels(&lod1), 3, "the source keeps its levels");
}

#[test]
fn add_level() {
    let lod = Lod::new();
    let (high, mid, low) = (object(), object(), object());
    Lod::add_level(&lod, &high, 5.0, 0.0);
    Lod::add_level(&lod, &mid, 25.0, 0.05);
    Lod::add_level(&lod, &low, 50.0, 0.1);

    let node = lod.borrow();
    let levels = node.payload.lod().unwrap().levels();
    for (level, (object, distance, hysteresis)) in
        levels
            .iter()
            .zip([(&high, 5.0, 0.0), (&mid, 25.0, 0.05), (&low, 50.0, 0.1)])
    {
        assert!(ObjectRef::ptr_eq(&level.object, object));
        assert_eq!((level.distance, level.hysteresis), (distance, hysteresis));
    }
    assert_eq!(levels.len(), 3);
}

#[test]
fn remove_level() {
    let lod = Lod::new();
    let (high, low) = (object(), object());
    Lod::add_level(&lod, &high, 0.0, 0.0);
    Lod::add_level(&lod, &low, 50.0, 0.0);
    assert!(!Lod::remove_level(&lod, 25.0));
    assert!(Lod::remove_level(&lod, 50.0));
    assert_eq!((levels(&lod), lod.children().len()), (1, 1));
    assert!(low.parent().is_none());
    assert!(ObjectRef::ptr_eq(&object_for(&lod, 60.0).unwrap(), &high));
}

#[test]
fn get_object_for_distance() {
    let lod = Lod::new();
    let (high, mid, low) = (object(), object(), object());
    assert!(object_for(&lod, 5.0).is_none());

    Lod::add_level(&lod, &high, 5.0, 0.0);
    assert!(ObjectRef::ptr_eq(&object_for(&lod, 0.0).unwrap(), &high));
    assert!(ObjectRef::ptr_eq(&object_for(&lod, 10.0).unwrap(), &high));

    Lod::add_level(&lod, &mid, 25.0, 0.0);
    Lod::add_level(&lod, &low, 50.0, 0.0);
    for (distance, expected) in [
        (0.0, &high),
        (10.0, &high),
        (25.0, &mid),
        (50.0, &low),
        (60.0, &low),
    ] {
        assert!(
            ObjectRef::ptr_eq(&object_for(&lod, distance).unwrap(), expected),
            "{distance}"
        );
    }
}

#[test]
fn raycast_without_levels() {
    let raycaster = Raycaster::default();
    assert!(raycaster.intersect_object(&Lod::new(), true).is_empty());
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

/// The reference tool's node: three boxes added out of order at ( 1, 2, 3 ).
fn reference_lod() -> (ObjectRef, Value) {
    let text = include_str!("fixtures/math_core/three_r187dev.json");
    let mut fixture: Value = serde_json::from_str(text).unwrap();
    let lod = Lod::new();
    lod.borrow_mut().position = Vector3::new(1.0, 2.0, 3.0);
    for (name, size, distance, hysteresis) in [
        ("low", 1.0, 50.0, 0.1),
        ("high", 3.0, 0.0, 0.0),
        ("mid", 2.0, -20.0, 0.25),
    ] {
        let geometry = Rc::new(box_geometry(size, size, size, 1, 1, 1));
        let mesh = Mesh::new(geometry, MeshBasicNodeMaterial::new());
        mesh.borrow_mut().name = name.to_string();
        Lod::add_level(&lod, &mesh, distance, hysteresis);
    }
    lod.update_matrix_world(false);
    (lod, fixture["lod"].take())
}

#[test]
fn levels_sort_as_threes_do() {
    let (lod, expected) = reference_lod();
    let node = lod.borrow();
    let levels = node.payload.lod().unwrap().levels();
    let expected = expected["levels"].as_array().unwrap();
    assert_eq!(levels.len(), expected.len());
    for (level, expected) in levels.iter().zip(expected) {
        assert_eq!(
            level.object.borrow().name,
            expected["name"].as_str().unwrap()
        );
        assert_eq!(level.distance, number(&expected["distance"]));
        assert_eq!(level.hysteresis, number(&expected["hysteresis"]));
    }
}

/// The distance walked out and back in, with hysteresis and zoom.
#[test]
fn update_matches_three() {
    let (lod, expected) = reference_lod();
    let updates = expected["updates"].as_array().unwrap();
    assert_eq!(updates.len(), 12);
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0);
    for step in updates {
        camera.node.borrow_mut().position = Vector3::new(1.0, 2.0, 3.0 + number(&step["distance"]));
        camera.zoom = number(&step["zoom"]);
        camera.update_matrix_world();
        Lod::update(&lod, &camera);

        let node = lod.borrow();
        let state = node.payload.lod().unwrap();
        let visible: Vec<Value> = state
            .levels()
            .iter()
            .map(|level| Value::Bool(level.object.borrow().visible))
            .collect();
        assert_eq!(&Value::Array(visible), &step["visible"], "{step}");
        assert_eq!(
            state.current_level() as f64,
            number(&step["current"]),
            "{step}"
        );
    }
}

#[test]
fn raycast_matches_three() {
    let (lod, expected) = reference_lod();
    let raycasts = expected["raycasts"].as_array().unwrap();
    assert_eq!(raycasts.len(), 5);
    for case in raycasts {
        let origin = Vector3::new(1.0, 2.0, 3.0 + number(&case["distance"]));
        let direction = Vector3::new(0.0, 0.0, -1.0);
        let raycaster = Raycaster::new(origin, direction, 0.0, f64::INFINITY);
        for (key, recursive) in [("own", false), ("recursive", true)] {
            let hits = raycaster.intersect_object(&lod, recursive);
            let expected = case[key].as_array().unwrap();
            assert_eq!(hits.len(), expected.len(), "{key} {case}");
            for (hit, expected) in hits.iter().zip(expected) {
                assert_eq!(hit.object.borrow().name, expected["name"].as_str().unwrap());
                assert!((hit.distance - number(&expected["distance"])).abs() < 1e-12);
            }
        }
    }
}
