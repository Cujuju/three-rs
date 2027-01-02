//! `Renderer::compile()`, `compile_object()`, `compile_compute()` and
//! `PassNode::compile()`: the first frame after one builds nothing, and is the
//! frame a renderer that never compiled draws.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

use three_rs::core::Layers;
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry};
use three_rs::lights::{AmbientLight, DirectionalLight, PointLight, ShadowMapType};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::{Color, ColorSpace, Matrix4, Vector3};
use three_rs::nodes::mrt;
use three_rs::nodes::tsl::{
    compute_node, instance_index, instanced_array, on_frame_update, output_property, range, vec3,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::objects::{Background, BatchedMesh, Group, InstancedMesh, Mesh, Scene};
use three_rs::renderer::{pass, RenderTarget, RenderTargetOptions};
use three_rs::textures::Texture;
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
/// - `InstancedMesh` with `instanceColor` and a `range()` node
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

    // Instanced mesh with `instanceColor`, `cast_shadow` and `range()`.
    let mut inst_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    inst_mat.color_node = Some(vec3(0.9, 0.6, 0.3).mul(range(0.2, 0.95)));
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

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    camera.object.position.set(0.0, 0.0, 5.0);
    (scene, camera)
}

fn centre_rgb(w: u32, h: u32, pixels: &[u8]) -> [u8; 3] {
    let at = ((h as usize / 2) * w as usize + w as usize / 2) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// The last render had nothing to build or upload but what changes per frame.
#[track_caller]
fn assert_warm(renderer: &Renderer) {
    let build = renderer.info().build;
    assert_eq!((build.programs_compiled, build.pipelines_built), (0, 0));
}

fn target(size: u32) -> RenderTarget {
    RenderTarget::new_with_options(size, size, RenderTargetOptions::default())
        .expect("default render target")
}

#[test]
fn the_first_frame_after_a_compile_builds_nothing() {
    let _gpu = gpu();
    for shadow_type in [ShadowMapType::Pcf, ShadowMapType::Vsm] {
        for to_target in [false, true] {
            let frame = |compile: bool| {
                // `range()` is seeded with the object's id.
                three_rs::testing::reset_page();
                let mut renderer = new_renderer(true, 64.0);
                renderer.shadow_map_enabled = true;
                renderer.shadow_map_type = shadow_type;
                let target = to_target.then(|| target(64));
                renderer.set_render_target(target.clone());
                let (scene, mut camera) = rich_scene();
                if compile {
                    let mut progress = Vec::new();
                    renderer.compile_with_progress(&scene, &mut camera, |loaded, total| {
                        progress.push((loaded, total));
                    });
                    // The background, three meshes, the glass twice, the
                    // batch.
                    let expected: Vec<_> = (1..=7).map(|loaded| (loaded, 7)).collect();
                    assert_eq!(progress, expected);
                }
                renderer.render(&scene, &mut camera);
                if compile {
                    assert_warm(&renderer);
                    assert_eq!(renderer.info().build.geometries_uploaded, 0);
                } else {
                    assert!(renderer.info().build.programs_compiled > 0);
                }
                let pixels = match &target {
                    Some(target) => renderer.read_target_pixels(target).unwrap().2,
                    None => renderer.read_canvas_pixels().unwrap().2,
                };
                (pixels, renderer.info().render)
            };
            let (compiled, fresh) = (frame(true), frame(false));
            assert!(
                compiled == fresh,
                "{shadow_type:?}, to a target: {to_target}"
            );
            assert!(fresh.0.chunks(4).any(|pixel| pixel != &fresh.0[..4]));
        }
    }
}

#[test]
fn a_compile_runs_the_hooks_and_draws_nothing() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (red, mut red_camera) = plane_scene(0xff0000);
    let target = target(32);
    renderer.render(&red, &mut red_camera);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&red, &mut red_camera);
    let canvas = renderer.read_canvas_pixels().unwrap();
    let in_target = renderer.read_target_pixels(&target).unwrap();
    assert_eq!(centre_rgb(32, 32, &canvas.2), [255, 0, 0]);
    assert_eq!(centre_rgb(32, 32, &in_target.2), [255, 0, 0]);

    let (mut green, mut green_camera) = plane_scene(0x00ff00);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let log = |name: &'static str| {
        let calls = calls.clone();
        move || calls.borrow_mut().push(name)
    };
    let (before, after) = (log("scene before"), log("scene after"));
    green.set_on_before_render(move |_, _, _, _| before());
    green.set_on_after_render(move |_, _, _, _| after());
    let (before, after) = (log("before"), log("after"));
    let mesh = green.children()[0].clone();
    mesh.borrow_mut()
        .set_on_before_render(move |_, _, _, _, _| before());
    mesh.borrow_mut()
        .set_on_after_render(move |_, _, _, _, _| after());

    let drawn = renderer.info().render;
    let clock = (renderer.node_frame().time, renderer.node_frame().render_id);
    renderer.compile(&green, &mut green_camera);
    renderer.set_render_target(None);
    renderer.compile(&green, &mut green_camera);
    let once = ["scene before", "before", "after"];
    assert_eq!(*calls.borrow(), [once, once].concat());
    assert_eq!(renderer.info().render, drawn);
    assert_eq!(
        (renderer.node_frame().time, renderer.node_frame().render_id),
        clock
    );
    assert!(renderer.read_canvas_pixels().unwrap() == canvas);
    assert!(renderer.read_target_pixels(&target).unwrap() == in_target);
}

/// The first render into a target clears its depth whatever `auto_clear_depth`
/// says, and a compile is not that render.
#[test]
fn a_compile_leaves_a_targets_depth_uninitialized() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 16.0);
    renderer.auto_clear_depth = false;
    let target = target(16);
    renderer.set_render_target(Some(target.clone()));
    let (scene, mut camera) = plane_scene(0x00ff00);
    renderer.compile(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_target_pixels(&target).unwrap();
    assert_eq!(centre_rgb(width, height, &pixels), [0, 255, 0]);
}

/// A loading screen is drawn for longer than the four-frame window of
/// `docs/api.md` decision 13.
#[test]
fn what_was_compiled_is_kept_until_its_scene_renders_or_drops() {
    const LOADING_FRAMES: usize = 30;
    const PAST_THE_WINDOW: usize = 6;
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    renderer.shadow_map_enabled = true;
    let (loading, mut loading_camera) = plane_scene(0x222222);
    // Without the output pass, whose material both scenes would share.
    let mut load = |renderer: &mut Renderer, frames: usize| {
        renderer.set_output_color_space(ColorSpace::LinearSrgb);
        for _ in 0..frames {
            renderer.render(&loading, &mut loading_camera);
        }
        renderer.set_output_color_space(ColorSpace::Srgb);
        (renderer.material_cache_len(), renderer.program_cache_lens())
    };
    let base = load(&mut renderer, 1);

    let (next, mut camera) = rich_scene();
    renderer.compile(&next, &mut camera);
    load(&mut renderer, LOADING_FRAMES);
    renderer.render(&next, &mut camera);
    assert_warm(&renderer);
    assert_eq!(load(&mut renderer, PAST_THE_WINDOW), base);

    renderer.compile(&next, &mut camera);
    assert!(load(&mut renderer, PAST_THE_WINDOW).0 > base.0);
    drop(next);
    assert_eq!(load(&mut renderer, PAST_THE_WINDOW), base);
}

#[test]
fn a_pass_is_compiled_for_its_own_target_and_mrt() {
    let _gpu = gpu();
    let mut renderer = new_renderer(true, 32.0);
    let (pass_scene, pass_camera) = plane_scene(0xd05040);
    let scene_pass = pass(
        Rc::new(RefCell::new(pass_scene)),
        Rc::new(RefCell::new(pass_camera)),
    );
    scene_pass.set_mrt(mrt(vec![
        ("output", output_property()),
        ("emissive", vec3(0.2, 0.4, 0.6)),
    ]));
    let _ = scene_pass.texture_node("emissive");
    let (outer, mut camera) = plane_scene(0);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(scene_pass.texture_node("output").xyz());
    outer.children()[0].borrow_mut().visible = false;
    outer.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));

    let drawn = renderer.info().render;
    scene_pass.compile(&mut renderer);
    assert_eq!(
        renderer.info().render,
        drawn,
        "the pass itself is not drawn"
    );
    assert!(renderer.render_target().is_none() && renderer.mrt().is_none());
    let pass_programs = renderer.info().build.programs_compiled;
    assert!(pass_programs > 0);

    // The outer compile updates the pass, which renders it for real.
    renderer.compile(&outer, &mut camera);
    assert_eq!(renderer.info().render.calls, drawn.calls + 1);
    renderer.render(&outer, &mut camera);
    assert_warm(&renderer);
}

/// A monitor in the scene it shows, on a layer the pass leaves out: the pass
/// renders the scene, with the camera, that the compile holds.
#[test]
fn a_scene_sampling_a_pass_over_itself_compiles() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (scene, camera) = plane_scene(0);
    let (scene, camera) = (Rc::new(RefCell::new(scene)), Rc::new(RefCell::new(camera)));
    let monitor = pass(scene.clone(), camera.clone());
    monitor.set_layers(Layers::new());
    camera.borrow_mut().object.layers.enable(1);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(monitor.texture_node("output").xyz());
    let screen = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    screen.borrow_mut().layers.set(1);
    scene.borrow().add(&screen);
    renderer.compile(&scene.borrow(), &camera);
    renderer.render(&scene.borrow(), &camera);
    assert_warm(&renderer);
}

#[test]
fn an_object_is_compiled_with_the_lights_of_the_scene_it_joins() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (mut scene, mut camera) = plane_scene(0);
    scene.background = Some(Background::Node(vec3(0.1, 0.2, 0.3)));
    scene.add(&DirectionalLight::new(Color::from_hex(0xffffff), 1.0));
    let hidden = AmbientLight::new(Color::from_hex(0xffffff), 1.0);
    hidden.borrow_mut().visible = false;
    scene.add(&hidden);
    let other = scene.children()[0].clone();
    other
        .borrow_mut()
        .set_on_before_render(|_, _, _, _, _| panic!("a mesh of the scene was queued"));

    let group = Group::new();
    group.add(&PointLight::new(Color::from_hex(0xffffff), 1.0, 0.0));
    group.add(&Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)),
    ));
    let mut progress = Vec::new();
    let record = |loaded, total| progress.push((loaded, total));
    renderer.compile_object(&group, &mut camera, &scene, record);
    assert_eq!(progress, [(1, 2), (2, 2)]);

    scene.remove(&other);
    scene.add(&group);
    renderer.render(&scene, &mut camera);
    assert_warm(&renderer);

    // Already in the scene, its light is not counted twice.
    let before = renderer.program_cache_lens();
    renderer.compile_object(&group, &mut camera, &scene, |_, _| {});
    assert_eq!(renderer.program_cache_lens(), before);

    renderer.compile_with_progress(&Scene::new(), &mut camera, |_, _| panic!("empty"));
}

/// An object below a moved parent is culled where the parent puts it.
#[test]
fn an_object_is_compiled_where_its_parents_put_it() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let (scene, mut camera) = plane_scene(0);
    let mesh = scene.children()[0].clone();
    let parent = Group::new();
    parent.add(&mesh);
    parent.borrow_mut().position.x = 100.0;
    renderer.compile_object(&mesh, &mut camera, &scene, |_, _| panic!("off screen"));
}

#[test]
fn a_compile_uploads_textures_and_runs_the_kernels_a_material_reads() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 32.0);
    let scene = Scene::new();
    let map = Texture::data_rgba8(4, 4, vec![255; 4 * 4 * 4]);
    map.set_generate_mipmaps(true);
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(map);
    material.color_node = Some(compute_node(
        ComputeFlow::new(Vec::new(), 1),
        vec3(1.0, 0.0, 0.0),
    ));
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    let (_, mut camera) = plane_scene(0);
    renderer.compile(&scene, &mut camera);
    assert_eq!(renderer.info().compute.calls, 1);
    renderer.render(&scene, &mut camera);
    assert_eq!(
        renderer.info().compute.calls,
        2,
        "the next frame is its own"
    );
    assert_warm(&renderer);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
}

/// A node updated once a frame is updated by a compile between two frames,
/// and by both of them.
#[test]
fn a_compile_is_a_frame_of_its_own() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 16.0);
    let (scene, mut camera) = plane_scene(0);
    let updates = Rc::new(RefCell::new(0));
    let counter = updates.clone();
    scene.children()[0]
        .borrow_mut()
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .color_node =
        Some(vec3(1.0, 0.0, 0.0).bypass(on_frame_update(move |_| *counter.borrow_mut() += 1)));
    renderer.render(&scene, &mut camera);
    assert_eq!(*updates.borrow(), 1);
    renderer.compile(&scene, &mut camera);
    assert_eq!(*updates.borrow(), 2);
    renderer.render(&scene, &mut camera);
    assert_eq!(*updates.borrow(), 3);
}

#[test]
fn kernels_are_compiled_without_a_dispatch() {
    let _gpu = gpu();
    let mut renderer = new_renderer(false, 16.0);
    let values = instanced_array(4, Type::F32);
    let fill = |value: f32| {
        let cell = values.element(instance_index());
        ComputeFlow::new(vec![cell.assign(three_rs::nodes::tsl::float(value))], 4)
    };
    let mut kernel = fill(2.0);
    kernel.on_init = Some(Box::new(fill(1.0)));
    let other = fill(3.0);

    let mut progress = Vec::new();
    renderer
        .compile_compute(&[&kernel, &other], |loaded, total| {
            progress.push((loaded, total));
        })
        .unwrap();
    assert_eq!(progress, [(1, 2), (2, 2)]);
    // `on_init` ran, neither kernel did.
    assert_eq!(renderer.info().compute.calls, 1);
    assert_eq!(renderer.read_storage_buffer(&values).unwrap(), [1.0; 4]);

    let built = renderer.info().build;
    renderer.compute(&kernel).unwrap();
    assert_eq!(renderer.info().build, built);
    assert_eq!(
        renderer.info().compute.calls,
        2,
        "on_init does not run again"
    );
    assert_eq!(renderer.read_storage_buffer(&values).unwrap(), [2.0; 4]);
}
