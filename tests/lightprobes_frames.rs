//! `LightProbeGrid.bake()` and `LightProbeGridHelper`, on
//! `webgpu_lightprobes`' own box. The page's frame is graded by its e2e rung
//! and the shaders by `tests/nodes_light_probe_grid_bake_wgsl.rs`; this checks
//! what the page does not do on its first frame:
//!
//! * the helper's spheres are three.js' own at sample points;
//! * a grid baked a few probes at a time is the grid baked in one call;
//! * a bounce of indirect light changes the box;
//! * the box's light still renders its shadow every frame after a bake;
//! * a range the grid does not have, or a bounce with nothing to bounce, is an
//!   error.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_lightprobes.rs"]
#[allow(dead_code)]
mod webgpu_lightprobes;

use three_rs::addons::lighting::{LightProbeGrid, LightProbeGridBakeOptions};
use webgpu_lightprobes::{animate, bake, init, App};

const WIDTH: usize = 800;
const HEIGHT: usize = 500;

/// Points on the probe spheres, and three.js r188's pixels there
/// (`tools/dump-webgpu.mjs --html` on the page with `showProbes: true`).
const PROBES: [(usize, usize, [u8; 3]); 5] = [
    (166, 50, [237, 238, 230]),
    (520, 149, [238, 237, 231]),
    (196, 281, [239, 236, 230]),
    (643, 362, [232, 238, 225]),
    (358, 452, [229, 233, 223]),
];

fn frame(app: &mut App) -> Vec<[u8; 4]> {
    animate(app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

fn options(pass: u32, start: u32, count: Option<u32>) -> LightProbeGridBakeOptions {
    let mut options = LightProbeGridBakeOptions::default();
    options.cubemap_size = 32;
    options.near = 0.05;
    options.far = 20.0;
    options.pass = pass;
    options.start = start;
    options.count = count;
    options
}

#[test]
fn bakes_the_box() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    let three_bounces = frame(&mut app);

    app.params.show_probes = true;
    let shown = frame(&mut app);
    for (x, y, expected) in PROBES {
        let [r, g, b, _] = shown[y * WIDTH + x];
        println!("({x}, {y}): {:?}, three.js {expected:?}", [r, g, b]);
        assert!(
            [r, g, b]
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(b) <= 3),
            "({x}, {y}) is {:?}, three.js has {expected:?}",
            [r, g, b]
        );
    }
    app.params.show_probes = false;

    app.params.bounces = 0;
    bake(&mut app);
    let direct = frame(&mut app);
    app.params.bounces = 1;
    bake(&mut app);
    let one_bounce = frame(&mut app);
    assert!(direct != one_bounce, "a bounce lit nothing");
    assert!(one_bounce != three_bounces, "two more bounces lit nothing");

    // The same two passes, in ranges that split rows and layers, on a grid of
    // its own.
    let probes = app.probes.take().unwrap();
    app.scene.remove(&probes.object());
    let ranged = LightProbeGrid::with_resolution(6.0, 5.0, 6.0, (6, 6, 6)).unwrap();
    ranged.object().borrow_mut().position.set(0.0, 2.5, 0.0);
    for pass in 0..2 {
        for start in (0..216).step_by(50) {
            ranged
                .bake(
                    &mut app.renderer,
                    &app.scene,
                    &options(pass, start, Some(50.min(216 - start))),
                )
                .unwrap();
        }
    }
    app.scene.add(&ranged.object());
    app.probes = Some(ranged.clone());
    // A probe's place in its batch depends on where its range starts, and so
    // the texels its faces are rendered to: equal to within a rounding step.
    let in_ranges = frame(&mut app);
    let largest = in_ranges
        .iter()
        .flatten()
        .zip(one_bounce.iter().flatten())
        .map(|(a, b)| a.abs_diff(*b))
        .max();
    println!("in ranges: {largest:?} off the whole bake");
    assert!(
        largest <= Some(1),
        "a bake in ranges is {largest:?} off the whole bake"
    );

    {
        let light = app.light.borrow();
        let shadow = light.light().unwrap().shadow.as_ref().unwrap();
        assert!(shadow.auto_update, "the bake left the shadow frozen");
    }
    let moved = app.scene.node.borrow().children[6].clone();
    moved.borrow_mut().position.x += 1.0;
    let with_shadow = frame(&mut app);
    // The floor to the left of the tall box, where its shadow falls and the
    // box itself never is.
    let floor = 405 * WIDTH + 245;
    assert!(
        with_shadow[floor..floor + 50] != in_ranges[floor..floor + 50],
        "the shadow did not follow its box"
    );

    let mut bounces = options(0, 0, Some(10));
    bounces.bounces = 1;
    for (what, options) in [
        ("a range past the last probe", options(0, 216, Some(1))),
        ("bounces of a part", bounces),
    ] {
        let error = ranged
            .bake(&mut app.renderer, &app.scene, &options)
            .expect_err(what);
        println!("{what}: {error}");
    }
    let fresh = LightProbeGrid::with_resolution(1.0, 1.0, 1.0, (2, 2, 2)).unwrap();
    let error = fresh
        .bake(&mut app.renderer, &app.scene, &options(1, 4, None))
        .expect_err("an indirect pass that starts at probe 4");
    println!("an indirect pass that starts at probe 4: {error}");
}
