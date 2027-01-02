//! `ArcballControls`.

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{
    ArcballControls, ArcballInput, ArcballKey, ArcballOperation, ArcballStateError, ControlsEvent,
    MouseButton, PointerEvent, PointerType,
};
use three_rs::cameras::PerspectiveCamera;
use three_rs::core::{Object3D, ObjectRef};
use three_rs::math::Vector3;

use crate::drag::create_objects;
use crate::replay::{
    array, assert_matches_three_js, boolean, number, pointer, vector3, wheel, Camera, Driver,
    HEIGHT, WIDTH,
};

struct Arcball {
    controls: ArcballControls,
    camera: Camera,
    scene: Option<ObjectRef>,
    /// `performance.now()`.
    now: f64,
    copied: Value,
}

impl Arcball {
    fn new(setup: &Value) -> Self {
        let mut camera = Camera::new(setup).0;
        let scene = (setup["scene"] != false).then(|| create_objects().0);
        let mut controls = ArcballControls::new(&mut camera.as_mut(), scene.as_ref());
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
        let (c, camera) = (&mut self.controls, &mut self.camera.as_mut());
        match method {
            "activateGizmos" => c.activate_gizmos(boolean(&args[0])),
            "copyState" => {
                self.copied = serde_json::from_str(&c.copy_state(camera)).expect("JSON");
            }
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
        if self.camera.apply(op, args) {
            return None;
        }

        let (now, name) = (self.now, |key: &str| args[key].as_str().expect("a name"));
        match op {
            "set" => {
                self.set(name("field"), &args["value"]);
                return None;
            }
            "call" => {
                self.call(name("method"), &args["args"]);
                return None;
            }
            "mouseaction" => return Some(self.mouse_action(args)),
            "resize" => {
                let (width, height) = (number(&args["width"]), number(&args["height"]));
                if let Camera::Perspective(c) = &mut self.camera {
                    c.aspect = width / height;
                    c.update_projection_matrix();
                }
                self.controls.set_element_size(width, height);
                self.controls.handle_resize(&self.camera.as_mut());
                return None;
            }
            _ => {}
        }

        let (controls, camera) = (&mut self.controls, &mut self.camera.as_mut());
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

        let events = self.controls.take_events().into_iter();
        let events: Value = events.map(ControlsEvent::type_name).collect();
        let own = json!({
            "target": array(&self.controls.target),
            "events": events,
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

#[test]
fn arcball_controls_match_three_js() {
    assert_matches_three_js("arcball", |setup| Box::new(Arcball::new(setup)));
}

fn camera() -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(45.0, 1.6, 0.25, 200.0);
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

fn mouse(x: f64) -> PointerEvent {
    PointerEvent {
        client_x: x,
        client_y: 250.0,
        ..Default::default()
    }
}

fn new_controls(camera: &mut PerspectiveCamera) -> ArcballControls {
    let mut controls = ArcballControls::new(camera, None);
    controls.set_element_size(WIDTH, HEIGHT);
    controls
}

fn position(camera: &PerspectiveCamera) -> Vector3 {
    camera.node.borrow().position
}

fn drag(controls: &mut ArcballControls, camera: &mut PerspectiveCamera) {
    controls.pointer_down(camera, &mouse(400.0), 0.0);
    controls.pointer_move(camera, &mouse(500.0), 400.0);
    controls.pointer_up(camera, &mouse(500.0), 800.0);
}

/// Three reads back `undefined` for the target it wrote.
#[test]
fn a_copied_state_brings_back_the_camera_and_the_target() {
    let mut camera = camera();
    let mut controls = new_controls(&mut camera);
    controls.target = Vector3::new(1.0, 0.5, -2.0);
    controls.update(&mut camera);
    drag(&mut controls, &mut camera);
    let copied = controls.copy_state(&camera);
    let (target, copied_position) = (controls.target, position(&camera));

    drag(&mut controls, &mut camera);
    controls.target = Vector3::ZERO;
    assert!(position(&camera).distance_to(&copied_position) > 0.1);

    controls.set_state_from_json(&mut camera, &copied).unwrap();
    assert_eq!(controls.target, target);
    assert!(position(&camera).distance_to(&copied_position) < 1e-9);
}

#[test]
fn a_bad_state_is_an_error_and_changes_nothing() {
    let mut camera = camera();
    let mut controls = new_controls(&mut camera);
    let before = controls.copy_state(&camera);
    controls.take_events();

    let mut paste = |json: &str| controls.set_state_from_json(&mut camera, json);
    assert!(matches!(paste("{"), Err(ArcballStateError::Json(_))));
    assert_eq!(paste("{}"), Ok(()));
    assert_eq!(
        paste(r#"{ "arcballState": {} }"#),
        Err(ArcballStateError::Field("target"))
    );
    let without_fov = before.replace("cameraFov", "fov");
    assert_eq!(
        paste(&without_fov),
        Err(ArcballStateError::Field("cameraFov"))
    );

    assert_eq!(controls.copy_state(&camera), before);
    assert_eq!(controls.take_events(), []);
}

/// Events no one takes do not pile up over the frames.
#[test]
fn undrained_arcball_events_are_dropped() {
    let queued_after = |frames: usize| {
        let mut camera = camera();
        let mut controls = new_controls(&mut camera);
        controls.enable_animations = false;
        for _ in 0..frames {
            drag(&mut controls, &mut camera);
            controls.animate(&mut camera, 800.0);
        }
        controls.take_events()
    };
    let events = queued_after(100);
    assert!(events.contains(&ControlsEvent::End));
    assert_eq!(events, queued_after(2));
}

/// A collapsed element gives finite positions.
#[test]
fn a_zero_sized_element_keeps_the_arcball_finite() {
    let mut camera = camera();
    let mut controls = ArcballControls::new(&mut camera, None);
    controls.set_element_size(0.0, 0.0);
    controls.pointer_down(&mut camera, &finger(1, 0.0, 0.0), 0.0);
    controls.pointer_move(&mut camera, &finger(1, 1.0, 1.0), 16.0);
    controls.pointer_down(&mut camera, &finger(2, 0.0, 0.0), 32.0);
    controls.pointer_move(&mut camera, &finger(2, 1.0, 1.0), 48.0);
    let position = position(&camera);
    assert!(position.length().is_finite(), "{position:?}");
}

/// `dispose()`.
#[test]
fn dropped_controls_take_the_gizmos_and_the_grid_out_of_the_scene() {
    let scene = Object3D::new_node();
    let mut camera = camera();
    let mut controls = ArcballControls::new(&mut camera, Some(&scene));
    controls.enable_grid = true;
    let right = PointerEvent {
        button: MouseButton::Right,
        ..mouse(400.0)
    };
    controls.pointer_down(&mut camera, &right, 0.0);
    assert_eq!(scene.children().len(), 2);
    drop(controls);
    assert!(scene.children().is_empty());
}
