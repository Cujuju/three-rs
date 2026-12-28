//! Reads a fixture, makes its calls on a port, and compares.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{
    KeyCode, MouseAction, MouseButton, OrbitCamera, PointerEvent, PointerType, TouchAction,
    WheelDelta, WheelEvent,
};
use three_rs::cameras::{OrthographicCamera, PerspectiveCamera};
use three_rs::core::{Object3D, ObjectRef};
use three_rs::math::{Quaternion, Vector3};

/// How close the ports have to be. Both sides are f64 doing the same
/// operations in the same order; the slack is for the last bits of
/// reassociation.
pub const TOLERANCE: f64 = 1e-9;

pub const WIDTH: f64 = 800.0;
pub const HEIGHT: f64 = 500.0;

const SCRIPT: &str = "tools/controls_reference.mjs";
const FIXTURES: &str = "tests/fixtures/controls";

/// One port, driven by a fixture's steps.
pub trait Driver {
    /// Makes the call `op` names. Returns what the JS method returned, if the
    /// port returns it too.
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool>;

    /// The state the reference records, by the same names. `events` and
    /// `requests` are those since the last call.
    fn state(&mut self) -> Map<String, Value>;
}

/// The scenario's camera, of either kind.
pub enum Camera {
    Perspective(PerspectiveCamera),
    Orthographic(OrthographicCamera),
}

impl Camera {
    /// `createCamera()` in `tools/controls_reference/run.mjs`. The parent is
    /// returned to be kept alive.
    pub fn new(setup: &Value) -> (Self, Option<ObjectRef>) {
        let setup = &setup["camera"];
        let mut camera = if setup["type"] == "orthographic" {
            Self::Orthographic(OrthographicCamera::new(-8.0, 8.0, 5.0, -5.0, 0.1, 200.0))
        } else {
            Self::Perspective(PerspectiveCamera::new(45.0, WIDTH / HEIGHT, 0.25, 200.0))
        };

        let node = camera.node();
        node.borrow_mut().position =
            optional(&setup["position"]).map_or(Vector3::new(3.0, 4.0, 5.0), vector3);
        if let Some(up) = optional(&setup["up"]) {
            node.borrow_mut().up = vector3(up);
        }
        camera.set_zoom(optional(&setup["zoom"]).map_or(1.0, number));

        let parent = optional(&setup["parent"]).map(|parent| {
            let object = Object3D::new_node();
            {
                let mut object = object.borrow_mut();
                object.position = vector3(&parent["position"]);
                let q = numbers(&parent["quaternion"]);
                let mut quaternion = Quaternion::default();
                quaternion.set(q[0], q[1], q[2], q[3]).normalize();
                object.set_rotation_from_quaternion(&quaternion);
            }
            object.add(&node);
            object.update_matrix_world(false);
            object
        });
        if let Some(target) = optional(&setup["lookAt"]) {
            node.look_at(&vector3(target));
        }
        camera.update_matrix_world();
        (camera, parent)
    }

    pub fn node(&self) -> ObjectRef {
        match self {
            Self::Perspective(c) => c.node.clone(),
            Self::Orthographic(c) => c.node.clone(),
        }
    }

    pub fn as_dyn(&mut self) -> &mut dyn OrbitCamera {
        match self {
            Self::Perspective(c) => c,
            Self::Orthographic(c) => c,
        }
    }

    fn set_zoom(&mut self, zoom: f64) {
        match self {
            Self::Perspective(c) => {
                c.zoom = zoom;
                c.update_projection_matrix();
            }
            Self::Orthographic(c) => {
                c.zoom = zoom;
                c.update_projection_matrix();
            }
        }
    }

    pub fn update_matrix_world(&mut self) {
        if let Some(parent) = self.node().parent() {
            parent.update_matrix_world(false);
        }
        match self {
            Self::Perspective(c) => c.update_matrix_world(),
            Self::Orthographic(c) => c.update_matrix_world(),
        }
    }

    /// The `camera` and `render` steps, which are the same for every control.
    pub fn apply(&mut self, op: &str, args: &Value) -> bool {
        match (op, args["field"].as_str()) {
            ("render", _) => self.update_matrix_world(),
            ("camera", Some("up")) => self.node().borrow_mut().up = vector3(&args["value"]),
            _ => return false,
        }
        true
    }

    pub fn state(&self) -> Map<String, Value> {
        let (zoom, projection) = match self {
            Self::Perspective(c) => (c.zoom, c.projection_matrix.elements[0]),
            Self::Orthographic(c) => (c.zoom, c.projection_matrix.elements[0]),
        };
        let node = self.node();
        let o = node.borrow();
        let (q, r) = (o.quaternion, o.rotation);
        let state = json!({
            "position": array(&o.position),
            "quaternion": [q.x, q.y, q.z, q.w],
            "rotation": [r.x, r.y, r.z],
            "up": array(&o.up),
            "zoom": zoom,
            "projection": projection,
            "cursor": "",
            "requests": [],
        });
        let Value::Object(state) = state else {
            unreachable!()
        };
        state
    }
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

/// Replays every scenario of `<control>.json` on the port `driver` builds from
/// its setup.
pub fn assert_matches_fixture(control: &str, driver: impl Fn(&Value) -> Box<dyn Driver>) {
    let path = root().join(FIXTURES).join(format!("{control}.json"));
    let fixture: Value = serde_json::from_str(&read(&path)).expect("the fixture is JSON");

    for (name, scenario) in fixture.as_object().expect("the fixture is an object") {
        let mut port = driver(&scenario["setup"]);
        // `state` holds only what changed, so a field keeps its last value.
        let mut want = Map::new();
        let mut previous_direction_y = None;

        let steps = scenario["steps"].as_array().expect("steps");
        for (index, step) in steps.iter().enumerate() {
            let op = step[0].as_str().expect("op");
            let returned = match op {
                "start" => None,
                _ => port.apply(op, &step[1]),
            };
            let mut got = port.state();
            for (field, value) in step[2].as_object().expect("state") {
                want.insert(field.clone(), value.clone());
            }
            // For local -Z, direction.y is -m23. Select the whole pose from the
            // preceding frame, before comparing any component of this move.
            if let Some(pose) = step[1]["exactPolePose"].as_object() {
                let sine = previous_direction_y.expect("pole entry");
                if sine >= 1.0 {
                    want.extend(pose.clone());
                } else {
                    assert_eq!(sine, 1.0_f64.next_down());
                }
            }
            previous_direction_y = got.get("direction").and_then(|v| v[1].as_f64());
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

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Under `CI` a missing checkout or node is a failure; locally it is a skip.
fn skip(reason: &str) {
    assert!(
        std::env::var_os("CI").is_none(),
        "the three.js re-run cannot run: {reason}"
    );
    eprintln!("not re-running three.js: {reason}");
}

/// Runs the reference script again; it has to write the committed fixtures.
pub fn assert_fixtures_are_current() {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/controls").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("controls");
    let output = match Command::new("node")
        .arg(root().join(SCRIPT))
        .arg(&three)
        .arg(&out)
        .output()
    {
        Ok(output) => output,
        Err(error) => return skip(&format!("cannot run node ({error})")),
    };
    assert!(
        output.status.success(),
        "{SCRIPT} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let committed = std::fs::read_dir(root().join(FIXTURES)).expect("the fixtures");
    for entry in committed {
        let path = entry.expect("a fixture").path();
        let name = path.file_name().expect("a file name");
        let want: Value = serde_json::from_str(&read(&out.join(name))).expect("JSON");
        let got: Value = serde_json::from_str(&read(&path)).expect("JSON");
        assert!(
            same(&want, &got),
            "{} is stale: run `node {SCRIPT}`",
            path.display()
        );
    }
}

/// Equal, with the tolerance: V8's `sin` and `atan2` may differ in the last
/// bit between versions of node.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => difference(a, b).is_none(),
    }
}
