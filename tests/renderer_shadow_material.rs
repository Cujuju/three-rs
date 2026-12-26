//! GPU readback tests for `ShadowNodeMaterial` / `ShadowMaterial` (issue #18).
//!
//! Verifies rendered pixels across:
//! - default black, `transparent = true` shadow catcher under one directional
//!   light (lit pixels stay fully transparent; shadowed pixels get `color * opacity`);
//! - custom `color` and `opacity` values;
//! - multiple shadow-casting lights (single-light shadows, overlap, partial
//!   `shadow.intensity` multiplicative `shadowMask`, plus non-shadow and ambient
//!   lights);
//! - only lights that cast no shadow (fully transparent everywhere);
//! - `receive_shadow = false` (fully transparent everywhere, even when another
//!   mesh in the scene receives shadows from the same light);
//! - no lights at all (matches three.js' `setupOutgoingLight()` black at
//!   `opacity`);
//! - linear fog with `fog = true` (fogged shadow, lit area still transparent)
//!   and `fog = false`.
//!
//! One `#[test]`: each render builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::objects::Background;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Fog, Mesh, MeshBasicNodeMaterial, OrthographicCamera,
    PointLight, Renderer, RendererParameters, Scene, ShadowNodeMaterial, SpotLight, Vector3,
};

const WIDTH: f64 = 128.0;
const HEIGHT: f64 = 128.0;
const HALF_EXTENT: f64 = 4.0;
/// Maximum allowed per-channel sRGB quantization / rounding delta (out of 255).
const CHANNEL_TOLERANCE: i32 = 2;

/// Linear background colour used across all scenarios.
fn bg_color() -> Color {
    Color::new(0.6, 0.7, 0.8)
}

/// Convert a linear channel in `[0, 1]` to 8-bit sRGB (IEC 61966-2-1).
fn linear_to_srgb_u8(c: f64) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Expected sRGB pixel when a fragment `(rgb, alpha)` blends (`NormalBlending`)
/// over `bg_color()`.
fn expected_blend(rgb: Color, alpha: f64) -> [u8; 3] {
    let bg = bg_color();
    [
        linear_to_srgb_u8(rgb.r * alpha + bg.r * (1.0 - alpha)),
        linear_to_srgb_u8(rgb.g * alpha + bg.g * (1.0 - alpha)),
        linear_to_srgb_u8(rgb.b * alpha + bg.b * (1.0 - alpha)),
    ]
}

/// Sample the pixel at world `(x, y)` on the `z = 0` plane under the
/// orthographic `[-HALF_EXTENT, HALF_EXTENT]` camera.
fn pixel_at(pixels: &[u8], x: f64, y: f64) -> [u8; 3] {
    let px = (((x + HALF_EXTENT) / (2.0 * HALF_EXTENT)) * WIDTH).floor() as usize;
    let py = (((HALF_EXTENT - y) / (2.0 * HALF_EXTENT)) * HEIGHT).floor() as usize;
    let i = (py * (WIDTH as usize) + px) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[track_caller]
fn assert_rgb_near(actual: [u8; 3], expected: [u8; 3], label: &str) {
    for c in 0..3 {
        let diff = (actual[c] as i32 - expected[c] as i32).abs();
        assert!(
            diff <= CHANNEL_TOLERANCE,
            "{label}: actual={actual:?} expected={expected:?} (channel {c} diff {diff} > {CHANNEL_TOLERANCE})"
        );
    }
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

fn make_dir_light(
    x: f64,
    y: f64,
    z: f64,
    cast_shadow: bool,
    intensity: f64,
) -> three_rs::ObjectRef {
    let light = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 1.0);
    {
        let mut obj = light.borrow_mut();
        obj.position.set(x, y, z);
        obj.cast_shadow = cast_shadow;
        if let Some(shadow) = obj.light_mut().unwrap().shadow.as_mut() {
            shadow.camera.set_bounds(-6.0, 6.0, 6.0, -6.0);
            shadow.camera.set_near(0.5);
            shadow.camera.set_far(20.0);
            shadow.map_size.set(512.0, 512.0);
            shadow.intensity = intensity;
            shadow.bias = -0.0005;
        }
    }
    light
}

/// Add a caster box at `(x, 0, 2)` and a shadow-catcher plane at `z = 0`.
fn add_caster(scene: &mut Scene, x: f64) {
    let caster = Mesh::new(
        Rc::new(box_geometry(1.5, 1.5, 0.5, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    {
        let mut obj = caster.borrow_mut();
        obj.position.set(x, 0.0, 2.0);
        obj.cast_shadow = true;
    }
    scene.add(&caster);
}

fn add_catcher(scene: &mut Scene, material: ShadowNodeMaterial, receive_shadow: bool) {
    let plane = Mesh::new(Rc::new(plane_geometry(8.0, 8.0, 1, 1)), material);
    plane.borrow_mut().receive_shadow = receive_shadow;
    scene.add(&plane);
}

fn render_scene(
    renderer: &mut Renderer,
    scene: &Scene,
    camera: &mut OrthographicCamera,
) -> Vec<u8> {
    renderer.render(scene, camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w, h), (WIDTH as u32, HEIGHT as u32));
    pixels
}

#[test]
fn shadow_material_gpu_readback() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH, HEIGHT);
    renderer.shadow_map_enabled = true;

    let mut camera = make_camera();
    let bg_srgb = expected_blend(Color::new(0.0, 0.0, 0.0), 0.0);

    // Sample points on the z = 0 plane:
    // - (0.0, 2.5): always lit (well outside both box shadows)
    // - (-1.0, 0.0): shadowed by caster A from light A at (-5, 0, 4)
    // - (+1.0, 0.0): shadowed by caster B from light B at (+5, 0, 4)
    // - (0.0, 0.0): shadowed by BOTH caster A (light A) and caster B (light B)
    let lit_pt = (0.0, 2.5);
    let shadow_a_pt = (-1.0, 0.0);
    let shadow_b_pt = (1.0, 0.0);
    let overlap_pt = (0.0, 0.0);

    // 1. Defaults (black, transparent = true, opacity = 1.0) with one directional light.
    {
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        scene.add(&make_dir_light(-5.0, 0.0, 4.0, true, 1.0));
        add_caster(&mut scene, -3.0);
        add_catcher(&mut scene, ShadowNodeMaterial::shadow(), true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, lit_pt.0, lit_pt.1),
            bg_srgb,
            "default lit",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            expected_blend(Color::new(0.0, 0.0, 0.0), 1.0),
            "default shadowed",
        );
    }

    // 2. Custom colour and opacity.
    {
        let tint = Color::new(0.2, 0.4, 0.9);
        let opacity = 0.5;
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        scene.add(&make_dir_light(-5.0, 0.0, 4.0, true, 1.0));
        add_caster(&mut scene, -3.0);
        let mut mat = ShadowNodeMaterial::shadow();
        mat.color = tint;
        mat.opacity = opacity;
        add_catcher(&mut scene, mat, true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(pixel_at(&pixels, lit_pt.0, lit_pt.1), bg_srgb, "tinted lit");
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            expected_blend(tint, opacity),
            "tinted shadowed",
        );
    }

    // 3. Multiple lights: two shadow-casting directional lights with intensity 0.5
    //    plus an AmbientLight and a non-shadow DirectionalLight.
    //    - lit: shadowMask = 1 * 1 = 1 -> alpha = 0
    //    - shadow A only: shadowMask = 0.5 * 1 = 0.5 -> alpha = opacity * 0.5
    //    - shadow B only: shadowMask = 1 * 0.5 = 0.5 -> alpha = opacity * 0.5
    //    - overlap: shadowMask = 0.5 * 0.5 = 0.25 -> alpha = opacity * 0.75
    {
        let tint = Color::new(0.1, 0.2, 0.3);
        let opacity = 0.8;
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        scene.add(&AmbientLight::new(Color::new(1.0, 1.0, 1.0), 1.0));
        scene.add(&make_dir_light(0.0, 5.0, 4.0, false, 1.0));
        scene.add(&make_dir_light(-5.0, 0.0, 4.0, true, 0.5));
        scene.add(&make_dir_light(5.0, 0.0, 4.0, true, 0.5));
        add_caster(&mut scene, -3.0);
        add_caster(&mut scene, 3.0);
        let mut mat = ShadowNodeMaterial::shadow();
        mat.color = tint;
        mat.opacity = opacity;
        add_catcher(&mut scene, mat, true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(pixel_at(&pixels, lit_pt.0, lit_pt.1), bg_srgb, "multi lit");
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            expected_blend(tint, opacity * 0.5),
            "multi shadow A only",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_b_pt.0, shadow_b_pt.1),
            expected_blend(tint, opacity * 0.5),
            "multi shadow B only",
        );
        assert_rgb_near(
            pixel_at(&pixels, overlap_pt.0, overlap_pt.1),
            expected_blend(tint, opacity * 0.75),
            "multi overlap shadow",
        );
    }

    // 4. Only lights that cast no shadow -> fully transparent everywhere.
    {
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        scene.add(&AmbientLight::new(Color::new(1.0, 1.0, 1.0), 1.0));
        scene.add(&make_dir_light(-5.0, 0.0, 4.0, false, 1.0));
        add_caster(&mut scene, -3.0);
        let mut mat = ShadowNodeMaterial::shadow();
        mat.opacity = 0.8;
        add_catcher(&mut scene, mat, true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, lit_pt.0, lit_pt.1),
            bg_srgb,
            "no-cast lit",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            bg_srgb,
            "no-cast under caster",
        );
    }

    // 5. `receive_shadow = false` -> fully transparent everywhere, even when
    //    another mesh in the same scene receives shadows from the same light.
    {
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        scene.add(&make_dir_light(-5.0, 0.0, 4.0, true, 1.0));
        add_caster(&mut scene, -3.0);
        // An off-side receiver so the light's shadow map is genuinely rendered.
        let other = Mesh::new(
            Rc::new(plane_geometry(0.5, 0.5, 1, 1)),
            MeshBasicNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 0.5, 0.0),
        );
        {
            let mut obj = other.borrow_mut();
            obj.position.set(3.5, 3.5, 0.0);
            obj.receive_shadow = true;
        }
        scene.add(&other);
        let mut mat = ShadowNodeMaterial::shadow();
        mat.opacity = 0.8;
        add_catcher(&mut scene, mat, false);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, lit_pt.0, lit_pt.1),
            bg_srgb,
            "receive_shadow=false lit",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            bg_srgb,
            "receive_shadow=false under caster",
        );
    }

    // 6. No lights at all: matches three.js' `setupOutgoingLight()` returning
    //    `vec3( 0 )` with `ShadowMaskModel` skipped, leaving `DiffuseColor.w`
    //    at `opacity` (black blended over background at `opacity`).
    {
        let opacity = 0.5;
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        let mut mat = ShadowNodeMaterial::shadow();
        mat.color = Color::new(1.0, 0.0, 0.0);
        mat.opacity = opacity;
        add_catcher(&mut scene, mat, true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, lit_pt.0, lit_pt.1),
            expected_blend(Color::new(0.0, 0.0, 0.0), opacity),
            "no lights",
        );
    }

    // 7. Linear fog: plane is at z = 0, camera at z = 10 -> viewZ = 10.
    //    Fog(fog_color, 5, 15) gives smoothstep(5, 15, 10) = 0.5.
    //    - fog = true: lit stays transparent; shadowed mixes shadow color with fog_color by 0.5.
    //    - fog = false: shadowed stays unfogged.
    {
        let tint = Color::new(0.0, 0.0, 0.0);
        let fog_color = Color::new(0.2, 0.8, 0.4);
        let opacity = 0.8;
        let fogged_rgb = Color::new(
            tint.r * 0.5 + fog_color.r * 0.5,
            tint.g * 0.5 + fog_color.g * 0.5,
            tint.b * 0.5 + fog_color.b * 0.5,
        );

        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));
        scene.fog = Some(Fog::new(fog_color, 5.0, 15.0).into());
        scene.add(&make_dir_light(-5.0, 0.0, 4.0, true, 1.0));
        add_caster(&mut scene, -3.0);
        let mut mat = ShadowNodeMaterial::shadow();
        mat.color = tint;
        mat.opacity = opacity;
        add_catcher(&mut scene, mat, true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, lit_pt.0, lit_pt.1),
            bg_srgb,
            "fog=true lit",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            expected_blend(fogged_rgb, opacity),
            "fog=true shadowed",
        );

        // Now with `fog = false`.
        let mut scene_no_fog = Scene::new();
        scene_no_fog.background = Some(Background::Color(bg_color()));
        scene_no_fog.fog = Some(Fog::new(fog_color, 5.0, 15.0).into());
        scene_no_fog.add(&make_dir_light(-5.0, 0.0, 4.0, true, 1.0));
        add_caster(&mut scene_no_fog, -3.0);
        let mut mat_no_fog = ShadowNodeMaterial::shadow();
        mat_no_fog.color = tint;
        mat_no_fog.opacity = opacity;
        mat_no_fog.fog = false;
        add_catcher(&mut scene_no_fog, mat_no_fog, true);

        let pixels = render_scene(&mut renderer, &scene_no_fog, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            expected_blend(tint, opacity),
            "fog=false shadowed",
        );
    }

    // 8. SpotLight and PointLight shadow casters feed `shadowMask` on the GPU.
    {
        let tint = Color::new(0.15, 0.3, 0.6);
        let opacity = 0.6;
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(bg_color()));

        // SpotLight at (-5, 0, 4) aiming at (0, 0, 0) shadows (-1, 0) via caster A.
        let spot = SpotLight::new(Color::new(1.0, 1.0, 1.0), 1.0);
        {
            let mut obj = spot.borrow_mut();
            obj.position.set(-5.0, 0.0, 4.0);
            obj.cast_shadow = true;
            let light = obj.light_mut().unwrap();
            light.angle = std::f64::consts::FRAC_PI_3;
            if let Some(shadow) = light.shadow.as_mut() {
                shadow.camera.set_near(0.5);
                shadow.camera.set_far(20.0);
                shadow.map_size.set(512.0, 512.0);
                shadow.bias = -0.0005;
            }
        }
        scene.add(&spot);

        // PointLight at (+5, 0, 4) shadows (+1, 0) via caster B.
        let point = PointLight::new(Color::new(1.0, 1.0, 1.0), 1.0, 20.0);
        {
            let mut obj = point.borrow_mut();
            obj.position.set(5.0, 0.0, 4.0);
            obj.cast_shadow = true;
            if let Some(shadow) = obj.light_mut().unwrap().shadow.as_mut() {
                shadow.camera.set_near(0.5);
                shadow.camera.set_far(20.0);
                shadow.map_size.set(512.0, 512.0);
                shadow.bias = -0.002;
            }
        }
        scene.add(&point);

        add_caster(&mut scene, -3.0);
        add_caster(&mut scene, 3.0);
        let mut mat = ShadowNodeMaterial::shadow();
        mat.color = tint;
        mat.opacity = opacity;
        add_catcher(&mut scene, mat, true);

        let pixels = render_scene(&mut renderer, &scene, &mut camera);
        assert_rgb_near(
            pixel_at(&pixels, lit_pt.0, lit_pt.1),
            bg_srgb,
            "spot+point lit",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_a_pt.0, shadow_a_pt.1),
            expected_blend(tint, opacity),
            "spot shadowed",
        );
        assert_rgb_near(
            pixel_at(&pixels, shadow_b_pt.0, shadow_b_pt.1),
            expected_blend(tint, opacity),
            "point shadowed",
        );
    }
}
