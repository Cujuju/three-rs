//! Runs a control's reference script, makes its calls on a port, and compares.

use std::path::Path;
use std::process::Command;

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{
    KeyCode, MouseAction, MouseButton, PointerEvent, PointerType, TouchAction, WheelDelta,
    WheelEvent,
};
use three_rs::cameras::{CameraMut, OrthographicCamera, PerspectiveCamera};
use three_rs::core::{Object3D, ObjectRef};
use three_rs::math::{Quaternion, Vector3};

/// How close the ports have to be. Both sides are f64 doing the same
/// operations in the same order; the slack is for the last bits of
/// reassociation.
pub const TOLERANCE: f64 = 1e-9;

pub const WIDTH: f64 = 800.0;
pub const HEIGHT: f64 = 500.0;

const SCRIPT: &str = "tools/controls_reference.mjs";

/// One port, driven by a script's steps.
pub trait Driver {
    /// Makes the call `op` names. Returns what the JS method returned, if the
    /// port returns it too.
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool>;

    /// The state the reference records, by the same names. `events` are those
    /// since the last call.
    fn state(&mut self) -> Map<String, Value>;
}

/// The scenario's camera, of either kind.
pub enum Camera {
    Perspective(Box<PerspectiveCamera>),
    Orthographic(Box<OrthographicCamera>),
}

impl Camera {
    /// `createCamera()` in `tools/controls_reference/run.mjs`. The parent is
    /// returned to be kept alive.
    pub fn new(setup: &Value) -> (Self, Option<ObjectRef>) {
        let setup = &setup["camera"];
        let position = optional(&setup["position"]).map_or(Vector3::new(3.0, 4.0, 5.0), vector3);
        let up = optional(&setup["up"]).map_or(Vector3::new(0.0, 1.0, 0.0), vector3);
        let zoom = optional(&setup["zoom"]).map_or(1.0, number);

        let mut parent = None;
        let mut camera = if setup["type"] == "orthographic" {
            assert!(setup["parent"].is_null(), "the port's has no parent");
            let mut camera = OrthographicCamera::new(-8.0, 8.0, 5.0, -5.0, 0.1, 200.0);
            (camera.object.position, camera.object.up) = (position, up);
            camera.zoom = zoom;
            camera.update_projection_matrix();
            Self::Orthographic(Box::new(camera))
        } else {
            let mut camera = PerspectiveCamera::new(45.0, WIDTH / HEIGHT, 0.25, 200.0);
            {
                let mut object = camera.node.borrow_mut();
                (object.position, object.up) = (position, up);
            }
            camera.zoom = zoom;
            camera.update_projection_matrix();
            parent = optional(&setup["parent"]).map(|setup| parent_of(&camera.node, setup));
            Self::Perspective(Box::new(camera))
        };

        if let Some(target) = optional(&setup["lookAt"]) {
            match &mut camera {
                Self::Perspective(c) => c.look_at(&vector3(target)),
                Self::Orthographic(c) => c.look_at(&vector3(target)),
            }
        }
        camera.update_matrix_world();
        (camera, parent)
    }

    pub fn as_mut(&mut self) -> CameraMut<'_> {
        match self {
            Self::Perspective(c) => c.as_mut().into(),
            Self::Orthographic(c) => c.as_mut().into(),
        }
    }

    fn with_object<T>(&mut self, f: impl FnOnce(&mut Object3D) -> T) -> T {
        match self {
            Self::Perspective(c) => f(&mut c.node.borrow_mut()),
            Self::Orthographic(c) => f(&mut c.object),
        }
    }

    pub fn update_matrix_world(&mut self) {
        match self {
            Self::Perspective(c) => {
                if let Some(parent) = c.node.parent() {
                    parent.update_matrix_world(false);
                }
                c.update_matrix_world();
            }
            Self::Orthographic(c) => c.update_matrix_world(),
        }
    }

    /// The `camera` and `render` steps, which are the same for every control.
    pub fn apply(&mut self, op: &str, args: &Value) -> bool {
        match (op, args["field"].as_str()) {
            ("render", _) => self.update_matrix_world(),
            ("camera", Some("up")) => self.with_object(|o| o.up = vector3(&args["value"])),
            _ => return false,
        }
        true
    }

    pub fn state(&mut self) -> Map<String, Value> {
        let (zoom, projection) = match self {
            Self::Perspective(c) => (c.zoom, c.projection_matrix.elements[0]),
            Self::Orthographic(c) => (c.zoom, c.projection_matrix.elements[0]),
        };
        let state = self.with_object(|o| {
            let (q, r) = (o.quaternion, o.rotation);
            json!({
                "position": array(&o.position),
                "quaternion": [q.x, q.y, q.z, q.w],
                "rotation": [r.x, r.y, r.z],
                "up": array(&o.up),
                "zoom": zoom,
                "projection": projection,
                "cursor": "",
            })
        });
        let Value::Object(state) = state else {
            unreachable!()
        };
        state
    }
}

/// `node`'s parent, as the scenario places it.
fn parent_of(node: &ObjectRef, setup: &Value) -> ObjectRef {
    let parent = Object3D::new_node();
    {
        let mut object = parent.borrow_mut();
        object.position = vector3(&setup["position"]);
        let q = numbers(&setup["quaternion"]);
        let mut quaternion = Quaternion::default();
        quaternion.set(q[0], q[1], q[2], q[3]).normalize();
        object.set_rotation_from_quaternion(&quaternion);
    }
    parent.add(node);
    parent.update_matrix_world(false);
    parent
}

pub fn array(v: &Vector3) -> Value {
    json!([v.x, v.y, v.z])
}

fn optional(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

pub fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"))
}

pub fn boolean(value: &Value) -> bool {
    value
        .as_bool()
        .unwrap_or_else(|| panic!("{value} is not a boolean"))
}

fn numbers(value: &Value) -> Vec<f64> {
    let values = value
        .as_array()
        .unwrap_or_else(|| panic!("{value} is not an array"));
    values.iter().map(number).collect()
}

pub fn vector3(value: &Value) -> Vector3 {
    let v = numbers(value);
    Vector3::new(v[0], v[1], v[2])
}

fn flag(args: &Value, name: &str) -> bool {
    args[name].as_bool().unwrap_or(false)
}

/// The step's pointer event; the defaults are `pointerEvent()`'s in
/// `run.mjs`.
pub fn pointer(args: &Value) -> PointerEvent {
    PointerEvent {
        pointer_id: args["id"].as_i64().unwrap_or(1) as i32,
        pointer_type: match args["type"].as_str() {
            None | Some("mouse") => PointerType::Mouse,
            Some("pen") => PointerType::Pen,
            Some("touch") => PointerType::Touch,
            Some(other) => panic!("pointer type {other}"),
        },
        button: match args["button"].as_str() {
            None | Some("left") => MouseButton::Left,
            Some("middle") => MouseButton::Middle,
            Some("right") => MouseButton::Right,
            Some(_) => MouseButton::Other,
        },
        client_x: number(&args["x"]),
        client_y: number(&args["y"]),
        ctrl_key: flag(args, "ctrl"),
        meta_key: flag(args, "meta"),
        shift_key: flag(args, "shift"),
    }
}

pub fn wheel(args: &Value) -> WheelEvent {
    WheelEvent {
        client_x: args["x"].as_f64().unwrap_or(0.0),
        client_y: args["y"].as_f64().unwrap_or(0.0),
        delta_x: args["dx"].as_f64().unwrap_or(0.0),
        delta_y: number(&args["dy"]),
        delta_mode: match args["mode"].as_str() {
            None | Some("pixel") => WheelDelta::Pixel,
            Some("line") => WheelDelta::Line,
            Some("page") => WheelDelta::Page,
            Some(other) => panic!("delta mode {other}"),
        },
        ctrl_key: flag(args, "ctrl"),
        meta_key: flag(args, "meta"),
        shift_key: flag(args, "shift"),
    }
}

pub fn key_code(args: &Value) -> KeyCode {
    match args["code"].as_str() {
        Some("KeyA") => KeyCode::KeyA,
        Some("KeyD") => KeyCode::KeyD,
        Some("KeyS") => KeyCode::KeyS,
        Some("KeyW") => KeyCode::KeyW,
        other => panic!("key {other:?}"),
    }
}

pub fn mouse_action(value: &Value) -> MouseAction {
    match value.as_str() {
        Some("ROTATE") => MouseAction::Rotate,
        Some("DOLLY") => MouseAction::Dolly,
        Some("PAN") => MouseAction::Pan,
        None => MouseAction::None,
        Some(other) => panic!("MOUSE.{other}"),
    }
}

pub fn touch_action(value: &Value) -> TouchAction {
    match value.as_str() {
        Some("ROTATE") => TouchAction::Rotate,
        Some("PAN") => TouchAction::Pan,
        Some("DOLLY_PAN") => TouchAction::DollyPan,
        Some("DOLLY_ROTATE") => TouchAction::DollyRotate,
        None => TouchAction::None,
        Some(other) => panic!("TOUCH.{other}"),
    }
}

/// Why `got` is not `want`, if it is not.
fn difference(want: &Value, got: &Value) -> Option<String> {
    match (want, got) {
        (Value::Number(w), Value::Number(g)) => {
            let off = (w.as_f64()? - g.as_f64()?).abs();
            (off > TOLERANCE).then(|| format!("off by {off:e}"))
        }
        (Value::Array(w), Value::Array(g)) if w.len() == g.len() => {
            w.iter().zip(g).find_map(|(w, g)| difference(w, g))
        }
        (Value::Object(w), Value::Object(g)) if w.len() == g.len() => w
            .iter()
            .find_map(|(key, w)| difference(w, g.get(key).unwrap_or(&Value::Null))),
        _ => (want != got).then(|| "different".to_string()),
    }
}

/// Replays every scenario of `<control>.mjs` on the port `driver` builds from
/// its setup.
pub fn assert_matches_three_js(control: &str, driver: impl Fn(&Value) -> Box<dyn Driver>) {
    let scenarios = reference(control);
    for (name, scenario) in scenarios.as_object().expect("scenarios by name") {
        let mut port = driver(&scenario["setup"]);
        // `state` holds only what changed, so a field keeps its last value.
        let mut want = Map::new();

        let steps = scenario["steps"].as_array().expect("steps");
        for (index, step) in steps.iter().enumerate() {
            let op = step[0].as_str().expect("op");
            let returned = match op {
                "start" => None,
                _ => port.apply(op, &step[1]),
            };
            let mut got = port.state();
            want.extend(step[2].as_object().expect("state").clone());
            if let Some(returned) = returned {
                got.insert("returned".into(), json!(returned));
            }

            for (field, want) in &want {
                let got = match got.get(field) {
                    Some(got) => got,
                    // A boolean the JS returns and this call on the port does
                    // not.
                    None if field == "returned" => continue,
                    None => panic!("the {control} driver does not report `{field}`"),
                };
                if let Some(why) = difference(want, got) {
                    panic!(
                        "{control} / {name}, step {index} ({op} {}): {field} is {got}, \
                         three.js has {want} ({why})",
                        step[1]
                    );
                }
            }
        }
        println!("{control} / {name}: {} steps match three.js", steps.len());
    }
}

/// What three.js does. Without Node or the pinned checkout there is no gate, so
/// either missing is a failure.
fn reference(control: &str) -> Value {
    let three = three_rs::testing::three_js_dir();
    assert!(
        three.join("examples/jsm/controls").is_dir(),
        "missing three.js at {} (set THREE_JS_DIR)",
        three.display()
    );
    let output = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(SCRIPT))
        .arg(three)
        .arg(control)
        .output()
        .unwrap_or_else(|err| panic!("{SCRIPT} needs node on PATH: {err}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{SCRIPT} {control}: {stderr}");
    serde_json::from_slice(&output.stdout).expect("the script prints JSON")
}
