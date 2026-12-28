//! Grades [`three_rs::addons::controls::OrbitControls`] against three.js'
//! `examples/jsm/controls/OrbitControls.js` itself.
//!
//! `tools/orbit_controls_reference.mjs` runs the JS class under node and
//! prints, for a dozen scripted event sequences, what it did to the camera.
//! This file replays the identical sequences through the port and asserts
//! every number matches to 1e-9 — the ladder's approach for the renderer
//! (three.js' own comparator, never a second implementation) applied to a
//! class that has no pixels.
//!
//! Skipped, with a note, when there is no three.js checkout or no node; the
//! same condition the rung harness skips on.

use std::cell::RefCell;
use std::path::Path;
use std::process::Command;

use three_rs::addons::controls::{
    Key, KeyEvent, MouseButton, OrbitCamera, OrbitCameraRef, OrbitControls, OrbitControlsEvent,
    PointerEvent, PointerType, TouchAction, WheelDelta, WheelEvent,
};
use three_rs::cameras::{ArrayCamera, OrthographicCamera, PerspectiveCamera};

/// The element the reference script stubs, and the frame the ladder grades.
const ELEMENT_WIDTH: f64 = 800.0;
const ELEMENT_HEIGHT: f64 = 500.0;

/// How close the port has to be. Both sides are f64 doing the same operations
/// in the same order, so the only differences are the last bits of
/// reassociation; anything structural is far larger than this.
const TOLERANCE: f64 = 1e-9;

/// A recorded step: one entry of the reference script's per-scenario array.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    position: [f64; 3],
    quaternion: [f64; 4],
    target: [f64; 3],
    zoom: f64,
    distance: f64,
    polar: f64,
    azimuth: f64,
    changed: Option<bool>,
    events: Vec<String>,
}

impl Step {
    /// What the port's state reads as, in the reference's shape.
    fn of(controls: &mut OrbitControls, camera: &PerspectiveCamera, changed: Option<bool>) -> Self {
        let events = controls
            .take_events()
            .into_iter()
            .map(|e| e.type_name().to_string())
            .collect();
        let object = camera.node.borrow();
        Self {
            position: [object.position.x, object.position.y, object.position.z],
            quaternion: [
                object.quaternion.x,
                object.quaternion.y,
                object.quaternion.z,
                object.quaternion.w,
            ],
            target: [controls.target.x, controls.target.y, controls.target.z],
            zoom: camera.zoom,
            distance: controls.get_distance(camera),
            polar: controls.get_polar_angle(),
            azimuth: controls.get_azimuthal_angle(),
            changed,
            events,
        }
    }

    fn of_ortho(
        controls: &mut OrbitControls,
        camera: &OrthographicCamera,
        changed: Option<bool>,
    ) -> Self {
        let events = controls
            .take_events()
            .into_iter()
            .map(|e| e.type_name().to_string())
            .collect();
        let object = camera.node.borrow();
        Self {
            position: [object.position.x, object.position.y, object.position.z],
            quaternion: [
                object.quaternion.x,
                object.quaternion.y,
                object.quaternion.z,
                object.quaternion.w,
            ],
            target: [controls.target.x, controls.target.y, controls.target.z],
            zoom: camera.zoom,
            distance: controls.get_distance(camera),
            polar: controls.get_polar_angle(),
            azimuth: controls.get_azimuthal_angle(),
            changed,
            events,
        }
    }

    fn from_json(value: &serde_json::Value) -> Self {
        let array = |key: &str| -> Vec<f64> {
            value[key]
                .as_array()
                .unwrap_or_else(|| panic!("reference step has no array `{key}`"))
                .iter()
                .map(|n| n.as_f64().expect("reference step is not numeric"))
                .collect()
        };
        let number = |key: &str| -> f64 {
            value[key]
                .as_f64()
                .unwrap_or_else(|| panic!("reference step has no number `{key}`"))
        };

        let position = array("position");
        let quaternion = array("quaternion");
        let target = array("target");
        let events = value["events"]
            .as_array()
            .unwrap_or_else(|| panic!("reference step has no array `events`"))
            .iter()
            .map(|e| {
                e.as_str()
                    .expect("reference event is not a string")
                    .to_string()
            })
            .collect();
        Self {
            position: [position[0], position[1], position[2]],
            quaternion: [quaternion[0], quaternion[1], quaternion[2], quaternion[3]],
            target: [target[0], target[1], target[2]],
            zoom: number("zoom"),
            distance: number("distance"),
            polar: number("polar"),
            azimuth: number("azimuth"),
            changed: value["changed"].as_bool(),
            events,
        }
    }
}

/// The camera every scenario starts from, matching the reference script's.
fn camera() -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(45.0, ELEMENT_WIDTH / ELEMENT_HEIGHT, 0.25, 200.0);
    camera.node.borrow_mut().position.set(3.0, 4.0, 5.0);
    camera.update_matrix_world();
    camera
}

fn ortho_camera(left: f64, right: f64, top: f64, bottom: f64) -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(left, right, top, bottom, 0.1, 200.0);
    camera.node.borrow_mut().position.set(3.0, 4.0, 5.0);
    camera.update_matrix_world();
    camera
}

fn controls_on(camera: &mut (impl OrbitCamera + ?Sized)) -> OrbitControls {
    let mut controls = OrbitControls::new(camera);
    controls.set_element_size(ELEMENT_WIDTH, ELEMENT_HEIGHT);
    controls
}

fn pointer(button: MouseButton, x: f64, y: f64) -> PointerEvent {
    PointerEvent {
        pointer_id: 1,
        button,
        client_x: x,
        client_y: y,
        ..Default::default()
    }
}

fn touch(id: i32, x: f64, y: f64) -> PointerEvent {
    PointerEvent {
        pointer_id: id,
        pointer_type: PointerType::Touch,
        button: MouseButton::Left,
        client_x: x,
        client_y: y,
        ..Default::default()
    }
}

fn wheel(x: f64, y: f64, delta_y: f64, delta_mode: WheelDelta, ctrl_key: bool) -> WheelEvent {
    WheelEvent {
        client_x: x,
        client_y: y,
        delta_y,
        delta_mode,
        ctrl_key,
        ..WheelEvent::default()
    }
}

fn arrow(key: Key, shift_key: bool) -> KeyEvent {
    KeyEvent {
        key,
        ctrl_key: false,
        meta_key: false,
        shift_key,
    }
}

/// Runs the reference script and returns its scenarios.
fn reference() -> Option<serde_json::Map<String, serde_json::Value>> {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/controls/OrbitControls.js")
        .exists()
    {
        eprintln!(
            "skipping: no three.js checkout at {} (set THREE_JS_DIR)",
            three.display()
        );
        return None;
    }

    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/orbit_controls_reference.mjs");
    let output = match Command::new("node").arg(&script).arg(&three).output() {
        Ok(output) => output,
        Err(error) => {
            eprintln!("skipping: cannot run node ({error})");
            return None;
        }
    };
    assert!(
        output.status.success(),
        "the reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim())
            .expect("the reference script's JSON");
    Some(json.as_object().expect("a JSON object").clone())
}

/// Asserts the port's steps are the reference's, and says which number of
/// which step of which scenario is not if they are ever not.
fn assert_matches(name: &str, expected: &serde_json::Value, actual: &[Step]) {
    let expected: Vec<Step> = expected
        .as_array()
        .unwrap_or_else(|| panic!("{name}: the reference has no steps"))
        .iter()
        .map(Step::from_json)
        .collect();

    assert_eq!(
        expected.len(),
        actual.len(),
        "{name}: the reference recorded {} steps, the port {}",
        expected.len(),
        actual.len()
    );

    for (index, (want, got)) in expected.iter().zip(actual).enumerate() {
        let check = |field: &str, want: f64, got: f64| {
            assert!(
                (want - got).abs() <= TOLERANCE,
                "{name} step {index}: {field} is {got}, three.js says {want} \
                 (off by {:e})\n  three.js: {want:?}\n  the port: {got:?}",
                (want - got).abs()
            );
        };

        for (axis, component) in ["x", "y", "z"].iter().enumerate() {
            check(
                &format!("position.{component}"),
                want.position[axis],
                got.position[axis],
            );
            check(
                &format!("target.{component}"),
                want.target[axis],
                got.target[axis],
            );
        }
        for (axis, component) in ["x", "y", "z", "w"].iter().enumerate() {
            check(
                &format!("quaternion.{component}"),
                want.quaternion[axis],
                got.quaternion[axis],
            );
        }
        check("zoom", want.zoom, got.zoom);
        check("distance", want.distance, got.distance);
        check("polar angle", want.polar, got.polar);
        check("azimuthal angle", want.azimuth, got.azimuth);

        assert_eq!(
            want.changed, got.changed,
            "{name} step {index}: update() returned {:?}, three.js returns {:?}",
            got.changed, want.changed
        );
        assert_eq!(
            want.events, got.events,
            "{name} step {index}: events were {:?}, three.js dispatched {:?}",
            got.events, want.events
        );
    }

    println!("{name}: {} steps match three.js", actual.len());
}

/// 1. A plain left drag: rotate, no damping.
fn rotate() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 500.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    let changed = controls.update(&mut camera, None);
    steps.push(Step::of(&mut controls, &camera, Some(changed)));

    steps
}

/// 2. The same drag with damping, then six updates with no input.
fn rotate_damped() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.enable_damping = true;
    controls.damping_factor = 0.1;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 470.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    for _ in 0..6 {
        let changed = controls.update(&mut camera, None);
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, Some(changed)));
    }

    steps
}

/// 3. The wheel, against both distance clamps and through every `deltaMode`.
fn wheel_dolly() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.min_distance = 4.0;
    controls.max_distance = 9.0;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    for _ in 0..8 {
        controls.wheel(
            &mut camera,
            &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
        );
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    for _ in 0..12 {
        controls.wheel(
            &mut camera,
            &wheel(400.0, 250.0, 120.0, WheelDelta::Pixel, false),
        );
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    for event in [
        wheel(400.0, 250.0, -3.0, WheelDelta::Line, false),
        wheel(400.0, 250.0, -1.0, WheelDelta::Page, false),
        wheel(400.0, 250.0, -10.0, WheelDelta::Pixel, true),
    ] {
        controls.wheel(&mut camera, &event);
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    steps
}

/// A right drag, panning in one of the two modes.
fn pan(screen_space_panning: bool) -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.screen_space_panning = screen_space_panning;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 480.0, 190.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 420.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 6. Auto-rotate, with and without a delta, and with a negative speed.
fn auto_rotate() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.0;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    for _ in 0..4 {
        let changed = controls.update(&mut camera, None);
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, Some(changed)));
    }

    for _ in 0..4 {
        let changed = controls.update(&mut camera, Some(1.0 / 60.0));
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, Some(changed)));
    }

    controls.auto_rotate_speed = -0.1;
    for _ in 0..2 {
        let changed = controls.update(&mut camera, Some(1.0 / 60.0));
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, Some(changed)));
    }

    steps
}

/// 7. Dragged hard into both ends of a polar clamp.
fn polar_clamp() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.min_polar_angle = std::f64::consts::PI / 4.0;
    controls.max_polar_angle = std::f64::consts::PI / 1.5;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    for i in 0..5 {
        let y = 250.0 - f64::from(i + 1) * 120.0;
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 400.0, y));
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    for i in 0..10 {
        let y = -600.0 + f64::from(i + 1) * 120.0;
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 400.0, y));
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    steps
}

/// 8. The azimuth clamp, whose `update()` has two branches.
fn azimuth_clamp() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.min_azimuth_angle = -0.3;
    controls.max_azimuth_angle = 0.9;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    for i in 0..8 {
        let x = 400.0 + f64::from(i + 1) * 140.0;
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, x, 250.0));
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    steps
}

/// 9. The arrow keys: pan, and pan faster with a modifier.
fn keys() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    let arrows = [
        Key::ArrowLeft,
        Key::ArrowUp,
        Key::ArrowRight,
        Key::ArrowDown,
    ];
    for shift_key in [false, true] {
        for key in arrows {
            controls.key(&mut camera, &arrow(key, shift_key));
            camera.update_matrix_world();
            steps.push(Step::of(&mut controls, &camera, None));
        }
    }

    steps
}

/// 10. A modified left drag (a pan) and a middle drag (a dolly).
fn modified_buttons() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    let shifted = |x: f64, y: f64| PointerEvent {
        shift_key: true,
        ..pointer(MouseButton::Left, x, y)
    };
    controls.pointer_down(&mut camera, &shifted(400.0, 250.0));
    controls.pointer_move(&mut camera, &shifted(470.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_up(&pointer(MouseButton::Left, 470.0, 300.0));
    controls.pointer_down(&mut camera, &pointer(MouseButton::Middle, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Middle, 400.0, 340.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Middle, 400.0, 180.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 11. `zoomToCursor`: down the pointer ray, not towards the target.
fn zoom_to_cursor() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.zoom_to_cursor = true;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    for (x, y) in [(200.0, 120.0), (650.0, 400.0), (400.0, 250.0)] {
        controls.wheel(&mut camera, &wheel(x, y, -120.0, WheelDelta::Pixel, false));
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, None));
    }

    steps
}

/// 12. `saveState()` / `reset()`.
fn save_and_reset() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.save_state(&camera);

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 520.0, 160.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.reset(&mut camera);
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 13. `start`, `change` and `end` dispatch order across drags, wheel, keys,
///     reset, disabled actions and damping.
fn events() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    // Idle move before any press.
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 450.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));

    // Drag: start, change, zero-delta move (no change), wheel mid-drag (ignored), end.
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    assert!(!controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Left, 460.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));

    // Wheel: normal (start, change, end), clamped (start, end), disabled zoom (none).
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.min_distance = controls.get_distance(&camera);
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.min_distance = 0.0;

    controls.enable_zoom = false;
    assert!(!controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enable_zoom = true;

    // Keys: pan enabled (change), pan disabled (none).
    assert!(controls.key(&mut camera, &arrow(Key::ArrowLeft, false)));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enable_pan = false;
    assert!(controls.key(&mut camera, &arrow(Key::ArrowLeft, false)));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enable_pan = true;

    // Disabled rotate action: no start on down, end on up.
    controls.enable_rotate = false;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 440.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Left, 440.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enable_rotate = true;

    // Unbound button (Other): no start on down, end on up.
    controls.pointer_down(&mut camera, &pointer(MouseButton::Other, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Other, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));

    // reset() after movement dispatches change directly and via update(); a
    // second reset() at the saved state dispatches change once.
    controls.reset(&mut camera);
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.reset(&mut camera);
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    // Disabled controls ignore down, wheel and key.
    controls.enabled = false;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    assert!(!controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    assert!(!controls.key(&mut camera, &arrow(Key::ArrowLeft, false)));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enabled = true;

    // Disabling mid-drag suppresses move, while pointer up still dispatches end.
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enabled = false;
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Left, 460.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enabled = true;

    // Damped drag: change continues on update() after end.
    controls.enable_damping = true;
    controls.damping_factor = 0.2;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 470.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Left, 470.0, 210.0));
    steps.push(Step::of(&mut controls, &camera, None));
    let coast_changed = controls.update(&mut camera, None);
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, Some(coast_changed)));

    steps
}

/// 14. One-finger touch rotate, enabled and disabled.
fn touch_one_finger_rotate() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 460.0, 220.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 500.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 500.0, 300.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.enable_rotate = false;
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 450.0, 210.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 450.0, 210.0));
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 15. One-finger touch pan: screen-space, world-space, and disabled.
fn touch_one_finger_pan() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.touches.one = TouchAction::Pan;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 480.0, 190.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 420.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 420.0, 300.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.screen_space_panning = false;
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 470.0, 200.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 470.0, 200.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.enable_pan = false;
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 450.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 450.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 16. Two-finger touch dolly-pan, finger lift back to one-finger rotate, and
///     `zoom_to_cursor` midpoint zoom.
fn touch_two_finger_dolly_pan() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_move(&mut camera, &touch(1, 310.0, 230.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 510.0, 230.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_move(&mut camera, &touch(1, 360.0, 270.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 440.0, 270.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_up(&touch(2, 440.0, 270.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 420.0, 240.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 420.0, 240.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.zoom_to_cursor = true;
    controls.pointer_down(&mut camera, &touch(1, 200.0, 140.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 320.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 380.0, 260.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 200.0, 140.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 380.0, 260.0));
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 17. Two-finger touch dolly-rotate, first-finger lift, and per-flag disables.
fn touch_two_finger_dolly_rotate() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    controls.touches.two = TouchAction::DollyRotate;
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 330.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 510.0, 230.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_up(&touch(1, 330.0, 210.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 560.0, 280.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 560.0, 280.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.enable_zoom = false;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 520.0, 200.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 520.0, 200.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.enable_zoom = true;
    controls.enable_rotate = false;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 530.0, 250.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 530.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 410.0, 200.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 410.0, 200.0));
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

/// 18. Touch edge cases: null mappings, disabled two-finger early return,
///     three-finger transitions, and damped two-finger coasting.
fn touch_edge_cases() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.touches.one = TouchAction::None;
    controls.touches.two = TouchAction::None;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 500.0, 200.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 500.0, 200.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.touches.one = TouchAction::Rotate;
    controls.touches.two = TouchAction::DollyPan;
    controls.enable_zoom = false;
    controls.enable_pan = false;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 510.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 510.0, 210.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.enable_zoom = true;
    controls.enable_pan = true;

    controls.pointer_down(&mut camera, &touch(1, 300.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 400.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(3, 500.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(3, 540.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(3, 540.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 440.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 440.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 340.0, 220.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 340.0, 220.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.enable_damping = true;
    controls.damping_factor = 0.2;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 520.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 520.0, 210.0));
    steps.push(Step::of(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 350.0, 250.0));
    steps.push(Step::of(&mut controls, &camera, None));
    for _ in 0..3 {
        let changed = controls.update(&mut camera, None);
        camera.update_matrix_world();
        steps.push(Step::of(&mut controls, &camera, Some(changed)));
    }

    steps
}

/// 19. Orthographic rotate: plain left drag, polar and azimuth clamps.
fn ortho_rotate() -> Vec<Step> {
    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 500.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.pointer_up(&pointer(MouseButton::Left, 500.0, 300.0));
    let changed = controls.update(&mut camera, None);
    steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));

    controls.min_polar_angle = std::f64::consts::PI / 4.0;
    controls.max_polar_angle = std::f64::consts::PI / 1.5;
    controls.min_azimuth_angle = -0.3;
    controls.max_azimuth_angle = 0.9;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 750.0, 20.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 50.0, 490.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Left, 50.0, 490.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    steps
}

/// 20. Orthographic damping and auto-rotate: damped rotate, damped pan, and coasting.
fn ortho_damped() -> Vec<Step> {
    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    let mut controls = controls_on(&mut camera);
    controls.enable_damping = true;
    controls.damping_factor = 0.1;
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 470.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Left, 470.0, 210.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    for _ in 0..4 {
        let changed = controls.update(&mut camera, None);
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));
    }

    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 480.0, 190.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Right, 480.0, 190.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    for _ in 0..4 {
        let changed = controls.update(&mut camera, None);
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));
    }

    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.5;
    for _ in 0..3 {
        let changed = controls.update(&mut camera, Some(1.0 / 60.0));
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));
    }

    steps
}

/// 21. Orthographic pan (screen-space, world-space, zoomed) and arrow keys.
fn ortho_pan_and_keys() -> Vec<Step> {
    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 480.0, 190.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 420.0, 300.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Right, 420.0, 300.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.screen_space_panning = false;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 470.0, 200.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Right, 470.0, 200.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.screen_space_panning = true;

    camera.zoom = 2.5;
    camera.update_projection_matrix();
    let shifted = |x: f64, y: f64| PointerEvent {
        shift_key: true,
        ..pointer(MouseButton::Left, x, y)
    };
    controls.pointer_down(&mut camera, &shifted(400.0, 250.0));
    controls.pointer_move(&mut camera, &shifted(500.0, 180.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&shifted(500.0, 180.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    let arrows = [
        Key::ArrowLeft,
        Key::ArrowUp,
        Key::ArrowRight,
        Key::ArrowDown,
    ];
    for shift_key in [false, true] {
        for key in arrows {
            controls.key(&mut camera, &arrow(key, shift_key));
            camera.update_matrix_world();
            steps.push(Step::of_ortho(&mut controls, &camera, None));
        }
    }

    steps
}

/// 22. Orthographic wheel zoom, middle-drag dolly, zoom limits and distance clamp.
fn ortho_zoom_and_limits() -> Vec<Step> {
    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    let mut controls = controls_on(&mut camera);
    controls.min_zoom = 0.5;
    controls.max_zoom = 2.0;
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    for _ in 0..16 {
        controls.wheel(
            &mut camera,
            &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
        );
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, None));
    }

    for _ in 0..30 {
        controls.wheel(
            &mut camera,
            &wheel(400.0, 250.0, 120.0, WheelDelta::Pixel, false),
        );
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, None));
    }

    for event in [
        wheel(400.0, 250.0, -3.0, WheelDelta::Line, false),
        wheel(400.0, 250.0, -1.0, WheelDelta::Page, false),
        wheel(400.0, 250.0, -10.0, WheelDelta::Pixel, true),
    ] {
        controls.wheel(&mut camera, &event);
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, None));
    }

    controls.pointer_down(&mut camera, &pointer(MouseButton::Middle, 400.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Middle, 400.0, 340.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Middle, 400.0, 180.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&pointer(MouseButton::Middle, 400.0, 180.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.min_distance = 8.0;
    controls.max_distance = 12.0;
    let changed = controls.update(&mut camera, None);
    steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));
    controls.min_distance = 1.0;
    controls.max_distance = 4.0;
    let changed = controls.update(&mut camera, None);
    steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));

    steps
}

/// 23. Orthographic `zoom_to_cursor`: asymmetric frustum, screen-space,
///     world-space (above and below tilt limit), and clamped at `max_zoom`.
fn ortho_zoom_to_cursor() -> Vec<Step> {
    let mut camera = ortho_camera(-6.0, 10.0, 6.0, -4.0);
    let mut controls = controls_on(&mut camera);
    controls.zoom_to_cursor = true;
    controls.max_zoom = 2.0;
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    for (x, y, dy) in [
        (200.0, 120.0, -120.0),
        (650.0, 400.0, -120.0),
        (150.0, 350.0, 120.0),
        (600.0, 100.0, -600.0),
        (600.0, 100.0, -600.0),
    ] {
        controls.wheel(&mut camera, &wheel(x, y, dy, WheelDelta::Pixel, false));
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, None));
    }

    controls.screen_space_panning = false;
    controls.max_zoom = f64::INFINITY;
    controls.wheel(
        &mut camera,
        &wheel(240.0, 160.0, -120.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.wheel(
        &mut camera,
        &wheel(560.0, 320.0, 120.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    camera.node.borrow_mut().position.set(3.0, 0.2, 5.0);
    controls.target.set(0.0, 0.0, 0.0);
    controls.update(&mut camera, None);
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.wheel(
        &mut camera,
        &wheel(240.0, 160.0, -120.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    steps
}

/// 24. Orthographic touch: one-finger rotate/pan, two-finger dolly-pan and
///     dolly-rotate, finger lift, `zoom_to_cursor` midpoint, and damped coasting.
fn ortho_touch() -> Vec<Step> {
    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 460.0, 220.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 460.0, 220.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.touches.one = TouchAction::Pan;
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 480.0, 190.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 480.0, 190.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.screen_space_panning = false;
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 450.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 450.0, 210.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.screen_space_panning = true;
    controls.touches.one = TouchAction::Rotate;

    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 310.0, 230.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 510.0, 230.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 510.0, 230.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 360.0, 200.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 360.0, 200.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.touches.two = TouchAction::DollyRotate;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(1, 330.0, 210.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 510.0, 240.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 330.0, 210.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 510.0, 240.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.touches.two = TouchAction::DollyPan;
    controls.zoom_to_cursor = true;
    controls.enable_damping = true;
    controls.damping_factor = 0.2;
    controls.pointer_down(&mut camera, &touch(1, 200.0, 140.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_down(&mut camera, &touch(2, 320.0, 220.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_move(&mut camera, &touch(2, 380.0, 260.0));
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(1, 200.0, 140.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.pointer_up(&touch(2, 380.0, 260.0));
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    for _ in 0..3 {
        let changed = controls.update(&mut camera, None);
        camera.update_matrix_world();
        steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));
    }

    steps
}

/// 25. Orthographic `save_state` / `reset` with zoom, and event order.
fn ortho_save_reset_and_events() -> Vec<Step> {
    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    camera.zoom = 1.5;
    camera.update_projection_matrix();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of_ortho(&mut controls, &camera, None)];

    controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.reset(&mut camera);
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 480.0, 210.0));
    controls.pointer_up(&pointer(MouseButton::Left, 480.0, 210.0));
    controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    controls.save_state(&camera);
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 470.0, 300.0));
    controls.pointer_up(&pointer(MouseButton::Right, 470.0, 300.0));
    controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, 240.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.reset(&mut camera);
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));
    controls.reset(&mut camera);
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.max_zoom = camera.zoom;
    controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    );
    camera.update_matrix_world();
    steps.push(Step::of_ortho(&mut controls, &camera, None));

    controls.min_zoom = camera.zoom + 0.5;
    controls.max_zoom = f64::INFINITY;
    let changed = controls.update(&mut camera, None);
    steps.push(Step::of_ortho(&mut controls, &camera, Some(changed)));

    steps
}

/// 26. Perspective rotate followed by pan with no `update_matrix_world()` in
///     between: verifies `update()` refreshes `matrix_world` before `look_at()`
///     as three.js does.
fn rotate_then_pan_without_matrix_update() -> Vec<Step> {
    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    let mut steps = vec![Step::of(&mut controls, &camera, None)];

    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 520.0, 190.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 600.0, 260.0));
    controls.pointer_up(&pointer(MouseButton::Left, 600.0, 260.0));
    steps.push(Step::of(&mut controls, &camera, None));

    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 490.0, 180.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 430.0, 290.0));
    controls.pointer_up(&pointer(MouseButton::Right, 430.0, 290.0));
    camera.update_matrix_world();
    steps.push(Step::of(&mut controls, &camera, None));

    steps
}

#[test]
fn all_camera_argument_shapes_compile() {
    fn exercise_read(controls: &mut OrbitControls, cam: &(impl OrbitCameraRef + ?Sized)) {
        let _ = controls.get_distance(cam);
        controls.save_state(cam);
    }

    fn exercise_mut(cam: &mut (impl OrbitCamera + ?Sized)) {
        let mut controls = OrbitControls::new(cam);
        controls.set_element_size(ELEMENT_WIDTH, ELEMENT_HEIGHT);
        exercise_read(&mut controls, cam);
        let _ = controls.update(cam, None);
        controls.pointer_down(cam, &pointer(MouseButton::Left, 400.0, 250.0));
        controls.pointer_move(cam, &pointer(MouseButton::Left, 420.0, 240.0));
        controls.pointer_up(&pointer(MouseButton::Left, 420.0, 240.0));
        let _ = controls.wheel(cam, &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false));
        let _ = controls.key(cam, &arrow(Key::ArrowLeft, false));
        controls.reset(cam);
    }

    fn check_all_shapes<C: OrbitCamera + 'static>(mut owned: C, make: impl Fn() -> C) {
        // Direct &mut C and &C.
        let mut controls = OrbitControls::new(&mut owned);
        let _ = controls.get_distance(&owned);
        controls.save_state(&owned);
        exercise_mut(&mut owned);

        // &mut r and &r where r: &mut C, plus &r_ref where r_ref: &C.
        let mut r: &mut C = &mut owned;
        let _ = controls.get_distance(&r);
        controls.save_state(&r);
        let _ = controls.update(&mut r, None);
        controls.pointer_down(&mut r, &pointer(MouseButton::Left, 400.0, 250.0));
        controls.pointer_move(&mut r, &pointer(MouseButton::Left, 410.0, 250.0));
        controls.pointer_up(&pointer(MouseButton::Left, 410.0, 250.0));
        let _ = controls.wheel(
            &mut r,
            &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
        );
        let _ = controls.key(&mut r, &arrow(Key::ArrowLeft, false));
        controls.reset(&mut r);
        let r_ref: &C = &owned;
        let _ = controls.get_distance(&r_ref);
        controls.save_state(&r_ref);

        // RefCell: &cell.borrow() (Ref), &cell.borrow_mut() and &mut cell.borrow_mut() (RefMut).
        let cell = RefCell::new(make());
        let mut cell_controls = OrbitControls::new(&mut cell.borrow_mut());
        let _ = cell_controls.get_distance(&cell.borrow());
        cell_controls.save_state(&cell.borrow());
        let _ = cell_controls.get_distance(&cell.borrow_mut());
        cell_controls.save_state(&cell.borrow_mut());
        let _ = cell_controls.update(&mut cell.borrow_mut(), None);
        cell_controls.pointer_down(
            &mut cell.borrow_mut(),
            &pointer(MouseButton::Left, 400.0, 250.0),
        );
        cell_controls.pointer_move(
            &mut cell.borrow_mut(),
            &pointer(MouseButton::Left, 410.0, 250.0),
        );
        cell_controls.pointer_up(&pointer(MouseButton::Left, 410.0, 250.0));
        let _ = cell_controls.wheel(
            &mut cell.borrow_mut(),
            &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
        );
        let _ = cell_controls.key(&mut cell.borrow_mut(), &arrow(Key::ArrowLeft, false));
        cell_controls.reset(&mut cell.borrow_mut());

        // Box<C> and Box<dyn OrbitCamera> / &mut dyn OrbitCamera / &dyn OrbitCameraRef.
        let mut boxed = Box::new(make());
        exercise_mut(&mut boxed);
        let _ = controls.get_distance(&boxed);
        controls.save_state(&boxed);

        let mut dyn_box: Box<dyn OrbitCamera> = Box::new(make());
        exercise_mut(&mut dyn_box);
        exercise_mut(&mut *dyn_box);
        let dyn_ref: &dyn OrbitCameraRef = &*dyn_box;
        exercise_read(&mut controls, dyn_ref);
    }

    check_all_shapes(camera(), camera);
    check_all_shapes(ortho_camera(-8.0, 8.0, 5.0, -5.0), || {
        ortho_camera(-8.0, 8.0, 5.0, -5.0)
    });

    let mut array = ArrayCamera::new(vec![camera()]);
    exercise_mut(&mut array);
}

#[test]
fn orthographic_camera_works_without_node() {
    use OrbitControlsEvent::{Change, End, Start};

    let mut camera = ortho_camera(-8.0, 8.0, 5.0, -5.0);
    let initial_proj = camera.projection_matrix;
    let mut controls = controls_on(&mut camera);
    assert!(controls.take_events().is_empty());

    // Wheel zoom changes zoom and refreshes projection_matrix without moving position.
    let initial_pos = camera.node.borrow().position;
    controls.min_zoom = 0.5;
    controls.max_zoom = 2.0;
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    ));
    assert!(camera.zoom > 1.0);
    assert_eq!(camera.node.borrow().position, initial_pos);
    assert_ne!(camera.projection_matrix, initial_proj);
    assert_eq!(controls.take_events(), vec![Start, Change, End]);

    // Clamping at max_zoom emits Start and End without Change.
    for _ in 0..20 {
        controls.wheel(
            &mut camera,
            &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
        );
    }
    let _ = controls.take_events();
    assert!((camera.zoom - 2.0).abs() < 1e-12);
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    ));
    assert_eq!(controls.take_events(), vec![Start, End]);

    // Clamping at min_zoom works symmetrically.
    for _ in 0..40 {
        controls.wheel(
            &mut camera,
            &wheel(400.0, 250.0, 120.0, WheelDelta::Pixel, false),
        );
    }
    let _ = controls.take_events();
    assert!((camera.zoom - 0.5).abs() < 1e-12);
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, 120.0, WheelDelta::Pixel, false),
    ));
    assert_eq!(controls.take_events(), vec![Start, End]);

    // Reset restores initial zoom and projection_matrix, emitting Change once when unmoved.
    controls.reset(&mut camera);
    assert!((camera.zoom - 1.0).abs() < 1e-12);
    assert_eq!(camera.projection_matrix, initial_proj);
    assert_eq!(controls.take_events(), vec![Change]);

    // Pan translates target and camera, and scales by frustum extent / zoom.
    let before_target = controls.target;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Right, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Right, 480.0, 200.0));
    controls.pointer_up(&pointer(MouseButton::Right, 480.0, 200.0));
    assert_eq!(controls.take_events(), vec![Start, Change, End]);
    assert!(controls.target.distance_to(&before_target) > 0.1);

    // Zoom to cursor shifts camera position toward the pointer while zooming.
    controls.zoom_to_cursor = true;
    camera.update_matrix_world();
    let before_cursor_pos = camera.node.borrow().position;
    controls.wheel(
        &mut camera,
        &wheel(200.0, 120.0, -120.0, WheelDelta::Pixel, false),
    );
    assert!(camera.zoom > 1.0);
    assert!(
        camera
            .node
            .borrow()
            .position
            .distance_to(&before_cursor_pos)
            > 0.01
    );
    assert_eq!(controls.take_events(), vec![Start, Change, End]);

    // save_state + reset preserves custom zoom and pose.
    controls.save_state(&camera);
    let saved_zoom = camera.zoom;
    let saved_pos = camera.node.borrow().position;
    let saved_target = controls.target;
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 470.0, 200.0));
    controls.pointer_up(&pointer(MouseButton::Left, 470.0, 200.0));
    controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, 120.0, WheelDelta::Pixel, false),
    );
    let _ = controls.take_events();
    controls.reset(&mut camera);
    assert!((camera.zoom - saved_zoom).abs() < 1e-12);
    assert!(camera.node.borrow().position.distance_to(&saved_pos) < 1e-12);
    assert!(controls.target.distance_to(&saved_target) < 1e-12);
    assert_eq!(controls.take_events(), vec![Change, Change]);

    // RefCell<OrthographicCamera>, Box<OrthographicCamera>, and &mut dyn OrbitCamera work.
    let shared = RefCell::new(ortho_camera(-8.0, 8.0, 5.0, -5.0));
    let mut shared_controls = OrbitControls::new(&mut shared.borrow_mut());
    assert!(shared_controls.wheel(
        &mut shared.borrow_mut(),
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    ));
    assert!(shared.borrow().zoom > 1.0);

    let mut boxed: Box<dyn OrbitCamera> = Box::new(ortho_camera(-8.0, 8.0, 5.0, -5.0));
    let mut dyn_controls = OrbitControls::new(&mut boxed);
    assert!(dyn_controls.wheel(
        &mut *boxed,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false),
    ));
}

#[test]
fn events_follow_three_js_order_without_node() {
    use OrbitControlsEvent::{Change, End, Start};

    assert_eq!(Start.type_name(), "start");
    assert_eq!(Change.type_name(), "change");
    assert_eq!(End.type_name(), "end");

    let mut camera = camera();
    let mut controls = controls_on(&mut camera);
    assert!(
        controls.take_events().is_empty(),
        "fresh controls should not queue the constructor's initial update"
    );

    // Unmatched pointer_up and idle pointer_move emit nothing.
    controls.pointer_up(&pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 450.0, 220.0));
    assert_eq!(controls.take_events(), vec![]);

    // Events accumulate across a full drag when drained once per frame.
    controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    // Zero-delta move during a drag leaves the camera still (no Change).
    controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
    // Wheel during an active drag is ignored and emits nothing.
    assert!(!controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    controls.pointer_up(&pointer(MouseButton::Left, 460.0, 220.0));
    assert_eq!(controls.take_events(), vec![Start, Change, End]);
    assert_eq!(controls.take_events(), vec![]);

    // Wheel zoom emits Start, Change, End and returns true for preventDefault.
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    assert_eq!(controls.take_events(), vec![Start, Change, End]);

    // Clamped at min_distance: wheel still consumes the event (true) and emits
    // Start then End without Change.
    controls.min_distance = controls.get_distance(&camera);
    assert!(controls.wheel(
        &mut camera,
        &wheel(400.0, 250.0, -120.0, WheelDelta::Pixel, false)
    ));
    assert_eq!(controls.take_events(), vec![Start, End]);
    controls.min_distance = 0.0;

    // Key pan emits Change only (no Start/End) and returns true for preventDefault.
    assert!(controls.key(&mut camera, &arrow(Key::ArrowLeft, false)));
    assert_eq!(controls.take_events(), vec![Change]);
    controls.enable_pan = false;
    assert!(controls.key(&mut camera, &arrow(Key::ArrowLeft, false)));
    assert_eq!(controls.take_events(), vec![]);
    controls.enable_pan = true;

    // reset() dispatches Change directly and again via update() when moved,
    // and once when already at the saved state.
    controls.reset(&mut camera);
    assert_eq!(controls.take_events(), vec![Change, Change]);
    controls.reset(&mut camera);
    assert_eq!(controls.take_events(), vec![Change]);

    // Two-finger touch: each down starts its gesture, lifting one finger
    // re-enters one-finger touch start (emitting Start), and End fires only
    // when the last tracked pointer releases.
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    controls.pointer_down(&mut camera, &touch(2, 460.0, 250.0));
    assert_eq!(controls.take_events(), vec![Start, Start]);
    controls.pointer_move(&mut camera, &touch(2, 500.0, 230.0));
    assert_eq!(controls.take_events(), vec![Change]);
    controls.pointer_up(&touch(2, 500.0, 230.0));
    assert_eq!(controls.take_events(), vec![Start]);
    controls.pointer_move(&mut camera, &touch(1, 430.0, 240.0));
    assert_eq!(controls.take_events(), vec![Change]);
    controls.pointer_up(&touch(1, 430.0, 240.0));
    assert_eq!(controls.take_events(), vec![End]);
}

#[test]
fn touch_gestures_work_without_node() {
    use OrbitControlsEvent::{Change, End, Start};

    let mut camera = camera();
    let mut controls = controls_on(&mut camera);

    // Default one-finger rotate changes azimuth and polar angles without panning.
    let initial_target = controls.target;
    let initial_azimuth = controls.get_azimuthal_angle();
    let initial_polar = controls.get_polar_angle();
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    controls.pointer_move(&mut camera, &touch(1, 460.0, 220.0));
    controls.pointer_up(&touch(1, 460.0, 220.0));
    assert_eq!(controls.take_events(), vec![Start, Change, End]);
    assert_eq!(controls.target, initial_target);
    assert!(controls.get_azimuthal_angle() < initial_azimuth);
    assert!(controls.get_polar_angle() > initial_polar);

    // One-finger pan translates the target.
    controls.touches.one = TouchAction::Pan;
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    controls.pointer_move(&mut camera, &touch(1, 470.0, 210.0));
    controls.pointer_up(&touch(1, 470.0, 210.0));
    assert_eq!(controls.take_events(), vec![Start, Change, End]);
    assert!(controls.target.distance_to(&initial_target) > 0.1);

    // Two-finger spread dollies in (distance shrinks) and pans target;
    // lifting one finger re-enters one-finger pan.
    let before_dolly = controls.get_distance(&camera);
    let before_target = controls.target;
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    controls.pointer_move(&mut camera, &touch(2, 550.0, 210.0));
    assert!(controls.get_distance(&camera) < before_dolly);
    assert!(controls.target.distance_to(&before_target) > 0.01);
    controls.pointer_up(&touch(2, 550.0, 210.0));
    let after_lift_target = controls.target;
    controls.pointer_move(&mut camera, &touch(1, 390.0, 250.0));
    assert!(controls.target.distance_to(&after_lift_target) > 0.01);
    controls.pointer_up(&touch(1, 390.0, 250.0));
    assert_eq!(
        controls.take_events(),
        vec![Start, Start, Change, Start, Change, End]
    );

    // Two-finger dolly-rotate dollies and rotates around midpoint.
    controls.touches.two = TouchAction::DollyRotate;
    let before_dist = controls.get_distance(&camera);
    let before_az = controls.get_azimuthal_angle();
    controls.pointer_down(&mut camera, &touch(1, 350.0, 250.0));
    controls.pointer_down(&mut camera, &touch(2, 450.0, 250.0));
    controls.pointer_move(&mut camera, &touch(2, 400.0, 220.0));
    controls.pointer_up(&touch(2, 400.0, 220.0));
    controls.pointer_up(&touch(1, 350.0, 250.0));
    assert!(controls.get_distance(&camera) > before_dist);
    assert!((controls.get_azimuthal_angle() - before_az).abs() > 0.01);
    assert_eq!(
        controls.take_events(),
        vec![Start, Start, Change, Start, End]
    );

    // Queue lifetime rule holds for touch: internal update_inner() during
    // pointer_move does not discard Start, and public update() discards stale
    // events only on the second update() if undrained.
    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    controls.pointer_move(&mut camera, &touch(1, 440.0, 250.0));
    controls.pointer_up(&touch(1, 440.0, 250.0));
    controls.update(&mut camera, None);
    assert_eq!(controls.take_events(), vec![Start, Change, End]);

    controls.pointer_down(&mut camera, &touch(1, 400.0, 250.0));
    controls.pointer_move(&mut camera, &touch(1, 440.0, 250.0));
    controls.pointer_up(&touch(1, 440.0, 250.0));
    controls.update(&mut camera, None);
    controls.update(&mut camera, None);
    assert_eq!(controls.take_events(), vec![]);
}

#[test]
fn undrained_queue_stays_bounded_and_per_frame_drain_works_before_or_after_update() {
    use OrbitControlsEvent::{Change, End, Start};

    // (a) Many undrained auto-rotate updates keep the queue bounded.
    {
        let mut camera = camera();
        let mut controls = controls_on(&mut camera);
        controls.auto_rotate = true;
        controls.auto_rotate_speed = 2.0;

        for _ in 0..100 {
            assert!(controls.update(&mut camera, Some(1.0 / 60.0)));
        }
        assert_eq!(controls.take_events(), vec![Change]);
    }

    // (b) Draining once per frame after update() keeps input events in order.
    {
        let mut camera = camera();
        let mut controls = controls_on(&mut camera);

        controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
        controls.pointer_up(&pointer(MouseButton::Left, 460.0, 220.0));
        assert!(!controls.update(&mut camera, None));
        assert_eq!(controls.take_events(), vec![Start, Change, End]);

        // An undrained drag survives the first update() and is dropped on entry
        // to the second update().
        controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
        controls.pointer_up(&pointer(MouseButton::Left, 460.0, 220.0));
        controls.update(&mut camera, None);
        controls.update(&mut camera, None);
        assert_eq!(controls.take_events(), vec![]);
    }

    // (c) Draining once per frame before update() keeps both the previous
    // frame's update() event and the new frame's input events in order.
    {
        let mut camera = camera();
        let mut controls = controls_on(&mut camera);
        controls.enable_damping = true;
        controls.damping_factor = 0.2;

        controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 460.0, 220.0));
        controls.pointer_up(&pointer(MouseButton::Left, 460.0, 220.0));
        assert_eq!(controls.take_events(), vec![Start, Change, End]);

        // Frame 1 update() coasts and queues Change.
        assert!(controls.update(&mut camera, None));

        // Frame 2 input arrives before frame 2's drain-then-update.
        controls.pointer_down(&mut camera, &pointer(MouseButton::Left, 400.0, 250.0));
        controls.pointer_move(&mut camera, &pointer(MouseButton::Left, 440.0, 210.0));
        controls.pointer_up(&pointer(MouseButton::Left, 440.0, 210.0));
        assert_eq!(controls.take_events(), vec![Change, Start, Change, End]);
        assert!(controls.update(&mut camera, None));
        assert_eq!(controls.take_events(), vec![Change]);
    }
}

#[test]
fn the_port_does_what_three_js_does() {
    let Some(reference) = reference() else {
        return;
    };

    let scenarios: Vec<(&str, Vec<Step>)> = vec![
        ("rotate", rotate()),
        ("rotate_damped", rotate_damped()),
        ("wheel_dolly", wheel_dolly()),
        ("pan_screen_space", pan(true)),
        ("pan_world_space", pan(false)),
        ("auto_rotate", auto_rotate()),
        ("polar_clamp", polar_clamp()),
        ("azimuth_clamp", azimuth_clamp()),
        ("keys", keys()),
        ("modified_buttons", modified_buttons()),
        ("zoom_to_cursor", zoom_to_cursor()),
        ("save_and_reset", save_and_reset()),
        ("events", events()),
        ("touch_one_finger_rotate", touch_one_finger_rotate()),
        ("touch_one_finger_pan", touch_one_finger_pan()),
        ("touch_two_finger_dolly_pan", touch_two_finger_dolly_pan()),
        (
            "touch_two_finger_dolly_rotate",
            touch_two_finger_dolly_rotate(),
        ),
        ("touch_edge_cases", touch_edge_cases()),
        ("ortho_rotate", ortho_rotate()),
        ("ortho_damped", ortho_damped()),
        ("ortho_pan_and_keys", ortho_pan_and_keys()),
        ("ortho_zoom_and_limits", ortho_zoom_and_limits()),
        ("ortho_zoom_to_cursor", ortho_zoom_to_cursor()),
        ("ortho_touch", ortho_touch()),
        ("ortho_save_reset_and_events", ortho_save_reset_and_events()),
        (
            "rotate_then_pan_without_matrix_update",
            rotate_then_pan_without_matrix_update(),
        ),
    ];

    // Neither side may quietly stop testing something: every scenario the
    // reference records has to be replayed here, and vice versa.
    let mut replayed: Vec<&str> = scenarios.iter().map(|(name, _)| *name).collect();
    let mut recorded: Vec<&str> = reference.keys().map(String::as_str).collect();
    replayed.sort_unstable();
    recorded.sort_unstable();
    assert_eq!(
        recorded, replayed,
        "the reference script and this test disagree about which scenarios exist"
    );

    for (name, steps) in &scenarios {
        assert_matches(name, &reference[*name], steps);
    }
}
