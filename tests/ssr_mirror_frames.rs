//! The mirror path of `ssr()`, over frames, on
//! `webgpu_postprocessing_ssr_mirror`'s own scene. three.js fails its own
//! reference for that page, so its e2e rung is ignored, and
//! the shaders are gated against three's dumps in
//! `tests/nodes_display_wgsl.rs`; what this checks is that they are wired up.
//!
//! SSR traces the *previous* frame's beauty pass, and the beauty pass shades
//! with what SSR found, so the picture is a feedback loop. Everything asserted
//! here is a consequence of that:
//!
//! * the first frame has nothing to reflect, and the second does: the disc
//!   under the model changes between them;
//! * each bounce is dimmer than the last, so a still scene settles;
//! * the disc's reflection is of the red casing above it, so it is redder
//!   than the bare disc;
//! * without the context the materials go back to the environment, and the
//!   reflection is gone.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_postprocessing_ssr_mirror.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssr_mirror;

use webgpu_postprocessing_ssr_mirror::{animate, init, update_output, App};

type Pixels = Vec<[u8; 4]>;

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;

fn frame(app: &mut App) -> Pixels {
    animate(app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

/// The part of the disc in front of the model, where its image falls.
fn disc(pixels: &Pixels) -> Pixels {
    (400..490)
        .flat_map(|y| (300..560).map(move |x| (y * WIDTH + x) as usize))
        .map(|i| pixels[i])
        .collect()
}

/// How many pixels differ by more than `limit` in some channel.
fn changed(a: &Pixels, b: &Pixels, limit: u8) -> usize {
    a.iter()
        .zip(b)
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > limit))
        .count()
}

/// Red over blue, summed.
fn redness(pixels: &Pixels) -> f64 {
    let sum = |channel: usize| pixels.iter().map(|p| f64::from(p[channel])).sum::<f64>();
    sum(0) / sum(2)
}

#[test]
fn reflects_the_previous_frame_and_settles() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();

    let first = frame(&mut app);
    let second = frame(&mut app);
    let reflected = changed(&disc(&first), &disc(&second), 8);
    println!("the second frame changes {reflected} of the disc's 23400 pixels");
    // 8738 between the first frame and the settled one when written.
    assert!(reflected > 4000, "no reflection on the disc: {reflected}");

    // 23513, 5412, 1191, 125, 8, 2 and 0 pixels by more than 2 of 255 when
    // written, from the second frame on.
    let mut previous = second;
    let mut steps = Vec::new();
    for _ in 0..8 {
        let next = frame(&mut app);
        steps.push(changed(&previous, &next, 2));
        previous = next;
    }
    println!("pixels each later frame changes: {steps:?}");
    assert!(
        steps[1] < steps[0] && steps[2] < steps[1],
        "the bounces do not fade: {steps:?}"
    );
    assert_eq!(steps[7], 0, "a still scene does not settle: {steps:?}");

    let (bare, settled) = (redness(&disc(&first)), redness(&disc(&previous)));
    println!("the disc's red over blue: {bare:.4} bare, {settled:.4} reflecting");
    // 1.0001 and 1.0095 when written: most of the disc still reflects the
    // white environment.
    assert!(
        settled > bare + 0.005,
        "the disc does not reflect the red casing: {bare:.4} -> {settled:.4}"
    );

    // `params.enabled = false`: `beautyPass.contextNode = null`.
    update_output(&mut app, false);
    let disabled = frame(&mut app);
    let mirrored = redness(&disc(&disabled));
    println!("the disc's red over blue with SSR disabled: {mirrored:.4}");
    assert!(
        (mirrored - bare).abs() < 0.002,
        "disabling SSR leaves a reflection: {bare:.4} -> {mirrored:.4}"
    );
}
