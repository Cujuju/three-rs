//! What `ArcballControls` does where the JS fails or has no equivalent.

use three_rs::addons::controls::{
    ArcballControls, ArcballStateError, Controls, ControlsEvent, PointerEvent,
};
use three_rs::cameras::PerspectiveCamera;
use three_rs::math::Vector3;

use crate::trait_object::{camera, finger};

const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 500.0;

fn mouse(x: f64) -> PointerEvent {
    PointerEvent {
        client_x: x,
        client_y: 250.0,
        ..Default::default()
    }
}

fn new_controls(camera: &mut PerspectiveCamera) -> ArcballControls {
    let mut controls = ArcballControls::new(camera, None);
    controls.connect(WIDTH, HEIGHT);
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

/// Three's `disconnect()` keeps the drag's input state, and then takes no
/// other press.
#[test]
fn arcball_works_after_a_disconnect_during_a_drag() {
    let mut camera = camera();
    let mut controls = new_controls(&mut camera);
    controls.pointer_down(&mut camera, &mouse(400.0), 0.0);
    controls.disconnect();
    controls.connect(WIDTH, HEIGHT);

    let before = position(&camera);
    drag(&mut controls, &mut camera);
    assert_ne!(position(&camera), before);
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
    controls.connect(0.0, 0.0);
    controls.pointer_down(&mut camera, &finger(1, 0.0, 0.0), 0.0);
    controls.pointer_move(&mut camera, &finger(1, 1.0, 1.0), 16.0);
    controls.pointer_down(&mut camera, &finger(2, 0.0, 0.0), 32.0);
    controls.pointer_move(&mut camera, &finger(2, 1.0, 1.0), 48.0);
    let position = position(&camera);
    assert!(position.length().is_finite(), "{position:?}");
}
