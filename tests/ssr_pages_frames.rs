//! The denoised SSR chain over frames, on the two pages that run it:
//! `webgpu_postprocessing_ssr_stochastic` and
//! `webgpu_postprocessing_ssr_animation`.
//!
//! The e2e rungs grade the first frame, which has no reflection in it: SSR
//! traces the *previous* frame's beauty pass, and three draws that frame
//! before the reprojection has been set up. What follows is a feedback loop,
//! so the frames after it are compared with three's own: the means below are
//! of `tools/dump-webgpu.mjs --html`'s frames, on copies of the pages whose
//! `requestAnimationFrame` runs that many callbacks.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_postprocessing_ssr_animation.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssr_animation;
#[path = "../examples/webgpu_postprocessing_ssr_stochastic.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssr_stochastic;

use three_rs::Renderer;
use webgpu_postprocessing_ssr_animation as animation;
use webgpu_postprocessing_ssr_stochastic as stochastic;

type Pixels = Vec<[u8; 4]>;

const WIDTH: usize = 800;
const HEIGHT: usize = 500;

fn read(renderer: &mut Renderer) -> Pixels {
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

/// How many pixels differ by more than `limit` in some channel.
fn changed(a: &Pixels, b: &Pixels, limit: u8) -> usize {
    a.iter()
        .zip(b)
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > limit))
        .count()
}

/// The mean of each channel, against that of three's frame.
fn assert_mean(what: &str, pixels: &Pixels, three: [f64; 3]) {
    let mean: [f64; 3] = std::array::from_fn(|channel| {
        pixels.iter().map(|p| f64::from(p[channel])).sum::<f64>() / pixels.len() as f64
    });
    println!("{what}: mean {mean:.3?}, three's {three:.3?}");
    // Equal to three decimals when written. The slack is for another
    // adapter's rounding, and is a fifth of what one more bounce adds.
    assert!(
        mean.iter().zip(three).all(|(a, b)| (a - b).abs() < 0.1),
        "{what}: mean {mean:.3?}, three's {three:.3?}"
    );
}

/// Black with full coverage, then the reflection fading in, against three's
/// second and twelfth frames.
fn animation_accumulates() {
    let mut app = animation::init();
    let mut frame = || {
        animation::animate(&mut app);
        read(&mut app.renderer)
    };

    let first = frame();
    let second = frame();
    let reflected = changed(&first, &second, 8);
    println!("animation: the second frame changes {reflected} pixels");
    // 138882 when written.
    assert!(reflected > 100_000, "no reflection: {reflected}");
    assert_mean("animation frame 2", &second, [100.824, 112.789, 123.953]);

    // 74678, 17523, 2707, … 317 when written.
    let mut previous = second;
    let mut steps = Vec::new();
    for _ in 3..=12 {
        let next = frame();
        steps.push(changed(&previous, &next, 8));
        previous = next;
    }
    println!("animation: pixels each later frame changes: {steps:?}");
    assert!(
        steps[1] < steps[0] && steps[2] < steps[1] && steps[9] < 1000,
        "the reflection does not settle: {steps:?}"
    );
    assert_mean("animation frame 12", &previous, [118.379, 129.288, 139.82]);
}

/// The dungeon's second frame against three's, its sky, and SSR switched off.
fn stochastic_keeps_its_sky() {
    let mut app = stochastic::init();

    stochastic::animate(&mut app);
    let first = read(&mut app.renderer);
    stochastic::animate(&mut app);
    let second = read(&mut app.renderer);

    // The beauty pass draws the sky, then reaches the first mesh, whose
    // context renders the pre-pass, which has the same sky in it. If the two
    // share a uniform buffer the beauty's is lost.
    let sky = |pixels: &Pixels| -> Pixels {
        (0..5)
            .flat_map(|y| (290..310).map(move |x| y * WIDTH + x))
            .map(|i| pixels[i])
            .collect()
    };
    let lost = changed(&sky(&first), &sky(&second), 8);
    assert_eq!(lost, 0, "the second frame's sky is not the first's");

    let reflected = changed(&first, &second, 8);
    println!("stochastic: the second frame changes {reflected} pixels");
    // 5239 when written.
    assert!(reflected > 2500, "no reflection: {reflected}");
    assert_mean("stochastic frame 2", &second, [91.166, 76.16, 65.548]);

    // The page's `Enabled` box: `beautyPass.contextNode = null`, and the
    // materials go back to the environment.
    stochastic::update_output_node(&mut app, false);
    stochastic::animate(&mut app);
    let disabled = changed(&second, &read(&mut app.renderer), 8);
    println!("stochastic: switching SSR off changes {disabled} pixels");
    assert!(disabled > 10_000, "SSR shades nothing: {disabled}");
}

#[test]
fn the_reflection_accumulates_as_three_s_does() {
    three_rs::testing::pin_time(Some(0.0));
    animation_accumulates();
    three_rs::testing::reset_page();
    stochastic_keeps_its_sky();
}
