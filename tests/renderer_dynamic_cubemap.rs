//! A PMREM follows the `CubeCamera` capture it is filtered from:
//! `CubeCamera.update()` sets `needsPMREMUpdate`, and `PMREMNode.updateBefore()`
//! filters again when `pmremVersion` has moved and not otherwise.
//!
//! The page grades one frame, whose PMREM is the first one either way.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use three_rs::textures::CubeTexture;

#[path = "../examples/webgpu_cubemap_dynamic.rs"]
#[allow(dead_code)]
mod page;

/// The +X face at the PMREM's sharpest level.
fn face(app: &mut page::App, pmrem: &CubeTexture) -> Vec<f32> {
    app.renderer
        .read_cube_pixels_rgba16f(pmrem, 0, 0)
        .unwrap()
        .2
}

#[test]
fn a_second_capture_is_filtered_again_and_nothing_else_is() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    let capture = app.cube_camera.render_target.texture.clone();
    let reflection = app.reflection.texture().clone();
    let environment = app.environment.texture().clone();

    assert_eq!(capture.pmrem_version(), 0);
    page::animate(&mut app);
    assert_eq!(capture.pmrem_version(), 1);
    let first = face(&mut app, &reflection);
    let sky = face(&mut app, &environment);

    // The box from +X to -X, and nothing else.
    app.cube.borrow_mut().position.set(-30.0, 0.0, 0.0);
    page::capture(&mut app);
    assert_eq!(capture.pmrem_version(), 2);
    assert_eq!(
        app.reflection.texture().id(),
        reflection.id(),
        "the PMREM is filtered in place"
    );
    let second = face(&mut app, &reflection);
    let moved = first
        .iter()
        .zip(&second)
        .filter(|(a, b)| (*a - *b).abs() > 0.01)
        .count();
    assert!(moved > 1000, "{moved} channels moved");
    assert!(sky == face(&mut app, &environment));

    // No capture since: no work. The counts add up from here.
    app.renderer.info_mut().auto_reset = false;
    let calls = app.renderer.info().render.calls;
    app.reflection.update(&mut app.renderer).unwrap();
    app.environment.update(&mut app.renderer).unwrap();
    assert_eq!(calls, app.renderer.info().render.calls);
    assert!(second == face(&mut app, &reflection));

    // The setter alone is enough.
    capture.set_needs_pmrem_update();
    app.reflection.update(&mut app.renderer).unwrap();
    assert!(app.renderer.info().render.calls > calls);
}
