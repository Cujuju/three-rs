//! Grades [`three_rs::addons::renderers::Css2DRenderer`] and
//! [`three_rs::addons::renderers::Css2DObject`] against three.js' own
//! `examples/jsm/renderers/CSS2DRenderer.js` run under node with a stubbed
//! `document`.
//!
//! `tools/css2d_renderer_reference.mjs` runs the JS classes through nine
//! scenarios (nested/rotated parents, hidden ancestors, layers, frustum
//! near/behind/far bounds, equal distances & `renderOrder`, `sortObjects =
//! false`, `OrthographicCamera`, and `matrixWorldAutoUpdate` + parented
//! cameras) plus a label lifecycle trace and writes the parsed DOM style outputs to
//! `tests/fixtures/css2d_renderer.json`. This test replays the identical
//! scenes in Rust under both `CoordinateSystem::WebGpu` (the `three-rs`
//! default) and `CoordinateSystem::WebGl`, asserting every position,
//! visibility, center, rotation, `z_index` and draw order matches.

#[path = "addons_css2d_renderer/lifecycle.rs"]
mod lifecycle;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::renderers::{Css2DLabel, Css2DObject, Css2DRenderer};
use three_rs::cameras::{ArrayCamera, OrthographicCamera, PerspectiveCamera};
use three_rs::core::{ObjectRef, Raycaster};
use three_rs::math::{CoordinateSystem, Vector2, Vector3};
use three_rs::objects::{Group, Scene};

/// Both sides are f64 doing the same matrix and projection math; slack is for
/// floating-point reassociation and JSON round-trip.
const TOLERANCE: f64 = 1e-9;

const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 600.0;

const SCRIPT: &str = "tools/css2d_renderer_reference.mjs";
const FIXTURE: &str = "tests/fixtures/css2d_renderer.json";

#[derive(Debug)]
struct ExpectedLabel {
    name: String,
    visible: bool,
    position: Option<[f64; 2]>,
    center: [f64; 2],
    rotation_2d: f64,
    z_index: Option<usize>,
}

impl ExpectedLabel {
    fn from_json(value: &serde_json::Value) -> Self {
        let pair = |key: &str| -> [f64; 2] {
            let arr = value[key]
                .as_array()
                .unwrap_or_else(|| panic!("expected array `{key}`"));
            [
                arr[0].as_f64().expect("numeric"),
                arr[1].as_f64().expect("numeric"),
            ]
        };
        let position = if value["position"].is_null() {
            None
        } else {
            Some(pair("position"))
        };
        Self {
            name: value["name"].as_str().expect("label name").to_string(),
            visible: value["visible"].as_bool().expect("visible bool"),
            position,
            center: pair("center"),
            rotation_2d: value["rotation_2d"].as_f64().expect("rotation_2d"),
            z_index: value["z_index"].as_u64().map(|n| n as usize),
        }
    }
}

fn make_label(name: &str, x: f64, y: f64, z: f64) -> ObjectRef {
    let label = Css2DObject::new();
    {
        let mut obj = label.borrow_mut();
        obj.name = name.to_string();
        obj.position.set(x, y, z);
    }
    label
}

fn make_renderer(width: f64, height: f64) -> Css2DRenderer {
    let mut renderer = Css2DRenderer::new();
    renderer.set_size(width, height);
    renderer
}

fn perspective_camera(
    fov: f64,
    aspect: f64,
    near: f64,
    far: f64,
    cs: CoordinateSystem,
) -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(fov, aspect, near, far);
    camera.coordinate_system = cs;
    camera.update_projection_matrix();
    camera
}

fn perspective_hierarchy(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let root_label = make_label("root", 0.0, 0.0, 0.0);
    scene.add(&root_label);

    let parent = Group::new();
    {
        let mut o = parent.borrow_mut();
        o.position.set(1.5, -0.5, -2.0);
        o.set_rotation(0.3, 0.8, -0.25);
        o.scale.set(1.5, 0.75, 2.0);
    }
    scene.add(&parent);

    let child = Group::new();
    {
        let mut o = child.borrow_mut();
        o.position.set(-1.0, 2.0, 0.5);
        o.set_rotation(-0.5, 0.4, 1.1);
    }
    parent.add(&child);

    let nested = make_label("nested", 0.4, -0.6, 0.8);
    {
        let mut o = nested.borrow_mut();
        let css = o.css2d_object_mut().unwrap();
        css.center.set(0.0, 1.0);
        css.rotation_2d = 0.45;
    }
    child.add(&nested);

    let grand_child = make_label("grandchild_of_label", 0.5, 0.25, -0.3);
    {
        let mut o = grand_child.borrow_mut();
        let css = o.css2d_object_mut().unwrap();
        css.center.set(1.0, 0.25);
        css.rotation_2d = -1.2;
    }
    nested.add(&grand_child);

    let offscreen_lateral = make_label("offscreen_lateral", 25.0, 0.0, 0.0);
    offscreen_lateral
        .borrow_mut()
        .css2d_object_mut()
        .unwrap()
        .center
        .set(0.0, 0.0);
    scene.add(&offscreen_lateral);

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.5, 100.0, cs);
    camera.node.borrow_mut().position.set(2.0, 3.0, 8.0);
    camera.look_at(&Vector3::new(0.5, 0.0, -1.0));

    let renderer = make_renderer(WIDTH, HEIGHT);
    vec![renderer.render(&scene, &mut camera)]
}

fn hidden_ancestors(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let visible_label = make_label("visible", 0.0, 0.0, 0.0);
    scene.add(&visible_label);

    let self_hidden = make_label("self_hidden", 1.0, 0.0, 0.0);
    self_hidden.borrow_mut().visible = false;
    scene.add(&self_hidden);

    let hidden_group = Group::new();
    {
        let mut o = hidden_group.borrow_mut();
        o.position.set(-1.0, 0.0, 0.0);
        o.visible = false;
    }
    scene.add(&hidden_group);

    let child_of_hidden = make_label("child_of_hidden", 0.0, 1.0, 0.0);
    hidden_group.add(&child_of_hidden);

    let deep_group = Group::new();
    hidden_group.add(&deep_group);
    let deep_child = make_label("deep_child_of_hidden", 0.0, -1.0, 0.0);
    deep_group.add(&deep_child);

    let toggle_group = Group::new();
    toggle_group.borrow_mut().position.set(0.0, 1.5, -1.0);
    scene.add(&toggle_group);
    let toggle_label = make_label("toggled", 0.2, 0.3, 0.0);
    toggle_group.add(&toggle_label);

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.1, 100.0, cs);
    camera.node.borrow_mut().position.set(0.0, 0.0, 6.0);

    let renderer = make_renderer(WIDTH, HEIGHT);
    let frame1 = renderer.render(&scene, &mut camera);

    toggle_group.borrow_mut().visible = false;
    let frame2 = renderer.render(&scene, &mut camera);

    vec![frame1, frame2]
}

fn layers(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let layer0 = make_label("layer0", -1.0, 0.0, 0.0);
    scene.add(&layer0);

    let layer1 = make_label("layer1", 0.0, 0.0, 0.0);
    layer1.borrow_mut().layers.set(1);
    scene.add(&layer1);

    let layer0_under_layer1 = make_label("layer0_under_layer1", 0.5, 0.5, 0.0);
    layer1.add(&layer0_under_layer1);

    let layer2 = make_label("layer2", 1.0, 0.0, 0.0);
    layer2.borrow_mut().layers.set(2);
    scene.add(&layer2);

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.1, 100.0, cs);
    camera.node.borrow_mut().position.set(0.0, 0.0, 6.0);
    camera.node.borrow_mut().layers.enable(2);

    let renderer = make_renderer(WIDTH, HEIGHT);
    vec![renderer.render(&scene, &mut camera)]
}

fn frustum_bounds(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let in_near = make_label("in_near", -1.0, 0.0, 7.5);
    let in_mid = make_label("in_mid", 0.0, 0.0, 0.0);
    let in_far = make_label("in_far", 1.0, 0.0, -9.5);
    let closer_than_near = make_label("closer_than_near", 0.0, 0.5, 8.8);
    let at_camera = make_label("at_camera", 0.0, 0.0, 10.0);
    let behind_camera = make_label("behind_camera", 0.0, 0.0, 15.0);
    let beyond_far = make_label("beyond_far", 0.0, 0.0, -15.0);

    let child_of_behind = make_label("child_of_behind", 0.5, -0.5, -15.0);
    behind_camera.add(&child_of_behind);

    for l in [
        &in_near,
        &in_mid,
        &in_far,
        &closer_than_near,
        &at_camera,
        &behind_camera,
        &beyond_far,
    ] {
        scene.add(l);
    }

    let mut camera = perspective_camera(60.0, WIDTH / HEIGHT, 2.0, 20.0, cs);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    let renderer = make_renderer(WIDTH, HEIGHT);
    vec![renderer.render(&scene, &mut camera)]
}

fn ordering(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let eq_first = make_label("eq_first", 0.0, 0.0, 0.0);
    let eq_second = make_label("eq_second", 0.0, 0.0, 0.0);
    let sphere_a = make_label("sphere_a", 3.0, 4.0, 5.0);
    let sphere_b = make_label("sphere_b", 0.0, 5.0, 5.0);
    let near_label = make_label("near", 0.0, 0.0, 6.0);

    let far_high_order = make_label("far_high_order", 0.0, 0.0, -5.0);
    far_high_order.borrow_mut().render_order = 2.0;

    let near_low_order = make_label("near_low_order", 0.0, 0.0, 7.0);
    near_low_order.borrow_mut().render_order = -1.0;

    let tie_order_a = make_label("tie_order_a", 0.0, 0.0, 2.0);
    tie_order_a.borrow_mut().render_order = 2.0;
    let tie_order_b = make_label("tie_order_b", 0.0, 0.0, 2.0);
    tie_order_b.borrow_mut().render_order = 2.0;

    let behind = make_label("behind_for_z", 0.0, 0.0, 14.0);
    let hidden = make_label("hidden_for_z", 0.0, 0.0, 4.0);
    hidden.borrow_mut().visible = false;

    for l in [
        &eq_first,
        &eq_second,
        &sphere_a,
        &sphere_b,
        &near_label,
        &far_high_order,
        &near_low_order,
        &tie_order_a,
        &tie_order_b,
        &behind,
        &hidden,
    ] {
        scene.add(l);
    }

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.5, 50.0, cs);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    let renderer = make_renderer(WIDTH, HEIGHT);
    vec![renderer.render(&scene, &mut camera)]
}

fn sort_objects_false(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let far = make_label("far", 0.0, 0.0, -5.0);
    let near = make_label("near", 0.0, 0.0, 5.0);
    let high_order = make_label("high_order", 0.0, 0.0, -8.0);
    high_order.borrow_mut().render_order = 10.0;

    scene.add(&far);
    scene.add(&near);
    scene.add(&high_order);

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.5, 50.0, cs);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    let mut renderer = make_renderer(WIDTH, HEIGHT);
    renderer.sort_objects = false;
    vec![renderer.render(&scene, &mut camera)]
}

fn orthographic(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let parent = Group::new();
    {
        let mut o = parent.borrow_mut();
        o.position.set(1.0, -1.0, 0.0);
        o.set_rotation(0.2, -0.6, 0.35);
    }
    scene.add(&parent);

    let nested = make_label("ortho_nested", 2.0, 1.0, -1.0);
    {
        let mut o = nested.borrow_mut();
        let css = o.css2d_object_mut().unwrap();
        css.center.set(0.25, 0.75);
        css.rotation_2d = -0.6;
    }
    parent.add(&nested);

    let mid = make_label("ortho_mid", -3.0, 2.0, 0.0);
    let closer_than_near = make_label("ortho_closer_than_near", 0.0, 0.0, 9.5);
    let behind_camera = make_label("ortho_behind", 0.0, 0.0, 15.0);
    let beyond_far = make_label("ortho_beyond_far", 0.0, 0.0, -25.0);

    let hidden_group = Group::new();
    hidden_group.borrow_mut().visible = false;
    scene.add(&hidden_group);
    let hidden_child = make_label("ortho_hidden", 0.0, 0.0, 0.0);
    hidden_group.add(&hidden_child);

    let wrong_layer = make_label("ortho_wrong_layer", 2.0, 2.0, 2.0);
    wrong_layer.borrow_mut().layers.set(3);

    let eq_a = make_label("ortho_eq_a", 3.0, 0.0, 6.0);
    let eq_b = make_label("ortho_eq_b", 0.0, 3.0, 6.0);

    let high_order = make_label("ortho_high_order", -2.0, -2.0, -10.0);
    high_order.borrow_mut().render_order = 3.0;

    for l in [
        &mid,
        &closer_than_near,
        &behind_camera,
        &beyond_far,
        &wrong_layer,
        &eq_a,
        &eq_b,
        &high_order,
    ] {
        scene.add(l);
    }

    let mut camera = OrthographicCamera::new(-10.0, 10.0, 8.0, -8.0, 1.0, 30.0);
    camera.coordinate_system = cs;
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.zoom = 1.25;
    camera.update_projection_matrix();

    let renderer = make_renderer(640.0, 480.0);
    vec![renderer.render(&scene, &mut camera)]
}

fn auto_update_and_parented_camera(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let target = make_label("target", 1.0, 0.5, -2.0);
    scene.add(&target);

    let rig = Group::new();
    {
        let mut o = rig.borrow_mut();
        o.position.set(0.0, 1.0, 6.0);
        o.set_rotation(0.0, 0.25, 0.0);
    }
    scene.add(&rig);

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.1, 100.0, cs);
    camera.node.borrow_mut().position.set(0.0, 0.0, 2.0);
    rig.add(&camera.node);

    let renderer = make_renderer(WIDTH, HEIGHT);
    let frame1 = renderer.render(&scene, &mut camera);

    scene.node.borrow_mut().matrix_world_auto_update = false;
    target.borrow_mut().position.set(-4.0, 2.0, -2.0);
    let frame2 = renderer.render(&scene, &mut camera);

    scene.node.borrow_mut().matrix_world_auto_update = true;
    rig.remove(&camera.node);
    camera.node.borrow_mut().matrix_world_auto_update = false;
    camera.node.borrow_mut().position.set(50.0, 50.0, 50.0);
    let frame3 = renderer.render(&scene, &mut camera);

    vec![frame1, frame2, frame3]
}

fn scaled_camera(cs: CoordinateSystem) -> Vec<Vec<Css2DLabel>> {
    let scene = Scene::new();

    let a = make_label("scaled_a", 1.5, -0.5, -2.0);
    let b = make_label("scaled_b", -2.0, 1.0, 0.0);
    scene.add(&a);
    scene.add(&b);

    let mut camera = perspective_camera(50.0, WIDTH / HEIGHT, 0.5, 100.0, cs);
    camera.node.borrow_mut().position.set(1.0, 2.0, 8.0);
    camera.look_at(&Vector3::ZERO);
    camera.node.borrow_mut().scale.set(2.0, 0.5, 3.0);

    let renderer = make_renderer(WIDTH, HEIGHT);
    vec![renderer.render(&scene, &mut camera)]
}

fn scenarios(cs: CoordinateSystem) -> Vec<(&'static str, bool, Vec<Vec<Css2DLabel>>)> {
    vec![
        ("perspective_hierarchy", true, perspective_hierarchy(cs)),
        ("hidden_ancestors", true, hidden_ancestors(cs)),
        ("layers", true, layers(cs)),
        ("frustum_bounds", true, frustum_bounds(cs)),
        ("ordering", true, ordering(cs)),
        ("sort_objects_false", false, sort_objects_false(cs)),
        ("orthographic", true, orthographic(cs)),
        (
            "auto_update_and_parented_camera",
            true,
            auto_update_and_parented_camera(cs),
        ),
        ("scaled_camera", true, scaled_camera(cs)),
    ]
}

fn parse(text: &str, origin: &str) -> serde_json::Map<String, serde_json::Value> {
    let json: serde_json::Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"));
    json.as_object()
        .unwrap_or_else(|| panic!("{origin} is not a JSON object"))
        .clone()
}

fn skip(reason: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn live_reference() -> Option<serde_json::Map<String, serde_json::Value>> {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/renderers/CSS2DRenderer.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("css2d_renderer.json");
    let output = match Command::new("node")
        .arg(root.join(SCRIPT))
        .arg(&three)
        .arg(&out)
        .output()
    {
        Ok(output) => output,
        Err(error) => return skip(&format!("cannot run node ({error})")),
    };
    assert!(
        output.status.success(),
        "the reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(&out).expect("the reference script's output");
    Some(parse(&text, "the reference script's output"))
}

fn assert_matches(
    origin: &str,
    cs: CoordinateSystem,
    reference: &serde_json::Map<String, serde_json::Value>,
) {
    let ported = scenarios(cs);
    assert_eq!(lifecycle::trace(cs), reference["lifecycle"]);
    assert_eq!(
        reference.len(),
        ported.len() + 1,
        "{origin} has {} scenarios, the test {}",
        reference.len(),
        ported.len()
    );

    for (name, sorted, actual_frames) in ported {
        let expected_frames = reference[name]["frames"]
            .as_array()
            .unwrap_or_else(|| panic!("{origin} scenario `{name}` has no `frames` array"));
        assert_eq!(
            expected_frames.len(),
            actual_frames.len(),
            "{name} ({cs:?}): {origin} has {} frames, port {}",
            expected_frames.len(),
            actual_frames.len()
        );

        for (frame_idx, (exp_frame, got_frame)) in
            expected_frames.iter().zip(&actual_frames).enumerate()
        {
            let expected: Vec<ExpectedLabel> = exp_frame
                .as_array()
                .expect("frame array")
                .iter()
                .map(ExpectedLabel::from_json)
                .collect();

            assert_eq!(
                expected.len(),
                got_frame.len(),
                "{name} frame {frame_idx} ({cs:?}): {origin} has {} labels, port {}",
                expected.len(),
                got_frame.len()
            );

            // Check returned Vec ordering invariant.
            if sorted {
                let mut seen_none = false;
                let mut prev_z = 0usize;
                for label in got_frame {
                    match label.z_index {
                        Some(z) => {
                            assert!(
                                !seen_none,
                                "{name} frame {frame_idx} ({cs:?}): sorted entry after hidden-subtree entry"
                            );
                            assert_eq!(
                                z,
                                prev_z + 1,
                                "{name} frame {frame_idx} ({cs:?}): expected ascending z_index 1..=n"
                            );
                            prev_z = z;
                        }
                        None => {
                            assert!(
                                !label.visible,
                                "{name} frame {frame_idx} ({cs:?}): z_index None entry must not be visible"
                            );
                            seen_none = true;
                        }
                    }
                }
            } else {
                // Traversal order preserved when `sort_objects == false`.
                let got_names: Vec<String> = got_frame
                    .iter()
                    .map(|l| l.object.borrow().name.clone())
                    .collect();
                let exp_names: Vec<String> = expected.iter().map(|e| e.name.clone()).collect();
                assert_eq!(
                    got_names, exp_names,
                    "{name} frame {frame_idx} ({cs:?}): unsorted traversal order mismatch"
                );
            }

            let by_name: HashMap<String, &Css2DLabel> = got_frame
                .iter()
                .map(|l| (l.object.borrow().name.clone(), l))
                .collect();

            for want in &expected {
                let got = by_name.get(&want.name).unwrap_or_else(|| {
                    panic!(
                        "{name} frame {frame_idx} ({cs:?}): missing label `{}`",
                        want.name
                    )
                });

                assert_eq!(
                    got.visible, want.visible,
                    "{name} frame {frame_idx} ({cs:?}) `{}`: visible mismatch",
                    want.name
                );

                assert!(
                    (got.center.x - want.center[0]).abs() <= TOLERANCE
                        && (got.center.y - want.center[1]).abs() <= TOLERANCE,
                    "{name} frame {frame_idx} ({cs:?}) `{}`: center {:?} != {:?}",
                    want.name,
                    got.center,
                    want.center
                );
                assert!(
                    (got.rotation_2d - want.rotation_2d).abs() <= TOLERANCE,
                    "{name} frame {frame_idx} ({cs:?}) `{}`: rotation_2d {} != {}",
                    want.name,
                    got.rotation_2d,
                    want.rotation_2d
                );

                if let Some([wx, wy]) = want.position {
                    assert!(
                        (got.position.x - wx).abs() <= TOLERANCE
                            && (got.position.y - wy).abs() <= TOLERANCE,
                        "{name} frame {frame_idx} ({cs:?}) `{}`: position ({}, {}) != ({wx}, {wy})",
                        want.name,
                        got.position.x,
                        got.position.y
                    );
                }

                // In `hidden_ancestors` frame 2, `toggled` became hidden on
                // frame 2: three.js leaves the stale frame-1 `style.zIndex` on
                // the `display: none` DOM element, whereas the stateless Rust
                // API returns `z_index: None` for hidden-subtree labels.
                let is_stale_dom_z =
                    name == "hidden_ancestors" && frame_idx == 1 && want.name == "toggled";
                if is_stale_dom_z {
                    assert_eq!(got.z_index, None);
                } else {
                    assert_eq!(
                        got.z_index, want.z_index,
                        "{name} frame {frame_idx} ({cs:?}) `{}`: z_index mismatch",
                        want.name
                    );
                }
            }
        }
    }
}

#[test]
fn matches_the_committed_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let reference = parse(&text, FIXTURE);
    assert_matches(FIXTURE, CoordinateSystem::WebGpu, &reference);
    assert_matches(FIXTURE, CoordinateSystem::WebGl, &reference);
}

#[test]
fn matches_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js run now", CoordinateSystem::WebGpu, &reference);
        assert_matches("three.js run now", CoordinateSystem::WebGl, &reference);
    }
}

#[test]
fn defaults_size_and_top_left() {
    let mut renderer = Css2DRenderer::new();
    assert!(renderer.sort_objects);
    assert_eq!(renderer.get_size(), (0.0, 0.0));
    renderer.set_size(800.0, 600.0);
    assert_eq!(renderer.get_size(), (800.0, 600.0));

    let scene = Scene::new();
    let label = Css2DObject::new();
    {
        let mut o = label.borrow_mut();
        assert!(o.is_css2d_object());
        assert_eq!(o.object_type, "Object3D");
        assert_eq!(o.css2d_object().unwrap().center, Vector2::new(0.5, 0.5));
        assert_eq!(o.css2d_object().unwrap().rotation_2d, 0.0);
        o.css2d_object_mut().unwrap().center = Vector2::new(0.0, 1.0);
    }
    scene.add(&label);

    let mut camera = PerspectiveCamera::new(50.0, 800.0 / 600.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let labels = renderer.render(&scene, &mut camera);
    assert_eq!(labels.len(), 1);
    assert!(labels[0].visible);
    assert!((labels[0].position.x - 400.0).abs() <= TOLERANCE);
    assert!((labels[0].position.y - 300.0).abs() <= TOLERANCE);

    let tl = labels[0].top_left(100.0, 40.0);
    assert!((tl.x - 400.0).abs() <= TOLERANCE);
    assert!((tl.y - 260.0).abs() <= TOLERANCE);
}

#[test]
fn clone_raycast_hidden_scene_and_subtree() {
    let label = Css2DObject::of(Css2DObject {
        center: Vector2::new(0.25, 0.75),
        rotation_2d: 0.5,
    });
    let cloned = label.borrow().clone().into_node();
    assert_eq!(
        cloned.borrow().css2d_object().copied(),
        Some(Css2DObject {
            center: Vector2::new(0.25, 0.75),
            rotation_2d: 0.5,
        })
    );

    let scene = Scene::new();
    let group = Group::new();
    group.add(&label);
    scene.add(&group);

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    // Raycaster ignores Css2DObject without panicking.
    let mut raycaster = Raycaster::default();
    raycaster.set_from_camera(&Vector2::new(0.0, 0.0), &camera);
    assert!(raycaster.intersect_object(&scene.node, true).is_empty());

    // `render_object` works on a non-Scene root and accepts ArrayCamera.
    let mut renderer = Css2DRenderer::new();
    renderer.set_size(200.0, 200.0);
    let mut array_camera = ArrayCamera::new(vec![]);
    array_camera.camera.node.borrow_mut().position.z = 5.0;
    let sub = renderer.render_object(&group, &mut array_camera);
    assert_eq!(sub.len(), 1);
    assert!(sub[0].visible);
    assert_eq!(sub[0].z_index, Some(1));

    // Hiding the scene hides every label and excludes them from zOrder.
    scene.node.borrow_mut().visible = false;
    let hidden = renderer.render(&scene, &mut camera);
    assert_eq!(hidden.len(), 1);
    assert!(!hidden[0].visible);
    assert_eq!(hidden[0].z_index, None);
}

/// A camera on a rig sees the rig's current pose however its matrices were
/// updated. three.js, with the rig at (1, 0, 6), puts the label at (292.77, 300).
#[test]
fn parented_camera_uses_its_current_world_matrix() {
    const THREE_JS_X: f64 = 292.77;
    const X_TOLERANCE: f64 = 0.005;
    let renderer = make_renderer(WIDTH, HEIGHT);
    let rig_with_camera = || {
        let rig = Group::new();
        rig.borrow_mut().position.set(1.0, 0.0, 6.0);
        let camera = PerspectiveCamera::new(50.0, WIDTH / HEIGHT, 0.1, 100.0);
        rig.add(&camera.node);
        (rig, camera)
    };
    let check = |labels: Vec<Css2DLabel>, case: &str| {
        assert!(labels[0].visible, "{case}: hidden");
        let position = labels[0].position;
        assert!(
            (position.x - THREE_JS_X).abs() <= X_TOLERANCE
                && (position.y - HEIGHT / 2.0).abs() <= TOLERANCE,
            "{case}: {position:?}"
        );
    };

    let scene = Scene::new();
    let holder = Group::new();
    holder.add(&make_label("label", 0.0, 0.0, 0.0));
    scene.add(&holder);

    let (rig, mut camera) = rig_with_camera();
    rig.update_matrix_world(false);
    check(
        renderer.render(&scene, &mut camera),
        "rig outside the scene",
    );

    let (rig, mut camera) = rig_with_camera();
    scene.add(&rig);
    scene.update_matrix_world();
    check(
        renderer.render_object(&holder, &mut camera),
        "subtree without the camera",
    );

    let (rig, mut camera) = rig_with_camera();
    scene.add(&rig);
    scene.node.borrow_mut().matrix_world_auto_update = false;
    scene.update_matrix_world();
    check(
        renderer.render(&scene, &mut camera),
        "scene updated by the app",
    );
}

/// `sort_by` panics on an inconsistent order once a slice is long enough.
#[test]
fn labels_at_nan_positions_are_hidden_and_do_not_panic() {
    const LABELS: usize = 200;
    const NAN_EVERY: usize = 7;
    let scene = Scene::new();
    for i in 0..LABELS {
        let x = if i % NAN_EVERY == 0 {
            f64::NAN
        } else {
            (i * 37 % LABELS) as f64 * 1e-3
        };
        scene.add(&make_label(&i.to_string(), x, 0.0, 0.0));
    }
    let mut camera = PerspectiveCamera::new(50.0, WIDTH / HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let labels = make_renderer(WIDTH, HEIGHT).render(&scene, &mut camera);
    assert_eq!(labels.len(), LABELS);
    let hidden = labels.iter().filter(|label| !label.visible).count();
    assert_eq!(hidden, LABELS.div_ceil(NAN_EVERY));
}
