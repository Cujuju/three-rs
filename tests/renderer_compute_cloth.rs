//! `webgpu_compute_cloth`'s simulation. The graded frame's clock stands at 0,
//! so it has run neither kernel.
//!
//! The first case is three's own result: `positions.json` is
//! `vertexPositionBuffer` read back from
//! `tools/dump-pages/compute_cloth_steps.html`, the page with 240 steps owed
//! (the `positions` of its `dump.json`, without the padding). The others are
//! worked out by hand from the page's kernels.
//!
//! Kam's PR #367 tested the port of an earlier r-number this way; the anchors,
//! the free fall and the push of the ball are from it.

#[path = "../examples/webgpu_compute_cloth.rs"]
#[allow(dead_code)]
mod example;

use three_rs::nodes::tsl::{float, instance_index, instanced_array, vec4_join, StorageArray};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::testing::pin_time;
use three_rs::{Renderer, RendererParameters};

/// `verletVertexColumns[ x ][ y ].id`
const fn id(x: usize, y: usize) -> usize {
    x * 31 + y
}

/// A `vec3` storage array through a `vec4` copy, which has the same stride.
fn read_vec3(renderer: &mut Renderer, data: &StorageArray) -> Vec<[f32; 3]> {
    let packed = instanced_array(data.count(), Type::Vec4);
    let copy = ComputeFlow::new(
        vec![packed
            .element(instance_index())
            .assign(vec4_join(vec![data.element(instance_index()), float(1.0)]))],
        data.count(),
    );
    renderer.compute(&copy).unwrap();
    let buffer = renderer.read_storage_buffer(&packed).unwrap();
    buffer.chunks(4).map(|v| [v[0], v[1], v[2]]).collect()
}

/// A second of clock is spent in 240 steps on both sides: the ball has gone
/// through the cloth, so springs, gravity, wind, damping, the ball and the
/// fixed vertices have all acted.
#[test]
fn after_240_steps_the_vertices_are_where_three_has_them() {
    pin_time(Some(0.0));
    let mut app = example::init();
    app.time_since_last_step = 240.5 / 360.0;
    example::simulate(&mut app);
    assert!((app.timestamp - 240.0 / 360.0).abs() < 1e-12);

    let actual = read_vec3(&mut app.renderer, &app.cloth.positions);
    let three: Vec<f32> =
        serde_json::from_str(include_str!("fixtures/webgpu_compute_cloth/positions.json")).unwrap();
    assert_eq!(three.len(), 961 * 3);
    assert!(three.iter().skip(1).step_by(3).any(|&y| y < 0.0));
    let (at, worst) = actual
        .iter()
        .flatten()
        .zip(&three)
        .map(|(a, b)| (a - b).abs())
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    println!("largest difference {worst} at vertex {}", at / 3);
    assert!(worst < 1e-4, "vertex {}: {worst}", at / 3);
}

/// Step by step, away from the fixed vertices, where the sheet stays flat.
#[test]
fn gravity_damping_wind_and_the_ball() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let cloth = example::Cloth::new(&example::VerletGeometry::new());
    let step = |renderer: &mut Renderer| {
        renderer.compute(&cloth.compute_spring_forces).unwrap();
        renderer.compute(&cloth.compute_vertex_forces).unwrap();
    };
    let close = |actual: f32, expected: f64| {
        assert!(
            (f64::from(actual) - expected).abs() < 2e-6,
            "expected {expected}, got {actual}"
        );
    };
    let middle = id(15, 15);
    let start = read_vec3(&mut renderer, &cloth.positions);
    assert_eq!(start[middle], [0.0, 0.5, 0.5]);

    // Gravity alone: every spring is at rest.
    cloth.wind.set(vec![0.0]);
    cloth.sphere.set(vec![0.0]);
    step(&mut renderer);
    let first = read_vec3(&mut renderer, &cloth.positions);
    for x in 0..31 {
        for y in 0..31 {
            let vertex = id(x, y);
            if y == 0 && x % 5 == 0 {
                assert_eq!(first[vertex], start[vertex], "fixed vertex {x}");
            } else {
                close(first[vertex][1], 0.5 - 0.00005);
                close(first[vertex][2], f64::from(start[vertex][2]));
            }
        }
    }

    // The force carries over, times the dampening: 0.99, then 0.
    step(&mut renderer);
    let second = read_vec3(&mut renderer, &cloth.positions);
    close(second[middle][1], 0.5 - 0.00005 * (1.0 + 1.99));
    cloth.dampening.set(vec![0.0]);
    step(&mut renderer);
    let third = read_vec3(&mut renderer, &cloth.positions);
    close(third[middle][1], 0.5 - 0.00005 * (1.0 + 1.99 + 1.0));

    // A ball a tenth of a unit behind the middle vertex pushes it to its
    // surface, 0.15 from its centre.
    cloth.sphere.set(vec![1.0]);
    let y = f64::from(third[middle][1]) - 0.00005;
    cloth.sphere_position.set(vec![0.0, y, 0.4]);
    step(&mut renderer);
    let pushed = read_vec3(&mut renderer, &cloth.positions);
    close(pushed[middle][1], y);
    close(pushed[middle][2], 0.55);
}

/// 360 steps a second, and never more than a sixtieth of a second in a frame.
#[test]
fn the_frame_rate_does_not_change_the_simulation() {
    pin_time(Some(0.0));
    let mut app = example::init();
    let steps = |app: &mut example::App, now: f64| {
        let before = app.timestamp;
        pin_time(Some(now));
        example::simulate(app);
        ((app.timestamp - before) * 360.0).round()
    };
    assert_eq!(steps(&mut app, 0.0), 0.0);
    assert_eq!(steps(&mut app, 2.0), 0.0);
    assert_eq!(steps(&mut app, 3.0), 1.0);
    assert_eq!(steps(&mut app, 1003.0), 6.0);
}

/// `params.wireframe` and `params.sphere`.
#[test]
fn the_wireframe_replaces_the_cloth() {
    pin_time(Some(0.0));
    let mut app = example::init();
    app.params.wireframe = true;
    app.params.sphere = false;
    example::animate(&mut app);
    assert!(!app.cloth_mesh.borrow().visible && !app.sphere.borrow().visible);
    let (_, _, both) = app.renderer.read_canvas_pixels().unwrap();
    app.spring_wireframe_object.borrow_mut().visible = false;
    app.renderer.render(&app.scene, &mut app.camera);
    let (_, _, vertices) = app.renderer.read_canvas_pixels().unwrap();
    app.vertex_wireframe_object.borrow_mut().visible = false;
    app.renderer.render(&app.scene, &mut app.camera);
    let (_, _, none) = app.renderer.read_canvas_pixels().unwrap();
    let differ = |a: &[u8], b: &[u8]| {
        let pixels = a.chunks(4).zip(b.chunks(4));
        pixels.filter(|(a, b)| a != b).count()
    };
    let (springs, sprites) = (differ(&both, &vertices), differ(&vertices, &none));
    assert!(springs > 1000 && sprites > 500, "{springs} {sprites}");
}
