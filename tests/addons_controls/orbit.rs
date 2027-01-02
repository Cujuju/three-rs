//! `OrbitControls`: events, touch, the cursor and the public methods.
//! `tests/addons_orbit_controls.rs` covers the rest of the class. And
//! `MapControls`, which derefs to one.

use std::ops::DerefMut;

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{
    ControlsEvent, CursorStyle, Key, KeyEvent, MapControls, OrbitControls, PointerEvent,
    PointerType,
};
use three_rs::cameras::{CameraMut, PerspectiveCamera};
use three_rs::core::ObjectRef;

use crate::replay::{
    array, assert_matches_three_js, boolean, number, pointer, touch_action, wheel, Camera, Driver,
    HEIGHT, WIDTH,
};

struct Orbit {
    controls: Box<dyn DerefMut<Target = OrbitControls>>,
    camera: Camera,
    _parent: Option<ObjectRef>,
}

impl Orbit {
    fn orbit_controls(setup: &Value) -> Self {
        Self::new(setup, |camera| {
            Box::new(Box::new(OrbitControls::new(camera)))
        })
    }

    fn map_controls(setup: &Value) -> Self {
        Self::new(setup, |camera| Box::new(MapControls::new(camera)))
    }

    fn new(
        setup: &Value,
        controls: impl FnOnce(&mut CameraMut<'_>) -> Box<dyn DerefMut<Target = OrbitControls>>,
    ) -> Self {
        let (mut camera, _parent) = Camera::new(setup);
        let mut controls = controls(&mut camera.as_mut());
        controls.set_element_size(WIDTH, HEIGHT);
        Self {
            controls,
            camera,
            _parent,
        }
    }

    fn set(&mut self, field: &str, value: &Value) {
        let controls = &mut self.controls;
        match field {
            "cursorStyle" => controls.set_cursor_style(match value.as_str() {
                Some("") => CursorStyle::Unset,
                Some("grab") => CursorStyle::Grab,
                other => panic!("cursorStyle {other:?}"),
            }),
            "enabled" => controls.enabled = boolean(value),
            "enableDamping" => controls.enable_damping = boolean(value),
            "enablePan" => controls.enable_pan = boolean(value),
            "enableRotate" => controls.enable_rotate = boolean(value),
            "enableZoom" => controls.enable_zoom = boolean(value),
            "screenSpacePanning" => controls.screen_space_panning = boolean(value),
            "touches.ONE" => controls.touches.one = touch_action(value),
            "touches.TWO" => controls.touches.two = touch_action(value),
            "zoomSpeed" => controls.zoom_speed = number(value),
            "zoomToCursor" => controls.zoom_to_cursor = boolean(value),
            _ => panic!("no field {field}"),
        }
    }

    fn call(&mut self, method: &str, args: &Value) {
        let (controls, camera) = (&mut self.controls, &mut self.camera.as_mut());
        let arg = |i: usize| number(&args[i]);
        match method {
            "pan" => controls.pan(camera, arg(0), arg(1)),
            "dollyIn" => controls.dolly_in(camera, arg(0)),
            "dollyOut" => controls.dolly_out(camera, arg(0)),
            "rotateLeft" => controls.rotate_left(camera, arg(0)),
            "rotateUp" => controls.rotate_up(camera, arg(0)),
            "saveState" => controls.save_state(camera),
            "reset" => controls.reset(camera),
            _ => panic!("no method {method}"),
        }
    }
}

impl Driver for Orbit {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        match op {
            _ if self.camera.apply(op, args) => return None,
            "set" => {
                self.set(args["field"].as_str().expect("field"), &args["value"]);
                return None;
            }
            "call" => {
                self.call(args["method"].as_str().expect("method"), &args["args"]);
                return None;
            }
            _ => {}
        }

        let (controls, camera) = (&mut self.controls, &mut self.camera.as_mut());
        match op {
            "down" => controls.pointer_down(camera, &pointer(args)),
            "move" => controls.pointer_move(camera, &pointer(args)),
            "up" | "cancel" => controls.pointer_up(&pointer(args)),
            "wheel" => {
                controls.wheel(camera, &wheel(args));
            }
            "keydown" => {
                let key = match args["code"].as_str() {
                    Some("ArrowUp") => Key::ArrowUp,
                    Some("ArrowLeft") => Key::ArrowLeft,
                    other => panic!("key {other:?}"),
                };
                let event = KeyEvent {
                    key,
                    ctrl_key: false,
                    meta_key: false,
                    shift_key: args["shift"].as_bool().unwrap_or(false),
                };
                controls.key(camera, &event);
            }
            "update" => return Some(controls.update(camera, None)),
            _ => panic!("no step {op}"),
        }
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        let controls = &mut self.controls;
        let distance = controls.get_distance(&self.camera.as_mut());
        let events: Value = controls
            .take_events()
            .into_iter()
            .map(ControlsEvent::type_name)
            .collect();
        state.insert("target".into(), array(&controls.target));
        state.insert("distance".into(), json!(distance));
        state.insert("polar".into(), json!(controls.get_polar_angle()));
        state.insert("azimuth".into(), json!(controls.get_azimuthal_angle()));
        state.insert("cursor".into(), json!(controls.cursor_icon().as_css()));
        state.insert("events".into(), events);
        state
    }
}

#[test]
fn orbit_controls_match_three_js() {
    assert_matches_three_js("orbit", |setup| Box::new(Orbit::orbit_controls(setup)));
}

#[test]
fn map_controls_match_three_js() {
    assert_matches_three_js("map", |setup| Box::new(Orbit::map_controls(setup)));
}

fn camera() -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(45.0, WIDTH / HEIGHT, 0.25, 200.0);
    camera.node.borrow_mut().position.set(3.0, 4.0, 5.0);
    camera.update_matrix_world();
    camera
}

fn finger(pointer_id: i32, x: f64, y: f64) -> PointerEvent {
    PointerEvent {
        pointer_id,
        pointer_type: PointerType::Touch,
        client_x: x,
        client_y: y,
        ..Default::default()
    }
}

/// A host may take the events before its `update`, after it, or never.
#[test]
fn undrained_events_are_dropped_by_the_second_update() {
    let mut camera = camera();
    let mut controls = OrbitControls::new(&mut camera);
    for _ in 0..100 {
        controls.pointer_down(&mut camera, &finger(1, 10.0, 10.0));
        controls.pointer_up(&finger(1, 10.0, 10.0));
        controls.update(&mut camera, None);
    }
    let gesture = [ControlsEvent::Start, ControlsEvent::End];
    assert_eq!(controls.take_events(), gesture);

    controls.pointer_down(&mut camera, &finger(1, 10.0, 10.0));
    controls.pointer_up(&finger(1, 10.0, 10.0));
    controls.update(&mut camera, None);
    assert_eq!(controls.take_events(), gesture);
}

/// A `NaN` camera in the JS.
#[test]
fn two_fingers_at_one_point_keep_the_camera_finite() {
    let mut camera = camera();
    let mut controls = OrbitControls::new(&mut camera);
    controls.pointer_down(&mut camera, &finger(1, 400.0, 250.0));
    controls.pointer_down(&mut camera, &finger(2, 400.0, 250.0));
    controls.pointer_move(&mut camera, &finger(2, 400.0, 250.0));
    controls.pointer_move(&mut camera, &finger(2, 450.0, 250.0));
    controls.pointer_move(&mut camera, &finger(2, 400.0, 250.0));
    let position = camera.node.borrow().position;
    assert!(position.length().is_finite(), "{position:?}");
}

/// A `TypeError` in the JS, which tracks no position for a mouse.
#[test]
fn a_finger_beside_a_mouse_does_not_panic() {
    let mut camera = camera();
    let mut controls = OrbitControls::new(&mut camera);
    let mouse = PointerEvent {
        pointer_id: 9,
        ..Default::default()
    };
    controls.pointer_down(&mut camera, &mouse);
    controls.pointer_down(&mut camera, &finger(1, 400.0, 250.0));
    controls.pointer_move(&mut camera, &finger(1, 450.0, 250.0));
    controls.pointer_up(&finger(1, 450.0, 250.0));
    controls.pointer_up(&mouse);
    let position = camera.node.borrow().position;
    assert!(position.length().is_finite(), "{position:?}");
}
