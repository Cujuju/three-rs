//! `webgpu_compute_water` in motion.
//!
//! The graded frame is the page's first, before any kernel has run. Single
//! steps on a flat pool are worked out by hand from the page's kernels here,
//! and sixty of the page's own steps are held against three's.

#[path = "../examples/webgpu_compute_water.rs"]
#[allow(dead_code)]
mod example;

use example::{BOUNDS, DUCK_STRIDE, NUM_DUCKS, WIDTH};
use three_rs::addons::simplex_noise::SimplexNoise;
use three_rs::testing::DeterministicRandom;
use three_rs::{Renderer, RendererParameters};

const LIMIT: f64 = 2.8;

#[track_caller]
fn close(actual: &[f64], expected: &[f64], epsilon: f64, what: &str) {
    assert_eq!(actual.len(), expected.len());
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() <= epsilon),
        "{what}: {actual:?} is not {expected:?}"
    );
}

fn renderer() -> Renderer {
    Renderer::new(RendererParameters::default()).unwrap()
}

/// `x, y, z, velocity.x, velocity.y` of every duck.
fn ducks(renderer: &mut Renderer, water: &example::Water) -> Vec<[f64; 5]> {
    renderer
        .read_struct_buffer(&water.duck_instance_data)
        .unwrap()
        .as_chunks::<DUCK_STRIDE>()
        .0
        .iter()
        .map(|duck| [0, 1, 2, 4, 5].map(|i| f64::from(f32::from_bits(duck[i]))))
        .collect()
}

/// The pointer lifts still water by `( cos( phase ) + 1 ) * mouseDeep * speed`,
/// `phase` reaching pi at `mouseSize`, and leaves the rest of it still.
#[test]
fn the_pointer_moves_still_water() {
    let mut renderer = renderer();
    let water = example::water(
        &vec![0.0; WIDTH * WIDTH],
        &vec![0.0; NUM_DUCKS * DUCK_STRIDE],
    );
    // Two columns off the middle of the pool, so x and y cannot be swapped.
    let cell = BOUNDS / WIDTH as f64;
    water.mouse_pos.set(vec![2.0 * cell, 0.0]);
    water.mouse_speed.set(vec![0.03, 0.04]);
    let mut ping_pong = false;
    example::step_heights(&mut renderer, &water, &mut ping_pong);
    assert!(ping_pong);
    assert_eq!(water.read_from_a.get(), vec![0.0]);

    let heights = renderer.read_storage_buffer(&water.height_b).unwrap();
    for y in 0..WIDTH {
        for x in 0..WIDTH {
            let distance = cell * (x as f64 - 66.0).hypot(y as f64 - 64.0);
            let phase = (distance * std::f64::consts::PI / 0.12).min(std::f64::consts::PI);
            let expected = (phase.cos() + 1.0) * 0.5 * 0.05;
            let actual = f64::from(heights[y * WIDTH + x]);
            assert!(
                (actual - expected).abs() < 1e-6,
                "({x}, {y}): {actual} is not {expected}"
            );
        }
    }
}

/// On still water a duck settles to 0.04 under it and loses 8% of its speed a
/// step; past the edge it is put back on it, with -0.4 of its speed.
#[test]
fn a_duck_bounces_off_the_edge() {
    let mut array = vec![0.0f32; NUM_DUCKS * DUCK_STRIDE];
    array[..6].copy_from_slice(&[0.0, 0.0, 0.0, 0.0, 0.1, -0.2]);
    array[8..14].copy_from_slice(&[2.79, 0.0, -2.79, 0.0, 0.1, -0.2]);
    let water = example::water(&vec![0.0; WIDTH * WIDTH], &array);
    let mut renderer = renderer();
    renderer.compute(&water.compute_ducks).unwrap();

    let ducks = ducks(&mut renderer, &water);
    let y = -0.04 * 0.98;
    close(&ducks[0], &[0.092, y, -0.184, 0.092, -0.184], 1e-6, "free");
    close(
        &ducks[1],
        &[LIMIT, y, -LIMIT, -0.4 * 0.092, 0.4 * 0.184],
        1e-6,
        "at the edge",
    );
}

/// After 20, 40 and 60 steps, from three.js r188 running the page's own
/// kernels in Chrome on the machine the port was graded on: `HeightA` at five
/// cells, and ducks 0, 1, 50 and 99.
type Checkpoint = ([f64; 5], [[f64; 5]; 4]);
const HEIGHT_CELLS: [usize; 5] = [0, 5000, 8256, 6218, 16383];
const DUCKS: [usize; 4] = [0, 1, 50, 99];
const THREE: [Checkpoint; 3] = [
    (
        [0.0074504, 0.0086177, -0.0116919, -0.0423563, 0.0410405],
        [
            [-1.4349524, -0.0378873, -1.6083171, -0.0182643, 0.0095025],
            [-1.6299275, -0.0233907, 0.7919215, -0.0088596, 0.0109133],
            [-0.1888477, -0.0155448, -1.3268543, 0.0065124, 0.0121961],
            [0.4396875, -0.0896568, 0.8028266, -0.0013110, 0.0071495],
        ],
    ),
    (
        [-0.0131893, 0.0020651, -0.0285885, -0.0230948, 0.0363300],
        [
            [-1.5470951, -0.0736669, -1.4743980, 0.0042149, -0.0057689],
            [-1.6773407, -0.0431160, 0.7857400, -0.0027614, -0.0072300],
            [-0.2101564, -0.0415757, -1.3486199, 0.0078467, 0.0060183],
            [0.3884105, -0.0278668, 0.5780047, -0.0049207, -0.0066904],
        ],
    ),
    (
        [-0.0102682, 0.0029413, -0.0129525, 0.0052067, -0.0265965],
        [
            [-1.5701007, -0.0315708, -1.3744960, 0.0031875, -0.0043072],
            [-1.6799717, -0.0358865, 0.8460005, -0.0007762, -0.0063284],
            [-0.1735478, -0.0527504, -1.3302109, -0.0038576, -0.0022451],
            [0.3905324, -0.0184361, 0.6169024, -0.0012829, -0.0040773],
        ],
    ),
];

/// The pointer pushes for the first ten steps, then lets go.
#[test]
fn sixty_steps_of_the_page_match_three() {
    let mut random = DeterministicRandom::new();
    let simplex = SimplexNoise::new(|| random.next());
    let heights = example::height_array(&simplex);
    let water = example::water(&heights, &example::duck_array(&mut random));
    water.mouse_pos.set(vec![0.5, -0.75]);

    let mut renderer = renderer();
    let mut ping_pong = false;
    for step in 1..=60 {
        let pushing = step <= 10;
        water.mouse_speed.set(if pushing {
            vec![0.03, 0.04]
        } else {
            vec![0.0; 2]
        });
        example::step_heights(&mut renderer, &water, &mut ping_pong);
        renderer.compute(&water.compute_ducks).unwrap();

        if step % 20 == 0 {
            let (three_heights, three_ducks) = THREE[step / 20 - 1];
            let heights = renderer.read_storage_buffer(&water.height_a).unwrap();
            let heights = HEIGHT_CELLS.map(|i| f64::from(heights[i]));
            close(&heights, &three_heights, 1e-5, &format!("step {step}"));
            let ducks = ducks(&mut renderer, &water);
            for (duck, three) in DUCKS.into_iter().zip(three_ducks) {
                close(
                    &ducks[duck],
                    &three,
                    1e-5,
                    &format!("step {step}, duck {duck}"),
                );
            }
        }
    }
}

/// The page through its own handlers: a drag that starts on the water pushes
/// it and holds the camera still, the kernels run every other frame, and the
/// picture changes.
#[test]
fn a_drag_pushes_the_water() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    let (width, height) = (example::INNER_WIDTH, example::INNER_HEIGHT);
    example::animate(&mut app);
    let (_, _, before) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!(app.water.read_from_a.get(), vec![1.0], "no step yet");

    example::pointer_down(&mut app);
    example::pointer_move(&mut app, 400.0, 250.0, width, height);
    example::animate(&mut app);
    // The camera looks at the origin.
    close(&app.water.mouse_pos.get(), &[0.0, 0.0], 1e-9, "position");
    close(&app.water.mouse_speed.get(), &[0.0, 0.0], 1e-9, "speed");
    assert_eq!(app.water.read_from_a.get(), vec![0.0], "one step");
    assert!(!app.controls.enabled);

    example::pointer_move(&mut app, 440.0, 250.0, width, height);
    example::animate(&mut app);
    let speed = app.water.mouse_speed.get();
    assert!(speed[0] > 0.1 && speed[1].abs() < 1e-9, "{speed:?}");
    example::animate(&mut app);
    assert_eq!(app.water.mouse_speed.get(), vec![0.0; 2], "held still");

    example::pointer_up(&mut app);
    assert!(app.controls.enabled);
    let (_, _, after) = app.renderer.read_canvas_pixels().unwrap();
    let changed = before
        .chunks(4)
        .zip(after.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert!(changed > 10_000, "{changed} pixels changed");
}
