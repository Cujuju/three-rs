//! The Color Grading extension on a pipeline, over frames:
//! `webgpu_color_grading`'s rung grades one frame of its exported table, and
//! this checks the page's other two views and the way between them.
//!
//! * the live table is not rounded to the six decimals of a `.cube` file, and
//!   the frame is the exported one's to a step of eight bits;
//! * the original is another picture, and comes back exactly when grading is
//!   taken off;
//! * a parameter changed while grading is on is in the next frame, and a frame
//!   with nothing changed is the same.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_color_grading.rs"]
#[allow(dead_code)]
mod webgpu_color_grading;

use three_rs::addons::inspector::color_grading::Module;
use webgpu_color_grading::{animate, init, load_preset, set_mode, App, Mode};

fn frame(app: &mut App) -> Vec<u8> {
    animate(app);
    app.renderer.read_canvas_pixels().unwrap().2
}

fn furthest(a: &[u8], b: &[u8]) -> u8 {
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

#[test]
fn the_views_switch_and_the_live_table_follows() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    let cube = frame(&mut app);

    set_mode(&mut app, Mode::Original);
    let original = frame(&mut app);
    assert!(furthest(&cube, &original) > 20, "the table does nothing");

    set_mode(&mut app, Mode::Live);
    let live = frame(&mut app);
    assert!(
        furthest(&cube, &live) <= 1,
        "live is {} from the exported table",
        furthest(&cube, &live)
    );
    assert_eq!(live, frame(&mut app), "a steady live frame");

    // A slider, while grading is on.
    app.grading.module_mut("contrast").unwrap().module = Module::Contrast {
        contrast: 0.2,
        contrast_pivot: 0.5,
    };
    app.grading.set_needs_update();
    let flat = frame(&mut app);
    assert!(furthest(&flat, &live) > 20, "the slider does nothing");

    // Another preset stays live, and black and white is grey.
    load_preset(&mut app, "High Contrast B&W");
    assert_eq!(app.mode, Mode::Live);
    let grey = frame(&mut app);
    assert!(grey.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));

    set_mode(&mut app, Mode::Original);
    assert_eq!(original, frame(&mut app), "the original, back again");
}
