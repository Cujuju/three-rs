//! `webgpu_tsl_vfx_tornado` away from the graded frame's zero time: `time`
//! moves it, and the uniforms the page's GUI edits reach the materials.

#[path = "../examples/webgpu_tsl_vfx_tornado.rs"]
#[allow(dead_code)]
mod page;

fn frame(app: &mut page::App, ms: f64) -> Vec<u8> {
    three_rs::testing::pin_time(Some(ms));
    page::animate(app);
    app.renderer.read_canvas_pixels().unwrap().2
}

fn changed(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
}

#[test]
fn time_and_the_uniforms_move_the_tornado() {
    let mut app = page::init();
    let start = frame(&mut app, 0.0);
    let moving = frame(&mut app, 750.0);
    let next = frame(&mut app, 1500.0);
    assert!(changed(&start, &moving) > 1000);
    assert!(changed(&moving, &next) > 1000);

    // Everything that moves is multiplied by `timeScale`, so at 0 the clock
    // has no effect and the frame is the one at time 0.
    app.uniforms.time_scale.set(vec![0.0]);
    assert_eq!(changed(&start, &frame(&mut app, 2250.0)), 0);

    // The displacement's amplitude is the vertex stage's.
    app.uniforms.parabol_amplitude.set(vec![0.4]);
    assert!(changed(&start, &frame(&mut app, 2250.0)) > 1000);
}
