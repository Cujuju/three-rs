//! Exercise the same objects the PNG examples render.
#[path = "../examples/charts/mod.rs"]
pub mod charts;

use charts::{bars, surface, Chart};
use three_rs::{PerspectiveCamera, Renderer, Scene, Vector2, Vector3};

fn pointer(chart: &Chart, mut point: Vector3) -> Vector2 {
    point.project(&chart.camera);
    Vector2::new(point.x, point.y)
}

fn resources(renderer: &Renderer) -> (usize, usize) {
    (renderer.geometry_cache_len(), renderer.buffer_cache_len())
}

fn exercise(mut chart: Chart, update: impl FnOnce(&Chart), instanced: bool) {
    let mut renderer = charts::renderer();
    let empty = Scene::new();
    let mut camera = PerspectiveCamera::new(45., 1., 0.1, 100.);
    renderer.render(&empty, &mut camera);
    let baseline = resources(&renderer);
    let before = chart.frame(&mut renderer);
    let live = resources(&renderer);
    assert!(live.0 > baseline.0);
    if instanced {
        assert!(live.1 > baseline.1);
    }
    assert!(chart.pick(Vector2::new(-1., 1.)).is_none());
    update(&chart);
    let after = chart.frame(&mut renderer);
    assert!(before != after, "stale frame");
    assert_eq!(resources(&renderer), live);
    chart.snap_top();
    let top = chart.frame(&mut renderer);
    assert!(top != after, "snap left the perspective frame unchanged");
    chart.dispose();
    // Renderer::sweep_caches retains instance buffers for four unused frames.
    const CACHE_GRACE_FRAMES: usize = 4;
    for _ in 0..=CACHE_GRACE_FRAMES {
        renderer.render(&empty, &mut camera);
    }
    assert_eq!(resources(&renderer), baseline);
}

#[test]
fn surface_peak_moves() {
    let chart = surface::build();
    let peak = Vector3::new(0., 2.7, 0.);
    let point = chart.pick(pointer(&chart, peak)).unwrap().point;
    assert!(point.distance_to(&peak) < 1e-5);
    exercise(
        chart,
        |chart| {
            surface::update(chart, 0.4);
            let lower = Vector3::new(0., 1.9, 0.);
            let point = chart.pick(pointer(chart, lower)).unwrap().point;
            assert!(point.distance_to(&lower) < 1e-5);
        },
        false,
    );
}

#[test]
fn front_corner_bar_is_the_last_instance() {
    let chart = bars::build();
    let corner = pointer(&chart, Vector3::new(3.5, 0.1, 3.5));
    assert_eq!(chart.pick(corner).unwrap().instance_id, Some(63));
    exercise(
        chart,
        |chart| {
            bars::update(chart, 63..64, 1.);
            assert_eq!(chart.pick(corner).unwrap().instance_id, Some(63));
        },
        true,
    );
}
