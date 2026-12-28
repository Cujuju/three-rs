//! `webgpu_reversed_depth_buffer`: what the page is there to show, and that
//! none of its three renderers builds anything once the first frame is drawn.
//! `App::renderer`'s counts are the e2e test's; the others' are only here.

#[path = "../examples/webgpu_reversed_depth_buffer.rs"]
#[allow(dead_code)]
mod example;

use three_rs::renderer::BuildCounts;

/// Where the red and the green square of each pair overlap, from the nearest
/// pair (at the bottom) to the farthest.
const OVERLAPS: [f64; 5] = [416.0, 283.0, 215.0, 141.0, 77.0];

#[test]
fn only_the_usual_depth_buffer_mixes_up_the_planes() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    example::animate(&mut app);
    // A pipeline's quad does not reset the counts by itself.
    for renderer in app.renderers.iter_mut().flatten() {
        renderer.info_mut().reset();
    }
    example::animate(&mut app);
    example::animate(&mut app);
    for renderer in app.renderers.as_ref().unwrap() {
        assert_eq!(renderer.info().build, BuildCounts::default());
    }

    let (width, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let at = |canvas: usize, x: f64, y: f64| {
        let i = (y as usize * width as usize + canvas * 264 + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let (red, green) = ([255, 0, 0], [0, 255, 0]);
    // The green pixels where red should be, over all pairs.
    let wrong = [0, 1, 2].map(|canvas| {
        let mut wrong = 0;
        for y in OVERLAPS {
            assert_eq!(at(canvas, 110.0, y), red, "canvas {canvas}, y = {y}");
            assert_eq!(at(canvas, 154.0, y), green, "canvas {canvas}, y = {y}");
            wrong += (124..140)
                .filter(|x| at(canvas, f64::from(*x), y) != red)
                .count();
        }
        wrong
    });
    assert!(wrong[0] > 30, "{wrong:?}");
    assert_eq!(wrong[1..], [0, 0]);

    // The third camera is the only reversed one: near is 1 and far 0.
    let depth = |camera: &three_rs::PerspectiveCamera, z: f64| {
        let e = camera.projection_matrix.elements;
        (e[10] * z + e[14]) / -z
    };
    let (camera, reversed) = (app.camera.borrow(), app.reversed_camera.borrow());
    assert!(depth(&camera, -5.0).abs() < 1e-12);
    assert!((depth(&camera, -9999.0) - 1.0).abs() < 1e-12);
    assert!((depth(&reversed, -5.0) - 1.0).abs() < 1e-12);
    assert!(depth(&reversed, -9999.0).abs() < 1e-12);
    drop((camera, reversed));

    example::resize(&mut app, 640.0, 360.0);
    example::animate(&mut app);
    assert_eq!(app.canvases[2].size(), (211, 360));
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (640, 360));
    let lit = pixels.as_chunks::<4>().0.iter();
    assert!(lit.filter(|p| p[0] > 200 || p[1] > 200).count() > 5000);
}
