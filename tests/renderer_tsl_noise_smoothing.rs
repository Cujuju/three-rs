//! `webgpu_tsl_noise_smoothing` over many frames and through its panel: what
//! the running average converges to with each noise, and what starts it again.
//!
//! The first frame is compared with three's in
//! `docs/webgpu_tsl_noise_smoothing-progress.md`.

#[path = "../examples/webgpu_tsl_noise_smoothing.rs"]
#[allow(dead_code)]
mod example;

use example::{App, Mode, Noise};

/// The greys of the two halves after `frames` more frames, without the
/// divider and the columns the blur mixes with it.
fn halves(app: &mut App, frames: u32) -> [Vec<u8>; 2] {
    for _ in 0..frames {
        example::animate(app);
    }
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let half = width / 2;
    [(0, half - 2), (half + 2, width)].map(|(from, to)| {
        (0..height)
            .flat_map(|y| (from..to).map(move |x| (4 * (y * width + x)) as usize))
            .map(|i| pixels[i])
            .collect()
    })
}

/// The mean and the standard deviation.
fn spread(greys: &[u8]) -> (f64, f64) {
    let n = greys.len() as f64;
    let mean = greys.iter().map(|&g| f64::from(g)).sum::<f64>() / n;
    let variance = greys
        .iter()
        .map(|&g| (f64::from(g) - mean).powi(2))
        .sum::<f64>()
        / n;
    (mean, variance.sqrt())
}

/// Nothing dithered and nothing blurred: every pixel shows the average of its
/// own samples, 0.5 in the limit, which sRGB encodes as 188.
#[test]
fn the_average_converges_and_starts_again() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    example::set_mode(&mut app, Mode::Uniform);
    example::set_spatial_blur(&mut app, false);

    let first = halves(&mut app, 1);
    for half in &first {
        assert!(spread(half).1 > 40.0, "{:?}", spread(half));
    }

    // A Weyl sequence visits the unit interval evenly, so its average settles
    // like 1 / n; independent samples, like 1 / sqrt( n ).
    let [white, weyl] = halves(&mut app, 63);
    let ((_, white), (mean, weyl)) = (spread(&white), spread(&weyl));
    assert!((mean - 188.0).abs() < 1.5, "{mean}");
    assert!(weyl < 2.0, "{weyl}");
    assert!(white > 3.0 * weyl, "{white} against {weyl}");

    // The other noise, by the same measure.
    example::set_noise(&mut app, Noise::InterleavedGradientNoise);
    assert_eq!(app.samples, 0);
    let (mean, gradient) = spread(&halves(&mut app, 64)[1]);
    assert!((mean - 188.0).abs() < 1.5, "{mean}");
    assert!(white > 2.0 * gradient, "{white} against {gradient}");

    // `samples = 0` starts the index again too: the same first frame.
    example::set_noise(&mut app, Noise::HierarchicalHashedWeyl);
    assert!(halves(&mut app, 1) == first);
}

/// Without the temporal blur each frame shows only its own sample, and
/// without the animation all of them are the same one.
#[test]
fn the_panel_stops_the_average_and_the_animation() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    let first = halves(&mut app, 1);
    assert!(halves(&mut app, 1) != first);

    example::set_animate(&mut app, false);
    assert!(halves(&mut app, 1) == first);
    assert!(halves(&mut app, 3) == first);

    example::set_animate(&mut app, true);
    example::set_temporal_blur(&mut app, false);
    assert!(halves(&mut app, 1) == first);
    let (_, one) = spread(&first[1]);
    let (_, later) = spread(&halves(&mut app, 63)[1]);
    assert!((one - later).abs() < 2.0, "{one} against {later}");
}

/// `Math.ceil` of the drawing buffer over the pixel size, both at the panel
/// and at the window.
#[test]
fn the_targets_follow_the_pixel_size() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    assert_eq!(app.targets[0].size(), (400, 250));
    halves(&mut app, 2);

    example::set_pixel_size(&mut app, 3.0);
    assert_eq!(app.samples, 0);
    for target in &app.targets {
        assert_eq!(target.size(), (267, 167));
    }
    halves(&mut app, 2);

    example::resize(&mut app, 301.0, 200.0);
    for target in &app.targets {
        assert_eq!(target.size(), (101, 67));
    }
    example::animate(&mut app);
    let (width, height, _) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (301, 200));
}
