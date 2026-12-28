//! What `webgpu_postprocessing_ssgi_ballpool`'s graded frame cannot show,
//! because the e2e clock stands still in it: the balls falling, the pointer
//! pushing and respawning them, and the resize that builds a new room. The
//! solver is the example's own and is not Rapier, so nothing here compares it
//! with three.js; it is held to what any solver of this room must do.

#[path = "../examples/webgpu_postprocessing_ssgi_ballpool.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssgi_ballpool;

use three_rs::testing::{pin_time, DeterministicRandom};
use three_rs::Vector3;
use webgpu_postprocessing_ssgi_ballpool::pool::{Ball, Pool, DEPTH, HEIGHT, RADIUS};
use webgpu_postprocessing_ssgi_ballpool::{animate, init, pointer_move, resize};

const STEP: f64 = 1.0 / 60.0;

fn mean_height(balls: &[Ball]) -> f64 {
    balls.iter().map(|ball| ball.position.y).sum::<f64>() / balls.len() as f64
}

#[test]
fn balls_fall_stay_in_the_room_and_come_to_rest() {
    let width = 9.6;
    let mut random = DeterministicRandom::new();
    let mut at = |half: f64| (random.next() - 0.5) * 2.0 * (half - RADIUS - 0.1);
    let balls: Vec<Ball> = (0..412)
        .map(|_| Ball {
            position: Vector3::new(
                at(width / 2.0),
                HEIGHT / 2.0 + at(HEIGHT / 2.0),
                at(DEPTH / 2.0),
            ),
            ..Default::default()
        })
        .collect();
    let mut pool = Pool::new(width, balls.clone());

    // `world.timestep = 0`, the graded frame's step.
    pool.step(0.0);
    assert!(pool
        .balls
        .iter()
        .zip(&balls)
        .all(|(a, b)| a.position == b.position));

    let start = mean_height(&pool.balls);
    for _ in 0..1200 {
        pool.step(STEP);
        for ball in &pool.balls {
            let p = ball.position;
            assert!(p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
            assert!(
                p.x.abs() < width / 2.0 && p.y > 0.0 && p.y < HEIGHT && p.z.abs() < DEPTH / 2.0,
                "a ball's centre left the room: {p:?}"
            );
        }
    }
    let end = mean_height(&pool.balls);
    let speed = pool
        .balls
        .iter()
        .map(|ball| ball.velocity.length())
        .sum::<f64>()
        / pool.balls.len() as f64;
    let mut overlap: f64 = 0.0;
    for (i, a) in pool.balls.iter().enumerate() {
        for b in &pool.balls[i + 1..] {
            overlap = overlap.max(2.0 * RADIUS - a.position.distance_to(&b.position));
        }
    }
    println!(
        "mean height {start:.3} -> {end:.3}, mean speed {speed:.4}, deepest overlap {overlap:.4}"
    );
    assert!(end < start * 0.5, "the balls did not fall");
    assert!(speed < 0.2, "the pile does not come to rest: {speed}");
    assert!(overlap < 0.1, "the balls sink into each other: {overlap}");
}

#[test]
fn the_pointer_moves_the_balls_and_the_light() {
    pin_time(Some(0.0));
    let mut app = init();
    animate(&mut app);
    let seeded: Vec<Vector3> = app.pool.balls.iter().map(|ball| ball.position).collect();

    // The clock moves: the balls start to fall.
    let mut now = 0.0;
    let mut tick = |app: &mut _| {
        now += 1000.0 / 60.0;
        pin_time(Some(now));
        animate(app);
    };
    for _ in 0..10 {
        tick(&mut app);
    }
    let fallen = mean_height(&app.pool.balls);
    assert!(fallen < seeded.iter().map(|p| p.y).sum::<f64>() / seeded.len() as f64);

    // The pointer's ray pushes what it passes, and pulls the light along.
    let light = app.mouse_light.borrow().position;
    let speed = |app: &webgpu_postprocessing_ssgi_ballpool::App| {
        app.pool
            .balls
            .iter()
            .map(|b| b.velocity.length())
            .fold(0.0, f64::max)
    };
    let before = speed(&app);
    for _ in 0..10 {
        pointer_move(&mut app, 0.5, 0.0);
        tick(&mut app);
    }
    println!("fastest ball {before:.2} -> {:.2}", speed(&app));
    assert!(speed(&app) > before + 5.0, "the pointer pushes nothing");
    assert!(app.mouse_light.borrow().position.x > light.x + 0.5);

    // A held button puts five balls a frame back under the ceiling, still.
    let under_the_ceiling = |app: &webgpu_postprocessing_ssgi_ballpool::App| {
        let balls = app.pool.balls.iter();
        balls
            .filter(|ball| {
                ball.position.y >= HEIGHT - RADIUS - 1.0 && ball.velocity == Vector3::ZERO
            })
            .count()
    };
    assert_eq!(under_the_ceiling(&app), 0);
    // Past the 50 ms the pointer counts as moving.
    for _ in 0..4 {
        tick(&mut app);
    }
    app.pointer_down = true;
    tick(&mut app);
    app.pointer_down = false;
    let respawned = under_the_ceiling(&app);
    println!("{respawned} balls under the ceiling");
    assert!(respawned >= 3, "{respawned} balls under the ceiling");

    // A resize builds another room, with the count its volume gives.
    let count = app.pool.balls.len();
    assert_eq!(count, 412);
    resize(&mut app, 400.0, 500.0);
    for _ in 0..8 {
        tick(&mut app);
    }
    assert!(app.pool.balls.len() < count);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (400, 500));
    // The new room fills the new view: its red wall at the left edge and its
    // green one at the right.
    let edge = |x: usize| pixels.as_chunks::<4>().0[400 * 400 + x];
    let (left, right) = (edge(2), edge(397));
    println!("after the resize: left {left:?}, right {right:?}");
    assert!(left[0] > 60 && left[0] > 3 * left[1], "{left:?}");
    assert!(right[1] > 60 && right[1] > right[0], "{right:?}");
}
