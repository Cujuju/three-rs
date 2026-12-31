//! GPU pass timings, including externally supplied devices and detached reads.
#![cfg(not(target_arch = "wasm32"))]

use pollster::block_on;
use three_rs::{
    materials::MeshBasicNodeMaterial,
    nodes::{
        tsl::{compute_node, vec4},
        ComputeFlow,
    },
    QuadMesh, RenderTarget,
};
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
    app.renderer.begin_timestamp_frame();
    example::animate(&mut app);
    let frame = app.renderer.begin_timestamp_frame();
    example::animate(&mut app);
    let render = app.renderer.resolve_timestamps_async(Render);
    let overlap = app.renderer.resolve_timestamps_async(Render);
    let compute = app.renderer.resolve_timestamps_async(Compute);
    app.renderer.begin_timestamp_frame();
    example::animate(&mut app);

    let first = block_on(render).unwrap();
    assert_eq!(first.frame, frame);
    assert_eq!(block_on(overlap), Some(first.clone()));
    for (kind, sample) in [(Render, first), (Compute, block_on(compute).unwrap())] {
        assert_eq!(sample.frame, frame);
        assert!(sample.milliseconds() > 0.0);
        assert_eq!(sample.skipped_passes, 0);
        assert_eq!(app.renderer.info().timestamp(kind), Some(sample.clone()));
        let next = block_on(app.renderer.resolve_timestamps_async(kind)).unwrap();
        assert_eq!(next.sequence, sample.sequence + 1);
        assert_eq!(next.frame, sample.frame + 1);
        assert_eq!(
            block_on(app.renderer.resolve_timestamps_async(kind)),
            Some(next.clone())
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
    assert_eq!(full.invalid_passes, 0);
    assert!(full
        .passes
        .iter()
        .map(|p| p.id.call)
        .eq(2..=PASSES_PER_POOL as u64 + 1));
    renderer.compute(&kernel).unwrap();
    let pending = renderer.resolve_timestamps_async(Compute);
    drop(renderer);
    let next = block_on(pending).unwrap();
    assert_eq!(next.skipped_passes, 0);
    assert_eq!(next.sequence, full.sequence + 1);
}

#[test]
fn screen_calls_and_nested_compute_share_one_display_tick() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    renderer.set_output_color_space(three_rs::ColorSpace::LinearSrgb);
    let frame = renderer.begin_timestamp_frame();
    let kernel = ComputeFlow::new(Vec::new(), 1);
    renderer.compute(&kernel).unwrap();
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(compute_node(kernel, vec4(1.0, 0.0, 0.0, 1.0)));
    let quad = QuadMesh::new(material);
    renderer.render_quad(&quad);
    renderer.render_quad(&QuadMesh::new(MeshBasicNodeMaterial::new()));
    for kind in [Render, Compute] {
        assert_eq!(renderer.timestamp_frame_calls(kind), 2);
        let sample = block_on(renderer.resolve_timestamps_async(kind)).unwrap();
        assert_eq!(sample.frames().collect::<Vec<_>>(), [frame]);
        assert_eq!(
            sample.duration,
            sample
                .passes
                .iter()
                .map(|p| p.duration)
                .sum::<std::time::Duration>()
        );
        for call in 1..=2 {
            let pass = sample.passes.iter().find(|p| p.id.call == call).unwrap();
            assert_eq!(sample.get_timestamp(pass.id), Some(pass.duration));
        }
    }
}

#[test]
fn target_only_ticks_preserve_passes_and_total_only_the_last_tick() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    renderer.set_render_target(Some(RenderTarget::new(16, 16)));
    let quad = QuadMesh::new(MeshBasicNodeMaterial::new());
    const TICKS: u64 = 3;
    for _ in 0..TICKS {
        renderer.begin_timestamp_frame();
        renderer.render_quad(&quad);
    }
    let sample = block_on(renderer.resolve_timestamps_async(Render)).unwrap();
    assert!(sample.frames().eq(1..=TICKS));
    assert_eq!(sample.passes.len(), TICKS as usize);
    assert_eq!(sample.duration, sample.passes.last().unwrap().duration);
    for pass in sample.passes.iter() {
        assert_eq!(pass.id.call, 1);
        assert_eq!(pass.id.context, sample.passes[0].id.context);
    }
}

#[test]
fn resolve_without_more_frames_exits_cleanly() {
    const CHILD: &str = "THREE_RS_TIMESTAMP_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let mut renderer = Renderer::new(tracked()).unwrap();
        if !renderer.track_timestamp() {
            return;
        }
        renderer.compute(&ComputeFlow::new(Vec::new(), 1)).unwrap();
        let sample = block_on(renderer.resolve_timestamps_async(Compute)).unwrap();
        assert_eq!(sample.frame, 0);
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "resolve_without_more_frames_exits_cleanly"])
        .env(CHILD, "1")
        .status()
        .unwrap();
    assert!(status.success(), "child exited with {status}");
}

#[test]
fn on_init_is_submitted_first_but_numbered_after_its_caller() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    let mut kernel = ComputeFlow::new(Vec::new(), 1);
    kernel.on_init = Some(Box::new(ComputeFlow::new(Vec::new(), 2)));
    renderer.compute(&kernel).unwrap();
    let sample = block_on(renderer.resolve_timestamps_async(Compute)).unwrap();
    assert!(sample.passes.iter().map(|p| p.id.call).eq([2, 1]));
}

#[test]
fn device_destroyed_before_first_resolve_disables_tracking() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    renderer.compute(&ComputeFlow::new(Vec::new(), 1)).unwrap();
    renderer.device().destroy();
    let pending = renderer.resolve_timestamps_async(Compute);
    assert!(!renderer.track_timestamp());
    assert_eq!(block_on(pending), None);
}

#[test]
fn lost_device_ends_pending_and_later_requests() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    renderer.compute(&ComputeFlow::new(Vec::new(), 1)).unwrap();
    let pending = renderer.resolve_timestamps_async(Compute);
    renderer.device().destroy();
    assert_eq!(block_on(pending), None);
    assert_eq!(block_on(renderer.resolve_timestamps_async(Compute)), None);
    assert!(!renderer.track_timestamp());
}

#[test]
fn shadow_output_and_present_are_distinct_calls() {
    use three_rs::{
        lights::ShadowMapType,
        Color, DirectionalLight, OrthographicCamera, Scene,
        TimestampContext::{Output, Present, Shadow, VsmHorizontal, VsmVertical},
    };
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = ShadowMapType::Vsm;
    renderer.set_output_color_space(three_rs::ColorSpace::Srgb);
    let scene = Scene::new();
    let light = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 1.0);
    light.borrow_mut().cast_shadow = true;
    scene.add(&light);
    let id = light.borrow().id;
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 1.0);
    renderer.set_size(16.0, 16.0);
    renderer.render(&scene, &mut camera);
    present(&mut renderer);
    let sample = block_on(renderer.resolve_timestamps_async(Render)).unwrap();
    let expected = [
        Shadow(id, None),
        VsmVertical(id),
        VsmHorizontal(id),
        three_rs::TimestampContext::Scene(scene.node.borrow().id, None),
        Output,
        Present,
    ];
    assert!(sample.passes.iter().map(|p| p.id.context).eq(expected));
    assert!(sample
        .passes
        .iter()
        .map(|p| p.id.call)
        .eq([2, 3, 4, 1, 5, 6]));
    assert_eq!(
        sample.duration,
        sample
            .passes
            .iter()
            .filter(|p| p.id.context != Present)
            .map(|p| p.duration)
            .sum::<std::time::Duration>()
    );
}

fn present(renderer: &mut Renderer) {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let surface = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 16,
            height: 16,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    assert!(renderer.present(&surface.create_view(&Default::default()), format));
}

#[test]
fn presentation_only_tick_keeps_the_last_render_frame() {
    let mut renderer = Renderer::new(tracked()).unwrap();
    if !renderer.track_timestamp() {
        return;
    }
    renderer.set_size(16.0, 16.0);
    let rendered = renderer.begin_timestamp_frame();
    renderer.render_quad(&QuadMesh::new(MeshBasicNodeMaterial::new()));
    let presented = renderer.begin_timestamp_frame();
    present(&mut renderer);
    let sample = block_on(renderer.resolve_timestamps_async(Render)).unwrap();
    assert_eq!(sample.frame, rendered);
    assert!(sample.frames().eq([rendered, presented]));
    assert_eq!(
        sample.duration,
        sample
            .passes
            .iter()
            .filter(|p| p.id.frame == rendered)
            .map(|p| p.duration)
            .sum::<std::time::Duration>()
    );

    present(&mut renderer);
    let only_present = block_on(renderer.resolve_timestamps_async(Render)).unwrap();
    assert_eq!(only_present.frame, presented);
    assert!(only_present.duration.is_zero());
}
