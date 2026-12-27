//! `webgpu_tsl_procedural_terrain`'s drag: the page's three pointer listeners,
//! through the raycast and into the `offset` uniform the terrain is built from.

#[path = "../examples/webgpu_tsl_procedural_terrain.rs"]
#[allow(dead_code)]
mod page;

#[test]
fn dragging_moves_the_terrain_and_releasing_returns_the_camera() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    // `drag.update()` is what finds the pointer over the plane. It runs before
    // `render()`, so on the first frame the plane has no world matrix yet, on
    // the page as here, and the second is the first that can hover.
    page::pointer_move(&mut app, 400.0, 250.0, 800.0, 500.0);
    page::animate(&mut app);
    page::animate(&mut app);
    let before = app.renderer.read_canvas_pixels().unwrap().2;
    let camera = app.camera.node.borrow().position;
    assert_eq!(app.uniforms.offset.get(), [0.0, 0.0]);

    page::pointer_down(&mut app);
    assert!(!app.controls.enabled);
    page::pointer_move(&mut app, 460.0, 280.0, 800.0, 500.0);
    page::animate(&mut app);

    // The camera looks along +x from (-10, 8, -2.2), so +x is up the screen
    // and +z is to its right. A drag right and down takes the ground with it:
    // `offset`, which the noise is sampled at, moves the other way.
    let dragged = app.uniforms.offset.get();
    assert!(dragged[0] > 0.1 && dragged[1] < -0.1, "offset: {dragged:?}");
    assert!(app.camera.node.borrow().position.distance_to(&camera) < 1e-8);
    let after = app.renderer.read_canvas_pixels().unwrap().2;
    let changed = before
        .chunks(4)
        .zip(after.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 16))
        .count();
    assert!(changed > 40_000, "{changed} of 400000 pixels changed");

    page::pointer_up(&mut app);
    assert!(app.controls.enabled);
    page::pointer_move(&mut app, 500.0, 210.0, 800.0, 500.0);
    page::animate(&mut app);
    assert_eq!(app.uniforms.offset.get(), dragged);
}
