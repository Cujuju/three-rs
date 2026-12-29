//! `Renderer::compile( scene, camera )` — port of three.js'
//! `Renderer.compileAsync( scene, camera )` (issue #10).
//!
//! Builds a `Renderer`, so it needs a GPU adapter and is listed in
//! `tests/gpu_only`. Serialised behind one mutex so a default multi-threaded
//! `cargo test` does not contend for the adapter.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

use three_rs::addons::lines::{LineSegments2, LineSegmentsGeometry};
use three_rs::core::{BufferAttribute, ObjectRef};
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry};
use three_rs::lights::{AmbientLight, DirectionalLight, PointLight, ShadowMapType, SpotLight};
use three_rs::materials::{Blending, MeshBasicNodeMaterial, Side, ToneMapping};
use three_rs::math::{Color, ColorSpace, Matrix4, Vector2, Vector3};
use three_rs::nodes::tsl::{
    custom, float, instance_index, output_property, range, screen_uv, texture_uv, to_varying, vec3,
};
use three_rs::nodes::velocity::velocity;
use three_rs::nodes::{mrt, CustomNode, NodeBuilder, NodeRef, NodeUpdateType, Type};
use three_rs::objects::{
    Background, BatchedMesh, Bone, InstancedMesh, Mesh, Scene, Skeleton, SkinnedMesh,
};
use three_rs::renderer::{pass, RenderTarget, RenderTargetOptions};
use three_rs::textures::{Texture, TextureType};
use three_rs::{OrthographicCamera, PerspectiveCamera, Renderer, RendererParameters};

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn new_renderer(antialias: bool, size: f64) -> Renderer {
    let mut params = RendererParameters::default();
    params.antialias = antialias;
    let mut renderer = Renderer::new(params).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(size, size);
    renderer
}

/// A scene exercising every precompiled path at once:
/// - shadow-casting directional light and point light (planar + cube shadows)
/// - opaque lit caster + receiver (`MeshPhongNodeMaterial`)
/// - transparent double-sided object (split into `BackSide` + `FrontSide`)
/// - `InstancedMesh` with `instanceColor` and a `range()` node (draws from
///   `DeterministicRandom` on bind)
/// - `BatchedMesh` with two instances
/// - skybox `Background::Node`
fn rich_scene() -> (Scene, PerspectiveCamera) {
    let mut scene = Scene::new();
    scene.background = Some(Background::Node(vec3(0.15, 0.25, 0.45)));

    let ambient = AmbientLight::new(Color::from_hex(0x404040), 0.6);
    scene.add(&ambient);

    let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), 1.5);
    {
        let mut obj = dir_light.borrow_mut();
        obj.position.set(4.0, 6.0, 5.0);
        obj.cast_shadow = true;
    }
    scene.add(&dir_light);

    let point_light = PointLight::new(Color::from_hex(0xffe0b0), 2.0, 20.0);
    {
        let mut obj = point_light.borrow_mut();
        obj.position.set(-3.0, 3.0, 4.0);
        obj.cast_shadow = true;
    }
    scene.add(&point_light);

    // Opaque lit ground plane receiving shadows.
    let ground = Mesh::new(
        Rc::new(plane_geometry(10.0, 10.0, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0x90a090)),
    );
    {
        let mut obj = ground.borrow_mut();
        obj.position.set(0.0, 0.0, -2.5);
        obj.receive_shadow = true;
    }
    scene.add(&ground);

    // Opaque lit sphere casting and receiving shadows.
    let sphere = Mesh::new(
        Rc::new(sphere_geometry(0.8, 16, 12)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xd05040)),
    );
    {
        let mut obj = sphere.borrow_mut();
        obj.position.set(-1.3, 0.5, 0.0);
        obj.cast_shadow = true;
        obj.receive_shadow = true;
    }
    scene.add(&sphere);

    // Transparent double-sided plane (`force_single_pass = false` splits into
    // back-side and front-side draws with distinct pipelines).
    let mut glass_mat = MeshBasicNodeMaterial::new();
    glass_mat.color = Color::from_hex(0x40c0ff);
    glass_mat.transparent = true;
    glass_mat.opacity = 0.45;
    glass_mat.side = Side::Double;
    glass_mat.force_single_pass = false;
    let glass = Mesh::new(Rc::new(plane_geometry(1.8, 1.8, 1, 1)), glass_mat);
    glass.borrow_mut().position.set(0.0, 0.0, 1.0);
    scene.add(&glass);

    // Instanced mesh with `instanceColor`, `cast_shadow`, and `range()` so
    // any premature random draw during `compile()` would shift its colours.
    let mut inst_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    inst_mat.color_node = Some(
        range(
            [0.2, 0.2, 0.2, 1.0],
            [0.95, 0.95, 0.95, 1.0],
            3,
            to_varying(None, instance_index()),
        )
        .xyz(),
    );
    let instanced = InstancedMesh::new(
        Rc::new(box_geometry(0.55, 0.55, 0.55, 1, 1, 1)),
        inst_mat,
        3,
    );
    {
        let mut obj = instanced.borrow_mut();
        obj.cast_shadow = true;
        obj.receive_shadow = true;
        let mesh = obj.payload.instanced_mesh_mut().unwrap();
        for i in 0..3 {
            let mut m = Matrix4::identity();
            m.make_translation(1.3, -0.9 + i as f64 * 0.9, 0.0);
            mesh.set_matrix_at(i, &m);
            mesh.set_color_at(i, &Color::new(0.9, 0.6, 0.3));
        }
    }
    scene.add(&instanced);

    // Batched mesh with two instances of a box geometry.
    let mut batch_mat = MeshBasicNodeMaterial::new();
    batch_mat.color = Color::from_hex(0x80e060);
    let batched = BatchedMesh::new(2, 64, 128, batch_mat);
    {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let g = bm.add_geometry(&box_geometry(0.5, 0.5, 0.5, 1, 1, 1));
        let id0 = bm.add_instance(g);
        let id1 = bm.add_instance(g);
        let mut m0 = Matrix4::identity();
        m0.make_translation(-1.3, -1.1, 0.2);
        let mut m1 = Matrix4::identity();
        m1.make_translation(0.0, -1.3, 0.2);
        bm.set_matrix_at(id0, &m0);
        bm.set_matrix_at(id1, &m1);
    }
    scene.add(&batched);

    let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 7.0);
    camera.look_at(&Vector3::ZERO);

    (scene, camera)
}

fn plane_scene(hex: u32) -> (Scene, OrthographicCamera) {
    let scene = Scene::new();
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(hex);
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);
    scene.add(&mesh);

    let camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 5.0);
    (scene, camera)
}

fn centre_rgb(w: u32, h: u32, pixels: &[u8]) -> [u8; 3] {
    let at = ((h as usize / 2) * w as usize + w as usize / 2) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
fn compile_to_canvas_prewarms_all_pipelines_and_matches_uncompiled_pixels() {
    let _gpu = gpu();

    let mut compiled = new_renderer(true, 64.0);
    compiled.shadow_map_enabled = true;
    let mut fresh = new_renderer(true, 64.0);
    fresh.shadow_map_enabled = true;

    let (scene_a, mut cam_a) = rich_scene();
    let (scene_b, mut cam_b) = rich_scene();

    let info_before = compiled.info().clone();
    let frame_before = (
        compiled.node_frame().frame_id,
        compiled.node_frame().render_id,
        compiled.node_frame().time,
        compiled.node_frame().delta_time,
    );

    compiled.compile(&scene_a, &mut cam_a);

    // Every pass (planar shadow, point shadow, background, opaque, double-sided
    // transparent back+front, instanced, batched, output quad) is compiled.
    let mats_after_compile = compiled.material_cache_len();
    let progs_after_compile = compiled.program_cache_lens();
    assert!(mats_after_compile >= 7, "mats={mats_after_compile}");
    assert!(progs_after_compile.0 >= 7, "progs={progs_after_compile:?}");
    assert!(progs_after_compile.1 >= 8, "progs={progs_after_compile:?}");
    assert_eq!(
        compiled.info().memory.programs,
        progs_after_compile.0 + progs_after_compile.3
    );

    // `compile()` leaves no trace in per-frame info counts or frame counters.
    assert_eq!(compiled.info().render, info_before.render);
    assert_eq!(compiled.info().build, info_before.build);
    assert_eq!(compiled.info().compute, info_before.compute);
    assert_eq!(compiled.info().memory.geometries, 0);
    assert_eq!(compiled.info().memory.textures, 0);
    assert_eq!(
        (
            compiled.node_frame().frame_id,
            compiled.node_frame().render_id,
            compiled.node_frame().time,
            compiled.node_frame().delta_time,
        ),
        frame_before
    );

    // First render after `compile()` creates zero programs and zero pipelines.
    compiled.render(&scene_a, &mut cam_a);
    assert_eq!(compiled.info().build.programs_compiled, 0);
    assert_eq!(compiled.info().build.pipelines_built, 0);
    assert_eq!(compiled.material_cache_len(), mats_after_compile);
    assert_eq!(compiled.program_cache_lens(), progs_after_compile);

    // Uncompiled reference renderer must actually build them on first render,
    // and produce bit-identical pixels and render counts.
    fresh.render(&scene_b, &mut cam_b);
    assert!(fresh.info().build.programs_compiled > 0);
    assert!(fresh.info().build.pipelines_built > 0);

    let (w1, h1, pixels_compiled) = compiled.read_canvas_pixels().unwrap();
    let (w2, h2, pixels_fresh) = fresh.read_canvas_pixels().unwrap();
    assert_eq!((w1, h1), (w2, h2));
    assert_eq!(pixels_compiled, pixels_fresh);
    assert_eq!(compiled.info().render, fresh.info().render);
    assert_eq!(compiled.info().memory, fresh.info().memory);

    // Sanity check: the scene actually rendered varied colours, not a blank frame.
    let (chunks, _) = pixels_compiled.as_chunks::<4>();
    let first = chunks[0];
    assert!(
        chunks.iter().any(|px| *px != first),
        "expected non-uniform pixels from the rich scene"
    );
}

#[test]
fn compile_to_render_target_and_vsm_prewarms_all_pipelines_and_matches_pixels() {
    let _gpu = gpu();

    let mut compiled = new_renderer(false, 64.0);
    compiled.shadow_map_enabled = true;
    compiled.shadow_map_type = ShadowMapType::Vsm;
    let mut fresh = new_renderer(false, 64.0);
    fresh.shadow_map_enabled = true;
    fresh.shadow_map_type = ShadowMapType::Vsm;

    let rt_compiled = RenderTarget::new_with_options(64, 64, RenderTargetOptions::default())
        .expect("default render target");
    let rt_fresh = RenderTarget::new_with_options(64, 64, RenderTargetOptions::default())
        .expect("default render target");
    let rt_id = rt_compiled.texture().id();

    compiled.set_render_target(Some(rt_compiled.clone()));
    fresh.set_render_target(Some(rt_fresh.clone()));

    let (scene_a, mut cam_a) = rich_scene();
    let (scene_b, mut cam_b) = rich_scene();

    compiled.compile(&scene_a, &mut cam_a);

    // Bound render target stays set.
    assert_eq!(
        compiled.render_target().map(|rt| rt.texture().id()),
        Some(rt_id)
    );

    let mats_after_compile = compiled.material_cache_len();
    let progs_after_compile = compiled.program_cache_lens();
    // Includes VSM vertical & horizontal blur pipelines in addition to the scene.
    assert!(mats_after_compile >= 8, "mats={mats_after_compile}");
    assert!(progs_after_compile.1 >= 9, "progs={progs_after_compile:?}");

    compiled.render(&scene_a, &mut cam_a);
    assert_eq!(compiled.info().build.programs_compiled, 0);
    assert_eq!(compiled.info().build.pipelines_built, 0);
    assert_eq!(compiled.material_cache_len(), mats_after_compile);
    assert_eq!(compiled.program_cache_lens(), progs_after_compile);

    fresh.render(&scene_b, &mut cam_b);
    assert!(fresh.info().build.programs_compiled > 0);
    assert!(fresh.info().build.pipelines_built > 0);

    let (_, _, pixels_compiled) = compiled.read_target_pixels(&rt_compiled).unwrap();
    let (_, _, pixels_fresh) = fresh.read_target_pixels(&rt_fresh).unwrap();
    assert_eq!(pixels_compiled, pixels_fresh);
    assert_eq!(compiled.info().render, fresh.info().render);
}

#[test]
fn compile_runs_hooks_without_drawing_the_outer_pass() {
    let _gpu = gpu();

    let mut renderer = new_renderer(false, 32.0);
    let (red_scene, mut ortho) = plane_scene(0xff0000);
    let rt = RenderTarget::new_with_options(32, 32, RenderTargetOptions::default())
        .expect("default render target");

    // Draw a red frame into both the canvas and the render target first.
    renderer.render(&red_scene, &mut ortho);
    let (cw, ch, canvas_before) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(centre_rgb(cw, ch, &canvas_before), [255, 0, 0]);

    renderer.set_render_target(Some(rt.clone()));
    renderer.render(&red_scene, &mut ortho);
    let (rw, rh, rt_before) = renderer.read_target_pixels(&rt).unwrap();
    assert_eq!(centre_rgb(rw, rh, &rt_before), [255, 0, 0]);

    // Configure non-default renderer settings and hook counters on the second scene.
    renderer.info_mut().auto_reset = false;
    renderer.set_clear_color(Color::from_hex(0x112233), 0.75);
    renderer.auto_clear = false;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.5;
    renderer.shadow_map_enabled = true;

    let hook_calls = Rc::new(RefCell::new(0usize));
    let (mut next_scene, mut persp) = rich_scene();
    {
        let c = hook_calls.clone();
        next_scene.set_on_before_render(move |_, _, _, _| *c.borrow_mut() += 1);
    }
    {
        let c = hook_calls.clone();
        next_scene.set_on_after_render(move |_, _, _, _| *c.borrow_mut() += 1);
    }
    for child in next_scene.children() {
        let c = hook_calls.clone();
        child
            .borrow_mut()
            .set_on_before_render(move |_, _, _, _, _| *c.borrow_mut() += 1);
    }

    let info_render_before = renderer.info().render;
    let info_build_before = renderer.info().build;
    let info_compute_before = renderer.info().compute;
    let frame_before = (
        renderer.node_frame().frame_id,
        renderer.node_frame().render_id,
        renderer.node_frame().time,
        renderer.node_frame().delta_time,
    );

    // Compile against the bound render target, then against the canvas.
    renderer.compile(&next_scene, &mut persp);
    assert_eq!(
        renderer.render_target().map(|t| t.texture().id()),
        Some(rt.texture().id())
    );

    renderer.set_render_target(None);
    renderer.compile(&next_scene, &mut persp);
    assert!(renderer.render_target().is_none());

    // Pixels in both canvas and render target must be untouched.
    let (_, _, canvas_after) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(canvas_after, canvas_before);
    let (_, _, rt_after) = renderer.read_target_pixels(&rt).unwrap();
    assert_eq!(rt_after, rt_before);

    // Info counts, frame counters, and renderer settings untouched.
    assert_eq!(renderer.info().render, info_render_before);
    assert_eq!(renderer.info().build, info_build_before);
    assert_eq!(renderer.info().compute, info_compute_before);
    assert_eq!(
        (
            renderer.node_frame().frame_id,
            renderer.node_frame().render_id,
            renderer.node_frame().time,
            renderer.node_frame().delta_time,
        ),
        frame_before
    );
    assert!(*hook_calls.borrow() > 2);
    assert_eq!(renderer.clear_color(), Color::from_hex(0x112233));
    assert!(!renderer.auto_clear);
    assert_eq!(renderer.tone_mapping, ToneMapping::AcesFilmic);
    assert_eq!(renderer.tone_mapping_exposure, 1.5);

    // Random draw isolation: compiling a scene whose material uses `range()`
    // must not consume draws from `DeterministicRandom`.
    let make_range_scene = || {
        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(
            range(
                [0.0, 0.0, 0.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                1,
                to_varying(None, instance_index()),
            )
            .xyz(),
        );
        let inst = InstancedMesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat, 1);
        inst.borrow_mut()
            .payload
            .instanced_mesh_mut()
            .unwrap()
            .set_matrix_at(0, &Matrix4::identity());
        scene.add(&inst);
        let cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
        (scene, cam)
    };
    let mut r_with_compile = new_renderer(false, 16.0);
    let mut r_without_compile = new_renderer(false, 16.0);
    let (unused_scene, mut unused_cam) = make_range_scene();
    let (drawn_a, mut drawn_cam_a) = make_range_scene();
    let (drawn_b, mut drawn_cam_b) = make_range_scene();

    r_with_compile.compile(&unused_scene, &mut unused_cam);
    r_with_compile.render(&drawn_a, &mut drawn_cam_a);
    r_without_compile.render(&drawn_b, &mut drawn_cam_b);

    assert_eq!(
        r_with_compile.read_canvas_pixels().unwrap().2,
        r_without_compile.read_canvas_pixels().unwrap().2,
        "compile() must not consume DeterministicRandom draws"
    );

    // Depth-initialisation isolation: compiling against a fresh render target
    // must not mark its depth attachment initialised, or a first render with
    // `auto_clear_depth = false` would test against wgpu's zero-initialised
    // depth buffer and draw nothing.
    let mut r_depth = new_renderer(false, 16.0);
    r_depth.auto_clear_depth = false;
    let fresh_rt = RenderTarget::new_with_options(16, 16, RenderTargetOptions::default())
        .expect("default render target");
    r_depth.set_render_target(Some(fresh_rt.clone()));
    let (green_scene, mut green_cam) = plane_scene(0x00ff00);
    r_depth.compile(&green_scene, &mut green_cam);
    r_depth.render(&green_scene, &mut green_cam);
    let (dw, dh, depth_pixels) = r_depth.read_target_pixels(&fresh_rt).unwrap();
    assert_eq!(
        centre_rgb(dw, dh, &depth_pixels),
        [0, 255, 0],
        "compile() must not clear the first-render depth-initialisation guard"
    );
}

#[test]
fn compile_culls_against_camera_supports_linear_canvas_and_shared_camera() {
    let _gpu = gpu();

    let mut renderer = new_renderer(true, 32.0);
    // LinearSrgb skips the internal framebuffer target and draws directly to
    // the multisampled canvas with no output pass.
    renderer.set_output_color_space(ColorSpace::LinearSrgb);

    let scene = Scene::new();
    let visible = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    scene.add(&visible);

    // Distinct shader (`MeshPhongNodeMaterial`) placed far outside the frustum.
    let culled = Mesh::new(
        Rc::new(sphere_geometry(0.5, 8, 8)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0x00ff00)),
    );
    culled.borrow_mut().position.set(500.0, 0.0, 0.0);
    scene.add(&culled);

    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(45.0, 1.0, 0.1, 100.0)));
    camera
        .borrow()
        .node
        .borrow_mut()
        .position
        .set(0.0, 0.0, 5.0);
    camera.borrow_mut().look_at(&Vector3::ZERO);

    renderer.compile(&scene, &camera);
    let after_compile = renderer.program_cache_lens();
    assert_eq!(
        after_compile.0, 1,
        "only the visible mesh should be compiled (no output pass, culled mesh skipped)"
    );
    assert_eq!(after_compile.1, 1);

    // Rendering from the same pose builds nothing.
    renderer.render(&scene, &camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);

    // Moving the camera to look at the previously culled mesh compiles it on
    // demand, proving frustum culling ran during `compile()`.
    camera
        .borrow()
        .node
        .borrow_mut()
        .position
        .set(500.0, 0.0, 5.0);
    camera.borrow_mut().look_at(&Vector3::new(500.0, 0.0, 0.0));
    renderer.render(&scene, &camera);
    assert_eq!(renderer.info().build.programs_compiled, 1);
    assert_eq!(renderer.info().build.pipelines_built, 1);
}

#[test]
fn compiled_entries_survive_loading_frames_and_evict_when_dropped_or_after_draw() {
    const GRACE: usize = 4;
    let _gpu = gpu();

    let mut renderer = new_renderer(false, 32.0);
    renderer.shadow_map_enabled = true;

    let (loading_scene, mut loading_cam) = plane_scene(0x222222);

    // Draw loading frames directly to the canvas in `LinearSrgb` so every call
    // closes a real frame (advancing `node_frame().frame_id`) without touching
    // `output_material`, `background_material`, shadows, or `next_scene`.
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    renderer.render(&loading_scene, &mut loading_cam);
    let mats_base = renderer.material_cache_len();
    let progs_base = renderer.program_cache_lens();
    assert_eq!(mats_base, 1);
    assert_eq!(progs_base.0, 1);
    assert_eq!(progs_base.1, 1);

    // 1. Compile `next_scene` for the sRGB canvas (including its output quad),
    //    draw 30 loading frames, then render `next_scene`: nothing may be
    //    evicted before its first draw.
    let (next_scene, mut next_cam) = rich_scene();
    renderer.set_output_color_space(ColorSpace::Srgb);
    renderer.compile(&next_scene, &mut next_cam);

    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    let frame_start = renderer.node_frame().frame_id;
    for _ in 0..30 {
        renderer.render(&loading_scene, &mut loading_cam);
    }
    assert_eq!(
        renderer.node_frame().frame_id,
        frame_start + 30,
        "each loading render to the canvas must advance the frame clock"
    );

    renderer.set_output_color_space(ColorSpace::Srgb);
    renderer.render(&next_scene, &mut next_cam);
    assert_eq!(
        renderer.info().build.programs_compiled,
        0,
        "precompiled programs must survive 30 loading frames before first draw"
    );
    assert_eq!(
        renderer.info().build.pipelines_built,
        0,
        "precompiled pipelines must survive 30 loading frames before first draw"
    );

    // 2. After its first draw, stopping renders of `next_scene` (even while
    //    `next_scene` stays alive in scope) evicts it under the normal grace
    //    window.
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    for _ in 0..GRACE + 2 {
        renderer.render(&loading_scene, &mut loading_cam);
    }
    assert_eq!(
        renderer.material_cache_len(),
        mats_base,
        "only the loading plane's material should remain after post-draw eviction"
    );
    assert_eq!(renderer.program_cache_lens(), progs_base);
    drop(next_scene);

    // 3. A compiled scene dropped without ever being drawn is released by the
    //    normal cache sweep.
    {
        let (ephemeral_scene, mut ephemeral_cam) = rich_scene();
        renderer.set_output_color_space(ColorSpace::Srgb);
        renderer.compile(&ephemeral_scene, &mut ephemeral_cam);
        assert!(renderer.material_cache_len() > mats_base);
        assert!(renderer.program_cache_lens().0 > progs_base.0);
        assert!(renderer.program_cache_lens().1 > progs_base.1);
    }
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    for _ in 0..GRACE + 2 {
        renderer.render(&loading_scene, &mut loading_cam);
    }
    assert_eq!(
        renderer.material_cache_len(),
        mats_base,
        "undrawn compiled scene must be evicted once dropped"
    );
    assert_eq!(renderer.program_cache_lens(), progs_base);
}

#[test]
fn pass_node_compile_prewarms_pass_and_mrt_pipelines() {
    let _gpu = gpu();

    let build_rig = |renderer: &mut Renderer| {
        let pass_scene = Rc::new(RefCell::new(Scene::new()));
        let mut sphere_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xd05040));
        sphere_mat.emissive = Color::from_hex(0x203040);
        let sphere = Mesh::new(Rc::new(sphere_geometry(0.7, 12, 10)), sphere_mat);
        pass_scene.borrow().add(&sphere);

        let mut pass_cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        pass_cam.node.borrow_mut().position.set(0.0, 0.0, 4.0);
        pass_cam.look_at(&Vector3::ZERO);
        let pass_cam = Rc::new(RefCell::new(pass_cam));

        let scene_pass = pass(pass_scene, pass_cam);
        let mut pass_mrt = mrt(vec![
            ("output", output_property()),
            ("emissive", vec3(0.2, 0.4, 0.6)),
        ]);
        pass_mrt.set_blend_mode("emissive", Blending::Additive);
        scene_pass.set_mrt(pass_mrt);
        let _ = scene_pass.texture_node("emissive");

        let outer_scene = Scene::new();
        let mut quad_mat = MeshBasicNodeMaterial::new();
        quad_mat.color_node = Some(scene_pass.texture_node("output").xyz());
        let quad = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), quad_mat);
        outer_scene.add(&quad);

        let outer_cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
        outer_cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);

        let _ = renderer;
        (scene_pass, outer_scene, outer_cam)
    };

    let mut compiled = new_renderer(true, 32.0);
    let mut fresh = new_renderer(true, 32.0);
    let (pass_a, outer_a, mut cam_a) = build_rig(&mut compiled);
    let (_pass_b, outer_b, mut cam_b) = build_rig(&mut fresh);

    pass_a.compile(&mut compiled);
    assert!(compiled.render_target().is_none());
    assert!(compiled.mrt().is_none());
    compiled.compile(&outer_a, &mut cam_a);

    compiled.render(&outer_a, &mut cam_a);
    assert_eq!(
        compiled.info().build.programs_compiled,
        0,
        "pass.compile() + renderer.compile() must warm both pass and outer shaders"
    );
    assert_eq!(
        compiled.info().build.pipelines_built,
        0,
        "pass.compile() + renderer.compile() must warm both pass and outer pipelines"
    );

    fresh.render(&outer_b, &mut cam_b);
    assert!(fresh.info().build.programs_compiled > 0);
    assert!(fresh.info().build.pipelines_built > 0);
    assert_eq!(
        compiled.read_canvas_pixels().unwrap().2,
        fresh.read_canvas_pixels().unwrap().2
    );
}

#[test]
fn compile_during_update_before_does_not_drop_outer_shadow_textures() {
    struct InnerCompileNode {
        inner: RefCell<Option<(Scene, PerspectiveCamera)>>,
    }

    impl CustomNode for InnerCompileNode {
        fn type_name(&self) -> &'static str {
            "InnerCompileNode"
        }
        fn node_type(&self) -> Type {
            Type::Vec3
        }
        fn setup(&self, _builder: &NodeBuilder) -> NodeRef {
            vec3(0.4, 0.6, 0.8)
        }
        fn update_before_type(&self) -> NodeUpdateType {
            NodeUpdateType::Render
        }
        fn update_before(&self, renderer: &mut Renderer) -> bool {
            let mut inner = self.inner.borrow_mut();
            if let Some((scene, cam)) = inner.as_mut() {
                renderer.compile(scene, cam);
            }
            true
        }
    }

    let make_shadow_scene = |map_size: f64, hook_node: Option<NodeRef>| {
        let scene = Scene::new();
        let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.5);
        {
            let mut obj = light.borrow_mut();
            obj.position.set(3.0, 5.0, 4.0);
            obj.cast_shadow = true;
            obj.light_mut()
                .unwrap()
                .shadow
                .as_mut()
                .unwrap()
                .map_size
                .set(map_size, map_size);
        }
        scene.add(&light);

        let caster = Mesh::new(
            Rc::new(box_geometry(0.8, 0.8, 0.8, 1, 1, 1)),
            MeshBasicNodeMaterial::phong(Color::from_hex(0xc04030)),
        );
        caster.borrow_mut().cast_shadow = true;
        scene.add(&caster);

        let ground = Mesh::new(
            Rc::new(plane_geometry(8.0, 8.0, 1, 1)),
            MeshBasicNodeMaterial::phong(Color::from_hex(0x90a090)),
        );
        {
            let mut obj = ground.borrow_mut();
            obj.position.set(0.0, 0.0, -2.0);
            obj.receive_shadow = true;
        }
        scene.add(&ground);

        // Place the `update_before` trigger on an object that neither casts nor
        // receives shadows so it runs in the main pass *after* both the shadow
        // depth pass and the VSM blur passes have finished.
        if let Some(node) = hook_node {
            let mut trigger_mat = MeshBasicNodeMaterial::new();
            trigger_mat.color_node = Some(node);
            let trigger = Mesh::new(Rc::new(plane_geometry(0.5, 0.5, 1, 1)), trigger_mat);
            trigger.borrow_mut().position.set(1.5, 1.5, 0.0);
            scene.add(&trigger);
        }

        let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 6.0);
        cam.look_at(&Vector3::ZERO);
        (scene, cam)
    };

    let _gpu = gpu();
    for shadow_type in [ShadowMapType::Pcf, ShadowMapType::Vsm] {
        let mut renderer = new_renderer(false, 32.0);
        renderer.shadow_map_enabled = true;
        renderer.shadow_map_type = shadow_type;

        let inner = make_shadow_scene(512.0, None);
        let hook = custom(InnerCompileNode {
            inner: RefCell::new(Some(inner)),
        });
        let (outer_scene, mut outer_cam) = make_shadow_scene(256.0, Some(hook));

        // Must neither panic nor discard the outer pass's shadow / VSM textures
        // when the inner `compile()` sees a different shadow map size.
        renderer.render(&outer_scene, &mut outer_cam);
        let pixels = renderer.read_canvas_pixels().unwrap().2;

        let mut reference = new_renderer(false, 32.0);
        reference.shadow_map_enabled = true;
        reference.shadow_map_type = shadow_type;
        let (ref_scene, mut ref_cam) = make_shadow_scene(256.0, Some(vec3(0.4, 0.6, 0.8)));
        reference.render(&ref_scene, &mut ref_cam);
        let ref_pixels = reference.read_canvas_pixels().unwrap().2;

        assert_eq!(
            pixels, ref_pixels,
            "inner compile() during update_before must not disturb outer {shadow_type:?} shadow pixels"
        );
    }
}

#[test]
fn compile_guards_shadow_maps_batched_fat_lines_skeleton_and_mrt() {
    struct DropWitnessNode(#[allow(dead_code)] Rc<()>);

    impl CustomNode for DropWitnessNode {
        fn type_name(&self) -> &'static str {
            "DropWitnessNode"
        }
        fn node_type(&self) -> Type {
            Type::F32
        }
        fn setup(&self, _builder: &NodeBuilder) -> NodeRef {
            float(0.5)
        }
    }

    let _gpu = gpu();

    // 1. `shadow_maps` restored: a compiled scene's custom `shadow_node` is
    //    not retained in `Renderer::shadow_maps` after `compile()` returns.
    {
        let mut renderer = new_renderer(false, 16.0);
        renderer.shadow_map_enabled = true;
        let witness = Rc::new(());
        let weak_witness = Rc::downgrade(&witness);
        {
            let scene = Scene::new();
            let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
            {
                let mut obj = light.borrow_mut();
                obj.position.set(2.0, 3.0, 4.0);
                obj.cast_shadow = true;
                obj.light_mut()
                    .unwrap()
                    .shadow
                    .as_mut()
                    .unwrap()
                    .shadow_node = Some(custom(DropWitnessNode(witness)));
            }
            scene.add(&light);
            let recv = Mesh::new(
                Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
                MeshBasicNodeMaterial::phong(Color::from_hex(0x808080)),
            );
            recv.borrow_mut().receive_shadow = true;
            scene.add(&recv);

            let mut cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
            cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
            renderer.compile(&scene, &mut cam);
        }
        let (empty_scene, mut empty_cam) = plane_scene(0x111111);
        for _ in 0..6 {
            renderer.render(&empty_scene, &mut empty_cam);
        }
        assert_eq!(
            weak_witness.strong_count(),
            0,
            "shadow_maps must be restored so compiled shadow nodes are not leaked"
        );
    }

    // 2. `BatchedMesh` and `LineSegments2` `onBeforeRender` guards.
    {
        let mut renderer = new_renderer(false, 64.0);
        renderer.set_size(64.0, 48.0);
        let scene = Scene::new();

        let batched = BatchedMesh::new(2, 64, 128, MeshBasicNodeMaterial::new());
        {
            let mut obj = batched.borrow_mut();
            let bm = obj.payload.batched_mesh_mut().unwrap();
            let g = bm.add_geometry(&box_geometry(0.5, 0.5, 0.5, 1, 1, 1));
            let i0 = bm.add_instance(g);
            let i1 = bm.add_instance(g);
            bm.set_matrix_at(i0, &Matrix4::identity());
            bm.set_matrix_at(i1, &Matrix4::identity());
        }
        scene.add(&batched);

        let mut line_geom = LineSegmentsGeometry::new();
        line_geom.set_positions([-0.5, 0.0, 0.0, 0.5, 0.0, 0.0]);
        let mut line_mat = MeshBasicNodeMaterial::line2(Color::from_hex(0xffaa00));
        line_mat.linewidth = 3.0;
        let fat_line = LineSegments2::new(&line_geom, line_mat);
        scene.add(&fat_line);

        let mut cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);

        renderer.compile(&scene, &mut cam);
        assert_eq!(
            batched
                .borrow()
                .payload
                .batched_mesh()
                .unwrap()
                .sub_draws()
                .len(),
            2,
            "compile() must run BatchedMesh::on_before_render"
        );
        assert_eq!(
            fat_line
                .borrow()
                .payload
                .mesh()
                .unwrap()
                .line_segments
                .as_ref()
                .unwrap()
                .resolution,
            Vector2::new(64.0, 48.0),
            "compile() must write LineSegments2 resolution"
        );

        renderer.render(&scene, &mut cam);
        assert_eq!(renderer.info().build.programs_compiled, 0);
        assert_eq!(renderer.info().build.pipelines_built, 0);
        assert_eq!(
            batched
                .borrow()
                .payload
                .batched_mesh()
                .unwrap()
                .sub_draws()
                .len(),
            2
        );
        assert_eq!(
            fat_line
                .borrow()
                .payload
                .mesh()
                .unwrap()
                .line_segments
                .as_ref()
                .unwrap()
                .resolution,
            Vector2::new(64.0, 48.0)
        );
    }

    // 3. `SkinnedMesh` skeleton guard (shadow + main pass), `SkinEntry.previous`
    //    under a velocity MRT, and MRT extra attachment count + blend state.
    {
        let mut renderer = new_renderer(false, 16.0);
        renderer.shadow_map_enabled = true;
        // Advance `frame_id` past 0 so `node_frame.claim(..., Frame)` would
        // fire if the skeleton guard were missing.
        let (warmup, mut warmup_cam) = plane_scene(0x000000);
        renderer.render(&warmup, &mut warmup_cam);

        let mut rt_opts = RenderTargetOptions::default();
        rt_opts.texture_type = TextureType::HalfFloat;
        let rt = RenderTarget::new_with_options(16, 16, rt_opts)
            .expect("HalfFloatType is a colour type");
        let _vel = rt.add_texture("velocity");
        let _extra = rt.add_texture("extra");

        let mut mrt_node = mrt(vec![
            ("output", output_property()),
            ("velocity", velocity()),
            ("extra", vec3(0.2, 0.4, 0.6)),
        ]);
        mrt_node.set_blend_mode("extra", Blending::Additive);

        let scene = Scene::new();
        let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
        {
            let mut obj = light.borrow_mut();
            obj.position.set(2.0, 3.0, 4.0);
            obj.cast_shadow = true;
        }
        scene.add(&light);

        let mut geom = plane_geometry(2.0, 2.0, 1, 1);
        let count = geom.position().unwrap().count();
        geom.set_attribute("skinIndex", BufferAttribute::new(vec![0.0; count * 4], 4));
        geom.set_attribute(
            "skinWeight",
            BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(count), 4),
        );
        let skinned = SkinnedMesh::new(
            Rc::new(geom),
            MeshBasicNodeMaterial::phong(Color::from_hex(0x60c080)),
        );
        skinned.borrow_mut().cast_shadow = true;
        skinned.borrow_mut().receive_shadow = true;
        let bone = Bone::new();
        skinned.add(&bone);
        let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone.clone()], None)));
        SkinnedMesh::bind(&skinned, skeleton.clone(), None);
        bone.borrow_mut().position.set(2.0, 0.0, 0.0);
        scene.add(&skinned);

        let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
        cam.look_at(&Vector3::ZERO);

        let bones_before = skeleton.borrow().bone_matrices.clone();
        renderer.set_render_target(Some(rt));
        renderer.set_mrt(Some(mrt_node));
        renderer.compile(&scene, &mut cam);

        assert_eq!(
            skeleton.borrow().bone_matrices,
            bones_before,
            "compile() must not run skeleton.update() in shadow or main pass"
        );

        renderer.render(&scene, &mut cam);
        assert_eq!(
            renderer.info().build.programs_compiled,
            0,
            "skinned velocity MRT shader must match compile()"
        );
        assert_eq!(
            renderer.info().build.pipelines_built,
            0,
            "MRT attachment count and blend state must match compile()"
        );
    }
}

#[test]
fn toggling_light_without_compile_keeps_all_variants() {
    let _gpu = gpu();

    // Point light toggled every 10 frames with 5 lit meshes, no `compile()`:
    // only the first off-cycle (frame 0) and first on-cycle (frame 10) build.
    let mut renderer = new_renderer(false, 32.0);
    let scene = Scene::new();
    for i in 0..5 {
        let mesh = Mesh::new(
            Rc::new(box_geometry(0.4, 0.4, 0.4, 1, 1, 1)),
            MeshBasicNodeMaterial::phong(Color::from_hex(0xc08040)),
        );
        mesh.borrow_mut().position.set(-2.0 + i as f64, 0.0, 0.0);
        scene.add(&mesh);
    }
    let light = PointLight::new(Color::from_hex(0xffffff), 2.0, 20.0);
    light.borrow_mut().position.set(0.0, 3.0, 4.0);
    light.borrow_mut().visible = false;
    scene.add(&light);

    let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
    cam.node.borrow_mut().position.set(0.0, 0.0, 8.0);
    cam.look_at(&Vector3::ZERO);

    for frame in 0..40 {
        if frame % 10 == 0 {
            let on = (frame / 10) % 2 == 1;
            light.borrow_mut().visible = on;
        }
        renderer.render(&scene, &mut cam);
        if frame >= 20 {
            assert_eq!(
                renderer.info().build.programs_compiled,
                0,
                "light toggle rebuilt programs on frame {frame}"
            );
            assert_eq!(
                renderer.info().build.pipelines_built,
                0,
                "light toggle rebuilt pipelines on frame {frame}"
            );
        }
    }
}

#[test]
fn toggling_cast_shadow_without_compile_keeps_all_variants() {
    let _gpu = gpu();

    // `cast_shadow` toggled every 10 frames, no `compile()`: same rule.
    let mut renderer = new_renderer(false, 32.0);
    renderer.shadow_map_enabled = true;
    let scene = Scene::new();
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.5);
    {
        let mut obj = light.borrow_mut();
        obj.position.set(2.0, 4.0, 4.0);
        obj.cast_shadow = false;
    }
    scene.add(&light);

    let ground = Mesh::new(
        Rc::new(plane_geometry(6.0, 6.0, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0x90a090)),
    );
    {
        let mut obj = ground.borrow_mut();
        obj.position.set(0.0, 0.0, -1.0);
        obj.receive_shadow = true;
    }
    scene.add(&ground);

    let caster = Mesh::new(
        Rc::new(box_geometry(0.6, 0.6, 0.6, 1, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xd05040)),
    );
    caster.borrow_mut().cast_shadow = true;
    scene.add(&caster);

    let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
    cam.node.borrow_mut().position.set(0.0, 0.0, 6.0);
    cam.look_at(&Vector3::ZERO);

    for frame in 0..40 {
        if frame % 10 == 0 {
            let casts = (frame / 10) % 2 == 1;
            light.borrow_mut().cast_shadow = casts;
        }
        renderer.render(&scene, &mut cam);
        if frame >= 20 {
            assert_eq!(
                renderer.info().build.programs_compiled,
                0,
                "cast_shadow toggle rebuilt programs on frame {frame}"
            );
            assert_eq!(
                renderer.info().build.pipelines_built,
                0,
                "cast_shadow toggle rebuilt pipelines on frame {frame}"
            );
        }
    }
}

#[test]
fn undrawn_compiled_scene_sampling_own_pass_does_not_leak() {
    let _gpu = gpu();

    let mut renderer = new_renderer(false, 32.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    let (loading_scene, mut loading_cam) = plane_scene(0x222222);
    renderer.render(&loading_scene, &mut loading_cam);
    let mats_base = renderer.material_cache_len();
    let progs_base = renderer.program_cache_lens();

    // Five scenes whose material samples a `PassNode` over that same scene,
    // compiled via `Renderer::compile` and dropped undrawn.
    let mut scene_weaks = Vec::new();
    for _ in 0..5 {
        let scene = Rc::new(RefCell::new(Scene::new()));
        let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 4.0);
        cam.look_at(&Vector3::ZERO);
        let cam = Rc::new(RefCell::new(cam));

        let self_pass = pass(scene.clone(), cam.clone());
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(self_pass.texture_node("output").xyz());
        let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);
        scene.borrow().add(&mesh);

        scene_weaks.push(Rc::downgrade(&scene));
        renderer.compile(&scene.borrow(), &cam);
    }

    for _ in 0..10 {
        renderer.render(&loading_scene, &mut loading_cam);
    }
    let alive = scene_weaks.iter().filter(|w| w.strong_count() > 0).count();
    assert_eq!(
        alive, 0,
        "undrawn compiled scenes sampling their own pass must not leak"
    );
    assert_eq!(renderer.material_cache_len(), mats_base);
    assert_eq!(renderer.program_cache_lens(), progs_base);
}

#[test]
fn undrawn_pass_compile_with_context_ao_does_not_leak() {
    let _gpu = gpu();

    let mut renderer = new_renderer(false, 32.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    let (loading_scene, mut loading_cam) = plane_scene(0x222222);
    renderer.render(&loading_scene, &mut loading_cam);
    let mats_base = renderer.material_cache_len();
    let progs_base = renderer.program_cache_lens();

    // Five scenes compiled through `PassNode::compile` with `set_context_ao`
    // sampling a pass over that same scene, then dropped undrawn.
    let mut ao_scene_weaks = Vec::new();
    for _ in 0..5 {
        let scene = Rc::new(RefCell::new(Scene::new()));
        let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 4.0);
        cam.look_at(&Vector3::ZERO);
        let cam = Rc::new(RefCell::new(cam));

        let mesh = Mesh::new(
            Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
            MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)),
        );
        scene.borrow().add(&mesh);

        let ao_pass = pass(scene.clone(), cam.clone());
        let scene_pass = pass(scene.clone(), cam.clone());
        scene_pass.set_context_ao(texture_uv(&ao_pass.texture(), screen_uv()).x());

        ao_scene_weaks.push(Rc::downgrade(&scene));
        scene_pass.compile(&mut renderer);
    }

    for _ in 0..10 {
        renderer.render(&loading_scene, &mut loading_cam);
    }
    let alive_ao = ao_scene_weaks
        .iter()
        .filter(|w| w.strong_count() > 0)
        .count();
    assert_eq!(
        alive_ao, 0,
        "undrawn PassNode::compile with set_context_ao must not leak"
    );
    assert_eq!(renderer.material_cache_len(), mats_base);
    assert_eq!(renderer.program_cache_lens(), progs_base);
}

#[test]
fn dropping_pass_node_after_first_render_still_updates_pass() {
    let _gpu = gpu();

    for precompile in [true, false] {
        let mut renderer = new_renderer(false, 16.0);

        let inner_scene = Rc::new(RefCell::new(Scene::new()));
        let mut red_mat = MeshBasicNodeMaterial::new();
        red_mat.color = Color::from_hex(0xff0000);
        let red = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), red_mat);
        inner_scene.borrow().add(&red);

        let mut green_mat = MeshBasicNodeMaterial::new();
        green_mat.color = Color::from_hex(0x00ff00);
        let green = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), green_mat);
        {
            let mut obj = green.borrow_mut();
            obj.position.set(0.0, 0.0, 0.5);
            obj.visible = false;
        }
        inner_scene.borrow().add(&green);

        let inner_cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
        inner_cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
        let inner_cam = Rc::new(RefCell::new(inner_cam));

        let scene_pass = pass(inner_scene.clone(), inner_cam.clone());

        let outer_scene = Scene::new();
        let mut quad_mat = MeshBasicNodeMaterial::new();
        quad_mat.color_node = Some(scene_pass.texture_node("output").xyz());
        let quad = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), quad_mat);
        outer_scene.add(&quad);

        let mut outer_cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
        outer_cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);

        if precompile {
            renderer.compile(&outer_scene, &mut outer_cam);
        }

        // First render draws red; from here the program owns the pass.
        renderer.render(&outer_scene, &mut outer_cam);
        if precompile {
            assert_eq!(renderer.info().build.pipelines_built, 0);
            assert_eq!(renderer.info().build.programs_compiled, 0);
        }
        let (w, h, pixels_first) = renderer.read_canvas_pixels().unwrap();
        assert_eq!(centre_rgb(w, h, &pixels_first), [255, 0, 0]);

        // Drop the caller's `PassNode` handle; the drawn program must keep the
        // pass alive so changing `inner_scene` updates the rendered frame.
        drop(scene_pass);
        green.borrow_mut().visible = true;

        renderer.render(&outer_scene, &mut outer_cam);
        let (w, h, pixels_second) = renderer.read_canvas_pixels().unwrap();
        assert_eq!(
            centre_rgb(w, h, &pixels_second),
            [0, 255, 0],
            "dropping PassNode after first render must keep updating (precompile={precompile})"
        );
    }
}

#[test]
fn shared_background_and_output_stay_pinned_when_another_scene_draws() {
    let _gpu = gpu();

    let mut renderer = new_renderer(false, 32.0);
    let shared_bg = vec3(0.2, 0.4, 0.7);

    let make_bg_scene = |hex: u32| {
        let mut scene = Scene::new();
        scene.background = Some(Background::Node(shared_bg.clone()));
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color = Color::from_hex(hex);
        let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), mat);
        scene.add(&mesh);
        scene
    };

    let scene_a = make_bg_scene(0xff0000);
    let scene_b = make_bg_scene(0x00ff00);
    let mut cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);

    // Compile B (pins `background_material` and `output_material` under B's scene).
    renderer.compile(&scene_b, &mut cam);

    // Draw A for a few frames, then drop A. Drawing A must remove only A's
    // owner, never B's pin on the shared background or output quad.
    for _ in 0..3 {
        renderer.render(&scene_a, &mut cam);
    }
    drop(scene_a);

    // 10 menu frames in LinearSrgb (does not draw `background_material` or
    // `output_material`, advancing past the 4-frame grace window).
    let (menu_scene, mut menu_cam) = plane_scene(0x222222);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    for _ in 0..10 {
        renderer.render(&menu_scene, &mut menu_cam);
    }

    // Now draw B in sRGB: both its background and output quad must still be warm.
    renderer.set_output_color_space(ColorSpace::Srgb);
    renderer.render(&scene_b, &mut cam);
    assert_eq!(
        renderer.info().build.programs_compiled,
        0,
        "drawing scene A must not cancel scene B's compile pin on shared background/output"
    );
    assert_eq!(
        renderer.info().build.pipelines_built,
        0,
        "drawing scene A must not cancel scene B's pipeline pin on shared background/output"
    );
}

#[test]
fn compiled_variant_never_drawn_is_evicted_with_its_material() {
    let _gpu = gpu();

    let mut renderer = new_renderer(false, 32.0);
    let scene = Scene::new();
    let mesh = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xc08040)),
    );
    scene.add(&mesh);

    let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
    cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
    cam.look_at(&Vector3::ZERO);

    // Compile without lights (builds unlit-phong variant + output quad = 2 programs).
    renderer.compile(&scene, &mut cam);
    assert_eq!(renderer.program_cache_lens().0, 2);

    // Add a light before ever drawing. The unlit variant stays warm with the
    // lit one while the material is drawn, and goes with it once it is not.
    let light = PointLight::new(Color::from_hex(0xffffff), 2.0, 20.0);
    light.borrow_mut().position.set(2.0, 3.0, 4.0);
    scene.add(&light);

    for _ in 0..50 {
        renderer.render(&scene, &mut cam);
    }
    assert_eq!(
        renderer.program_cache_lens().0,
        3,
        "a material being drawn keeps the variants compiled for later"
    );

    mesh.borrow_mut().visible = false;
    for _ in 0..10 {
        renderer.render(&scene, &mut cam);
    }
    let lens = renderer.program_cache_lens();
    assert_eq!(
        (lens.0, lens.1),
        (1, 1),
        "only the output quad is still drawn"
    );
}

/// Five scenes, each with a monitor showing a pass over that same scene.
#[test]
fn recompiling_a_drawn_scene_sampling_its_own_pass_does_not_leak() {
    let _gpu = gpu();

    // The monitor leaves the view before the scene goes, or the scene goes at once.
    for frames_looking_away in [50, 0] {
        let mut renderer = new_renderer(false, 32.0);
        renderer.set_output_color_space(ColorSpace::LinearSrgb);
        let (other_scene, mut other_cam) = plane_scene(0x222222);
        renderer.render(&other_scene, &mut other_cam);
        let materials = renderer.material_cache_len();
        let programs = renderer.program_cache_lens();

        let mut dropped = Vec::new();
        for _ in 0..5 {
            let scene = Rc::new(RefCell::new(Scene::new()));
            let film_cam = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
            film_cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
            let monitor_pass = pass(scene.clone(), Rc::new(RefCell::new(film_cam)));
            let mut material = MeshBasicNodeMaterial::new();
            material.color_node = Some(monitor_pass.texture_node("output").xyz());
            let monitor = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
            // Seen by the main camera only: a pass cannot sample its own target.
            monitor.borrow_mut().layers.set(1);
            scene.borrow().add(&monitor);

            let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
            cam.node.borrow_mut().layers.enable(1);
            cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
            for _ in 0..3 {
                renderer.render(&scene.borrow(), &mut cam);
            }
            renderer.compile(&scene.borrow(), &mut cam);
            cam.look_at(&Vector3::new(0.0, 0.0, 10.0));
            for _ in 0..frames_looking_away {
                renderer.render(&scene.borrow(), &mut cam);
            }
            dropped.push(Rc::downgrade(&scene));
        }

        for _ in 0..20 {
            renderer.render(&other_scene, &mut other_cam);
        }
        let alive = dropped.iter().filter(|s| s.strong_count() > 0).count();
        assert_eq!(alive, 0, "frames_looking_away={frames_looking_away}");
        assert_eq!(renderer.material_cache_len(), materials);
        assert_eq!(renderer.program_cache_lens(), programs);
    }
}

#[test]
fn variants_compiled_for_a_scene_already_rendering_stay_warm() {
    let _gpu = gpu();

    variants_stay_warm_under(PointLight::new(Color::from_hex(0xffffff), 2.0, 20.0));

    // A light whose map the compiled variant names.
    let projector = SpotLight::new(Color::from_hex(0xffffff), 2.0);
    projector.borrow_mut().light_mut().unwrap().map = Some(Texture::data_rgba8(1, 1, vec![255; 4]));
    variants_stay_warm_under(projector);
}

fn variants_stay_warm_under(light: ObjectRef) {
    // A post effect's MRT pass, warmed while the scene keeps rendering without it.
    let mut renderer = new_renderer(false, 32.0);
    let scene = Rc::new(RefCell::new(Scene::new()));
    let mesh = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xc08040)),
    );
    scene.borrow().add(&mesh);
    light.borrow_mut().position.set(2.0, 3.0, 4.0);
    scene.borrow().add(&light);
    let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
    cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
    cam.look_at(&Vector3::ZERO);
    let cam = Rc::new(RefCell::new(cam));

    let draw = |renderer: &mut Renderer, frames: usize| {
        for _ in 0..frames {
            renderer.render(&scene.borrow(), &cam);
        }
    };
    draw(&mut renderer, 3);

    let effect = pass(scene.clone(), cam.clone());
    effect.set_mrt(mrt(vec![
        ("output", output_property()),
        ("emissive", vec3(0.2, 0.4, 0.6)),
    ]));
    effect.compile(&mut renderer);
    light.borrow_mut().visible = false;
    renderer.compile(&scene.borrow(), &cam);
    light.borrow_mut().visible = true;

    draw(&mut renderer, 10);
    let compiled = renderer.program_cache_lens();

    light.borrow_mut().visible = false;
    draw(&mut renderer, 1);
    assert_eq!(
        renderer.info().build.programs_compiled,
        0,
        "the variant without the light was compiled"
    );
    assert_eq!(renderer.info().build.pipelines_built, 0);
    light.borrow_mut().visible = true;

    let (_, mut quad_cam) = plane_scene(0xffffff);
    let quad_scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(effect.texture_node("output").xyz());
    quad_scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    renderer.render(&quad_scene, &mut quad_cam);
    let enabled = renderer.program_cache_lens();
    assert_eq!(
        (enabled.0, enabled.1),
        (compiled.0 + 1, compiled.1 + 1),
        "enabling the effect builds its quad and nothing for the scene"
    );
}

#[test]
fn compile_preserves_existing_framebuffer_target_and_nested_borrowed_camera() {
    let _gpu = gpu();

    // 1. Existing internal framebuffer target is not resized or dropped when
    //    `set_size` precedes `compile()`.
    {
        let mut renderer = new_renderer(false, 32.0);
        let (mut red_scene, mut cam) = plane_scene(0xff0000);
        let captured: Rc<RefCell<Option<RenderTarget>>> = Rc::new(RefCell::new(None));
        {
            let captured = captured.clone();
            red_scene.set_on_before_render(move |_, _, _, target| {
                *captured.borrow_mut() = target.cloned();
            });
        }
        renderer.render(&red_scene, &mut cam);
        let fbt = captured
            .borrow()
            .clone()
            .expect("sRGB canvas render uses internal framebuffer target");
        assert_eq!(fbt.size(), (32, 32));
        assert_eq!(
            fbt.texture().with_gpu(|g| (g.width(), g.height())),
            (32, 32)
        );

        let (other_scene, mut other_cam) = plane_scene(0x00ff00);
        renderer.set_size(64.0, 64.0);
        renderer.compile(&other_scene, &mut other_cam);

        assert_eq!(
            fbt.size(),
            (32, 32),
            "compile() must not resize an existing framebuffer target"
        );
        assert_eq!(
            fbt.texture().with_gpu(|g| (g.width(), g.height())),
            (32, 32),
            "compile() must not drop the existing framebuffer target's GPU texture"
        );
    }

    // 2. Nested `compile()` inside `update_before` accepts a shared camera
    //    already borrowed by the outer `render()`, while a top-level `compile()`
    //    rejects a camera borrowed by the caller.
    {
        struct NestedCompileSameCam {
            scene: Rc<Scene>,
            camera: Rc<RefCell<PerspectiveCamera>>,
        }

        impl CustomNode for NestedCompileSameCam {
            fn type_name(&self) -> &'static str {
                "NestedCompileSameCam"
            }
            fn node_type(&self) -> Type {
                Type::Vec3
            }
            fn setup(&self, _builder: &NodeBuilder) -> NodeRef {
                vec3(0.3, 0.6, 0.9)
            }
            fn update_before_type(&self) -> NodeUpdateType {
                NodeUpdateType::Render
            }
            fn update_before(&self, renderer: &mut Renderer) -> bool {
                renderer.compile(&self.scene, &self.camera);
                true
            }
        }

        let mut renderer = new_renderer(false, 16.0);
        let mut cam = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        cam.node.borrow_mut().position.set(0.0, 0.0, 5.0);
        cam.look_at(&Vector3::ZERO);
        let shared_cam = Rc::new(RefCell::new(cam));

        let inner_scene = Rc::new(Scene::new());
        let inner_mesh = Mesh::new(
            Rc::new(sphere_geometry(0.6, 10, 8)),
            MeshBasicNodeMaterial::phong(Color::from_hex(0x40d080)),
        );
        inner_scene.add(&inner_mesh);

        let outer_scene = Scene::new();
        let mut outer_mat = MeshBasicNodeMaterial::new();
        outer_mat.color_node = Some(custom(NestedCompileSameCam {
            scene: inner_scene.clone(),
            camera: shared_cam.clone(),
        }));
        let outer_mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), outer_mat);
        outer_scene.add(&outer_mesh);

        // Outer render borrows `shared_cam`; nested `compile(&inner_scene, &shared_cam)`
        // must succeed rather than panicking.
        renderer.render(&outer_scene, &shared_cam);
        renderer.render(&inner_scene, &shared_cam);
        assert_eq!(renderer.info().build.programs_compiled, 0);
        assert_eq!(renderer.info().build.pipelines_built, 0);

        // Top-level `compile()` must still panic when the caller holds a borrow
        // on the shared camera.
        let _borrow = shared_cam.borrow();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            renderer.compile(&inner_scene, &shared_cam);
        }))
        .is_err();
        assert!(
            panicked,
            "top-level compile() must reject a camera already borrowed by the caller"
        );
    }
}

/// Issue #88: the bind pose sits outside the camera and the bone brings the
/// skin into view. The first cull must use the posed bounds, so `compile()`
/// warms the pipeline and the first frame draws.
#[test]
fn skin_posed_into_view_is_compiled_and_drawn() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 64.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);

    let mut geometry = plane_geometry(64.0, 64.0, 1, 1);
    geometry.translate(532.0, 32.0, 0.0);
    geometry.set_attribute("skinIndex", BufferAttribute::new(vec![0.0; 16], 4));
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(4), 4),
    );
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff2020);
    let skinned = SkinnedMesh::new(Rc::new(geometry), material);
    let bone = Bone::new();
    skinned.add(&bone);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone.clone()], None)));
    SkinnedMesh::bind(&skinned, skeleton, None);
    bone.borrow_mut().position.x = -500.0;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x0000ff));
    scene.add(&skinned);
    let mut camera = OrthographicCamera::new(0.0, 64.0, 64.0, 0.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    renderer.compile(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    assert_eq!(renderer.info().render.calls, 1);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let centre = centre_rgb(w, h, &pixels);
    assert!(centre[0] > 200 && centre[2] < 50, "got {centre:?}");
}

#[test]
fn replaced_materials_lose_undrawn_compile_pins() {
    let _gpu = gpu();
    const REPLACEMENTS: usize = 30;
    const FRAMES_PAST_GRACE: usize = 10;
    enum Replacement {
        Mesh,
        OverrideSource,
        Override,
    }
    use Replacement::*;
    let counts = [Mesh, OverrideSource, Override].map(|case| {
        let mut renderer = new_renderer(false, 32.0);
        renderer.set_output_color_space(ColorSpace::LinearSrgb);
        let (mut scene, mut camera) = plane_scene(0xffffff);
        let mesh = scene.children()[0].clone();
        if !matches!(case, Mesh) {
            scene.override_material = Some(MeshBasicNodeMaterial::new());
        }
        let replace = |scene: &mut Scene| {
            let material = MeshBasicNodeMaterial::new();
            match case {
                Override => scene.override_material.replace(material),
                Mesh | OverrideSource => mesh
                    .borrow_mut()
                    .mesh_mut()
                    .unwrap()
                    .material
                    .replace(material),
            }
        };
        // An unchanged material must survive unrelated loading frames.
        renderer.compile(&scene, &mut camera);
        let (loading, mut loading_camera) = plane_scene(0);
        for _ in 0..FRAMES_PAST_GRACE {
            renderer.render(&loading, &mut loading_camera);
        }
        assert_eq!(renderer.material_cache_len(), 2);

        let mut detached = Vec::new();
        for _ in 0..REPLACEMENTS {
            replace(&mut scene);
            renderer.compile(&scene, &mut camera);
            let old = replace(&mut scene);
            if matches!(case, OverrideSource) {
                // Keeping the old source elsewhere must not pin it on this mesh.
                detached.push(old);
            }
            renderer.render(&scene, &mut camera);
        }
        // Let the last drawn materials age past the cache grace window.
        for _ in 0..FRAMES_PAST_GRACE {
            renderer.render(&scene, &mut camera);
        }
        renderer.material_cache_len()
    });
    assert_eq!(
        counts,
        [1, 1, 1],
        "mesh, override source and override cache sizes"
    );
}

#[test]
fn grouped_compile_pins_follow_material_slots_across_loading_frames() {
    const FRAMES_PAST_GRACE: usize = 10;
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    let (loading, mut loading_camera) = plane_scene(0);
    let mut load = |renderer: &mut Renderer| {
        for _ in 0..FRAMES_PAST_GRACE {
            renderer.render(&loading, &mut loading_camera);
        }
    };

    let scene = Scene::new();
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 5.0);
    let mut geometry = plane_geometry(2.0, 2.0, 1, 1);
    // One triangle per slot, with distinct shaders so rebuilds are observable.
    geometry.add_group(0, 3, 0);
    geometry.add_group(3, 3, 1);
    let material = |red| {
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(vec3(red, 0.0, 0.0));
        mat
    };
    let mesh = Mesh::with_materials(Rc::new(geometry), vec![material(0.2), material(0.4)]);
    scene.add(&mesh);
    renderer.compile(&scene, &mut camera);
    load(&mut renderer);
    assert_eq!(renderer.material_cache_len(), 3, "loading and both slots");

    let detached = std::mem::replace(
        &mut mesh.borrow_mut().mesh_mut().unwrap().materials[1],
        material(0.6),
    );
    load(&mut renderer);
    assert_eq!(renderer.material_cache_len(), 2, "loading and slot zero");
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().render.calls, 2);
    assert_eq!(
        renderer.info().build.programs_compiled,
        1,
        "only the replacement"
    );
    drop(detached);

    renderer.compile(&scene, &mut camera);
    mesh.borrow_mut().mesh_mut().unwrap().materials.swap(0, 1);
    load(&mut renderer);
    assert_eq!(renderer.material_cache_len(), 1, "only loading remains");
    renderer.render(&scene, &mut camera);
    assert_eq!(
        renderer.info().build.programs_compiled,
        2,
        "both slots moved"
    );
}

#[test]
fn compile_object_uses_target_lighting_and_reports_only_queued_items() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (mut scene, mut camera) = plane_scene(0);
    let unrelated = scene.children()[0].clone();
    unrelated
        .borrow_mut()
        .set_on_before_render(|_, _, _, _, _| panic!("target mesh queued"));
    scene.background = Some(Background::Node(vec3(0.1, 0.2, 0.3)));
    scene.add(&DirectionalLight::new(Color::from_hex(0xffffff), 1.0));
    let hidden = AmbientLight::new(Color::from_hex(0xffffff), 1.0);
    hidden.borrow_mut().visible = false;
    scene.add(&hidden);
    let mesh = Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)),
    );
    let log = Rc::new(RefCell::new(Vec::new()));
    let calls = log.clone();
    scene.set_on_before_render(move |_, _, _, _| calls.borrow_mut().push("scene"));
    let calls = log.clone();
    scene.set_on_after_render(move |_, _, _, _| calls.borrow_mut().push("scene after"));
    let calls = log.clone();
    mesh.borrow_mut()
        .set_on_before_render(move |_, _, _, _, _| calls.borrow_mut().push("before"));
    let calls = log.clone();
    mesh.borrow_mut()
        .set_on_after_render(move |_, _, _, _, _| calls.borrow_mut().push("after"));
    for _ in 0..2 {
        let mut progress = Vec::new();
        renderer.compile_object(&mesh, &mut camera, &scene, |loaded, total| {
            assert_eq!(*log.borrow(), ["scene", "before", "after"]);
            progress.push((loaded, total));
        });
        assert_eq!(progress, [(1, 2), (2, 2)]);
        log.borrow_mut().clear();
    }
    scene.remove(&unrelated);
    scene.add(&mesh);
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    renderer.compile_with_progress(&Scene::new(), &mut camera, |_, _| panic!("empty list"));
}

#[test]
fn compile_updates_reflections_and_compute_before_first_render() {
    use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
    use three_rs::nodes::tsl::compute_node;
    use three_rs::nodes::ComputeFlow;
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let scene = Scene::new();
    let mirror = reflector(ReflectorParameters::default());
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(compute_node(
        ComputeFlow::new(Vec::new(), 1),
        mirror.node().xyz(),
    ));
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.add(&mirror.target());
    scene.add(&mesh);
    let reflected = Mesh::new(
        Rc::new(box_geometry(0.5, 0.5, 0.5, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    reflected.borrow_mut().position.z = 1.0;
    scene.add(&reflected);
    let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
    camera.node.borrow_mut().position.z = 4.0;
    renderer.compile(&scene, &mut camera);
    assert_eq!(renderer.info().compute.calls, 1);
    assert!(renderer.info().render.calls > 0);
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().compute.calls, 2);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
}

#[test]
fn compile_uploads_sampled_mip_chains() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let scene = Scene::new();
    let map = Texture::data_rgba8(4, 4, vec![255; 4 * 4 * 4]);
    map.set_generate_mipmaps(true);
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(map);
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    camera.node.borrow_mut().position.z = 5.0;
    renderer.compile(&scene, &mut camera);
    assert_eq!(renderer.texture_cache_lens().0, 1);
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
}

#[test]
fn compile_same_scene_pass_supplies_attachments_to_downstream_quads() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (scene, camera) = plane_scene(0);
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let source = pass(scene.clone(), camera.clone());
    let effect = three_rs::nodes::display::rtt(source.texture_node("output"));
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(effect.node().xyz());
    scene.borrow().add(&Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        material,
    ));
    renderer.compile(&scene.borrow(), &camera);
    assert!(renderer.info().render.calls > 0);
}

#[test]
fn compile_object_projects_detached_shadow_casters() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    renderer.shadow_map_enabled = true;
    let (scene, mut camera) = plane_scene(0);
    let mesh = scene.children()[0].clone();
    scene.remove(&mesh);
    mesh.borrow_mut().cast_shadow = true;
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
    light.borrow_mut().position.set(1.0, 1.0, 4.0);
    light.borrow_mut().cast_shadow = true;
    scene.add(&light);
    renderer.compile_object(&mesh, &mut camera, &scene, |_, _| {});
    scene.add(&mesh);
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
}

#[test]
fn compile_object_respects_matrix_overrides() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (scene, mut camera) = plane_scene(0);
    let mesh = scene.children()[0].clone();
    scene.remove(&mesh);
    mesh.borrow_mut().update_matrix_world_override = Some(Rc::new(|node, force| {
        node.borrow_mut().position.x = 100.0;
        node.update_matrix_world_base(force);
    }));
    renderer.compile_object(&mesh, &mut camera, &scene, |_, _| panic!("off screen"));
}

#[test]
fn compile_object_counts_attached_lights_once() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (scene, mut camera) = plane_scene(0);
    scene.remove(&scene.children()[0]);
    let group = three_rs::objects::Group::new();
    group.add(&DirectionalLight::new(Color::from_hex(0xffffff), 1.0));
    group.add(&Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)),
    ));
    scene.add(&group);
    renderer.compile_object(&group, &mut camera, &scene, |_, _| {});
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
}

#[test]
fn compile_object_refreshes_a_manual_local_matrix_after_parent_motion() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (scene, mut camera) = plane_scene(0);
    let mesh = scene.children()[0].clone();
    let parent = three_rs::objects::Group::new();
    parent.add(&mesh);
    parent.update_matrix_world(true);
    mesh.borrow_mut().matrix_auto_update = false;
    parent.borrow_mut().position.x = 100.0;
    renderer.compile_object(&mesh, &mut camera, &scene, |_, _| panic!("off screen"));
}

#[test]
fn compile_object_preserves_an_opted_out_material_in_node_updates() {
    use three_rs::nodes::tsl::{on_before_object_update, vec4};
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (mut scene, mut camera) = plane_scene(0);
    let mesh = scene.children()[0].clone();
    scene.remove(&mesh);
    scene.override_material = Some(MeshBasicNodeMaterial::new());
    let updates = Rc::new(RefCell::new(Vec::new()));
    let observed = updates.clone();
    let uuid = {
        let mut object = mesh.borrow_mut();
        let source = object.mesh_mut().unwrap().material.as_mut().unwrap();
        source.allow_override = false;
        source.fragment_node = Some(vec4(0.0, 1.0, 0.0, 1.0).bypass(on_before_object_update(
            move |renderer| {
                let material = renderer.node_frame().material().unwrap();
                observed
                    .borrow_mut()
                    .push(material.object.uuid().to_owned());
            },
        )));
        source.object.uuid().to_owned()
    };
    renderer.compile_object(&mesh, &mut camera, &scene, |_, _| {});
    assert_eq!(updates.borrow().as_slice(), std::slice::from_ref(&uuid));
    scene.add(&mesh);
    renderer.render(&scene, &mut camera);
    assert_eq!(*updates.borrow(), [uuid.clone(), uuid]);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
}
