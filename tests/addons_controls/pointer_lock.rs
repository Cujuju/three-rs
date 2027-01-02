//! `PointerLockControls`.

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{PointerLockControls, PointerLockRequest};
use three_rs::core::ObjectRef;

use crate::replay::{array, assert_matches_three_js, boolean, number, Camera, Driver};

struct PointerLock {
    controls: PointerLockControls,
    camera: Camera,
    events: Vec<Value>,
    requests: Vec<Value>,
}

impl PointerLock {
    fn new(setup: &Value) -> Self {
        Self {
            controls: PointerLockControls::new(),
            camera: Camera::new(setup).0,
            events: Vec::new(),
            requests: Vec::new(),
        }
    }

    fn node(&self) -> ObjectRef {
        match &self.camera {
            Camera::Perspective(camera) => camera.node.clone(),
            Camera::Orthographic(_) => panic!("the scenarios have none"),
        }
    }

    fn call(&mut self, method: &str, args: &Value) {
        let (controls, node) = (&self.controls, self.node());
        let request = match method {
            "lock" => controls.lock(args[0].as_bool().unwrap_or(false)),
            "unlock" => controls.unlock(),
            "moveForward" => return controls.move_forward(&node, number(&args[0])),
            "moveRight" => return controls.move_right(&node, number(&args[0])),
            _ => panic!("no method {method}"),
        };
        self.requests.push(json!(match request {
            PointerLockRequest::Lock {
                unadjusted_movement: true,
            } => "lock-unadjusted",
            PointerLockRequest::Lock { .. } => "lock",
            PointerLockRequest::Unlock => "exit",
        }));
    }

    fn set(&mut self, field: &str, value: &Value) {
        let controls = &mut self.controls;
        match field {
            "enabled" => controls.enabled = boolean(value),
            "maxPolarAngle" => controls.max_polar_angle = number(value),
            "minPolarAngle" => controls.min_polar_angle = number(value),
            "pointerSpeed" => controls.pointer_speed = number(value),
            _ => panic!("no field {field}"),
        }
    }
}

impl Driver for PointerLock {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        if self.camera.apply(op, args) {
            return None;
        }

        let node = self.node();
        let event = match op {
            "mousemove" => {
                self.controls
                    .mouse_move(&node, number(&args["dx"]), number(&args["dy"]))
            }
            "lockchange" => Some(self.controls.pointer_lock_change(boolean(&args["locked"]))),
            "call" => {
                self.call(args["method"].as_str().expect("method"), &args["args"]);
                None
            }
            "set" => {
                self.set(args["field"].as_str().expect("field"), &args["value"]);
                None
            }
            _ => panic!("no step {op} {args}"),
        };
        self.events.extend(event.map(|e| json!(e.type_name())));
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        let direction = self.controls.get_direction(&self.node());
        state.insert("direction".into(), array(&direction));
        state.insert("locked".into(), json!(self.controls.is_locked()));
        state.insert("events".into(), std::mem::take(&mut self.events).into());
        state.insert("requests".into(), std::mem::take(&mut self.requests).into());
        state
    }
}

#[test]
fn pointer_lock_controls_match_three_js() {
    assert_matches_three_js("pointer_lock", |setup| Box::new(PointerLock::new(setup)));
}
