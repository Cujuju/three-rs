//! GPU readback tests for shadows of materials with `position_node` and
//! `cast_shadow_position_node` (issue #46).
//!
//! Geometry shared across directional, spot, point, instanced and VSM tests:
//! - Receiver: white lit plane on `z = 0`, spanning `[-5, 5] x [-5, 5]`.
//! - Camera: `OrthographicCamera(-4, 4, 4, -4, 0.1, 20)` at `(0, 0, 10)` looking
//!   at the origin, so world `(x, 0, 0)` maps cleanly to the horizontal centre
//!   line of the image.
//! - Light at `(0, 5, 4)` shining toward `(0, 0, 0)`:
//!   - A directional light casts a caster at `(x_c, 2.5, 2)` onto `(x_c, 0, 0)`.
//!   - A spot or point light at `(0, 5, 4)` casts `(x_c, 2.5, 2)` onto
//!     `(2 * x_c, 0, 0)`.
//! - Because the caster sits at `y = 2.5` while its shadow lands on `y = 0`,
//!   the camera sees the receiver's shadow unobstructed.

use std::rc::Rc;
use std::sync::Mutex;

use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::materials::Side;
use three_rs::nodes::tsl::{float, instance_index, position_local, vec3, vec3_join};
use three_rs::nodes::tsl::{normal_local, position_geometry, to_varying};
use three_rs::objects::{BatchedMesh, InstancedMesh};
use three_rs::{
    Color, DirectionalLight, Matrix4, Mesh, MeshBasicNodeMaterial, OrthographicCamera, PointLight,
    Renderer, RendererParameters, Scene, SpotLight, Vector3,
};

const WIDTH: f64 = 128.0;
const HEIGHT: f64 = 128.0;
const HALF_EXTENT: f64 = 4.0;
const LIT_MIN: u8 = 150;
const SHADOW_MAX: u8 = 40;

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn make_renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH, HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer
}

fn make_camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(
        -HALF_EXTENT,
        HALF_EXTENT,
        HALF_EXTENT,
        -HALF_EXTENT,
        0.1,
        20.0,
    );
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.look_at(&Vector3::ZERO);
    camera
}

fn make_receiver() -> three_rs::ObjectRef {
    let mat = MeshBasicNodeMaterial::lambert(Color::new(1.0, 1.0, 1.0));
    let plane = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), mat);
    plane.borrow_mut().receive_shadow = true;
    plane
}

fn make_dir_light() -> three_rs::ObjectRef {
    let light = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 3.0);
    {
        let mut obj = light.borrow_mut();
        obj.position.set(0.0, 5.0, 4.0);
        obj.cast_shadow = true;
        if let Some(shadow) = obj.light_mut().unwrap().shadow.as_mut() {
            shadow.camera.set_bounds(-6.0, 6.0, 6.0, -6.0);
            shadow.camera.set_near(0.5);
            shadow.camera.set_far(20.0);
            shadow.map_size.set(512.0, 512.0);
            shadow.bias = -0.0005;
        }
    }
    light
}

fn make_point_light() -> three_rs::ObjectRef {
    let light = PointLight::new(Color::new(1.0, 1.0, 1.0), 80.0, 25.0);
    {
        let mut obj = light.borrow_mut();
        obj.position.set(0.0, 5.0, 4.0);
        obj.cast_shadow = true;
        if let Some(shadow) = obj.light_mut().unwrap().shadow.as_mut() {
            shadow.map_size.set(512.0, 512.0);
            shadow.bias = -0.0005;
        }
    }
    light
}

fn pixel_at(pixels: &[u8], x: f64, y: f64) -> [u8; 3] {
    let px = (((x + HALF_EXTENT) / (2.0 * HALF_EXTENT)) * WIDTH).floor() as usize;
    let py = (((HALF_EXTENT - y) / (2.0 * HALF_EXTENT)) * HEIGHT).floor() as usize;
    let i = (py * (WIDTH as usize) + px) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[track_caller]
fn assert_shadowed(pixels: &[u8], x: f64, y: f64, label: &str) {
    let px = pixel_at(pixels, x, y);
    assert!(
        px[0] <= SHADOW_MAX && px[1] <= SHADOW_MAX && px[2] <= SHADOW_MAX,
        "{label}: expected shadowed pixel <= {SHADOW_MAX} at ({x}, {y}), got {px:?}"
    );
}

#[track_caller]
fn assert_lit(pixels: &[u8], x: f64, y: f64, label: &str) {
    let px = pixel_at(pixels, x, y);
    assert!(
        px[0] >= LIT_MIN && px[1] >= LIT_MIN && px[2] >= LIT_MIN,
        "{label}: expected lit pixel >= {LIT_MIN} at ({x}, {y}), got {px:?}"
    );
}

fn render_pixels(
    renderer: &mut Renderer,
    scene: &Scene,
    camera: &mut OrthographicCamera,
) -> Vec<u8> {
    renderer.render(scene, camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w, h), (WIDTH as u32, HEIGHT as u32));
    pixels
}

/// Directional light + `position_node`: box at `x = -2` shifted by `+4` in
/// local space casts its shadow at `x = +2`, not `x = -2`.
#[test]
fn directional_position_node_casts_deformed_shadow() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    scene.add(&make_dir_light());
    scene.add(&make_receiver());

    let mut mat = MeshBasicNodeMaterial::new();
    mat.position_node = Some(position_local().add(vec3(4.0, 0.0, 0.0)));
    let caster = Mesh::new(Rc::new(box_geometry(1.2, 1.2, 0.4, 1, 1, 1)), mat);
    {
        let mut obj = caster.borrow_mut();
        obj.position.set(-2.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&caster);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_shadowed(
        &pixels,
        2.0,
        0.0,
        "directional position_node deformed shadow",
    );
    assert_lit(
        &pixels,
        -2.0,
        0.0,
        "directional position_node undeformed spot",
    );
}

/// Two casters with distinct `position_node`s in the same shadow pass cast
/// independent shadows, and mutating `position_node` + `set_needs_update()`
/// rebuilds the shadow program and moves the shadow. (The unit test in
/// `src/materials/node_material.rs` directly asserts distinct `cache_key`s.)
#[test]
fn multiple_position_nodes_and_version_bump_update_shadow() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    scene.add(&make_dir_light());
    scene.add(&make_receiver());

    let geom = Rc::new(box_geometry(1.2, 1.2, 0.4, 1, 1, 1));
    let mut mat_left = MeshBasicNodeMaterial::new();
    mat_left.position_node = Some(position_local().add(vec3(-2.0, 0.0, 0.0)));
    let left = Mesh::new(geom.clone(), mat_left);
    {
        let mut obj = left.borrow_mut();
        obj.position.set(0.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&left);

    let mut mat_right = MeshBasicNodeMaterial::new();
    mat_right.position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)));
    let right = Mesh::new(geom, mat_right);
    {
        let mut obj = right.borrow_mut();
        obj.position.set(0.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&right);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_shadowed(&pixels, -2.0, 0.0, "two casters: left shadow");
    assert_shadowed(&pixels, 2.0, 0.0, "two casters: right shadow");
    assert_lit(&pixels, 0.0, 0.0, "two casters: undeformed origin lit");

    {
        let mut obj = left.borrow_mut();
        let mat = obj.mesh_mut().unwrap().material.as_mut().unwrap();
        mat.position_node = Some(position_local());
        mat.set_needs_update();
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_lit(&pixels, -2.0, 0.0, "after edit: old -2 spot is lit");
    assert_shadowed(&pixels, 0.0, 0.0, "after edit: new 0 spot is shadowed");
    assert_shadowed(&pixels, 2.0, 0.0, "after edit: right shadow stays at +2");
}

/// Spot light + `position_node`: ray from (0, 5, 4) through (x, 2.5, 2) hits
/// z = 0 at (2 * x, 0). Box at x = -1 shifted by +2 lands at x = +2.
#[test]
fn spot_position_node_casts_deformed_shadow() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    let light = SpotLight::new(Color::new(1.0, 1.0, 1.0), 60.0);
    {
        let mut obj = light.borrow_mut();
        obj.position.set(0.0, 5.0, 4.0);
        obj.cast_shadow = true;
        let spot = obj.light_mut().unwrap();
        spot.distance = 25.0;
        spot.angle = std::f64::consts::FRAC_PI_3;
        spot.penumbra = 0.0;
        spot.decay = 1.0;
        if let Some(shadow) = spot.shadow.as_mut() {
            shadow.map_size.set(512.0, 512.0);
            shadow.bias = -0.0005;
        }
    }
    scene.add(&light);
    scene.add(&make_receiver());

    let mut mat = MeshBasicNodeMaterial::new();
    mat.position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)));
    let caster = Mesh::new(Rc::new(box_geometry(0.9, 0.9, 0.4, 1, 1, 1)), mat);
    {
        let mut obj = caster.borrow_mut();
        obj.position.set(-1.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&caster);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_shadowed(&pixels, 2.0, 0.0, "spot position_node deformed shadow");
    assert_lit(&pixels, -2.0, 0.0, "spot position_node undeformed spot");
}

/// Point light + `position_node` through the 6-face cube shadow pass.
#[test]
fn point_position_node_casts_deformed_shadow() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    scene.add(&make_point_light());
    scene.add(&make_receiver());

    let mut mat = MeshBasicNodeMaterial::new();
    mat.position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)));
    let caster = Mesh::new(Rc::new(box_geometry(0.9, 0.9, 0.4, 1, 1, 1)), mat);
    {
        let mut obj = caster.borrow_mut();
        obj.position.set(-1.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&caster);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_shadowed(&pixels, 2.0, 0.0, "point position_node deformed shadow");
    assert_lit(&pixels, -2.0, 0.0, "point position_node undeformed spot");
}

/// `InstancedMesh` + `position_node`: instances at x = -2 and x = 0, each
/// shifted in local space by +1.5 -> shadows at x = -0.5 and x = +1.5.
#[test]
fn instanced_mesh_position_node_casts_deformed_shadows() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    scene.add(&make_dir_light());
    scene.add(&make_receiver());

    let mut mat = MeshBasicNodeMaterial::new();
    mat.position_node = Some(position_local().add(vec3(1.5, 0.0, 0.0)));
    let instanced = InstancedMesh::new(Rc::new(box_geometry(1.0, 1.0, 0.4, 1, 1, 1)), mat, 2);
    {
        let mut obj = instanced.borrow_mut();
        obj.cast_shadow = true;
        obj.frustum_culled = false;
        let im = obj.payload.instanced_mesh_mut().unwrap();
        let mut m0 = Matrix4::identity();
        m0.make_translation(-2.0, 2.5, 2.0);
        im.set_matrix_at(0, &m0);
        let mut m1 = Matrix4::identity();
        m1.make_translation(0.0, 2.5, 2.0);
        im.set_matrix_at(1, &m1);
    }
    scene.add(&instanced);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_shadowed(&pixels, -0.5, 0.0, "instanced instance 0 deformed shadow");
    assert_shadowed(&pixels, 1.5, 0.0, "instanced instance 1 deformed shadow");
    assert_lit(&pixels, -2.0, 0.0, "instanced instance 0 undeformed spot");
}

/// A 30° Y rotation gives the plane normal an X component of 1/2.
/// Scaling X changes the plane width but must not scale the two-unit offset.
#[test]
fn position_node_sees_transformed_positions_and_normals() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();
    let mut matrix = Matrix4::identity();
    matrix.make_rotation_y(std::f64::consts::FRAC_PI_6);
    matrix.scale(&Vector3::new(1.5, 1.0, 1.0));
    matrix.set_position(-1.0, 2.5, 2.0);

    for batched in [false, true] {
        for absolute in [false, true] {
            let scene = Scene::new();
            scene.add(&make_dir_light());
            scene.add(&make_receiver());
            let mut mat = MeshBasicNodeMaterial::new();
            mat.side = Side::Double;
            mat.position_node = Some(if absolute {
                // The transformed normal places the centre at x = 2 independently of the instance translation.
                let x = normal_local().x().mul(4.0);
                position_geometry().add(vec3_join(vec![x, float(2.5), float(2.0)]))
            } else {
                position_local().add(vec3(2.0, 0.0, 0.0))
            });
            mat.fragment_node = Some(to_varying(Some("casterNormal"), normal_local()));
            let plane = plane_geometry(1.0, 1.0, 1, 1);
            let caster = if batched {
                let mesh = BatchedMesh::new(1, 4, 6, mat);
                {
                    let mut object = mesh.borrow_mut();
                    let batch = object.payload.batched_mesh_mut().unwrap();
                    let geometry = batch.add_geometry(&plane);
                    let instance = batch.add_instance(geometry);
                    batch.set_matrix_at(instance, &matrix);
                }
                mesh
            } else {
                let mesh = InstancedMesh::new(Rc::new(plane), mat, 1);
                mesh.borrow_mut().set_matrix_at(0, &matrix);
                mesh
            };
            caster.borrow_mut().cast_shadow = true;
            scene.add(&caster);
            let pixels = render_pixels(&mut renderer, &scene, &mut camera);
            let x = if absolute { 2.0 } else { 1.0 };
            let label = format!("batched={batched}, absolute={absolute}");
            let [red, green, blue] = pixel_at(&pixels, x, 2.5);
            // Normal (0.5, 0, sqrt(3)/2) in linear or sRGB output.
            assert!(
                red > SHADOW_MAX && red < blue && green <= SHADOW_MAX && blue >= LIT_MIN,
                "{label}: expected transformed normal, got {red}, {green}, {blue}"
            );
            assert_shadowed(&pixels, x, 0.0, &label);
            assert_lit(&pixels, -1.0, 0.0, &label);
        }
    }
}

/// Plain `Mesh` with `geometry.instance_count = Some(2)` and a per-instance
/// `position_node` driven by `instance_index()`: both instances must cast
/// shadows in directional and point shadow passes, not just instance 0.
#[test]
fn instanced_buffer_geometry_position_node_casts_all_instances() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    // Instance 0 shifts to x = -1.0, instance 1 shifts to x = +1.0.
    let offset_x = instance_index().to_float().mul(float(2.0)).sub(float(1.0));
    let pos_node = position_local().add(vec3_join(vec![offset_x, float(0.0), float(0.0)]));

    for use_point in [false, true] {
        let scene = Scene::new();
        if use_point {
            scene.add(&make_point_light());
        } else {
            scene.add(&make_dir_light());
        }
        scene.add(&make_receiver());

        let mut geom = box_geometry(0.8, 0.8, 0.4, 1, 1, 1);
        geom.instance_count = Some(2);
        let mut mat = MeshBasicNodeMaterial::new();
        mat.position_node = Some(pos_node.clone());
        let mesh = Mesh::new(Rc::new(geom), mat);
        {
            let mut obj = mesh.borrow_mut();
            obj.position.set(0.0, 2.5, 2.0);
            obj.cast_shadow = true;
            obj.frustum_culled = false;
        }
        scene.add(&mesh);

        let pixels = render_pixels(&mut renderer, &scene, &mut camera);
        let sx = if use_point { 2.0 } else { 1.0 };
        let kind = if use_point { "point" } else { "directional" };
        assert_shadowed(&pixels, -sx, 0.0, &format!("{kind} instanced geo inst 0"));
        assert_shadowed(&pixels, sx, 0.0, &format!("{kind} instanced geo inst 1"));
        assert_lit(&pixels, 0.0, 0.0, &format!("{kind} instanced geo origin"));
    }
}

/// A 2000-instance `InstancedMesh` (whose `instanceMatrix` exceeds the 64 KiB
/// uniform buffer limit and must take the instanced vertex attribute path) with
/// a smaller draw count (`geometry.instance_count = Some(100)` or
/// `InstancedMesh.count = 100`) must not panic in directional or point shadow
/// passes, and must cast shadows from its active instances.
#[test]
fn large_instanced_mesh_with_small_draw_count_casts_shadow() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    for (label, use_geo_count, use_point) in [
        ("dir geo.instance_count=100", true, false),
        ("dir mesh.count=100", false, false),
        ("point geo.instance_count=100", true, true),
        ("point mesh.count=100", false, true),
    ] {
        let scene = Scene::new();
        if use_point {
            scene.add(&make_point_light());
        } else {
            scene.add(&make_dir_light());
        }
        scene.add(&make_receiver());

        let mut geom = box_geometry(0.9, 0.9, 0.4, 1, 1, 1);
        if use_geo_count {
            geom.instance_count = Some(100);
        }
        let mut mat = MeshBasicNodeMaterial::new();
        mat.position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)));
        let instanced = InstancedMesh::new(Rc::new(geom), mat, 2000);
        {
            let mut obj = instanced.borrow_mut();
            obj.cast_shadow = true;
            obj.frustum_culled = false;
            let im = obj.payload.instanced_mesh_mut().unwrap();
            if !use_geo_count {
                im.count = 100;
            }
            // Place instance 0 at (-1, 2.5, 2) -> shifted by +2 -> (+1, 2.5, 2).
            // Hide instances 1..100 out of view behind the camera.
            let mut m0 = Matrix4::identity();
            m0.make_translation(-1.0, 2.5, 2.0);
            im.set_matrix_at(0, &m0);
            let mut hidden = Matrix4::identity();
            hidden.make_translation(100.0, 100.0, 100.0);
            for i in 1..100 {
                im.set_matrix_at(i, &hidden);
            }
        }
        scene.add(&instanced);

        let pixels = render_pixels(&mut renderer, &scene, &mut camera);
        let sx = if use_point { 2.0 } else { 1.0 };
        assert_shadowed(&pixels, sx, 0.0, label);
        assert_lit(&pixels, -sx, 0.0, label);
    }
}

/// VSM (`ShadowMapType::Vsm`) + `position_node`, and toggling the same material
/// between `Pcf` and `Vsm` (which flips `shadow_material.side` and exercises
/// the side-split shadow cache key variant).
#[test]
fn vsm_and_pcf_toggle_position_node_shadow() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    let light = make_dir_light();
    {
        let mut obj = light.borrow_mut();
        if let Some(shadow) = obj.light_mut().unwrap().shadow.as_mut() {
            shadow.radius = 2.0;
            shadow.blur_samples = 4;
            shadow.bias = -0.0005;
        }
    }
    scene.add(&light);
    scene.add(&make_receiver());

    let mut mat = MeshBasicNodeMaterial::new();
    mat.position_node = Some(position_local().add(vec3(4.0, 0.0, 0.0)));
    let caster = Mesh::new(Rc::new(box_geometry(1.4, 1.4, 0.4, 1, 1, 1)), mat);
    {
        let mut obj = caster.borrow_mut();
        obj.position.set(-2.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&caster);

    for (step, shadow_type) in [
        ShadowMapType::Pcf,
        ShadowMapType::Vsm,
        ShadowMapType::Pcf,
        ShadowMapType::Vsm,
    ]
    .into_iter()
    .enumerate()
    {
        renderer.shadow_map_type = shadow_type;
        let pixels = render_pixels(&mut renderer, &scene, &mut camera);
        assert_shadowed(
            &pixels,
            2.0,
            0.0,
            &format!("step {step} ({shadow_type:?}): deformed shadow"),
        );
        assert_lit(
            &pixels,
            -2.0,
            0.0,
            &format!("step {step} ({shadow_type:?}): undeformed spot"),
        );
        if step >= 2 {
            assert_eq!(
                renderer.info().build.programs_compiled,
                0,
                "step {step} ({shadow_type:?}): both PCF and VSM shadow variants should stay cached"
            );
        }
    }
}

/// `cast_shadow_position_node` takes precedence over `position_node`, works
/// when `position_node` is `None`, and updates after `set_needs_update()`.
#[test]
fn cast_shadow_position_node_precedence_and_update() {
    let _gpu = gpu();
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let scene = Scene::new();
    scene.add(&make_dir_light());
    scene.add(&make_receiver());

    // `position_node` shifts the visible mesh to `x = -2` (at y = 2.5),
    // while `cast_shadow_position_node` shifts the shadow to `x = +2` (at y = 0).
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::new(1.0, 0.0, 0.0);
    mat.position_node = Some(position_local().add(vec3(-2.0, 0.0, 0.0)));
    mat.cast_shadow_position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)));
    let caster = Mesh::new(Rc::new(box_geometry(1.2, 1.2, 0.4, 1, 1, 1)), mat);
    {
        let mut obj = caster.borrow_mut();
        obj.position.set(0.0, 2.5, 2.0);
        obj.cast_shadow = true;
        obj.frustum_culled = false;
    }
    scene.add(&caster);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    let at_main = pixel_at(&pixels, -2.0, 2.5);
    assert!(
        at_main[0] > 200 && at_main[1] < 40,
        "visible caster should be red at (-2, 2.5), got {at_main:?}"
    );
    assert_shadowed(&pixels, 2.0, 0.0, "cast_shadow_position_node shadow");
    assert_lit(
        &pixels,
        -2.0,
        0.0,
        "position_node spot must not be shadowed",
    );
    assert_lit(&pixels, 0.0, 0.0, "undeformed origin must not be shadowed");

    // Clear `position_node`, move `cast_shadow_position_node` to `-2`, bump version.
    {
        let mut obj = caster.borrow_mut();
        let mat = obj.mesh_mut().unwrap().material.as_mut().unwrap();
        mat.position_node = None;
        mat.cast_shadow_position_node = Some(position_local().add(vec3(-2.0, 0.0, 0.0)));
        mat.set_needs_update();
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_shadowed(&pixels, -2.0, 0.0, "cast_shadow_position_node alone at -2");
    assert_lit(&pixels, 2.0, 0.0, "previous +2 shadow spot now lit");
    assert_lit(&pixels, 0.0, 0.0, "undeformed origin stays lit");
}
