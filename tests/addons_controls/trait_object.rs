//! What the fixtures cannot show: every port behind `dyn Controls`, and where
//! a port departs from the JS on purpose.

use three_rs::addons::controls::{
    ArcballControls, Controls, ControlsEvent, DragControls, FirstPersonControls, FlyControls,
    KeyCode, MapControls, MouseButton, OrbitControls, PointerEvent, PointerLockControls,
    PointerType, TrackballControls, TransformControls,
};
use three_rs::cameras::PerspectiveCamera;
use three_rs::math::Vector3;

pub fn camera() -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(45.0, 1.6, 0.25, 200.0);
    camera.node.borrow_mut().position.set(3.0, 4.0, 5.0);
    camera.update_matrix_world();
    camera
}

pub fn finger(pointer_id: i32, x: f64, y: f64) -> PointerEvent {
    PointerEvent {
        pointer_id,
        pointer_type: PointerType::Touch,
        client_x: x,
        client_y: y,
        ..Default::default()
    }
}

/// A host can hold any of the controls, switch them on and off, and step them.
#[test]
fn every_port_is_a_dyn_controls() {
    let mut camera = camera();
    let all: Vec<Box<dyn Controls>> = vec![
        Box::new(OrbitControls::new(&mut camera)),
        Box::new(MapControls::new(&mut camera)),
        Box::new(TrackballControls::new(&mut camera)),
        Box::new(FlyControls::new()),
        Box::new(FirstPersonControls::new(&camera.node)),
        Box::new(PointerLockControls::new()),
        Box::new(DragControls::new(Vec::new())),
        Box::new(TransformControls::new()),
        Box::new(ArcballControls::new(&mut camera, None)),
    ];
    for mut controls in all {
        assert!(controls.enabled());
        assert!(controls.is_connected());
        controls.set_enabled(false);
        assert!(!controls.enabled());
        controls.set_enabled(true);

        controls.disconnect();
        assert!(!controls.is_connected());
        controls.connect(640.0, 480.0);
        assert!(controls.is_connected());

        controls.update(&mut camera, 1.0 / 60.0);
        controls.dispose();
        assert!(!controls.is_connected());
    }
}

/// `Controls::update` is the port's own `update` with its delta.
#[test]
fn the_trait_s_update_steps_the_port() {
    let mut camera = camera();
    let mut fly = FlyControls::new();
    fly.key_down(KeyCode::KeyD, false);
    let before = camera.node.borrow().position;
    Controls::update(&mut fly, &mut camera, 0.5);
    let moved = camera.node.borrow().position.distance_to(&before);
    assert!((moved - 0.5).abs() < 1e-9, "moved {moved}");
    assert_eq!(fly.take_events(), [ControlsEvent::Change]);
}

/// With the trait in scope, `update` on the port itself is still Orbit's.
#[test]
fn map_controls_update_takes_an_optional_delta() {
    let mut camera = camera();
    let mut controls = MapControls::new(&mut camera);
    controls.pan(&mut camera, 40.0, 0.0);
    assert!(!controls.update(&mut camera, None));
    camera.node.borrow_mut().position.x += 1.0;
    assert!(controls.update(&mut camera, None));
}

/// The listeners `FirstPersonControls.disconnect()` removes.
#[test]
fn disconnected_first_person_controls_take_no_input() {
    let camera = camera();
    let mut controls = FirstPersonControls::new(&camera.node);
    controls.disconnect();
    controls.key_down(KeyCode::KeyW);
    controls.pointer_down(MouseButton::Left, 10.0, 10.0);
    controls.touch_start(10.0, 10.0);
    assert!(!controls.mouse_drag_on());
    let before = camera.node.borrow().position;
    controls.update(&camera.node, 0.5);
    assert_eq!(camera.node.borrow().position, before);

    controls.connect(800.0, 500.0);
    controls.key_down(KeyCode::KeyW);
    controls.update(&camera.node, 0.5);
    assert_ne!(camera.node.borrow().position, before);
}

/// Events no one takes do not pile up.
#[test]
fn undrained_events_are_dropped() {
    let mut camera = camera();
    let mut fly = FlyControls::new();
    fly.key_down(KeyCode::KeyD, false);
    for _ in 0..100 {
        fly.update(&camera.node, 0.5);
    }
    assert_eq!(fly.take_events(), [ControlsEvent::Change]);

    let mut trackball = TrackballControls::new(&mut camera);
    for _ in 0..100 {
        trackball.pointer_down(&finger(1, 10.0, 10.0));
        trackball.pointer_up(&finger(1, 10.0, 10.0));
        trackball.update(&mut camera);
    }
    assert!(trackball.take_events().len() <= 3);
}

/// Three's `disconnect()` keeps the pointers that are down, and then never
/// listens for moves again.
#[test]
fn trackball_works_after_a_disconnect_during_a_drag() {
    let mut camera = camera();
    let mut controls = TrackballControls::new(&mut camera);
    let at = |x| PointerEvent {
        client_x: x,
        client_y: 250.0,
        ..Default::default()
    };
    controls.pointer_down(&at(400.0));
    controls.disconnect();
    controls.connect(800.0, 500.0);

    let before = camera.node.borrow().position;
    controls.pointer_down(&at(400.0));
    controls.pointer_move(&at(500.0));
    controls.update(&mut camera);
    assert_ne!(camera.node.borrow().position, before);
}

/// `0 / 0` in the JS.
#[test]
fn trackball_survives_two_fingers_at_one_point() {
    let mut camera = camera();
    let mut controls = TrackballControls::new(&mut camera);
    controls.pointer_down(&finger(1, 400.0, 250.0));
    controls.pointer_down(&finger(2, 400.0, 250.0));
    controls.update(&mut camera);
    controls.pointer_move(&finger(2, 450.0, 250.0));
    controls.update(&mut camera);
    let position = camera.node.borrow().position;
    assert!(position.length().is_finite(), "{position:?}");
}

/// A collapsed element gives finite positions.
#[test]
fn a_zero_sized_element_keeps_the_camera_finite() {
    let mut camera = camera();
    let mut controls = TrackballControls::new(&mut camera);
    controls.connect(0.0, 0.0);
    controls.pointer_down(&finger(1, 0.0, 0.0));
    controls.pointer_move(&finger(1, 1.0, 1.0));
    controls.update(&mut camera);
    let position: Vector3 = camera.node.borrow().position;
    assert!(position.length().is_finite(), "{position:?}");
}

/// Three sets the ray before it looks at the selection or the pointer type.
#[test]
fn a_touch_over_nothing_still_moves_the_drag_raycaster() {
    let camera = camera();
    let mut controls = DragControls::new(Vec::new());
    controls.connect(800.0, 500.0);
    controls.pointer_move(&camera, &finger(1, 100.0, 100.0));
    let before = controls.raycaster.ray.direction;
    controls.pointer_move(&camera, &finger(1, 700.0, 100.0));
    assert_ne!(controls.raycaster.ray.direction, before);
}
