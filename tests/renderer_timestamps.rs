//! GPU pass timings, including externally supplied devices and detached reads.
#![cfg(not(target_arch = "wasm32"))]

use pollster::block_on;
use three_rs::{
    Renderer, RendererParameters,
    TimestampQuery::{Compute, Render},
};

#[path = "../examples/webgpu_compute_points.rs"]
#[allow(dead_code)]
mod example;

fn tracked() -> RendererParameters {
    let mut parameters = RendererParameters::default();
    parameters.track_timestamp = true;
    parameters
}

#[test]
fn default_device_requests_no_timestamps_and_adoption_cannot_enable_them() {
    let mut app = example::init();
    example::animate(&mut app);
    assert!(!app
        .renderer
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY));
    assert!(!app.renderer.track_timestamp());
    for kind in [Render, Compute] {
        assert_eq!(block_on(app.renderer.resolve_timestamps_async(kind)), None);
        assert_eq!(app.renderer.info().timestamp(kind), None);
    }

    let mut adopted = Renderer::with_device(
        tracked(),
        app.renderer.adapter().clone(),
        app.renderer.device().clone(),
        app.renderer.queue().clone(),
    );
    assert!(!adopted.has_feature("timestamp-query"));
    assert!(!adopted.track_timestamp());
    adopted.render(&app.scene, &mut app.camera);
    for kind in [Render, Compute] {
        assert_eq!(block_on(adopted.resolve_timestamps_async(kind)), None);
    }
}

#[test]
fn detached_resolves_share_a_batch_and_keep_new_passes_for_the_next() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    let supported = renderer
        .adapter()
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY);
    assert_eq!(renderer.has_feature("timestamp-query"), supported);
    assert_eq!(renderer.track_timestamp(), supported);
    if !supported {
        assert_eq!(block_on(renderer.resolve_timestamps_async(Render)), None);
        return;
    }

    let mut app = example::init();
    renderer.set_size(example::INNER_WIDTH, example::INNER_HEIGHT);
    app.renderer = renderer;
    assert_eq!(
        block_on(app.renderer.resolve_timestamps_async(Render)),
        None
    );
    example::animate(&mut app);
    example::animate(&mut app);
    let frame = app.renderer.node_frame().frame_id;
    let render = app.renderer.resolve_timestamps_async(Render);
    let overlap = app.renderer.resolve_timestamps_async(Render);
    let compute = app.renderer.resolve_timestamps_async(Compute);
    example::animate(&mut app);

    let first = block_on(render).unwrap();
    assert_eq!(first.frame, frame);
    assert_eq!(block_on(overlap), Some(first));
    for (kind, sample) in [(Render, first), (Compute, block_on(compute).unwrap())] {
        assert!(sample.milliseconds() > 0.0);
        assert_eq!(sample.skipped_passes, 0);
        assert_eq!(app.renderer.info().timestamp(kind), Some(sample));
        let next = block_on(app.renderer.resolve_timestamps_async(kind)).unwrap();
        assert_eq!(next.sequence, sample.sequence + 1);
        assert_eq!(next.frame, sample.frame + 1);
        assert_eq!(
            block_on(app.renderer.resolve_timestamps_async(kind)),
            Some(next)
        );
        app.renderer.info_mut().reset();
        assert_eq!(app.renderer.info().timestamp(kind), Some(next));
    }

    let mut disabled = Renderer::with_device(
        RendererParameters::default(),
        app.renderer.adapter().clone(),
        app.renderer.device().clone(),
        app.renderer.queue().clone(),
    );
    assert!(disabled.has_feature("timestamp-query"));
    assert!(!disabled.track_timestamp());
    disabled.render(&app.scene, &mut app.camera);
    assert_eq!(block_on(disabled.resolve_timestamps_async(Render)), None);
}

#[test]
fn full_pool_counts_skips_and_recovers_after_resolve() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    // WebGPUBackend allocates two of its 2048 queries per pass.
    const PASSES_PER_POOL: usize = 2048 / 2;
    let kernel = three_rs::nodes::ComputeFlow::new(Vec::new(), 1);
    for _ in 0..=PASSES_PER_POOL {
        renderer.compute(&kernel).unwrap();
    }
    let full = block_on(renderer.resolve_timestamps_async(Compute)).unwrap();
    assert_eq!(full.skipped_passes, 1);
    renderer.compute(&kernel).unwrap();
    let pending = renderer.resolve_timestamps_async(Compute);
    drop(renderer);
    let next = block_on(pending).unwrap();
    assert_eq!(next.skipped_passes, 0);
    assert_eq!(next.sequence, full.sequence + 1);
}
