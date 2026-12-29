//! Build for wasm32, then run wasm-bindgen --target web and initialize
//! the module in a page. Success sets data-css2d="passed" on the body.

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
fn main() {
    use three_rs::addons::renderers::{Css2DObject, Css2DRenderer};
    use three_rs::{PerspectiveCamera, Scene, Vector2};

    console_error_panic_hook::set_once();
    let body = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .body()
        .unwrap();
    let mut renderer = Css2DRenderer::with_dom_element(None);
    renderer.set_size(800.0, 600.0);
    let container = renderer.dom_element().unwrap().clone();
    body.append_child(&container).unwrap();
    assert_eq!(container.client_width(), 800);
    assert_eq!(container.client_height(), 600);
    assert_eq!(
        container.style().get_property_value("overflow").unwrap(),
        "hidden"
    );

    let scene = Scene::new();
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;
    let node = Css2DObject::with_html_element(None);
    let element = Css2DObject::html_element(&node).unwrap();
    element.set_inner_html("<span>Price</span>");
    let style = |key| element.style().get_property_value(key).unwrap();
    assert_eq!(style("position"), "absolute");
    assert_eq!(style("user-select"), "none");
    assert_eq!(element.get_attribute("draggable").as_deref(), Some("false"));
    {
        let mut object = node.borrow_mut();
        let label = object.css2d_object_mut().unwrap();
        label.center = Vector2::new(0.25, 1.0);
        label.rotation_2d = 0.5;
    }
    scene.add(&node);
    renderer.render(&scene, &mut camera);
    assert!(element.is_connected());
    assert_eq!(style("transform-origin"), "25% 100%");
    assert_eq!(
        style("transform"),
        "translate(-25%, -100%) translate(400px, 300px) rotate(-0.5rad)"
    );
    assert_eq!(style("z-index"), "1");

    let copy = node.borrow().clone().into_node();
    let other = Css2DObject::html_element(&copy).unwrap();
    assert!(!other.is_connected());
    assert_eq!(other.inner_html(), element.inner_html());
    node.add(&copy);
    renderer.render(&scene, &mut camera);
    assert!(other.is_connected());
    assert_eq!(style("z-index"), "2");
    renderer.sort_objects = false;
    node.borrow_mut().visible = false;
    renderer.render(&scene, &mut camera);
    assert_eq!(style("display"), "none");
    assert_eq!(other.style().get_property_value("display").unwrap(), "none");
    node.borrow_mut().visible = true;
    renderer.render(&scene, &mut camera);
    assert_eq!(style("display"), "");
    assert_eq!(style("z-index"), "2");
    scene.add(&copy);
    assert!(!other.is_connected());
    assert!(element.is_connected());
    node.add(&copy);
    renderer.render(&scene, &mut camera);
    node.remove_from_parent();
    assert!(!element.is_connected() && !other.is_connected());
    container.remove();
    body.set_attribute("data-css2d", "passed").unwrap();
}
