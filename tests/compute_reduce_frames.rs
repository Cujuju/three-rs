//! `webgpu_compute_reduce` over its four steps, for each of its algorithms.
//! The e2e rung sees one frame of two of them, and its right half clamps every
//! sum from `size / 2` up to one shade.
//!
//! * Each algorithm sums 262144 values. The page's are all ones, which a
//!   kernel that read some element twice and skipped another would get right;
//!   here they are random, except where the page's own kernel races (see
//!   `create_reduce_2()`).
//! * Reduce 3 and 4 also leave one sum per workgroup, checked row by row.
//! * A right sum turns the plane green and a wrong one red, and the reset
//!   brings the ones back.
//!
//! The random data with a known sum is Kam's, from #367.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_compute_reduce.rs"]
#[allow(dead_code)]
mod page;

use page::{animate, init, Algorithm, App, DisplayMode, Side, NUM_ROWS, ROW_SIZE, SIZE};
use three_rs::renderer::SUBGROUP_FEATURES;
use three_rs::testing::{pin_time, DeterministicRandom};

fn input(app: &mut App) -> Vec<u32> {
    app.renderer
        .read_storage_buffer_u32(&app.sides[0].input)
        .unwrap()
}

fn workgroup_sums(app: &mut App) -> Vec<u32> {
    app.renderer
        .read_storage_buffer_u32(&app.sides[0].workgroup_sums)
        .unwrap()
}

/// The middle of the left plane.
fn pixel(app: &mut App) -> [u8; 3] {
    let (width, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let at = 4 * (250 * width as usize + 200);
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
fn every_algorithm_sums_its_input_and_the_plane_says_so() {
    let ones = vec![1u32; SIZE as usize];
    // `SIZE` ones in random slots: the total is known, the parts are uneven.
    let mut random = DeterministicRandom::new();
    let mut scattered = vec![0u32; SIZE as usize];
    for _ in 0..SIZE {
        scattered[(random.next() * f64::from(SIZE)) as usize] += 1;
    }

    pin_time(Some(0.0));
    let mut app = init();
    let subgroups = app.renderer.features().contains(SUBGROUP_FEATURES);

    for algorithm in [
        Algorithm::Reduce0,
        Algorithm::Reduce1,
        Algorithm::Reduce2,
        Algorithm::Reduce3,
        Algorithm::Reduce4,
        Algorithm::IncorrectBaseline,
    ] {
        let needs_subgroups = matches!(algorithm, Algorithm::Reduce3 | Algorithm::Reduce4);
        if needs_subgroups && !subgroups {
            eprintln!("skipping {algorithm:?}: no subgroups on this adapter");
            continue;
        }
        let data = if algorithm == Algorithm::Reduce2 {
            &ones
        } else {
            &scattered
        };
        let mut side = Side::new(data, true, algorithm);
        side.set_display(DisplayMode::InputElement0);
        app.sides[0] = side;

        // Run Algo. The render after it still has `highlight` at 0.
        pin_time(Some(0.0));
        animate(&mut app);
        let wrong = algorithm == Algorithm::IncorrectBaseline;
        let expected = if wrong { 99999 } else { SIZE };
        assert_eq!(input(&mut app)[0], expected, "{algorithm:?}");
        let [r, g, b] = pixel(&mut app);
        assert!(r == g && g == b, "{algorithm:?}: grey before it validates");

        if needs_subgroups {
            let width = match algorithm {
                Algorithm::Reduce3 => ROW_SIZE as usize,
                // 256 invocations of 4 `vec4`s
                _ => 256 * 4 * 4,
            };
            let mut rows: Vec<u32> = data.chunks(width).map(|row| row.iter().sum()).collect();
            rows.resize(NUM_ROWS as usize, 0);
            assert_eq!(workgroup_sums(&mut app), rows, "{algorithm:?}");
        }

        // The frames until the next step validate.
        animate(&mut app);
        let [r, g, b] = pixel(&mut app);
        assert_eq!(b, 0, "{algorithm:?}");
        if wrong {
            assert!(r > 170 && g == 0, "a wrong sum is red, not {r} {g} {b}");
        } else {
            assert!(r == 0 && g > 170, "{algorithm:?}: green, not {r} {g} {b}");
        }

        // Validate: its own render is the last one in colour.
        pin_time(Some(1000.0));
        animate(&mut app);
        assert_eq!(pixel(&mut app), [r, g, b]);
        animate(&mut app);
        let [r, g, b] = pixel(&mut app);
        assert!(r == g && g == b, "{algorithm:?}: grey again");
        assert_eq!(input(&mut app)[0], expected, "{algorithm:?}");

        // Reset.
        pin_time(Some(2000.0));
        animate(&mut app);
        assert_eq!(input(&mut app), ones, "{algorithm:?}");
        assert_eq!(workgroup_sums(&mut app), [0; NUM_ROWS as usize]);

        // Run Algo again, over the ones.
        pin_time(Some(3000.0));
        animate(&mut app);
        assert_eq!(input(&mut app)[0], expected, "{algorithm:?}");
    }

    pin_time(None);
}
