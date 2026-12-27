//! `builtinIndirectDiffuseContext()`, over frames, on
//! `webgpu_postprocessing_ssgi`'s own scene. three.js fails its own reference
//! for that page's first frame, so its e2e rung is ignored, and the shaders
//! are gated against three's dumps in `tests/nodes_display_wgsl.rs`; what
//! this checks is that they are wired up.
//!
//! SSGI gathers the *previous* frame's beauty, and the beauty pass shades
//! with what SSGI found. So:
//!
//! * the first frame has no bounced light and the second does: the white
//!   floor beside the red wall turns redder, and beside the green one
//!   greener;
//! * `Direct` shows the beauty pass without its context, so the bounce is
//!   gone, and `Combined` brings it back;
//! * the GI and AO views show SSGI's two targets.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_postprocessing_ssgi.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssgi;

use webgpu_postprocessing_ssgi::{animate, init, update_postprocessing, App, Output};

const WIDTH: usize = 800;
const HEIGHT: usize = 500;

/// Frames for TRAA to settle after a change of output.
const SETTLE: usize = 8;

fn frames(app: &mut App, count: usize) -> Vec<[u8; 4]> {
    for _ in 0..count {
        animate(app);
    }
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

/// The mean RGB of a rectangle.
fn mean(pixels: &[[u8; 4]], x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> [f64; 3] {
    let count = (x.len() * y.len()) as f64;
    let mut sum = [0.0; 3];
    for row in y {
        for pixel in &pixels[row * WIDTH + x.start..row * WIDTH + x.end] {
            for (sum, &value) in sum.iter_mut().zip(pixel) {
                *sum += f64::from(value) / count;
            }
        }
    }
    sum
}

/// Red over green on the back wall beside the left (red) and right (green)
/// walls.
fn bleed(pixels: &[[u8; 4]]) -> (f64, f64) {
    let ratio = |[r, g, _]: [f64; 3]| r / g.max(1.0);
    (
        ratio(mean(pixels, 250..275, 200..300)),
        ratio(mean(pixels, 525..550, 200..300)),
    )
}

#[test]
fn the_beauty_pass_shades_the_bounced_light() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();

    let (red_first, green_first) = bleed(&frames(&mut app, 1));
    let (red, green) = bleed(&frames(&mut app, SETTLE));
    println!(
        "red over green, first frame {red_first:.3} {green_first:.3}, settled {red:.3} {green:.3}"
    );
    assert!(red > red_first + 0.05, "no red bounce");
    assert!(green < green_first - 0.05, "no green bounce");

    update_postprocessing(&mut app, Output::Direct);
    let (red_direct, green_direct) = bleed(&frames(&mut app, SETTLE));
    println!("direct only: {red_direct:.3} {green_direct:.3}");
    assert!(red_direct < red - 0.05 && green_direct > green + 0.05);

    update_postprocessing(&mut app, Output::Ao);
    let ao = mean(&frames(&mut app, SETTLE), 250..550, 150..350);
    println!("AO: {ao:.1?}");
    assert!((ao[0] - ao[1]).abs() < 1.0 && (ao[0] - ao[2]).abs() < 1.0);
    assert!(ao[0] > 20.0 && ao[0] < 254.0);

    update_postprocessing(&mut app, Output::Gi);
    let (red_gi, green_gi) = bleed(&frames(&mut app, SETTLE));
    println!("GI: {red_gi:.3} {green_gi:.3}");
    assert!(red_gi > 1.1 && green_gi < 0.9);

    update_postprocessing(&mut app, Output::Combined);
    let (red_again, green_again) = bleed(&frames(&mut app, SETTLE));
    println!("combined again: {red_again:.3} {green_again:.3}");
    assert!((red_again - red).abs() < 0.03 && (green_again - green).abs() < 0.03);
}
