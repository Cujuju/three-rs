//! The ports that move a camera, behind [`Driver`].

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{
    Controls, ControlsEvent, CursorStyle, FlyControls, Key, KeyEvent, MapControls, OrbitControls,
    PointerLockControls, PointerLockRequest, TrackballControls,
};
use three_rs::core::ObjectRef;

use crate::replay::{
    array, boolean, key_code, number, pointer, touch_action, wheel, Camera, Driver, HEIGHT, WIDTH,
};

pub fn names(events: Vec<ControlsEvent>) -> Value {
    events.iter().map(|e| e.type_name()).collect()
}

/// `connect` and `disconnect`, which are [`Controls`]' for every port.
pub fn apply_connection(controls: &mut dyn Controls, op: &str, args: &Value) -> bool {
    match op {
        "connect" => controls.connect(number(&args["width"]), number(&args["height"])),
        "disconnect" => controls.disconnect(),
        _ => return false,
    }
    true
}

/// `OrbitControls`, alone or inside `MapControls`.
enum OrbitKind {
    Orbit(OrbitControls),
    Map(MapControls),
}

pub struct Orbit {
    controls: OrbitKind,
    camera: Camera,
    _parent: Option<ObjectRef>,
}

impl Orbit {
    pub fn new_orbit(setup: &Value) -> Self {
        let (mut camera, _parent) = Camera::new(setup);
        let controls = OrbitKind::Orbit(OrbitControls::new(camera.as_dyn()));
        Self::sized(controls, camera, _parent)
    }

    pub fn new_map(setup: &Value) -> Self {
        let (mut camera, _parent) = Camera::new(setup);
        let controls = OrbitKind::Map(MapControls::new(camera.as_dyn()));
        Self::sized(controls, camera, _parent)
    }

    fn sized(controls: OrbitKind, camera: Camera, _parent: Option<ObjectRef>) -> Self {
        let mut this = Self {
            controls,
            camera,
            _parent,
        };
        this.split().0.set_element_size(WIDTH, HEIGHT);
        this
    }

    fn split(&mut self) -> (&mut OrbitControls, &mut Camera) {
        let controls = match &mut self.controls {
            OrbitKind::Orbit(controls) => controls,
            OrbitKind::Map(controls) => &mut **controls,
        };
        (controls, &mut self.camera)
    }

    fn set(&mut self, field: &str, value: &Value) {
        let controls = self.split().0;
        match field {
            "cursorStyle" => controls.set_cursor_style(match value.as_str() {
                Some("auto") => CursorStyle::Auto,
                Some("grab") => CursorStyle::Grab,
                other => panic!("cursorStyle {other:?}"),
            }),
            "enableDamping" => controls.enable_damping = boolean(value),
            "enableRotate" => controls.enable_rotate = boolean(value),
            "screenSpacePanning" => controls.screen_space_panning = boolean(value),
            "touches.ONE" => controls.touches.one = touch_action(value),
            "touches.TWO" => controls.touches.two = touch_action(value),
            "zoomToCursor" => controls.zoom_to_cursor = boolean(value),
            _ => panic!("no field {field}"),
        }
    }

    fn call(&mut self, method: &str, args: &Value) {
        let (controls, camera) = self.split();
        let camera = camera.as_dyn();
        let arg = |i: usize| number(&args[i]);
        match method {
            "pan" => controls.pan(camera, arg(0), arg(1)),
            "dollyIn" => controls.dolly_in(camera, arg(0)),
            "dollyOut" => controls.dolly_out(camera, arg(0)),
            "rotateLeft" => controls.rotate_left(camera, arg(0)),
            "rotateUp" => controls.rotate_up(camera, arg(0)),
            _ => panic!("no method {method}"),
        }
    }
}

impl Driver for Orbit {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        let connection: &mut dyn Controls = match &mut self.controls {
            OrbitKind::Orbit(controls) => controls,
            OrbitKind::Map(controls) => controls,
        };
        if apply_connection(connection, op, args) || self.camera.apply(op, args) {
            return None;
        }

        let (controls, camera) = self.split();
        let camera = camera.as_dyn();
        match op {
            "down" => controls.pointer_down(camera, &pointer(args)),
            "move" => controls.pointer_move(camera, &pointer(args)),
            "up" => controls.pointer_up(&pointer(args)),
            "wheel" => {
                controls.wheel(camera, &wheel(args));
            }
            "keydown" => {
                let key = match args["code"].as_str() {
                    Some("ArrowUp") => Key::ArrowUp,
                    Some("ArrowLeft") => Key::ArrowLeft,
                    other => panic!("key {other:?}"),
                };
                let shift_key = args["shift"].as_bool().unwrap_or(false);
                controls.key(
                    camera,
                    &KeyEvent {
                        key,
                        ctrl_key: false,
                        meta_key: false,
                        shift_key,
                    },
                );
            }
            "update" => return Some(controls.update(camera, None)),
            "set" => self.set(args["field"].as_str().expect("field"), &args["value"]),
            "call" => self.call(args["method"].as_str().expect("method"), &args["args"]),
            _ => panic!("no step {op}"),
        }
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let (controls, camera) = self.split();
        let mut state = camera.state();
        let distance = controls.get_distance(camera.as_dyn());
        state.insert("target".into(), array(&controls.target));
        state.insert("distance".into(), json!(distance));
        state.insert("polar".into(), json!(controls.get_polar_angle()));
        state.insert("azimuth".into(), json!(controls.get_azimuthal_angle()));
        state.insert("cursor".into(), json!(controls.cursor_icon().as_css()));
        state.insert("events".into(), names(controls.take_events()));
        state
    }
}

pub struct Trackball {
    controls: TrackballControls,
    camera: Camera,
    _parent: Option<ObjectRef>,
}

impl Trackball {
    pub fn new(setup: &Value) -> Self {
        let (mut camera, _parent) = Camera::new(setup);
        let mut controls = TrackballControls::new(camera.as_dyn());
        controls.set_element_size(WIDTH, HEIGHT);
        Self {
            controls,
            camera,
            _parent,
        }
    }
}

impl Driver for Trackball {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        let controls = &mut self.controls;
        if apply_connection(controls, op, args) || self.camera.apply(op, args) {
            return None;
        }

        let value = &args["value"];
        match (op, args["field"].as_str()) {
            ("down", _) => controls.pointer_down(&pointer(args)),
            ("move", _) => controls.pointer_move(&pointer(args)),
            ("up", _) => controls.pointer_up(&pointer(args)),
            ("cancel", _) => controls.pointer_cancel(&pointer(args)),
            ("wheel", _) => {
                controls.wheel(&wheel(args));
            }
            ("keydown", _) => controls.key_down(key_code(args)),
            ("keyup", _) => controls.key_up(),
            ("update", _) => controls.update(self.camera.as_dyn()),
            ("call", _) if args["method"] == "reset" => controls.reset(self.camera.as_dyn()),
            ("set", Some("enabled")) => controls.enabled = boolean(value),
            ("set", Some("maxDistance")) => controls.max_distance = number(value),
            ("set", Some("maxZoom")) => controls.max_zoom = number(value),
            ("set", Some("minDistance")) => controls.min_distance = number(value),
            ("set", Some("minZoom")) => controls.min_zoom = number(value),
            ("set", Some("multiTouchRoll")) => controls.multi_touch_roll = boolean(value),
            ("set", Some("noPan")) => controls.no_pan = boolean(value),
            ("set", Some("noRotate")) => controls.no_rotate = boolean(value),
            ("set", Some("noZoom")) => controls.no_zoom = boolean(value),
            ("set", Some("rollSpeed")) => controls.roll_speed = number(value),
            ("set", Some("staticMoving")) => controls.static_moving = boolean(value),
            _ => panic!("no step {op} {args}"),
        }
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        state.insert("target".into(), array(&self.controls.target));
        state.insert("events".into(), names(self.controls.take_events()));
        state
    }
}

pub struct PointerLock {
    controls: PointerLockControls,
    camera: Camera,
    events: Vec<Value>,
    requests: Vec<Value>,
}

impl PointerLock {
    pub fn new(setup: &Value) -> Self {
        Self {
            controls: PointerLockControls::new(),
            camera: Camera::new(setup).0,
            events: Vec::new(),
            requests: Vec::new(),
        }
    }

    fn call(&mut self, method: &str, args: &Value) {
        let (controls, node) = (&self.controls, self.camera.node());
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
}

impl Driver for PointerLock {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        let controls = &mut self.controls;
        if apply_connection(controls, op, args) || self.camera.apply(op, args) {
            return None;
        }

        let value = &args["value"];
        let event = match (op, args["field"].as_str()) {
            ("mousemove", _) => {
                let (dx, dy) = (number(&args["dx"]), number(&args["dy"]));
                controls.mouse_move(&self.camera.node(), dx, dy)
            }
            ("lockchange", _) => controls.pointer_lock_change(boolean(&args["locked"])),
            ("call", _) => {
                self.call(args["method"].as_str().expect("method"), &args["args"]);
                None
            }
            ("set", Some(field)) => {
                match field {
                    "enabled" => controls.enabled = boolean(value),
                    "maxPolarAngle" => controls.max_polar_angle = number(value),
                    "minPolarAngle" => controls.min_polar_angle = number(value),
                    "pointerSpeed" => controls.pointer_speed = number(value),
                    _ => panic!("no field {field}"),
                }
                None
            }
            _ => panic!("no step {op} {args}"),
        };
        self.events.extend(event.map(|e| json!(e.type_name())));
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        let direction = self.controls.get_direction(&self.camera.node());
        state.insert("direction".into(), array(&direction));
        state.insert("locked".into(), json!(self.controls.is_locked()));
        state.insert("events".into(), std::mem::take(&mut self.events).into());
        state.insert("requests".into(), std::mem::take(&mut self.requests).into());
        state
    }
}

pub struct Fly {
    controls: FlyControls,
    camera: Camera,
}

impl Fly {
    pub fn new(setup: &Value) -> Self {
        let mut controls = FlyControls::new();
        controls.set_element_size(WIDTH, HEIGHT);
        Self {
            controls,
            camera: Camera::new(setup).0,
        }
    }
}

impl Driver for Fly {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        let controls = &mut self.controls;
        if apply_connection(controls, op, args) || self.camera.apply(op, args) {
            return None;
        }

        match op {
            "down" => controls.pointer_down(pointer(args).button),
            "move" => {
                let event = pointer(args);
                controls.pointer_move(event.client_x, event.client_y);
            }
            "up" => controls.pointer_up(pointer(args).button),
            "keydown" => controls.key_down(key_code(args), false),
            "keyup" => controls.key_up(key_code(args)),
            "update" => {
                controls.update(&self.camera.node(), number(&args["delta"]));
            }
            "set" if args["field"] == "rollSpeed" => controls.roll_speed = number(&args["value"]),
            _ => panic!("no step {op} {args}"),
        }
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        state.insert("events".into(), names(self.controls.take_events()));
        // Fly's `update()` returns nothing in the JS.
        state.insert("returned".into(), Value::Null);
        state
    }
}
