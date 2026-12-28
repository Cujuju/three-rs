//! `LightProbeGridVoxelBaker` over frames, on `webgpu_baking_lightprobes`' own
//! scene. The page's screenshot is a finished bake of a room with other random
//! colors, so its e2e rung is ignored; the shaders are gated against three's
//! dumps in `tests/nodes_light_probe_grid_voxel_baker_wgsl.rs`, and what this
//! checks is the bake they make up.
//!
//! The probes are the scene's only light, so:
//!
//! * on the first frame nothing is lit, and only the unlit ceiling shows;
//! * twenty frames later (four layers of sixteen a frame, five passes) the bake
//!   is done, and the frame is three.js' own at sample points on each surface;
//! * a step after that changes nothing;
//! * `reset()` starts over with other colors, and the last bake stays on screen
//!   until the first pass of the new one is packed.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_baking_lightprobes.rs"]
#[allow(dead_code)]
mod webgpu_baking_lightprobes;

use three_rs::addons::lighting::BakeState;
use webgpu_baking_lightprobes::{animate, init, reset, App};

const WIDTH: usize = 800;
const HEIGHT: usize = 500;

/// Points on each surface of the finished bake, and three.js r188's pixels
/// there (`tools/dump-webgpu.mjs --html tools/dump-pages/baking_lightprobes_done.html`).
const FINISHED: [(&str, usize, usize, [u8; 3]); 6] = [
    ("ceiling", 400, 110, [252, 252, 252]),
    ("floor", 400, 400, [0, 175, 86]),
    ("left wall", 260, 250, [102, 174, 171]),
    ("right wall", 540, 250, [0, 81, 16]),
    ("top of the knot", 370, 170, [201, 230, 207]),
    // Lit from the ceiling around the knot and by the green floor under it.
    ("bottom of the knot", 360, 340, [18, 134, 56]),
];

fn frame(app: &mut App) -> Vec<[u8; 4]> {
    animate(app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

fn at(pixels: &[[u8; 4]], x: usize, y: usize) -> [u8; 3] {
    let [r, g, b, _] = pixels[y * WIDTH + x];
    [r, g, b]
}

#[test]
fn bakes_the_room_over_twenty_frames() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();

    // `baker.stats` on the page.
    let stats = &app.probe_baker.stats;
    assert_eq!(
        (
            stats.voxels,
            stats.probes,
            stats.valid_probes,
            stats.triangles
        ),
        (287_496, 4096, 3638, 8204)
    );

    let first = frame(&mut app);
    assert_eq!(app.probe_baker.state(), BakeState::Baking);
    for (name, x, y, _) in FINISHED {
        let lit = at(&first, x, y) != [0, 0, 0];
        assert_eq!(lit, name == "ceiling", "{name} on the first frame");
    }

    let mut frames = 1;
    let mut last = first;
    while app.probe_baker.state() != BakeState::Done {
        last = frame(&mut app);
        frames += 1;
        assert!(frames <= 20, "the bake did not finish");
    }
    assert_eq!(frames, 20);

    for (name, x, y, expected) in FINISHED {
        let actual = at(&last, x, y);
        println!("{name}: {actual:?}, three.js {expected:?}");
        assert!(
            actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 3),
            "{name} is {actual:?}, three.js has {expected:?}"
        );
    }

    assert!(
        frame(&mut app) == last,
        "a step of a finished bake drew something"
    );

    reset(&mut app);
    assert_eq!(app.probe_baker.state(), BakeState::Baking);
    let rebaking = frame(&mut app);
    let floor = at(&rebaking, 400, 400);
    println!("floor after a reset: {floor:?}");
    assert_ne!(floor, [0, 0, 0], "the last bake did not stay on screen");
    assert_ne!(floor, at(&last, 400, 400), "the floor kept its color");
}
