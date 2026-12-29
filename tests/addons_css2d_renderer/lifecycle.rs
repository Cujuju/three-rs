use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::addons::renderers::Css2DElement;

use super::*;

#[derive(Clone)]
struct Element {
    name: &'static str,
    attached: Cell<bool>,
    trace: Rc<RefCell<Vec<Value>>>,
}

impl Css2DElement for Element {
    fn set_visible(&self, visible: bool) {
        self.trace
            .borrow_mut()
            .push(json!([self.name, "visible", visible]));
    }

    fn present(&self, _: &Css2DRenderer, label: &Css2DLabel) {
        let (origin, transform) = label.css_transform();
        self.trace
            .borrow_mut()
            .push(json!([self.name, "present", origin, transform]));
        self.attached.set(true);
    }

    fn set_z_index(&self, index: usize) {
        self.trace.borrow_mut().push(json!([self.name, "z", index]));
    }

    fn detach(&self) {
        if self.attached.replace(false) {
            self.trace.borrow_mut().push(json!([self.name, "detach"]));
        }
    }

    fn clone_element(&self) -> Rc<dyn Css2DElement> {
        Rc::new(Self {
            attached: Cell::new(false),
            ..self.clone()
        })
    }
}

pub(super) fn trace(cs: CoordinateSystem) -> Value {
    let scene = Scene::new();
    let mut camera = perspective_camera(50.0, 1.0, 0.1, 2000.0, cs);
    camera.node.borrow_mut().position.z = 5.0;
    let mut renderer = make_renderer(WIDTH, HEIGHT);
    let trace = Rc::new(RefCell::new(Vec::new()));
    let label = |name| {
        let element = Rc::new(Element {
            name,
            attached: Cell::new(false),
            trace: trace.clone(),
        });
        let node = Css2DObject::with_element(element.clone());
        let before = trace.clone();
        let camera_id = camera.node.borrow().id;
        let root = scene.node.downgrade();
        {
            let mut object = node.borrow_mut();
            let binding = object.css2d.as_mut().unwrap();
            binding.on_before_render = Some(Rc::new(move |node, renderer, scene, camera| {
                assert!(ObjectRef::ptr_eq(scene, &root.upgrade().unwrap()));
                assert_eq!(camera.id(), camera_id);
                assert_eq!(renderer.get_size(), (WIDTH, HEIGHT));
                before.borrow_mut().push(json!([name, "before"]));
                let mut object = node.borrow_mut();
                let label = object.css2d_object_mut().unwrap();
                label.center = Vector2::new(0.25, 1.0);
                label.rotation_2d = 0.5;
            }));
            binding.on_after_render = Some(Rc::new(move |node, _, _, _| {
                element
                    .trace
                    .borrow_mut()
                    .push(json!([name, "after", element.attached.get()]));
                if name == "child" {
                    node.parent().unwrap().borrow_mut().render_order = 1.0;
                }
            }));
        }
        node
    };
    let parent = label("parent");
    let child = label("child");
    child.borrow_mut().render_order = 0.5;
    parent.add(&child);
    scene.add(&parent);
    fn render(
        renderer: &Css2DRenderer,
        scene: &Scene,
        camera: &mut (impl three_rs::RenderCamera + ?Sized),
    ) {
        renderer.render(scene, camera);
    }
    render(&renderer, &scene, &mut camera);
    child.borrow_mut().layers.set(1);
    renderer.render(&scene, &mut camera);
    renderer.sort_objects = false;
    parent.borrow_mut().visible = false;
    renderer.render(&scene, &mut camera);
    parent.remove_from_parent();
    Value::Array(trace.take())
}

#[test]
fn cloned_label_has_an_independent_element_and_removal_listener() {
    let trace = Rc::new(RefCell::new(Vec::new()));
    let original = Rc::new(Element {
        name: "price",
        attached: Cell::new(false),
        trace: trace.clone(),
    });
    let node = Css2DObject::with_element(original.clone());
    node.borrow_mut().css2d.as_mut().unwrap().on_after_render =
        Some(Rc::new(|_, _, _, _| panic!("copied a render hook")));
    let copy = node.borrow().clone().into_node();
    let scene = Scene::new();
    scene.add(&copy);
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;
    let mut renderer = make_renderer(WIDTH, HEIGHT);
    renderer.sort_objects = false;
    renderer.render(&scene, &mut camera);
    assert!(!original.attached.get());
    node.add(&copy);
    assert_eq!(
        trace.take(),
        vec![
            json!(["price", "visible", true]),
            json!([
                "price",
                "present",
                "50% 50%",
                "translate(-50%, -50%) translate(400px, 300px) rotate(0rad)"
            ]),
            json!(["price", "detach"]),
        ]
    );
}
