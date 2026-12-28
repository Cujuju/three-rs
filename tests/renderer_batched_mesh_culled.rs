//! GPU readback and `info()` tests for `BatchedMesh` with no visible instances
//! (issue #58): main pass, planar/point shadow passes, and `Renderer::compile`.
//!
//! Creates a `Renderer`, so it needs a GPU adapter and is listed in
//! `tests/gpu_only`. Serialised behind one mutex so a default multi-threaded
//! `cargo test` does not contend for the adapter.

use std::rc::Rc;
use std::sync::Mutex;

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::{AmbientLight, DirectionalLight, PointLight};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::{Color, ColorSpace, Matrix4, Vector3};
use three_rs::objects::{BatchedMesh, Mesh, Scene};
use three_rs::{OrthographicCamera, PerspectiveCamera, Renderer, RendererParameters};

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn new_renderer(size: f64) -> Renderer {
    let mut params = RendererParameters::default();
    params.antialias = false;
    let mut renderer = Renderer::new(params).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(size, size);
    renderer
}

fn pixel_rgb(w: u32, pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = (y as usize * w as usize + x as usize) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn centre_rgb(w: u32, h: u32, pixels: &[u8]) -> [u8; 3] {
    pixel_rgb(w, pixels, w / 2, h / 2)
}

/// An indexed quad covering `[x0, x1] x [y0, y1]` in the `z = 0` plane.
fn xy_quad(x0: f64, y0: f64, x1: f64, y1: f64) -> BufferGeometry {
    let mut g = plane_geometry(x1 - x0, y1 - y0, 1, 1);
    let mut m = Matrix4::identity();
    m.make_translation((x0 + x1) * 0.5, (y0 + y1) * 0.5, 0.0);
    g.apply_matrix4(&m);
    g
}

/// A non-indexed two-triangle quad covering `[x0, x1] x [y0, y1]` at `z = 0`.
fn xy_quad_unindexed(x0: f64, y0: f64, x1: f64, y1: f64) -> BufferGeometry {
    let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
    let mut g = BufferGeometry::new();
    g.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                x0, y0, 0.0, x1, y0, 0.0, x1, y1, 0.0, //
                x0, y0, 0.0, x1, y1, 0.0, x0, y1, 0.0,
            ],
            3,
        ),
    );
    g.set_attribute(
        "normal",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, //
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
            ],
            3,
        ),
    );
    g
}

/// A box centred at `(cx, cy, cz)` with dimensions `(w, h, d)`.
fn translated_box(cx: f64, cy: f64, cz: f64, w: f64, h: f64, d: f64) -> BufferGeometry {
    let mut g = box_geometry(w, h, d, 1, 1, 1);
    let mut m = Matrix4::identity();
    m.make_translation(cx, cy, cz);
    g.apply_matrix4(&m);
    g
}

/// Issue #58 main-pass repro: orthographic camera over `[0, 64] x [0, 64]`,
/// quad A over `[0, 64]` with no instance, quad B over `[500, 564]` with one
/// instance at the identity matrix. Every instance is culled, so nothing must
/// draw and `info().render` must record zero calls and zero triangles. Moving
/// the instance into view afterwards must draw it without building a new
/// pipeline.
#[test]
fn main_pass_culled_batched_mesh_draws_nothing_and_counts_zero() {
    let _gpu = gpu();
    let mut renderer = new_renderer(64.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x0000ff));

    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0xff2020);
    let batched = BatchedMesh::new(4, 32, 64, mat);
    // Leaves only the per-instance cull: the batch's own sphere is cached, and
    // these tests move an instance after the first cull.
    batched.borrow_mut().frustum_culled = false;
    let instance_b = {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let _geom_a = bm.add_geometry(&xy_quad(0.0, 0.0, 64.0, 64.0));
        let geom_b = bm.add_geometry(&xy_quad(500.0, 0.0, 564.0, 64.0));
        let id = bm.add_instance(geom_b);
        bm.set_matrix_at(id, &Matrix4::identity());
        id
    };
    scene.add(&batched);

    let mut camera = OrthographicCamera::new(0.0, 64.0, 64.0, 0.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    // Frame 1: quad B's instance is outside [0, 64]; quad A has no instance.
    // Use LinearSrgb so no output-conversion quad runs and info().render counts
    // reflect only the scene pass (0 calls, 0 triangles for the empty batch).
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    renderer.render(&scene, &mut camera);
    assert_eq!(
        batched
            .borrow()
            .payload
            .batched_mesh()
            .unwrap()
            .multi_draw_count(),
        0,
        "all instances should be culled"
    );

    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let centre = centre_rgb(w, h, &pixels);
    assert!(
        centre[2] > 100 && centre[0] < 20,
        "centre pixel should be blue background, got {centre:?} (quad A leaked)"
    );
    assert_eq!(
        renderer.info().render.calls,
        0,
        "culled BatchedMesh must record 0 draw calls"
    );
    assert_eq!(
        renderer.info().render.triangles,
        0,
        "culled BatchedMesh must record 0 triangles"
    );

    // Frame 2: translate quad B's instance into [0, 64]. Must draw red using
    // the pipeline already built on frame 1.
    {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let mut m = Matrix4::identity();
        m.make_translation(-500.0, 0.0, 0.0);
        bm.set_matrix_at(instance_b, &m);
    }
    renderer.render(&scene, &mut camera);
    assert_eq!(
        batched
            .borrow()
            .payload
            .batched_mesh()
            .unwrap()
            .multi_draw_count(),
        1
    );
    assert_eq!(renderer.info().render.calls, 1);
    assert_eq!(renderer.info().render.triangles, 2);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);

    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let centre = centre_rgb(w, h, &pixels);
    assert!(
        centre[0] > 200 && centre[2] < 50,
        "visible instance should draw red, got {centre:?}"
    );
}

/// A `BatchedMesh` with geometries added but zero instances at all (both
/// indexed and unindexed) must draw nothing and count zero calls.
#[test]
fn main_pass_zero_instances_indexed_and_unindexed_draw_nothing() {
    let _gpu = gpu();
    let mut renderer = new_renderer(32.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    let mut camera = OrthographicCamera::new(0.0, 32.0, 32.0, 0.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    for indexed in [true, false] {
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x00ff00));

        let mut mat = MeshBasicNodeMaterial::new();
        mat.color = Color::from_hex(0xff00ff);
        let batched = BatchedMesh::new(2, 16, 24, mat);
        // Leaves only the per-instance cull: the batch's own sphere is cached
        // empty before the first instance is added below.
        batched.borrow_mut().frustum_culled = false;
        let geom = if indexed {
            xy_quad(0.0, 0.0, 32.0, 32.0)
        } else {
            xy_quad_unindexed(0.0, 0.0, 32.0, 32.0)
        };
        let geom_id = {
            let mut obj = batched.borrow_mut();
            obj.payload.batched_mesh_mut().unwrap().add_geometry(&geom)
        };
        scene.add(&batched);

        renderer.render(&scene, &mut camera);
        assert_eq!(renderer.info().render.calls, 0, "indexed={indexed}");
        assert_eq!(renderer.info().render.triangles, 0, "indexed={indexed}");
        let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
        let centre = centre_rgb(w, h, &pixels);
        assert!(
            centre[1] > 100 && centre[0] < 20,
            "indexed={indexed}: expected green background, got {centre:?}"
        );

        // Adding one visible instance must render it cleanly in both modes.
        {
            let mut obj = batched.borrow_mut();
            let bm = obj.payload.batched_mesh_mut().unwrap();
            let id = bm.add_instance(geom_id);
            bm.set_matrix_at(id, &Matrix4::identity());
        }
        renderer.render(&scene, &mut camera);
        assert_eq!(renderer.info().render.calls, 1, "indexed={indexed}");
        assert_eq!(renderer.info().render.triangles, 2, "indexed={indexed}");
        let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
        let centre = centre_rgb(w, h, &pixels);
        assert!(
            centre[0] > 200 && centre[2] > 200,
            "indexed={indexed}: expected magenta quad, got {centre:?}"
        );
    }
}

/// Planar shadow pass (directional light): a shadow-casting `BatchedMesh`
/// whose instances are all culled from the shadow camera must cast no shadow
/// and record zero shadow draw calls. Moving an instance into the light path
/// must cast a shadow using the batch's instance transform.
#[test]
fn directional_shadow_pass_culled_batched_mesh_casts_no_shadow() {
    let _gpu = gpu();
    let mut renderer = new_renderer(64.0);
    renderer.shadow_map_enabled = true;

    let build_base_scene = || {
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));

        let ambient = AmbientLight::new(Color::from_hex(0x202020), 1.0);
        scene.add(&ambient);

        // Directional light shining from (32, 32, 70) toward (32, 32, 0),
        // covering [0, 64] x [0, 64] in its shadow frustum.
        let light = DirectionalLight::new(Color::from_hex(0xffffff), 2.5);
        let target = {
            let mut obj = light.borrow_mut();
            obj.position.set(32.0, 32.0, 70.0);
            obj.cast_shadow = true;
            let l = obj.light_mut().unwrap();
            let target = l.target.as_ref().unwrap().clone();
            target.borrow_mut().position.set(32.0, 32.0, 0.0);
            let shadow = l.shadow.as_mut().unwrap();
            shadow.camera.set_bounds(-32.0, 32.0, 32.0, -32.0);
            shadow.camera.set_near(1.0);
            shadow.camera.set_far(80.0);
            target
        };
        scene.add(&light);
        scene.add(&target);

        // Receiver plane at z = 0 filling the viewport [0, 64] x [0, 64].
        let mut receiver_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
        receiver_mat.side = Side::Double;
        let receiver = Mesh::new(Rc::new(xy_quad(0.0, 0.0, 64.0, 64.0)), receiver_mat);
        receiver.borrow_mut().receive_shadow = true;
        scene.add(&receiver);

        let camera = OrthographicCamera::new(0.0, 64.0, 64.0, 0.0, 0.1, 100.0);
        camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
        (scene, camera)
    };

    // Unshadowed reference: only the lit receiver plane.
    let (ref_scene, mut ref_cam) = build_base_scene();
    renderer.render(&ref_scene, &mut ref_cam);
    let ref_calls = renderer.info().render.calls;
    let ref_triangles = renderer.info().render.triangles;
    let (w, h, ref_pixels) = renderer.read_canvas_pixels().unwrap();
    let lit_centre = centre_rgb(w, h, &ref_pixels);
    assert!(
        lit_centre[0] > 180,
        "lit receiver should be bright, got {lit_centre:?}"
    );

    // Scene with a shadow-casting BatchedMesh placed well behind the camera
    // (z = 60, between the light at z = 70 and the receiver at z = 0; radius
    // ~45.3 stays behind z = 10) so the main camera culls it and only sees the
    // receiver, isolating the shadow pass.
    // Box A covers [0, 64] at z = 60 with NO instance; box B covers [500, 564]
    // at z = 60 with ONE instance at identity (outside the shadow frustum).
    let (scene, mut camera) = build_base_scene();
    let mut batch_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    batch_mat.side = Side::Double;
    let batched = BatchedMesh::new(4, 64, 128, batch_mat);
    // Leaves only the per-instance cull: the batch's own sphere is cached, and
    // these tests move an instance after the first cull.
    batched.borrow_mut().frustum_culled = false;
    let instance_b = {
        let mut obj = batched.borrow_mut();
        obj.cast_shadow = true;
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let _box_a = bm.add_geometry(&translated_box(32.0, 32.0, 60.0, 64.0, 64.0, 2.0));
        let box_b = bm.add_geometry(&translated_box(532.0, 32.0, 60.0, 64.0, 64.0, 2.0));
        let id = bm.add_instance(box_b);
        bm.set_matrix_at(id, &Matrix4::identity());
        id
    };
    scene.add(&batched);

    renderer.render(&scene, &mut camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let culled_centre = centre_rgb(w, h, &pixels);
    assert_eq!(
        culled_centre, lit_centre,
        "culled BatchedMesh must not cast a phantom shadow from box A"
    );
    // Same counts as the scene without the BatchedMesh (0 shadow calls and 0
    // main calls from the culled BatchedMesh).
    assert_eq!(
        renderer.info().render.calls,
        ref_calls,
        "culled shadow-casting BatchedMesh must contribute 0 calls"
    );
    assert_eq!(
        renderer.info().render.triangles,
        ref_triangles,
        "culled shadow-casting BatchedMesh must contribute 0 triangles"
    );

    // Now move box B's instance into the light path at [0, 64] x [0, 64], z = 15.
    // It must cast a real shadow onto the receiver and need no new pipeline.
    {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let mut m = Matrix4::identity();
        m.make_translation(-500.0, 0.0, 0.0);
        bm.set_matrix_at(instance_b, &m);
    }
    renderer.render(&scene, &mut camera);
    assert_eq!(
        renderer.info().render.calls,
        ref_calls + 1,
        "1 shadow draw for visible instance + reference calls"
    );
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let shadowed_centre = centre_rgb(w, h, &pixels);
    assert!(
        shadowed_centre[0] + 60 < lit_centre[0],
        "visible batched instance must cast shadow: shadowed={shadowed_centre:?} lit={lit_centre:?}"
    );
}

/// Point light shadow pass (6-face cube shadow): a shadow-casting `BatchedMesh`
/// whose instances are all outside the point light's shadow range must cast no
/// shadow and record zero calls. Moving an instance between light and receiver
/// must cast a real shadow.
#[test]
fn point_shadow_pass_culled_batched_mesh_casts_no_shadow() {
    let _gpu = gpu();
    let mut renderer = new_renderer(64.0);
    renderer.shadow_map_enabled = true;

    let build_base_scene = || {
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));

        let ambient = AmbientLight::new(Color::from_hex(0x202020), 1.0);
        scene.add(&ambient);

        let light = PointLight::new(Color::from_hex(0xffffff), 40.0, 15.0);
        {
            let mut obj = light.borrow_mut();
            obj.position.set(0.0, 0.0, 5.0);
            obj.cast_shadow = true;
            let shadow = obj.light_mut().unwrap().shadow.as_mut().unwrap();
            shadow.camera.set_near(0.5);
            shadow.camera.set_far(15.0);
        }
        scene.add(&light);

        let mut receiver_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
        receiver_mat.side = Side::Double;
        let receiver = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), receiver_mat);
        receiver.borrow_mut().receive_shadow = true;
        scene.add(&receiver);

        let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 50.0);
        camera.node.borrow_mut().position.set(0.0, 0.0, 2.0);
        camera.look_at(&Vector3::ZERO);
        (scene, camera)
    };

    let (ref_scene, mut ref_cam) = build_base_scene();
    renderer.render(&ref_scene, &mut ref_cam);
    let ref_calls = renderer.info().render.calls;
    let ref_triangles = renderer.info().render.triangles;
    let (w, h, ref_pixels) = renderer.read_canvas_pixels().unwrap();
    let lit_centre = centre_rgb(w, h, &ref_pixels);
    assert!(
        lit_centre[0] > 150,
        "point-lit receiver should be bright, got {lit_centre:?}"
    );

    // Caster behind the camera (z = 3.5, between light at z = 5 and receiver at
    // z = 0). Box A sits at (0, 0, 3.5) with NO instance; box B sits at
    // (100, 0, 3.5) with ONE instance at identity (outside the point light's
    // far = 15 shadow frustum on all 6 faces).
    let (scene, mut camera) = build_base_scene();
    let mut batch_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    batch_mat.side = Side::Double;
    let batched = BatchedMesh::new(4, 64, 128, batch_mat);
    // Leaves only the per-instance cull: the batch's own sphere is cached, and
    // these tests move an instance after the first cull.
    batched.borrow_mut().frustum_culled = false;
    let instance_b = {
        let mut obj = batched.borrow_mut();
        obj.cast_shadow = true;
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let _box_a = bm.add_geometry(&translated_box(0.0, 0.0, 3.5, 4.0, 4.0, 0.5));
        let box_b = bm.add_geometry(&translated_box(100.0, 0.0, 3.5, 4.0, 4.0, 0.5));
        let id = bm.add_instance(box_b);
        bm.set_matrix_at(id, &Matrix4::identity());
        id
    };
    scene.add(&batched);

    renderer.render(&scene, &mut camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let culled_centre = centre_rgb(w, h, &pixels);
    assert_eq!(
        culled_centre, lit_centre,
        "culled BatchedMesh must not cast a phantom point shadow from box A"
    );
    assert_eq!(
        renderer.info().render.calls,
        ref_calls,
        "culled point-shadow BatchedMesh must contribute 0 calls"
    );
    assert_eq!(
        renderer.info().render.triangles,
        ref_triangles,
        "culled point-shadow BatchedMesh must contribute 0 triangles"
    );

    // Move box B's instance between light and receiver: must cast a shadow.
    {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let mut m = Matrix4::identity();
        m.make_translation(-100.0, 0.0, 0.0);
        bm.set_matrix_at(instance_b, &m);
    }
    renderer.render(&scene, &mut camera);
    assert!(renderer.info().render.calls > ref_calls);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let shadowed_centre = centre_rgb(w, h, &pixels);
    assert!(
        shadowed_centre[0] + 60 < lit_centre[0],
        "visible batched instance must cast point shadow: shadowed={shadowed_centre:?} lit={lit_centre:?}"
    );
}

/// `Renderer::compile` must still build both the main-pass and shadow-pass
/// pipelines for a `BatchedMesh` with no visible instances, so that neither an
/// empty render nor the first render with a visible instance compiles a new
/// program or pipeline.
#[test]
fn compile_warms_empty_batched_mesh_for_main_and_shadow_passes() {
    let _gpu = gpu();
    let mut renderer = new_renderer(64.0);
    renderer.shadow_map_enabled = true;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x0000ff));

    let ambient = AmbientLight::new(Color::from_hex(0x202020), 1.0);
    scene.add(&ambient);

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 2.5);
    let target = {
        let mut obj = light.borrow_mut();
        obj.position.set(32.0, 32.0, 20.0);
        obj.cast_shadow = true;
        let l = obj.light_mut().unwrap();
        let target = l.target.as_ref().unwrap().clone();
        target.borrow_mut().position.set(32.0, 32.0, 0.0);
        let shadow = l.shadow.as_mut().unwrap();
        shadow.camera.set_bounds(-32.0, 32.0, 32.0, -32.0);
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(40.0);
        target
    };
    scene.add(&light);
    scene.add(&target);

    let mut receiver_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    receiver_mat.side = Side::Double;
    let receiver = Mesh::new(Rc::new(xy_quad(0.0, 0.0, 64.0, 64.0)), receiver_mat);
    receiver.borrow_mut().receive_shadow = true;
    scene.add(&receiver);

    // Caster at z = 5 (visible to both main camera at z = 10 and shadow camera
    // at z = 20 when in [0, 64]). Initially only box B has an instance, at
    // x = [500, 564] (culled in both passes).
    let mut batch_mat = MeshBasicNodeMaterial::phong(Color::from_hex(0xff2020));
    batch_mat.side = Side::Double;
    let batched = BatchedMesh::new(4, 64, 128, batch_mat);
    // Leaves only the per-instance cull: the batch's own sphere is cached, and
    // these tests move an instance after the first cull.
    batched.borrow_mut().frustum_culled = false;
    let instance_b = {
        let mut obj = batched.borrow_mut();
        obj.cast_shadow = true;
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let _box_a = bm.add_geometry(&translated_box(32.0, 32.0, 5.0, 20.0, 20.0, 2.0));
        let box_b = bm.add_geometry(&translated_box(532.0, 32.0, 5.0, 20.0, 20.0, 2.0));
        let id = bm.add_instance(box_b);
        bm.set_matrix_at(id, &Matrix4::identity());
        id
    };
    scene.add(&batched);

    let mut camera = OrthographicCamera::new(0.0, 64.0, 64.0, 0.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    renderer.compile(&scene, &mut camera);
    assert!(
        batched
            .borrow()
            .payload
            .batched_mesh()
            .unwrap()
            .sub_draws()
            .is_empty(),
        "compile() must not run BatchedMesh::on_before_render"
    );
    assert_eq!(renderer.info().render.calls, 0);

    // Frame 1 (still culled): zero programs/pipelines built, zero calls from
    // the BatchedMesh (only the receiver + sRGB output quad draw = 2 calls).
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    assert_eq!(renderer.info().render.calls, 2);

    // Frame 2 (first visible instance in both main and shadow passes): zero
    // new programs/pipelines built!
    {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let mut m = Matrix4::identity();
        m.make_translation(-500.0, 0.0, 0.0);
        bm.set_matrix_at(instance_b, &m);
    }
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    assert_eq!(
        renderer.info().render.calls,
        4,
        "1 shadow draw + 1 main draw for BatchedMesh + 1 main draw for receiver + 1 output quad"
    );
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let centre = centre_rgb(w, h, &pixels);
    assert!(
        centre[0] > 180 && centre[1] < 80,
        "first visible instance should draw red at centre, got {centre:?}"
    );
}

/// Issue #71: the added geometry sits outside the camera, and its instance's
/// matrix brings it into view. The batch must be culled by its instances'
/// bounds, so it draws, and `compile()` warms its pipeline.
#[test]
fn instance_translated_into_view_is_compiled_and_drawn() {
    let _gpu = gpu();
    let mut renderer = new_renderer(64.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x0000ff));
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0xff2020);
    let batched = BatchedMesh::new(1, 4, 6, mat);
    let instance = {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        let geometry = bm.add_geometry(&xy_quad(500.0, 0.0, 564.0, 64.0));
        let id = bm.add_instance(geometry);
        let mut m = Matrix4::identity();
        m.make_translation(-500.0, 0.0, 0.0);
        bm.set_matrix_at(id, &m);
        id
    };
    scene.add(&batched);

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

    // Out of view with a recomputed sphere: the whole batch is culled.
    {
        let mut obj = batched.borrow_mut();
        let bm = obj.payload.batched_mesh_mut().unwrap();
        bm.set_matrix_at(instance, &Matrix4::identity());
        bm.compute_bounding_sphere();
        // Only the object-level cull can drop the draw now.
        bm.per_object_frustum_culled = false;
    }
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().render.calls, 0);
}
