//! `SunLight` and the cascades of its `SunLightShadow`, against three.js r188.
//!
//! `tools/sun_light_reference.mjs` runs three's own
//! `SunLightShadow.updateMatrices()` under node on the inputs below; its output
//! is committed as `tests/fixtures/sun_light/three_r188.json`.

use serde_json::Value;
use three_rs::addons::lights::SunLight;
use three_rs::cameras::{OrthographicCamera, PerspectiveCamera, RenderCamera};
use three_rs::lights::{LightKind, LightShadow, ShadowCamera};
use three_rs::math::{Color, Matrix4, Vector2, Vector3};

fn scenario(name: &str) -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/sun_light/three_r188.json"
    );
    let text = std::fs::read_to_string(path).expect("the sun light fixture");
    let value: Value = serde_json::from_str(&text).expect("the fixture is JSON");
    assert_eq!(value["revision"], "188", "the fixture's three.js revision");
    let found = value["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|scenario| scenario["name"] == name)
        .unwrap_or_else(|| panic!("no scenario {name}"));
    found["steps"].as_array().unwrap().clone()
}

/// To a relative 1e-9: the port and three round the same doubles through
/// different `pow`s and inversions, and the light's distance multiplies it.
#[track_caller]
fn assert_close(actual: &[f64], expected: &Value, what: &str) {
    let expected: Vec<f64> = expected
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(actual.len(), expected.len(), "{what}: length");
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert!(
            (a - e).abs() <= 1e-9 * e.abs().max(1.0),
            "{what}[{i}]: port {a:e}, three {e:e}"
        );
    }
}

#[track_caller]
fn check(shadow: &LightShadow, step: &Value, what: &str) {
    let cascades = shadow.cascades.as_ref().expect("a sun shadow");
    for i in 0..2 {
        let expected = &step[i];
        let what = format!("{what}, cascade {i}");
        let v = cascades.viewport(i);
        assert_close(
            &[v.x, v.y, v.z, v.w],
            &expected["viewport"],
            &format!("{what}, viewport"),
        );
        let d = cascades.cascade_data(i);
        assert_close(
            &[d.x, d.y, d.z, d.w],
            &expected["data"],
            &format!("{what}, data"),
        );
        let c = cascades.camera(i);
        assert_close(
            &[c.left, c.right, c.top, c.bottom, c.near, c.far],
            &expected["planes"],
            &format!("{what}, planes"),
        );
        let matrix = |m: &Matrix4| m.elements.to_vec();
        assert_close(
            &matrix(&c.object.matrix_world),
            &expected["matrixWorld"],
            &format!("{what}, matrixWorld"),
        );
        assert_close(
            &matrix(&c.projection_matrix),
            &expected["projection"],
            &format!("{what}, projection"),
        );
        assert_close(
            &matrix(cascades.matrix(i)),
            &expected["matrix"],
            &format!("{what}, matrix"),
        );
    }
}

#[test]
fn a_sun_light_starts_as_three_builds_it() {
    let light = SunLight::new(Color::new(1.0, 0.5, 0.25), 2.0);
    let object = light.borrow();
    assert_eq!(object.object_type, "SunLight");
    assert_eq!(
        (object.position.x, object.position.y, object.position.z),
        (0.0, 1.0, 0.0)
    );
    let light = object.light().unwrap();
    assert_eq!(light.kind, LightKind::Sun);
    assert!(light.target.is_none());
    let shadow = light.shadow.as_ref().unwrap();
    assert!(shadow.cascades.is_some());
    assert_eq!((shadow.map_size.x, shadow.map_size.y), (1024.0, 1024.0));
    assert_eq!((shadow.camera.near(), shadow.camera.far()), (0.5, 500.0));
    assert!(matches!(shadow.camera, ShadowCamera::Orthographic(_)));
}

#[test]
fn the_cascades_follow_a_moving_perspective_camera() {
    let mut shadow = LightShadow::sun();
    shadow.map_size = Vector2::new(2048.0, 2048.0);
    shadow.camera.set_far(10000.0);
    let mut camera = PerspectiveCamera::new(60.0, 1.6, 100.0, 10000.0);
    for (t, step) in [0.0_f64, 1.5, 7.0].iter().zip(scenario("instancing_morph")) {
        camera.node.borrow_mut().position.set(
            (t / 10.0).sin() * 3000.0,
            1500.0 + 1000.0 * (t / 5.0).cos(),
            (t / 10.0).cos() * 3000.0,
        );
        camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
        camera.update_matrix_world();
        shadow.update_sun_matrices(Vector3::new(200.0, 1000.0, 50.0), &camera);
        check(&shadow, &step, &format!("t = {t}"));
    }
}

#[test]
fn an_overhead_sun_with_a_wide_filter_and_an_oblong_map() {
    let mut shadow = LightShadow::sun();
    shadow.map_size = Vector2::new(512.0, 256.0);
    shadow.radius = 4.5;
    shadow.camera.set_near(2.0);
    let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 2000.0);
    camera.node.borrow_mut().position.set(3.0, 4.0, 5.0);
    camera.look_at(&Vector3::new(-1.0, 0.0, 2.0));
    camera.update_matrix_world();
    shadow.update_sun_matrices(Vector3::new(0.0, 1.0, 0.0), &camera);
    check(&shadow, &scenario("overhead")[0], "overhead");
}

#[test]
fn an_orthographic_view_from_a_zero_near_plane() {
    let mut shadow = LightShadow::sun();
    let mut camera = OrthographicCamera::new(-8.0, 8.0, 5.0, -5.0, 0.0, 60.0);
    camera.object.position.set(10.0, 6.0, -4.0);
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));
    RenderCamera::update_matrix_world(&mut camera);
    shadow.update_sun_matrices(Vector3::new(-3.0, 2.0, 1.0), &camera);
    check(&shadow, &scenario("orthographic")[0], "orthographic");
}
