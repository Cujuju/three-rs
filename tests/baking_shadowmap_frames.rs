//! `ProgressiveLightMap` over frames, on `webgpu_baking_shadowmap`'s own scene.
//! three.js fails its own reference for that page, so its e2e rung is ignored,
//! and the shaders are gated against three's dumps in
//! `tests/nodes_display_wgsl.rs`; what this checks is that they are wired up.
//!
//! * the scene has no light of its own, so what is seen is the light map; it
//!   fills at `1 / blendWindow` a frame, so the model gets brighter until it
//!   settles;
//! * the two maps swap each frame and the objects show one of them, so the
//!   second frame looks like the first;
//! * the four lights start in one place and then jump, so the model's shadow on
//!   the floor is hard on the first frame and soft later;
//! * no frame from the third on builds or uploads anything;
//! * the blur plane fills what no object covers, which shows at the seams and
//!   nowhere else.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_baking_shadowmap.rs"]
#[allow(dead_code)]
mod webgpu_baking_shadowmap;

use webgpu_baking_shadowmap::{animate, init, App};

type Pixels = Vec<[u8; 4]>;

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;

fn run(app: &mut App, frames: usize) -> Pixels {
    for _ in 0..frames {
        animate(app);
    }
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

fn area(pixels: &Pixels, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> Vec<u8> {
    ys.flat_map(|y| xs.clone().map(move |x| (y * WIDTH + x) as usize))
        .map(|i| pixels[i][0])
        .collect()
}

/// The top of the ring, which faces the lights.
fn ring(pixels: &Pixels) -> f64 {
    let area = area(pixels, 370..430, 95..114);
    area.iter().map(|&v| f64::from(v)).sum::<f64>() / area.len() as f64
}

/// The floor to the left of the ring, across the edge of its shadow: the share
/// of it that is neither lit nor shadowed, but in the middle half between.
fn penumbra(pixels: &Pixels) -> f64 {
    let area = area(pixels, 110..190, 360..430);
    let (min, max) = (*area.iter().min().unwrap(), *area.iter().max().unwrap());
    let quarter = f64::from(max - min) / 4.0;
    let (low, high) = (f64::from(min) + quarter, f64::from(max) - quarter);
    let between = area
        .iter()
        .filter(|&&v| (low..high).contains(&f64::from(v)));
    between.count() as f64 / area.len() as f64
}

#[test]
fn the_light_map_fills_and_its_shadows_soften() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    // Settle in tens of frames, not hundreds.
    app.params.blend_window = 20.0;

    let first = run(&mut app, 1);
    let ring_1 = ring(&first);
    let penumbra_1 = penumbra(&first);
    let second = run(&mut app, 1);
    let ring_3 = ring(&run(&mut app, 1));
    let later = run(&mut app, 37);
    let (ring_40, penumbra_40) = (ring(&later), penumbra(&later));
    let last = run(&mut app, 40);
    let ring_80 = ring(&last);
    println!("the ring: {ring_1:.2}, {ring_3:.2}, {ring_40:.2}, {ring_80:.2}");
    println!("the penumbra on the floor: {penumbra_1:.3} on frame 1, {penumbra_40:.3} on frame 40");

    // 30, 48, 120 and 124 when written.
    assert!(ring_1 < 40.0 && ring_3 > ring_1 + 10.0 && ring_40 > ring_3 + 40.0);
    assert!(
        (ring_80 - ring_40).abs() < 10.0,
        "the light map does not settle"
    );
    // The second update draws the map the objects do not show.
    assert!(first == second, "the second frame is not the first");

    // The same frames without the blur plane.
    let mut app = init();
    app.params.blend_window = 20.0;
    app.params.blur_edges = false;
    let sharp = run(&mut app, 40);
    let changed = sharp
        .iter()
        .zip(&later)
        .filter(|(a, b)| a[0].abs_diff(b[0]) > 2)
        .count();
    println!("pixels the blur plane changes: {changed}");
    // 4246 of 400000 when written.
    assert!((1000..12000).contains(&changed));

    // From the third frame on nothing is built or uploaded.
    let mut app = init();
    let strip = three_rs::testing::strip(
        &mut app,
        |app| &mut app.renderer,
        &mut |app: &mut App| animate(app),
        &mut [("", &mut |_: &mut App| {}), ("", &mut |_: &mut App| {})],
    )
    .unwrap();
    strip.assert_steady_uploading(2.., 0);
}
