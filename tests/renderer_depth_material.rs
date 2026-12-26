//! GPU readback test for [`MeshBasicNodeMaterial::depth`].
//!
//! Covers `three-rs`'s only supported depth mode: forward `[0, 1]` WebGPU depth
//! (`CoordinateSystem::WebGpu`; reversed and logarithmic depth are unsupported).
//!
//! Tolerances:
//! - `HalfFloat` (`rgba16float`) target: `2e-3` per channel — binary16 has 10
//!   mantissa bits (half-ulp `2^-11 ≈ 4.9e-4` on `[0.5, 1.0]`), plus `f32`
//!   matrix upload and rasteriser depth interpolation.
//! - `Rgba8Unorm` target / canvas: `±1` LSB (`1 / 255`) for 8-bit quantisation
//!   and sRGB OETF rounding.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions in a binary concurrently.

use std::rc::Rc;

use three_rs::cameras::RenderCamera;
use three_rs::geometries::plane_geometry;
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    AmbientLight, Color, DirectionalLight, Fog, InstancedMesh, Matrix4, Mesh,
    MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, PerspectiveCamera, PointLight, Renderer,
    RendererParameters, Scene, SceneFog, Texture, TextureType,
};

const W: u32 = 32;
const H: u32 = 32;
const HALF_FLOAT_TOL: f32 = 2e-3;
const U8_TOL: i32 = 1;

fn perspective_camera() -> PerspectiveCamera {
    let mut c = PerspectiveCamera::new(60.0, 1.0, 1.0, 10.0);
    c.node.borrow_mut().position.set(0.0, 0.0, 0.0);
    c.update_matrix_world();
    c
}

fn ortho_camera() -> OrthographicCamera {
    let mut c = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 1.0, 11.0);
    c.node.borrow_mut().position.set(0.0, 0.0, 0.0);
    c.update_matrix_world();
    c
}

/// Expected `1 - ndc_z` at `(0, 0, world_z)` computed from `proj * view`.
fn expected_shade(camera: &dyn RenderCamera, world_z: f64) -> f32 {
    let mut pv = Matrix4::identity();
    pv.multiply_matrices(&camera.projection_matrix(), &camera.matrix_world_inverse());
    let e = pv.elements;
    let ndc_z = (e[10] * world_z + e[14]) / (e[11] * world_z + e[15]);
    assert!(
        (0.0..=1.0).contains(&ndc_z),
        "z={world_z} outside [0, 1]: {ndc_z}"
    );
    let shade = (1.0 - ndc_z) as f32;
    assert!(
        (shade - ndc_z as f32).abs() > 0.1,
        "z={world_z} too close to 0.5 to catch inversion"
    );
    shade
}

fn srgb_oetf(linear: f64) -> f64 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

fn target(texture_type: TextureType) -> RenderTarget {
    let mut opts = RenderTargetOptions::default();
    opts.texture_type = texture_type;
    opts.depth_buffer = true;
    RenderTarget::new_with_options(W, H, opts).expect("colour target")
}

fn sample_f32(pixels: &[f32], x: u32, y: u32) -> [f32; 4] {
    let i = ((y * W + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn pixel_u8(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn assert_rgba_f32(actual: [f32; 4], expected: [f32; 4], label: &str) {
    for (ch, (a, e)) in actual.into_iter().zip(expected).enumerate() {
        assert!(
            (a - e).abs() <= HALF_FLOAT_TOL,
            "{label} ch {ch}: got {a:.6}, expected {e:.6} (tol {HALF_FLOAT_TOL}); {actual:?}"
        );
    }
}

fn assert_rgb_u8(actual: [u8; 4], expected: u8, label: &str) {
    for ch in 0..3 {
        let diff = (i32::from(actual[ch]) - i32::from(expected)).abs();
        assert!(
            diff <= U8_TOL,
            "{label} ch {ch}: got {}, expected {expected} (tol ±{U8_TOL}); {actual:?}",
            actual[ch]
        );
    }
}

fn quad_at(z: f64, size: f64, material: MeshBasicNodeMaterial) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(size, size, 1, 1)), material);
    mesh.borrow_mut().position.z = z;
    mesh
}

fn render_hf_center<'a, C: three_rs::renderer::IntoSceneCamera<'a>>(
    renderer: &mut Renderer,
    hf: &RenderTarget,
    scene: &Scene,
    camera: C,
) -> [f32; 4] {
    renderer.set_render_target(Some(hf.clone()));
    renderer.render(scene, camera);
    let (_, _, pixels) = renderer.read_target_pixels_rgba16f(hf).unwrap();
    renderer.set_render_target(None);
    sample_f32(&pixels, W / 2, H / 2)
}

#[test]
fn depth_material_matches_projection_and_stays_unlit() {
    let mut renderer = Renderer::new(RendererParameters::default()).expect("a Metal wgpu device");
    println!(
        "adapter: {} ({:?})",
        renderer.adapter_info().name,
        renderer.adapter_info().backend
    );
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);

    let hf = target(TextureType::HalfFloat);
    let u8_rt = target(TextureType::UnsignedByte);

    perspective_and_canvas(&mut renderer, &hf);
    orthographic(&mut renderer, &hf, &u8_rt);
    opacity_blending_and_alpha_map(&mut renderer, &hf);
    unlit_fog_free_and_override(&mut renderer, &hf);
    instanced_color_does_not_tint(&mut renderer, &hf);
    alpha_cutout(&mut renderer, &hf);
}

fn perspective_and_canvas(renderer: &mut Renderer, hf: &RenderTarget) {
    let mut cam = perspective_camera();
    let mut prev = f32::INFINITY;

    for z in [-1.25, -2.0, -5.0] {
        let s = expected_shade(&cam, z);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        scene.add(&quad_at(z, 20.0, MeshBasicNodeMaterial::depth()));

        let px = render_hf_center(renderer, hf, &scene, &mut cam);
        assert_rgba_f32(px, [s, s, s, 1.0], &format!("persp HalfFloat z={z}"));
        assert!(
            px[0] < prev,
            "must darken monotonically: {} vs {prev}",
            px[0]
        );
        prev = px[0];

        renderer.render(&scene, &mut cam);
        let (_, _, canvas) = renderer.read_canvas_pixels().unwrap();
        let srgb = (srgb_oetf(f64::from(s)) * 255.0).round() as u8;
        assert_rgb_u8(
            pixel_u8(&canvas, W / 2, H / 2),
            srgb,
            &format!("persp sRGB canvas z={z}"),
        );
    }
}

fn orthographic(renderer: &mut Renderer, hf: &RenderTarget, u8_rt: &RenderTarget) {
    let mut cam = ortho_camera();

    for z in [-3.0, -9.0] {
        let s = expected_shade(&cam, z);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        scene.add(&quad_at(z, 4.0, MeshBasicNodeMaterial::depth()));

        let px = render_hf_center(renderer, hf, &scene, &mut cam);
        assert_rgba_f32(px, [s, s, s, 1.0], &format!("ortho HalfFloat z={z}"));

        renderer.set_render_target(Some(u8_rt.clone()));
        renderer.render(&scene, &mut cam);
        let (_, _, pixels) = renderer.read_target_pixels(u8_rt).unwrap();
        renderer.set_render_target(None);
        assert_rgb_u8(
            pixel_u8(&pixels, W / 2, H / 2),
            (f64::from(s) * 255.0).round() as u8,
            &format!("ortho Rgba8Unorm z={z}"),
        );
    }
}

fn opacity_blending_and_alpha_map(renderer: &mut Renderer, hf: &RenderTarget) {
    let mut cam = ortho_camera();
    let z = -3.0;
    let s = expected_shade(&cam, z);
    let opacity = 0.4_f32;

    // Opaque material still writes `opacity` to alpha directly (matches WebGL).
    let mut opaque_mat = MeshBasicNodeMaterial::depth();
    opaque_mat.opacity = f64::from(opacity);
    let scene_opaque = Scene::new();
    scene_opaque.add(&quad_at(z, 4.0, opaque_mat));
    let px = render_hf_center(renderer, hf, &scene_opaque, &mut cam);
    assert_rgba_f32(px, [s, s, s, opacity], "opaque depth alpha = opacity");

    // Transparent over clear `(0, 0, 0, 0)` with a grey `alpha_map` (0.5):
    // `alpha_map` must NOT scale output alpha — only `opacity` reaches output.
    let grey = Texture::data_rgba8(1, 1, vec![128, 128, 128, 255]);
    grey.set_min_filter(MinFilter::Nearest);
    grey.set_mag_filter(TextureFilter::Nearest);
    let mut trans_mat = MeshBasicNodeMaterial::depth();
    trans_mat.transparent = true;
    trans_mat.opacity = f64::from(opacity);
    trans_mat.alpha_map = Some(grey);
    let scene_clear = Scene::new();
    scene_clear.add(&quad_at(z, 4.0, trans_mat.clone()));
    renderer.set_clear_color(Color::new(0.0, 0.0, 0.0), 0.0);
    let px = render_hf_center(renderer, hf, &scene_clear, &mut cam);
    let p = s * opacity;
    assert_rgba_f32(
        px,
        [p, p, p, opacity],
        "transparent depth with grey alpha_map over clear",
    );

    // Same transparent depth quad blended over an opaque red backdrop.
    let mut red = MeshBasicNodeMaterial::new();
    red.color = Color::new(1.0, 0.0, 0.0);
    let mut scene_blend = Scene::new();
    scene_blend.set_background(Color::from_hex(0x000000));
    scene_blend.add(&quad_at(-6.0, 4.0, red));
    scene_blend.add(&quad_at(z, 4.0, trans_mat));
    renderer.set_clear_color(Color::new(0.0, 0.0, 0.0), 1.0);
    let px = render_hf_center(renderer, hf, &scene_blend, &mut cam);
    assert_rgba_f32(
        px,
        [opacity * s + (1.0 - opacity), opacity * s, opacity * s, 1.0],
        "transparent depth blended over red backdrop",
    );
}

fn unlit_fog_free_and_override(renderer: &mut Renderer, hf: &RenderTarget) {
    let mut cam = perspective_camera();
    let z = -2.0;
    let s = expected_shade(&cam, z);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.fog = Some(SceneFog::Linear(Fog::new(
        Color::from_hex(0x0000ff),
        0.5,
        2.0,
    )));
    scene.add(&AmbientLight::new(Color::from_hex(0xff0000), 5.0));
    let dir = DirectionalLight::new(Color::from_hex(0x00ff00), 10.0);
    dir.borrow_mut().position.set(0.0, 0.0, 5.0);
    scene.add(&dir);
    let pt = PointLight::new(Color::from_hex(0x0000ff), 20.0, 0.0);
    scene.add(&pt);
    scene.add(&quad_at(z, 20.0, MeshBasicNodeMaterial::depth()));

    let px = render_hf_center(renderer, hf, &scene, &mut cam);
    assert_rgba_f32(px, [s, s, s, 1.0], "unlit and fog-free");

    // `scene.override_material` overrides a lit standard material.
    let mut scene_ov = Scene::new();
    scene_ov.set_background(Color::from_hex(0x000000));
    scene_ov.override_material = Some(MeshBasicNodeMaterial::depth());
    scene_ov.add(&AmbientLight::new(Color::from_hex(0xff0000), 4.0));
    scene_ov.add(&quad_at(
        z,
        20.0,
        MeshBasicNodeMaterial::standard(Color::from_hex(0xff0000), 0.5, 0.0),
    ));
    let px = render_hf_center(renderer, hf, &scene_ov, &mut cam);
    assert_rgba_f32(px, [s, s, s, 1.0], "override_material over lit standard");
}

fn instanced_color_does_not_tint(renderer: &mut Renderer, hf: &RenderTarget) {
    let mut cam = ortho_camera();
    let z = -3.0;
    let s = expected_shade(&cam, z);
    let mut m = Matrix4::identity();
    m.make_translation(0.0, 0.0, z);

    let make_instanced = |mat: MeshBasicNodeMaterial| {
        let obj = InstancedMesh::new(Rc::new(plane_geometry(4.0, 4.0, 1, 1)), mat, 1);
        {
            let mut o = obj.borrow_mut();
            let im = o.payload.instanced_mesh_mut().unwrap();
            im.set_matrix_at(0, &m);
            im.set_color_at(0, &Color::new(1.0, 0.0, 0.0));
        }
        obj
    };

    // Direct `depth()` on an InstancedMesh with red instance colour.
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&make_instanced(MeshBasicNodeMaterial::depth()));
    let px = render_hf_center(renderer, hf, &scene, &mut cam);
    assert_rgba_f32(px, [s, s, s, 1.0], "instanced mesh direct depth()");

    // Same InstancedMesh drawn through `scene.override_material`.
    let mut scene_ov = Scene::new();
    scene_ov.set_background(Color::from_hex(0x000000));
    scene_ov.override_material = Some(MeshBasicNodeMaterial::depth());
    scene_ov.add(&make_instanced(MeshBasicNodeMaterial::new()));
    let px = render_hf_center(renderer, hf, &scene_ov, &mut cam);
    assert_rgba_f32(px, [s, s, s, 1.0], "instanced mesh via override_material");
}

fn alpha_cutout(renderer: &mut Renderer, hf: &RenderTarget) {
    let mut cam = ortho_camera();
    let z = -3.0;
    let s = expected_shade(&cam, z);

    let alpha_tex = Texture::data_rgba8(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]);
    alpha_tex.set_min_filter(MinFilter::Nearest);
    alpha_tex.set_mag_filter(TextureFilter::Nearest);

    let mut mat = MeshBasicNodeMaterial::depth();
    mat.alpha_map = Some(alpha_tex);
    mat.alpha_test = 0.5;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&quad_at(z, 2.0, mat));

    renderer.set_render_target(Some(hf.clone()));
    renderer.render(&scene, &mut cam);
    let (_, _, pixels) = renderer.read_target_pixels_rgba16f(hf).unwrap();
    renderer.set_render_target(None);

    assert_rgba_f32(
        sample_f32(&pixels, W / 4, H / 2),
        [0.0, 0.0, 0.0, 1.0],
        "alpha_test discarded left half",
    );
    assert_rgba_f32(
        sample_f32(&pixels, 3 * W / 4, H / 2),
        [s, s, s, 1.0],
        "alpha_test kept right half",
    );
}
