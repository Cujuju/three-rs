//! `DragControls`.

use std::rc::Rc;

use serde_json::{json, Map, Value};
use three_rs::addons::controls::{DragControls, DragControlsEvent};
use three_rs::core::{Object3D, ObjectRef};
use three_rs::geometries::box_geometry_default;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::objects::{Group, Mesh};

use crate::replay::{
    assert_matches_three_js, boolean, mouse_action, number, pointer, touch_action, Camera, Driver,
    HEIGHT, WIDTH,
};

struct Drag {
    controls: DragControls,
    camera: Camera,
    scene: ObjectRef,
    objects: Vec<(&'static str, ObjectRef)>,
    events: Vec<DragControlsEvent>,
}

/// `createObjects()` in `tools/controls_reference/run.mjs`: the scene, and
/// its objects by name.
pub fn create_objects() -> (ObjectRef, Vec<(&'static str, ObjectRef)>) {
    let cube = |x, y, z| {
        let node = Mesh::new(
            Rc::new(box_geometry_default()),
            MeshBasicNodeMaterial::default(),
        );
        node.borrow_mut().position.set(x, y, z);
        node
    };

    let scene = Object3D::new_node();
    let outer = Group::new();
    {
        let mut outer = outer.borrow_mut();
        outer.position.set(1.5, 0.5, -0.5);
        outer.set_rotation(0.3, 0.4, -0.2);
        outer.scale.set(1.5, 1.2, 0.8);
    }
    let inner = Group::new();
    inner.borrow_mut().position.set(0.2, 0.3, 0.1);
    let a = cube(-1.5, 0.0, 0.0);
    let b = cube(0.0, 0.0, 0.0);
    let c = cube(0.0, 1.4, 0.0);
    scene.add(&a);
    scene.add(&outer);
    outer.add(&inner);
    inner.add(&b);
    b.add(&c);
    scene.update_matrix_world(false);

    let objects = vec![
        ("a", a),
        ("b", b),
        ("c", c),
        ("inner", inner),
        ("outer", outer),
    ];
    (scene, objects)
}

impl Drag {
    fn new(setup: &Value) -> Self {
        let (scene, objects) = create_objects();
        let default = json!(["a", "outer"]);
        let draggable = match &setup["objects"] {
            Value::Null => &default,
            names => names,
        };
        let draggable = draggable.as_array().expect("objects").iter();
        let mut controls = DragControls::new(
            draggable
                .map(|name| {
                    let found = objects.iter().find(|(n, _)| name == n);
                    found.expect("an object of that name").1.clone()
                })
                .collect(),
        );
        controls.set_element_size(WIDTH, HEIGHT);

        Self {
            controls,
            camera: Camera::new(setup).0,
            scene,
            objects,
            events: Vec::new(),
        }
    }

    fn set(&mut self, field: &str, value: &Value) {
        let controls = &mut self.controls;
        match field {
            "enabled" => controls.enabled = boolean(value),
            "mouseButtons.LEFT" => controls.mouse_buttons.left = mouse_action(value),
            "recursive" => controls.recursive = boolean(value),
            "rotateSpeed" => controls.rotate_speed = number(value),
            "touches.ONE" => controls.touch = touch_action(value),
            "transformGroup" => controls.transform_group = boolean(value),
            _ => panic!("no field {field}"),
        }
    }
}

impl Driver for Drag {
    fn apply(&mut self, op: &str, args: &Value) -> Option<bool> {
        if op == "render" {
            self.scene.update_matrix_world(false);
        }
        if self.camera.apply(op, args) {
            return None;
        }

        if op == "set" {
            self.set(args["field"].as_str().expect("field"), &args["value"]);
            return None;
        }

        let (controls, camera) = (&mut self.controls, &self.camera.as_mut());
        let events = match op {
            "down" => controls.pointer_down(camera, &pointer(args)),
            "move" => controls.pointer_move(camera, &pointer(args)),
            "up" => controls.pointer_up(),
            _ => panic!("no step {op}"),
        };
        self.events.extend(events);
        None
    }

    fn state(&mut self) -> Map<String, Value> {
        let mut state = self.camera.state();
        for (name, object) in &self.objects {
            let o = object.borrow();
            let (p, q) = (o.position, o.quaternion);
            state.insert((*name).into(), json!([p.x, p.y, p.z, q.x, q.y, q.z, q.w]));
        }
        let name_of = |object: &ObjectRef| {
            let mut objects = self.objects.iter();
            objects
                .find(|(_, o)| ObjectRef::ptr_eq(o, object))
                .map(|o| o.0)
        };
        let events = self.events.iter().map(|e| {
            let name = name_of(e.object()).expect("an object of the scene");
            format!("{}:{name}", e.type_name())
        });
        state.insert("events".into(), events.collect());
        state.insert("cursor".into(), json!(self.controls.cursor_icon().as_css()));
        self.events.clear();
        state
    }
}

#[test]
fn drag_controls_match_three_js() {
    assert_matches_three_js("drag", |setup| Box::new(Drag::new(setup)));
}
