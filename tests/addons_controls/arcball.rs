//! `ArcballControls`, behind [`Driver`].

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{
    ArcballControls, ArcballInput, ArcballKey, ArcballOperation, Controls, MouseButton,
};
use three_rs::core::ObjectRef;

use crate::drag::create_objects;
use crate::drivers::{apply_connection, names};
use crate::replay::{
    array, boolean, number, pointer, vector3, wheel, Camera, Driver, HEIGHT, WIDTH,
};

pub struct Arcball {
    controls: ArcballControls,
    camera: Camera,
    scene: Option<ObjectRef>,
    /// `performance.now()`.
    now: f64,
    copied: Value,
}

impl Arcball {
    pub fn new(setup: &Value) -> Self {
        let mut camera = Camera::new(setup).0;
        let scene = (setup["scene"] != false).then(|| create_objects().0);
        let mut controls = ArcballControls::new(camera.as_dyn(), scene.as_ref());
        controls.set_element_size(WIDTH, HEIGHT);
        Self {
            controls,
            camera,
            scene,
            now: 0.0,
            copied: Value::Null,
        }
    }

    fn set(&mut self, field: &str, value: &Value) {
        let c = &mut self.controls;
        match field {
            "target" => c.target = vector3(value),
            "enabled" => c.enabled = boolean(value),
            "enableAnimations" => c.enable_animations = boolean(value),
            "enableFocus" => c.enable_focus = boolean(value),
            "enableGrid" => c.enable_grid = boolean(value),
            "enablePan" => c.enable_pan = boolean(value),
            "enableRotate" => c.enable_rotate = boolean(value),
            "enableZoom" => c.enable_zoom = boolean(value),
            "adjustNearFar" => c.adjust_near_far = boolean(value),
            "cursorZoom" => c.cursor_zoom = boolean(value),
            "dampingFactor" => c.damping_factor = number(value),
            "wMax" => c.w_max = number(value),
            "minDistance" => c.min_distance = number(value),
            "maxDistance" => c.max_distance = number(value),
            "minFov" => c.min_fov = number(value),
            "maxFov" => c.max_fov = number(value),
            "minZoom" => c.min_zoom = number(value),
            "maxZoom" => c.max_zoom = number(value),
            _ => panic!("no field {field}"),
        }
    }

    fn call(&mut self, method: &str, args: &Value) {
        let (c, camera) = (&mut self.controls, self.camera.as_dyn());
        match method {
            "activateGizmos" => c.activate_gizmos(boolean(&args[0])),
            "copyState" => {
                self.copied = serde_json::from_str(&c.copy_state(camera)).expect("JSON");
            }
            "dispose" => c.dispose(),
            "disposeGrid" => c.dispose_grid(),
            "reset" => c.reset(camera),
            "saveState" => c.save_state(camera),
            "setGizmosVisible" => c.set_gizmos_visible(boolean(&args[0])),
            "setTbRadius" => c.set_tb_radius(camera, number(&args[0])),
            _ => panic!("no method {method}"),
        }
    }

    fn mouse_action(&mut self, args: &Value) -> bool {
        let input = match args["mouse"].as_str() {
            Some("WHEEL") => ArcballInput::Wheel,
            Some("left") => ArcballInput::Button(MouseButton::Left),
            Some("right") => ArcballInput::Button(MouseButton::Right),
            _ => ArcballInput::Button(MouseButton::Other),
        };
        let key = args["key"].as_str().map(|key| match key {
            "SHIFT" => ArcballKey::Shift,
            _ => ArcballKey::Ctrl,
        });
        let operation = match args["operation"].as_str() {
            None => return self.controls.unset_mouse_action(input, key),
            Some("PAN") => ArcballOperation::Pan,
            Some("ROTATE") => ArcballOperation::Rotate,
            Some("ZOOM") => ArcballOperation::Zoom,
            Some("FOV") => ArcballOperation::Fov,
            Some(other) => panic!("no operation {other}"),
        };
        self.controls.set_mouse_action(operation, input, key)
    }
}

impl Driver for Arcball {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        if let ("render", Some(scene)) = (op, &self.scene) {
            scene.update_matrix_world(false);
        }
        if apply_connection(&mut self.controls, op, args) || self.camera.apply(op, args) {
            return None;
        }

        let (now, name) = (self.now, |key: &str| args[key].as_str().expect("a name"));
        let (controls, camera) = (&mut self.controls, self.camera.as_dyn());
        match op {
            "down" => controls.pointer_down(camera, &pointer(args), now),
            "move" => controls.pointer_move(camera, &pointer(args), now),
            "up" => controls.pointer_up(camera, &pointer(args), now),
            "cancel" => controls.pointer_cancel(&pointer(args)),
            "wheel" => {
                controls.wheel(camera, &wheel(args));
            }
            "wait" => {
                self.now += number(&args["ms"]);
                if args["frame"] == true {
                    controls.animate(camera, self.now);
                }
            }
            "update" => controls.update(camera),
            "setcamera" => controls.set_camera(camera),
            "restore" => controls
                .set_state_from_json(camera, &args["state"].to_string())
                .expect("a state"),
            "resize" => {
                let (width, height) = (number(&args["width"]), number(&args["height"]));
                if let Camera::Perspective(c) = &mut self.camera {
                    c.aspect = width / height;
                    c.update_projection_matrix();
                }
                controls.set_element_size(width, height);
                controls.handle_resize(self.camera.as_dyn());
            }
            "mouseaction" => return Some(self.mouse_action(args)),
            "set" => self.set(name("field"), &args["value"]),
            "call" => self.call(name("method"), &args["args"]),
            _ => panic!("no step {op}"),
        }
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        let (near, far) = match &self.camera {
            Camera::Perspective(c) => (c.near, c.far),
            Camera::Orthographic(c) => (c.near, c.far),
        };
        let placed = |object: &ObjectRef| {
            let o = object.borrow();
            let (p, q) = (o.position, o.quaternion);
            vec![p.x, p.y, p.z, q.x, q.y, q.z, q.w]
        };
        let first_x = |object: &ObjectRef| {
            let object = object.borrow();
            let geometry = &object.line().expect("a line").geometry;
            geometry.get_attribute("position").expect("points").get_x(0)
        };

        let gizmos = self.controls.gizmos().clone();
        let circle = gizmos.children()[0].clone();
        let mut gizmos_placed = placed(&gizmos);
        gizmos_placed.extend(gizmos.borrow().scale.to_array());
        let children = self.scene.as_ref().map_or(Vec::new(), ObjectRef::children);
        let grid = children
            .iter()
            .find(|o| o.borrow().object_type == "GridHelper")
            .map(|grid| {
                let mut state = placed(grid);
                state.push(first_x(grid));
                state
            });
        let opacity = circle.borrow().material().expect("a material").opacity;

        let own = json!({
            "target": array(&self.controls.target),
            "events": names(self.controls.take_events()),
            "near": near,
            "far": far,
            "gizmos": gizmos_placed,
            "radius": first_x(&circle),
            "opacity": opacity,
            "visible": gizmos.borrow().visible,
            "grid": grid,
            "sceneChildren": children.len(),
            "animating": self.controls.is_animating(),
            "copied": self.copied,
        });
        state.extend(own.as_object().expect("an object").clone());
        state
    }
}
