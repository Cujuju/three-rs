//! `GPUTimer`: what it measures, over which passes, and how the result comes.

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use three_rs::geometries::plane_geometry;
use three_rs::nodes::tsl::{atomic_add, instanced_array, uint};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{
    GpuTime, GpuTimer, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    assert!(
        renderer
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY),
        "the adapter has timestamp queries, and the renderer asks for them"
    );
    renderer.set_size(256.0, 256.0);
    renderer
}

fn scene() -> (Scene, OrthographicCamera) {
    let scene = Scene::new();
    let mesh = Mesh::new(
        std::rc::Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    scene.add(&mesh);
    (
        scene,
        OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, -1.0, 1.0),
    )
}

/// Enough invocations that the clock cannot miss it.
fn kernel() -> ComputeFlow {
    let counter = instanced_array(1, Type::U32).to_atomic();
    let add = atomic_add(counter.element(uint(0)), uint(1));
    ComputeFlow::new(vec![add], 1 << 20)
}

/// The start, the end and the time between them, which has to be that.
fn span(time: Option<GpuTime>) -> (f64, f64) {
    let time = time.expect("a measurement");
    let (start, end) = (time.start.unwrap(), time.end.unwrap());
    assert!(time.delta > 0.0, "{time:?}");
    assert!((end - start - time.delta).abs() < 1e-3, "{time:?}");
    (start, end)
}

/// Overlapping timers, over both kinds of pass.
#[test]
fn a_timer_spans_the_passes_issued_while_it_runs() {
    let (mut renderer, (scene, mut camera), kernel) = (renderer(), scene(), kernel());

    let outer = GpuTimer::begin(&mut renderer);
    renderer.compute(&kernel).unwrap();
    let inner = GpuTimer::begin(&mut renderer);
    renderer.compute(&kernel).unwrap();
    let inner = inner.end();
    renderer.render(&scene, &mut camera);
    let outer = outer.end();
    let after = GpuTimer::begin(&mut renderer);
    renderer.compute(&kernel).unwrap();
    let after = after.end();

    let outer = span(renderer.read_gpu_timing(&outer));
    let inner = span(renderer.read_gpu_timing(&inner));
    let after = span(renderer.read_gpu_timing(&after));
    assert!(
        outer.0 < inner.0 && inner.1 < outer.1,
        "{inner:?} {outer:?}"
    );
    assert!(after.1 > outer.1, "{outer:?} {after:?}");
}

/// Each round is read before the next is drawn, so its times are all later. A
/// query read before its pass has written it gives the last round's, or 0.
#[test]
fn no_reading_is_of_an_earlier_pass() {
    let (mut renderer, kernel) = (renderer(), kernel());
    let mut last_end = 0.0;
    for round in 0..4 {
        let timings = [(); 6].map(|()| {
            let timer = GpuTimer::begin(&mut renderer);
            renderer.compute(&kernel).unwrap();
            timer.end()
        });
        let spans = timings.map(|timing| span(renderer.read_gpu_timing(&timing)));
        for (start, _) in spans {
            assert!(start > last_end, "{round}: {spans:?} after {last_end}");
        }
        last_end = spans.iter().map(|(_, end)| *end).fold(last_end, f64::max);
    }
}

#[test]
fn a_timer_over_no_pass_measures_nothing() {
    let (mut renderer, kernel) = (renderer(), kernel());
    renderer.compute(&kernel).unwrap();
    let timing = GpuTimer::begin(&mut renderer).end();
    renderer.compute(&kernel).unwrap();
    let nothing = GpuTime {
        start: None,
        end: None,
        delta: 0.0,
    };
    assert_eq!(timing.get(), Poll::Ready(Some(nothing)));
    assert_eq!(renderer.read_gpu_timing(&timing), Some(nothing));
}

/// More passes than a query set holds, twice, so that the second time reuses
/// the sets of the first.
#[test]
fn a_full_query_set_is_followed_by_another() {
    const PASSES: usize = 2 * (wgpu::QUERY_SET_MAX_QUERIES as usize / 2) + 1;
    let mut renderer = renderer();
    let (kernel, small) = (kernel(), ComputeFlow::new(Vec::new(), 1));
    for _ in 0..2 {
        let all = GpuTimer::begin(&mut renderer);
        let first = GpuTimer::begin(&mut renderer);
        renderer.compute(&kernel).unwrap();
        let first = first.end();
        for _ in 0..PASSES - 2 {
            renderer.compute(&small).unwrap();
        }
        let last = GpuTimer::begin(&mut renderer);
        renderer.compute(&kernel).unwrap();
        let (last, all) = (last.end(), all.end());

        let all = span(renderer.read_gpu_timing(&all));
        let first = span(renderer.read_gpu_timing(&first));
        let last = span(renderer.read_gpu_timing(&last));
        assert_eq!((all.0, all.1), (first.0, last.1));
        assert!(first.1 < last.0);
    }
}

#[derive(Default)]
struct Wakes(AtomicUsize);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// Nothing waits for the GPU here: the renders that follow bring the result.
#[test]
fn the_result_is_a_future_that_rendering_settles() {
    let (mut renderer, (scene, mut camera)) = (renderer(), scene());
    let timer = GpuTimer::begin(&mut renderer);
    renderer.render(&scene, &mut camera);
    let timing = timer.end();

    let wakes = Arc::new(Wakes::default());
    let waker = Waker::from(wakes.clone());
    let mut future = pin!(timing.clone());
    let mut poll = || future.as_mut().poll(&mut Context::from_waker(&waker));
    assert!(poll().is_pending() && poll().is_pending());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while timing.get().is_pending() {
        assert!(std::time::Instant::now() < deadline, "no result");
        renderer.render(&scene, &mut camera);
    }
    assert_eq!(wakes.0.load(Ordering::SeqCst), 1);
    assert_eq!(poll(), timing.get());
    let Poll::Ready(time) = timing.get() else {
        unreachable!()
    };
    span(time);
}

#[test]
fn what_cannot_be_read_is_none() {
    let (mut one, mut other, kernel) = (renderer(), renderer(), kernel());
    let timed = |renderer: &mut Renderer| {
        let timer = GpuTimer::begin(renderer);
        renderer.compute(&kernel).unwrap();
        timer.end()
    };
    let (timing, foreign) = (timed(&mut one), timed(&mut other));
    assert!(one.read_gpu_timing(&timing).is_some());
    assert_eq!(one.read_gpu_timing(&foreign), None, "another renderer's");

    assert!(foreign.get().is_pending());
    drop(other);
    assert_eq!(foreign.get(), Poll::Ready(None), "its renderer is gone");

    // A device that was not asked for the feature.
    let adapter = one.adapter().clone();
    let descriptor = wgpu::DeviceDescriptor::default();
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).unwrap();
    let mut without = Renderer::with_device(RendererParameters::default(), adapter, device, queue);
    let timing = timed(&mut without);
    assert_eq!(timing.get(), Poll::Ready(None));
    assert_eq!(without.read_gpu_timing(&timing), None);
}
