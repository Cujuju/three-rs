//! `webgpu_camera_logarithmicdepthbuffer`: its bar, pointer and wheel, and
//! that neither of its two renderers builds anything once the first frame is
//! drawn. `App::renderer`'s counts are the e2e test's; the other renderer's
//! are only here.

#[path = "../examples/webgpu_camera_logarithmicdepthbuffer.rs"]
#[allow(dead_code)]
mod example;

use three_rs::renderer::BuildCounts;

#[test]
fn the_page_follows_its_bar_pointer_and_wheel() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    example::animate(&mut app);
    // `init().then( animate )` and one animation frame.
    let start = app.cameras[0].node.borrow().position;
    assert!((start.z - 1e-6 * 0.015_f64.exp()).abs() < 1e-15);

    for _ in 0..2 {
        example::animate(&mut app);
        assert_eq!(app.renderer.info().build, BuildCounts::default());
        let log = app.log_renderer.as_ref().unwrap();
        assert_eq!(log.info().build, BuildCounts::default());
    }

    example::resize(&mut app, 640.0, 360.0);
    example::set_split(&mut app, 0.625);
    example::pointer_move(&mut app, 480.0, 90.0);
    example::wheel(&mut app, 1.0);
    example::animate(&mut app);
    let position = app.cameras[0].node.borrow().position;
    assert_eq!(position, app.cameras[1].node.borrow().position);
    assert!(position.x > 0.0 && position.y < 0.0);
    assert!((app.zoom_speed - 0.095).abs() < 1e-10);
    assert_eq!(app.canvases[0].size(), (400, 360));
    assert_eq!(app.canvases[1].size(), (240, 360));

    // The two canvases show adjacent parts of one view.
    let [left, right] = [0, 1].map(|i| app.cameras[i].view.unwrap());
    assert_eq!(left.width, right.offset_x);
    assert_eq!(left.width + right.width, right.full_width);

    // The bar at each end of the window.
    for split in [0.0, 1.0] {
        example::set_split(&mut app, split);
        example::animate(&mut app);
        let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
        assert_eq!((width, height), (640, 360));
        let lit = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 20)
            .count();
        assert!(lit > 10000, "{lit} pixels lit with the bar at {split}");
    }
}
