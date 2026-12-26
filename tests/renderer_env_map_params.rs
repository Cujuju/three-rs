//! Per-material `env_map_intensity` and `env_map_rotation` (`MaterialProperties.js`'
//! `materialEnvIntensity` and `materialEnvRotation`):
//!
//! - `env_map_intensity` scales a PBR material's own `pmrem_env` radiance and
//!   irradiance (0, 1, 2) as an object uniform, rebuilding no program or pipeline.
//! - `env_map_rotation` rotates a material's own `pmrem_env` (`Standard`/`Physical`)
//!   or `env_map` (`Basic`) using `makeRotationFromEuler( rot ).transpose()` ahead of
//!   `CubeTextureNode`'s `-x` handedness flip, rebuilding no program or pipeline.
//! - When a material has its own env map, `scene.environment_intensity` and
//!   `scene.environment_rotation` do not leak into it.
//! - When a PBR material has no `pmrem_env` and reads `scene.environment`, three.js
//!   selects `scene.environment_intensity` and `scene.environment_rotation`, ignoring
//!   the material's own `env_map_intensity` and `env_map_rotation`.
//! - `Background.material` is unaffected by `scene.environment_rotation`.
//! - A `QuadMesh` material uses its own `env_map_rotation`.

use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;
use std::sync::Mutex;

use three_rs::geometries::plane_geometry;
use three_rs::math::{Color, Euler};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::vec3;
use three_rs::textures::{CubeTexture, Image};
use three_rs::{
    Background, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, OrthographicCamera,
    QuadMesh, Renderer, RendererParameters, Scene, ToneMapping,
};

const W: u32 = 32;
const H: u32 = 32;

/// One adapter/device at a time so multi-threaded `cargo test` does not contend
/// for the GPU.
static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer.tone_mapping = ToneMapping::None;
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();
    camera
}

fn solid_face(size: u32, rgba: [u8; 4]) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for _ in 0..(size * size) {
        data.extend_from_slice(&rgba);
    }
    Image::rgba8(size, size, data)
}

/// Six-face cube texture at mid-low linear intensity (`64 / 255 ≈ 0.251`) so
/// `env_map_intensity = 2.0` stays below 1.0 without clipping.
///
/// Cube face indices `[+X, -X, +Y, -Y, +Z, -Z]`. Because WebGPU cube sampling
/// negates `x` (`vec3( -dir.x, dir.yz )`):
/// - world `( 0,  0, +1)` samples face 4 (`+Z`, blue)
/// - world `(-1,  0,  0)` samples face 0 (`+X`, red)
/// - world `(+1,  0,  0)` samples face 1 (`-X`, green)
/// - world `( 0, +1,  0)` samples face 2 (`+Y`, cyan)
/// - world `( 0, -1,  0)` samples face 3 (`-Y`, magenta)
/// - world `( 0,  0, -1)` samples face 5 (`-Z`, yellow)
fn directional_cube() -> CubeTexture {
    const C: u8 = 64;
    CubeTexture::new(vec![
        solid_face(16, [C, 0, 0, 255]), // +X cube -> world -X (red)
        solid_face(16, [0, C, 0, 255]), // -X cube -> world +X (green)
        solid_face(16, [0, C, C, 255]), // +Y cube -> world +Y (cyan)
        solid_face(16, [C, 0, C, 255]), // -Y cube -> world -Y (magenta)
        solid_face(16, [0, 0, C, 255]), // +Z cube -> world +Z (blue)
        solid_face(16, [C, C, 0, 255]), // -Z cube -> world -Z (yellow)
    ])
}

/// Uniform-colour cube texture for distinguishing `scene.environment` from the
/// material's own `pmrem_env`.
fn solid_cube(rgba: [u8; 4]) -> CubeTexture {
    CubeTexture::new((0..6).map(|_| solid_face(16, rgba)).collect())
}

fn center_rgb(renderer: &mut Renderer) -> [u8; 3] {
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let i = ((h as usize / 2) * w as usize + w as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn linear_to_srgb_u8(linear: f64) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let srgb = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round() as u8
}

#[track_caller]
fn assert_rgb_near(got: [u8; 3], want: [u8; 3], tol: u8, label: &str) {
    for c in 0..3 {
        assert!(
            got[c].abs_diff(want[c]) <= tol,
            "{label}: got {got:?}, want {want:?} (tol {tol})"
        );
    }
}

#[track_caller]
fn assert_no_rebuild(renderer: &Renderer, label: &str) {
    let build = &renderer.info().build;
    assert_eq!(
        (build.programs_compiled, build.pipelines_built),
        (0, 0),
        "{label}: expected uniform-only update, got {build:?}"
    );
}

#[test]
fn standard_material_env_map_intensity_and_rotation_are_uniforms_and_isolated_from_scene() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut camera = camera();

    let mut material_env = PmremEnvironment::new(&directional_cube());
    material_env.update(&mut renderer).unwrap();

    let mut scene_env = PmremEnvironment::new(&solid_cube([64, 0, 64, 255]));
    scene_env.update(&mut renderer).unwrap();

    // Smooth metallic front-facing quad: reflection vector is (0, 0, +1),
    // diffuse contribution is 0, Fresnel F0 = 1 -> output is radiance * intensity.
    let mut mat = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 0.0, 1.0);
    mat.pmrem_env = Some(material_env.handle());
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&mesh);

    let base_linear = 64.0 / 255.0;
    let s1 = linear_to_srgb_u8(base_linear);
    let s2 = linear_to_srgb_u8(base_linear * 2.0);
    const TOL: u8 = 4;

    // Warm render: intensity 1, identity rotation -> +Z face (blue).
    renderer.render(&scene, &mut camera);
    let p1 = center_rgb(&mut renderer);
    assert_rgb_near(p1, [0, 0, s1], TOL, "intensity 1, identity rotation");

    // Intensity 0 -> black, no rebuild.
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_intensity = 0.0;
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "intensity -> 0");
    assert_eq!(center_rgb(&mut renderer), [0, 0, 0], "intensity 0 is black");

    // Intensity 2 -> twice linear brightness, no rebuild.
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_intensity = 2.0;
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "intensity -> 2");
    let p2 = center_rgb(&mut renderer);
    assert_rgb_near(p2, [0, 0, s2], TOL, "intensity 2");
    assert!(
        p2[2] > p1[2] + 30,
        "intensity 2 ({p2:?}) > intensity 1 ({p1:?})"
    );

    // Restore intensity 1 and rotate +90° around Y:
    // R_y(+pi/2)^T * (0, 0, +1) = (-1, 0, 0) -> world -X -> red (face 0).
    {
        let mut obj = mesh.borrow_mut();
        let m = obj.payload.material_mut().unwrap();
        m.env_map_intensity = 1.0;
        m.env_map_rotation = Euler::new(0.0, FRAC_PI_2, 0.0);
    }
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "rotation -> +pi/2 Y");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [s1, 0, 0],
        TOL,
        "rotation +pi/2 Y samples world -X (red)",
    );

    // Rotate -90° around Y:
    // R_y(-pi/2)^T * (0, 0, +1) = (+1, 0, 0) -> world +X -> green (face 1).
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_rotation = Euler::new(0.0, -FRAC_PI_2, 0.0);
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "rotation -> -pi/2 Y");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [0, s1, 0],
        TOL,
        "rotation -pi/2 Y samples world +X (green)",
    );

    // Rotate +90° around X:
    // R_x(+pi/2)^T * (0, 0, +1) = (0, +1, 0) -> world +Y -> cyan (face 2).
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_rotation = Euler::new(FRAC_PI_2, 0.0, 0.0);
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "rotation -> +pi/2 X");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [0, s1, s1],
        TOL,
        "rotation +pi/2 X samples world +Y (cyan)",
    );

    // Scene environment values must NOT leak into a material with its own pmrem_env.
    scene.environment = Some(scene_env.handle());
    scene.environment_intensity = 0.0;
    scene.environment_rotation = Euler::new(0.0, PI, 0.0);
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_rotation = Euler::new(0.0, FRAC_PI_2, 0.0);
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "scene env added while material owns pmrem_env");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [s1, 0, 0],
        TOL,
        "scene.environment_intensity=0 and environment_rotation=pi do not leak",
    );

    scene.environment_intensity = 5.0;
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "scene env intensity changed");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [s1, 0, 0],
        TOL,
        "scene.environment_intensity=5 does not leak",
    );
}

#[test]
fn scene_environment_wins_when_material_has_no_own_env_map() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut camera = camera();

    let mut scene_env = PmremEnvironment::new(&directional_cube());
    scene_env.update(&mut renderer).unwrap();

    // Material has NO pmrem_env, but sets non-default env_map_intensity and
    // env_map_rotation. Three.js (`MaterialProperties.js`) ignores them when
    // `material.envMap === null` and reads `scene.environmentIntensity` /
    // `scene.environmentRotation` instead.
    let mut mat = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 0.0, 1.0);
    mat.env_map_intensity = 0.0;
    mat.env_map_rotation = Euler::new(0.0, PI, 0.0);
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.environment = Some(scene_env.handle());
    scene.environment_intensity = 1.0;
    scene.environment_rotation = Euler::new(0.0, FRAC_PI_2, 0.0);
    scene.add(&mesh);

    let s1 = linear_to_srgb_u8(64.0 / 255.0);
    const TOL: u8 = 4;

    renderer.render(&scene, &mut camera);
    assert_rgb_near(
        center_rgb(&mut renderer),
        [s1, 0, 0],
        TOL,
        "scene environment intensity and rotation apply when pmrem_env is None",
    );

    // Changing scene.environment_intensity and scene.environment_rotation updates
    // the uniform without rebuilding pipelines.
    scene.environment_intensity = 2.0;
    scene.environment_rotation = Euler::new(0.0, -FRAC_PI_2, 0.0);
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "scene env uniform update");
    let s2 = linear_to_srgb_u8(128.0 / 255.0);
    assert_rgb_near(
        center_rgb(&mut renderer),
        [0, s2, 0],
        TOL,
        "scene environment updated to intensity 2, -pi/2 Y (green)",
    );

    // Background skybox (`Background.material` is a bare `NodeMaterial` in three)
    // must NOT be rotated by `scene.environment_rotation`.
    scene.remove(&mesh);
    scene.background = Some(Background::Pmrem(scene_env.handle()));
    scene.environment_rotation = Euler::new(0.0, FRAC_PI_2, 0.0);
    renderer.render(&scene, &mut camera);
    // Camera looks down -Z, so the skybox direction at screen center is (0, 0, -1)
    // -> face 5 (-Z, yellow), NOT rotated by scene.environment_rotation.
    assert_rgb_near(
        center_rgb(&mut renderer),
        [s1, s1, 0],
        TOL,
        "skybox background is unaffected by scene.environment_rotation",
    );
}

#[test]
fn basic_material_env_map_rotation_uses_shared_uniform_without_rebuild() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut camera = camera();

    let cube = directional_cube();
    let mut scene_env = PmremEnvironment::new(&solid_cube([64, 0, 64, 255]));
    scene_env.update(&mut renderer).unwrap();

    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::new(1.0, 1.0, 1.0);
    mat.env_map = Some(cube);
    mat.reflectivity = 1.0;
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.environment = Some(scene_env.handle());
    scene.environment_rotation = Euler::new(0.0, PI, 0.0);
    scene.add(&mesh);

    let s1 = linear_to_srgb_u8(64.0 / 255.0);
    const TOL: u8 = 4;

    // Identity env_map_rotation -> +Z face (blue); scene.environment_rotation does not leak.
    renderer.render(&scene, &mut camera);
    assert_rgb_near(
        center_rgb(&mut renderer),
        [0, 0, s1],
        TOL,
        "basic env_map identity rotation (scene rotation isolated)",
    );

    // +90° Y -> world -X -> red, no rebuild.
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_rotation = Euler::new(0.0, FRAC_PI_2, 0.0);
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "basic env_map rotation -> +pi/2 Y");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [s1, 0, 0],
        TOL,
        "basic env_map +pi/2 Y samples world -X (red)",
    );

    // -90° Y -> world +X -> green, no rebuild.
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .env_map_rotation = Euler::new(0.0, -FRAC_PI_2, 0.0);
    renderer.render(&scene, &mut camera);
    assert_no_rebuild(&renderer, "basic env_map rotation -> -pi/2 Y");
    assert_rgb_near(
        center_rgb(&mut renderer),
        [0, s1, 0],
        TOL,
        "basic env_map -pi/2 Y samples world +X (green)",
    );
}

#[test]
fn env_map_intensity_scales_the_irradiance_of_a_matte_surface() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut camera = camera();

    let mut env = PmremEnvironment::new(&solid_cube([64, 64, 64, 255]));
    env.update(&mut renderer).unwrap();

    // Rough dielectric: almost all of the light is `irradiance * diffuse`.
    let mut mat = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
    mat.pmrem_env = Some(env.handle());
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&mesh);

    // A white surface under a uniform environment reflects all of it.
    for intensity in [0.0, 1.0, 2.0] {
        mesh.borrow_mut()
            .payload
            .material_mut()
            .unwrap()
            .env_map_intensity = intensity;
        renderer.render(&scene, &mut camera);
        let want = linear_to_srgb_u8(64.0 / 255.0 * intensity);
        const TOL: u8 = 4;
        assert_rgb_near(
            center_rgb(&mut renderer),
            [want; 3],
            TOL,
            &format!("matte surface at intensity {intensity}"),
        );
    }
}

#[test]
fn quad_mesh_material_uses_its_own_env_map_rotation() {
    let _gpu = gpu();
    let mut renderer = renderer();

    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::new(1.0, 1.0, 1.0);
    mat.env_map = Some(directional_cube());
    mat.reflectivity = 1.0;
    // The quad's geometry has no normals, so the reflection needs one.
    mat.normal_node = Some(vec3(0.0, 0.0, 1.0));
    let mut quad = QuadMesh::new(mat);

    let mut face = |rotation: Euler| {
        quad.material.env_map_rotation = rotation;
        renderer.render_quad(&quad);
        center_rgb(&mut renderer)
    };
    let identity = face(Euler::default());
    let quarter_turn = face(Euler::new(0.0, FRAC_PI_2, 0.0));
    let opposite_turn = face(Euler::new(0.0, -FRAC_PI_2, 0.0));

    let s1 = linear_to_srgb_u8(64.0 / 255.0);
    const TOL: u8 = 4;
    assert_rgb_near(identity, [0, 0, s1], TOL, "quad, no rotation (blue)");
    assert_rgb_near(quarter_turn, [s1, 0, 0], TOL, "quad, +pi/2 Y (red)");
    assert_rgb_near(opposite_turn, [0, s1, 0], TOL, "quad, -pi/2 Y (green)");
}
