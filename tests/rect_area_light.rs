//! `RectAreaLight`'s data against three.js itself: `RectAreaLightTexturesLib`'s
//! tables, the light's power and `RectAreaLightHelper`, all computed live by
//! `tools/rect_area_light_reference.mjs` from the pinned checkout. A missing
//! `node` or checkout fails the test. The shading is gated against dumped
//! WGSL in `tests/nodes_display_wgsl.rs`.

use std::process::Command;

use serde_json::Value;
use three_rs::addons::helpers::RectAreaLightHelper;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::materials::Side;
use three_rs::testing::three_js_dir;
use three_rs::textures::{MinFilter, Texture, TextureFilter};
use three_rs::{Color, Group, ObjectRef, RectAreaLight, Scene, Vector3};

fn reference() -> Value {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tools/rect_area_light_reference.mjs"
    );
    let output = Command::new("node")
        .arg(script)
        .arg(three_js_dir())
        .output()
        .unwrap_or_else(|error| panic!("the rect area light gate needs node on PATH: {error}"));
    assert!(
        output.status.success(),
        "{script} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("the reference script prints JSON")
}

fn close(name: &str, ours: &[f64], three: &Value) {
    let three: Vec<f64> = three
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(ours.len(), three.len(), "{name}");
    for (a, b) in ours.iter().zip(&three) {
        assert!((a - b).abs() < 1e-9, "{name}: {ours:?} is not {three:?}");
    }
}

#[test]
fn the_ltc_tables_are_three_s() {
    let reference = reference();
    let ltc = RectAreaLightTexturesLib::init();
    let check = |name: &str, texture: &Texture, format: wgpu::TextureFormat| {
        let three = &reference["tables"][name];
        assert_eq!(texture.format(), format, "{name}");
        let inner = texture.borrow();
        assert_eq!(three["width"], inner.width, "{name}");
        assert_eq!(three["height"], inner.height, "{name}");
        assert_eq!(three["minNearest"], inner.min_filter == MinFilter::Nearest);
        assert_eq!(
            three["magLinear"],
            inner.mag_filter == TextureFilter::Linear
        );
        assert!(!inner.flip_y && !inner.generate_mipmaps, "{name}");
        let hex: String = inner
            .data
            .as_ref()
            .unwrap()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert!(
            three["bytes"] == hex,
            "{name} differs; run tools/ltc_tables.mjs"
        );
    };
    check("LTC_HALF_1", &ltc.half_1, wgpu::TextureFormat::Rgba16Float);
    check("LTC_HALF_2", &ltc.half_2, wgpu::TextureFormat::Rgba16Float);
    check(
        "LTC_FLOAT_1",
        &ltc.float_1,
        wgpu::TextureFormat::Rgba32Float,
    );
    check(
        "LTC_FLOAT_2",
        &ltc.float_2,
        wgpu::TextureFormat::Rgba32Float,
    );
}

/// `helper()` of the script.
fn scenario(intensity: f64, color: Option<Color>) -> (ObjectRef, RectAreaLightHelper, Scene) {
    let parent = Group::new();
    {
        let mut parent = parent.borrow_mut();
        parent.position.set(1.0, 2.0, 3.0);
        parent.set_rotation(0.3, -0.7, 0.2);
        parent.scale.set(2.0, 2.0, 2.0);
    }
    let light = RectAreaLight::new(Color::from_hex(0x4080ff), intensity, 4.0, 10.0);
    light.borrow_mut().position.set(-5.0, 6.0, 5.0);
    light.look_at(&Vector3::new(0.0, 0.0, 0.0));
    parent.add(&light);
    let helper = RectAreaLightHelper::new(&light, color);
    let scene = Scene::new();
    scene.add(&parent);
    scene.add(&helper.node);
    (light, helper, scene)
}

#[test]
fn the_helper_is_three_s() {
    let reference = reference();
    for (name, intensity, color) in [
        ("bright", 5.0, None),
        ("dim", 0.5, None),
        ("own", 5.0, Some(Color::from_hex(0xff8000))),
    ] {
        let three = &reference["helpers"][name];
        let (light, helper, scene) = scenario(intensity, color);
        // The scene's own update must leave the pose alone.
        scene.node.update_matrix_world(false);

        let power = light.borrow().light().unwrap().power();
        close(name, &[power], &Value::Array(vec![three["power"].clone()]));

        let line = helper.node.borrow();
        let panel = line.children[0].borrow();
        for (object, part) in [(&*line, "line"), (&*panel, "panel")] {
            let label = format!("{name} {part}");
            let geometry = object.geometry().unwrap();
            let positions: Vec<f64> = geometry
                .get_attribute("position")
                .unwrap()
                .array()
                .iter()
                .map(|&v| f64::from(v))
                .collect();
            close(&label, &positions, &three[part]);
            close(
                &label,
                &object.matrix_world.elements,
                &three[format!("{part}Matrix")],
            );
            let material = object.material().unwrap();
            let c = material.color;
            close(&label, &[c.r, c.g, c.b], &three[format!("{part}Color")]);
            assert_eq!(three[format!("{part}Fog")], material.fog, "{label}");
        }
        assert_eq!(
            three["panelBack"],
            panel.material().unwrap().side == Side::Back
        );
    }
}

/// The light's setters round-trip its power through its area.
#[test]
fn power_is_intensity_times_area_times_pi() {
    let light = RectAreaLight::new(Color::new(1.0, 1.0, 1.0), 1.0, 2.0, 3.0);
    let mut light = light.borrow_mut();
    let light = light.light_mut().unwrap();
    light.set_power(12.0 * std::f64::consts::PI);
    assert!((light.light.intensity - 2.0).abs() < 1e-12);
}
