//! `TrackballControls`.

use serde_json::{Map, Value};
use three_rs::addons::controls::{ControlsEvent, PointerEvent, PointerType, TrackballControls};
use three_rs::cameras::PerspectiveCamera;
use three_rs::core::ObjectRef;

use crate::replay::{
    array, assert_matches_three_js, boolean, key_code, number, pointer, wheel, Camera, Driver,
    HEIGHT, WIDTH,
};

struct Trackball {
    controls: TrackballControls,
    camera: Camera,
    _parent: Option<ObjectRef>,
}

impl Trackball {
    fn new(setup: &Value) -> Self {
        let (mut camera, _parent) = Camera::new(setup);
        let mut controls = TrackballControls::new(&mut camera.as_mut());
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
            "enabled" => controls.enabled = boolean(value),
            "maxDistance" => controls.max_distance = number(value),
            "maxZoom" => controls.max_zoom = number(value),
            "minDistance" => controls.min_distance = number(value),
            "minZoom" => controls.min_zoom = number(value),
            "multiTouchRoll" => controls.multi_touch_roll = boolean(value),
            "noPan" => controls.no_pan = boolean(value),
            "noRotate" => controls.no_rotate = boolean(value),
            "noZoom" => controls.no_zoom = boolean(value),
            "rollSpeed" => controls.roll_speed = number(value),
            "staticMoving" => controls.static_moving = boolean(value),
            _ => panic!("no field {field}"),
        }
    }
}

impl Driver for Trackball {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        if self.camera.apply(op, args) {
            return None;
        }

        let controls = &mut self.controls;
        match op {
            "down" => controls.pointer_down(&pointer(args)),
            "move" => controls.pointer_move(&pointer(args)),
            "up" | "cancel" => controls.pointer_up(&pointer(args)),
            "wheel" => {
                controls.wheel(&wheel(args));
            }
            "keydown" => controls.key_down(key_code(args)),
            "keyup" => controls.key_up(),
            "update" => controls.update(&mut self.camera.as_mut()),
            "call" if args["method"] == "reset" => controls.reset(&mut self.camera.as_mut()),
            "set" => self.set(args["field"].as_str().expect("field"), &args["value"]),
            _ => panic!("no step {op} {args}"),
        }
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        let events = self.controls.take_events().into_iter();
        state.insert("target".into(), array(&self.controls.target));
        state.insert(
            "events".into(),
            events.map(ControlsEvent::type_name).collect(),
        );
        state
    }
}

#[test]
fn trackball_controls_match_three_js() {
    assert_matches_three_js("trackball", |setup| Box::new(Trackball::new(setup)));
}

/// A `NaN` camera in the JS.
#[test]
fn two_fingers_at_one_point_keep_the_camera_finite() {
    let finger = |pointer_id, x| PointerEvent {
        pointer_id,
        pointer_type: PointerType::Touch,
        client_x: x,
        client_y: 250.0,
        ..Default::default()
    };
    let mut camera = PerspectiveCamera::new(45.0, WIDTH / HEIGHT, 0.25, 200.0);
    camera.node.borrow_mut().position.set(3.0, 4.0, 5.0);
    let mut controls = TrackballControls::new(&mut camera);
    controls.pointer_down(&finger(1, 400.0));
    controls.pointer_down(&finger(2, 400.0));
    controls.update(&mut camera);
    controls.pointer_move(&finger(2, 450.0));
    controls.update(&mut camera);
    let position = camera.node.borrow().position;
    assert!(position.length().is_finite(), "{position:?}");
}
