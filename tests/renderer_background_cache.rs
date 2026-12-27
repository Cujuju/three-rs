//! Background and shared-material program cache tests (issues #61 and #62).
//!
//! Builds a `Renderer`, so it needs a GPU adapter and is listed in
//! `tests/gpu_only`. Serialised behind one mutex so a default multi-threaded
//! `cargo test` does not contend for the adapter.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

use three_rs::geometries::plane_geometry;
use three_rs::lights::{DirectionalLight, ShadowFilterFn};
use three_rs::materials::environment::EnvironmentNode;
use three_rs::materials::{MeshBasicNodeMaterial, ToneMapping};
use three_rs::math::Color;
use three_rs::nodes::tsl::{float, fog, vec3};
use three_rs::objects::{Background, Mesh, Scene};
use three_rs::renderer::pass;
use three_rs::{OrthographicCamera, Renderer, RendererParameters};

const GRACE: usize = 4;

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn renderer() -> Renderer {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(16.0, 16.0);
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();
    camera
}

fn centre_rgb(renderer: &mut Renderer) -> [u8; 3] {
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = ((h as usize / 2) * w as usize + w as usize / 2) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn linear_to_srgb_u8(c: f64) -> u8 {
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn distinct_rgb(i: usize) -> (f64, f64, f64) {
    let r = (i % 4) as f64 / 3.0;
    let g = ((i / 4) % 4) as f64 / 3.0;
    let b = ((i / 16) % 4) as f64 / 3.0;
    (r, g, b)
}

#[track_caller]
fn assert_rgb_near(actual: [u8; 3], expected: [u8; 3], label: &str) {
    for c in 0..3 {
        assert!(
            actual[c].abs_diff(expected[c]) <= 2,
            "{label}: got {actual:?}, expected {expected:?}"
        );
    }
}

/// Issue #61: replacing `Background::Node` or `Background::EnvironmentNode`
/// after dropping the previous node must always draw the new colour, even when
/// the allocator reuses the dropped node's address.
#[test]
fn replacing_background_node_always_draws_new_colour() {
    const FRAMES: usize = 40;
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();
    let mut scene = Scene::new();

    for frame in 0..FRAMES {
        let (r, g, b) = distinct_rgb(frame);
        // Drop the previous node first so the allocator can reuse its address.
        scene.background = None;
        scene.background = Some(Background::Node(vec3(r, g, b)));
        renderer.render(&scene, &mut cam);
        let expected = [
            linear_to_srgb_u8(r),
            linear_to_srgb_u8(g),
            linear_to_srgb_u8(b),
        ];
        assert_rgb_near(
            centre_rgb(&mut renderer),
            expected,
            &format!("Background::Node frame {frame}"),
        );
    }

    for frame in 0..16 {
        let (r, g, b) = distinct_rgb(frame + 1);
        scene.background = None;
        scene.background = Some(Background::EnvironmentNode(EnvironmentNode::new(
            move |_, _| vec3(r, g, b),
        )));
        renderer.render(&scene, &mut cam);
        let expected = [
            linear_to_srgb_u8(r),
            linear_to_srgb_u8(g),
            linear_to_srgb_u8(b),
        ];
        assert_rgb_near(
            centre_rgb(&mut renderer),
            expected,
            &format!("Background::EnvironmentNode frame {frame}"),
        );
    }
}

/// Same `NodeRef::key()` identity check on `Scene::fog_node`: replacing a
/// dropped `FogNode` on every frame must always draw the new fog colour.
#[test]
fn replacing_fog_node_always_draws_new_colour() {
    const FRAMES: usize = 30;
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();

    let mut scene = Scene::new();
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0xffffff);
    let plane = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), mat);
    scene.add(&plane);

    for frame in 0..FRAMES {
        let (r, g, b) = distinct_rgb(frame);
        scene.fog_node = None;
        scene.fog_node = Some(fog(vec3(r, g, b), float(1.0)));
        renderer.render(&scene, &mut cam);
        let expected = [
            linear_to_srgb_u8(r),
            linear_to_srgb_u8(g),
            linear_to_srgb_u8(b),
        ];
        assert_rgb_near(
            centre_rgb(&mut renderer),
            expected,
            &format!("FogNode frame {frame}"),
        );
    }
}

/// Issue #62: while one scene keeps drawing its background, 20 other
/// backgrounds (both drawn and precompiled) that are dropped must be evicted
/// and return the program and pipeline caches to baseline.
#[test]
fn dropped_backgrounds_evict_while_another_background_draws() {
    const EXTRA: usize = 20;
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();

    let mut steady = Scene::new();
    steady.background = Some(Background::Node(vec3(0.1, 0.2, 0.3)));
    let plane = Mesh::new(
        Rc::new(plane_geometry(0.5, 0.5, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    steady.add(&plane);

    renderer.render(&steady, &mut cam);
    let baseline = renderer.program_cache_lens();
    assert_eq!(baseline.0, 3, "mesh + background + output quad");

    // 1. Precompile 20 ephemeral backgrounds and drop them undrawn: compile()
    //    does not sweep, so all 20 enter the cache alongside `steady`.
    let mut dropped_nodes = Vec::new();
    for i in 0..EXTRA {
        let f = (i + 1) as f64 / (EXTRA + 2) as f64;
        let mut compiled_scene = Scene::new();
        compiled_scene.background = Some(Background::Node(vec3(0.4, f, 0.2)));
        dropped_nodes.push(compiled_scene.node.downgrade());
        renderer.compile(&compiled_scene, &mut cam);
    }
    assert_eq!(
        renderer.program_cache_lens().0,
        baseline.0 + EXTRA,
        "all {EXTRA} precompiled backgrounds should be cached before sweep"
    );

    // 2. Draw 20 more ephemeral backgrounds and drop them while `steady` keeps
    //    drawing its own background on every iteration.
    for i in 0..EXTRA {
        let f = (i + 1) as f64 / (EXTRA + 2) as f64;
        let mut drawn_scene = Scene::new();
        drawn_scene.background = Some(Background::Node(vec3(f, 0.2, 0.4)));
        dropped_nodes.push(drawn_scene.node.downgrade());
        renderer.render(&drawn_scene, &mut cam);
        renderer.render(&steady, &mut cam);
        assert_eq!(renderer.info().build.programs_compiled, 0);
        assert_eq!(renderer.info().build.pipelines_built, 0);
    }

    // Keep drawing `steady` past the grace window; all 40 dropped variants
    // must evict while `steady` stays warm.
    for _ in 0..GRACE + 3 {
        renderer.render(&steady, &mut cam);
    }
    assert_eq!(
        dropped_nodes
            .iter()
            .filter(|w| w.upgrade().is_some())
            .count(),
        0,
        "dropped scenes must be released"
    );
    assert_eq!(
        renderer.program_cache_lens(),
        baseline,
        "dropped background programs and pipelines must return to baseline"
    );
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
}

/// PR #56 contract under per-variant background eviction: a precompiled
/// background stays warm while another background draws, builds nothing on
/// its first draw, and evicts after it stops drawing.
#[test]
fn precompiled_background_stays_warm_while_another_draws_then_evicts() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();

    let mut steady = Scene::new();
    steady.background = Some(Background::Node(vec3(1.0, 0.0, 0.0)));
    renderer.render(&steady, &mut cam);
    let baseline = renderer.program_cache_lens();

    let mut precompiled = Scene::new();
    precompiled.background = Some(Background::Node(vec3(0.0, 0.0, 1.0)));
    renderer.compile(&precompiled, &mut cam);

    // Draw `steady` well past the grace window: `precompiled` must stay pinned.
    for _ in 0..GRACE + 6 {
        renderer.render(&steady, &mut cam);
    }
    assert_eq!(renderer.program_cache_lens().0, baseline.0 + 1);

    // First draw of `precompiled` must build nothing and draw blue.
    renderer.render(&precompiled, &mut cam);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    assert_eq!(centre_rgb(&mut renderer), [0, 0, 255]);

    // Once drawn, stopping renders of `precompiled` (even while it stays alive)
    // evicts its variant while `steady` keeps drawing.
    for _ in 0..GRACE + 3 {
        renderer.render(&steady, &mut cam);
    }
    assert_eq!(renderer.program_cache_lens(), baseline);
    drop(precompiled);
}

/// PR #56 self-pass cycle rule on the shared background material: a scene
/// whose background samples a pass holding that scene alive must still be
/// released (both undrawn-compiled and drawn-then-recompiled) while another
/// background keeps drawing.
#[test]
fn background_sampling_pass_over_scene_does_not_leak() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();

    let mut steady = Scene::new();
    steady.background = Some(Background::Node(vec3(0.2, 0.3, 0.4)));
    renderer.render(&steady, &mut cam);
    let baseline = renderer.program_cache_lens();

    let mut scene_weaks = Vec::new();
    for draw_first in [false, true] {
        let outer = Rc::new(RefCell::new(Scene::new()));
        let inner = Rc::new(RefCell::new(Scene::new()));
        {
            let hold_outer = outer.clone();
            inner.borrow_mut().set_on_before_render(move |_, _, _, _| {
                let _ = &hold_outer;
            });
        }
        let pass_cam = Rc::new(RefCell::new(camera()));
        let bg_pass = pass(inner, pass_cam);
        outer.borrow_mut().background =
            Some(Background::Node(bg_pass.texture_node("output").xyz()));

        if draw_first {
            renderer.render(&outer.borrow(), &mut cam);
        }
        renderer.compile(&outer.borrow(), &mut cam);
        scene_weaks.push(Rc::downgrade(&outer));
    }

    for _ in 0..GRACE + 4 {
        renderer.render(&steady, &mut cam);
    }
    assert_eq!(
        scene_weaks.iter().filter(|w| w.strong_count() > 0).count(),
        0,
        "scenes whose background samples a pass owning them must be released"
    );
    assert_eq!(renderer.program_cache_lens(), baseline);
}

/// Output quad shared-material check: switching `tone_mapping` builds extra
/// `output_material` variants that must evict once no longer drawn while the
/// active tone mapping keeps drawing.
#[test]
fn unused_output_quad_variants_evict_while_output_draws() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x4080c0)));
    renderer.tone_mapping = ToneMapping::None;
    renderer.render(&scene, &mut cam);
    let baseline = renderer.program_cache_lens();

    for tm in [
        ToneMapping::Linear,
        ToneMapping::Reinhard,
        ToneMapping::Cineon,
        ToneMapping::AcesFilmic,
        ToneMapping::AgX,
        ToneMapping::Neutral,
    ] {
        renderer.tone_mapping = tm;
        renderer.render(&scene, &mut cam);
    }
    assert!(
        renderer.program_cache_lens().0 > baseline.0,
        "distinct tone mappings must compile distinct output quad programs"
    );

    renderer.tone_mapping = ToneMapping::None;
    for _ in 0..GRACE + 3 {
        renderer.render(&scene, &mut cam);
    }
    assert_eq!(
        renderer.program_cache_lens(),
        baseline,
        "unused output quad tone-mapping variants must evict"
    );
}

/// Same address-reuse check on `ShadowFilterFn` (`light.shadow.filter_node`):
/// replacing the filter after dropping the previous one must always draw the
/// new filter's output rather than hitting a stale cached program.
#[test]
fn replacing_shadow_filter_fn_always_draws_new_colour() {
    const FRAMES: usize = 40;
    let _gpu = gpu();
    let mut renderer = renderer();
    renderer.shadow_map_enabled = true;
    let mut cam = camera();

    let scene = Scene::new();
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut obj = light.borrow_mut();
        obj.position.set(0.0, 0.0, 5.0);
        obj.cast_shadow = true;
    }
    scene.add(&light);

    let receiver = Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)),
    );
    receiver.borrow_mut().receive_shadow = true;
    scene.add(&receiver);

    // Alternate distinct shadow-factor levels across 40 frames, dropping each
    // previous `ShadowFilterFn` before allocating the next.
    let mut seen_levels = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        let level = (frame % 4) as f64 / 3.0;
        {
            let mut obj = light.borrow_mut();
            let shadow = obj.light_mut().unwrap().shadow.as_mut().unwrap();
            shadow.filter_node = None;
            shadow.filter_node = Some(ShadowFilterFn::new(move |_| float(level)));
        }
        renderer.render(&scene, &mut cam);
        seen_levels.push(centre_rgb(&mut renderer)[0]);
    }
    // Check that each of the 4 cyclic levels consistently matches its first
    // frame and is strictly ordered (0 < 1/3 < 2/3 < 1).
    let expected = [
        seen_levels[0],
        seen_levels[1],
        seen_levels[2],
        seen_levels[3],
    ];
    assert!(
        expected[0] < expected[1] && expected[1] < expected[2] && expected[2] < expected[3],
        "shadow filter levels must produce distinct monotonic brightnesses: {expected:?}"
    );
    for (frame, &actual) in seen_levels.iter().enumerate() {
        let want = expected[frame % 4];
        assert!(
            actual.abs_diff(want) <= 1,
            "ShadowFilterFn frame {frame}: got red={actual}, expected {want}"
        );
    }
}

/// Issue #62 edge case: in a long-lived scene, compiling background A and
/// replacing it with B before drawing (repeated 20 times) must evict the
/// replaced dropped backgrounds once rendering resumes, rather than pinning
/// them for the scene's whole lifetime.
#[test]
fn replaced_compiled_backgrounds_on_live_scene_evict() {
    const ROUNDS: usize = 20;
    let _gpu = gpu();
    let mut renderer = renderer();
    let mut cam = camera();

    let mut scene = Scene::new();
    renderer.render(&scene, &mut cam);
    let output_only = renderer.program_cache_lens();
    assert_eq!(output_only.0, 1, "output quad only");

    for round in 0..ROUNDS {
        let f = (round + 1) as f64 / (ROUNDS + 2) as f64;
        scene.background = Some(Background::Node(vec3(f, 0.1, 0.2)));
        renderer.compile(&scene, &mut cam);
        scene.background = Some(Background::Node(vec3(0.2, 0.8, 0.3)));
    }
    assert!(
        renderer.program_cache_lens().0 >= output_only.0 + ROUNDS,
        "all {ROUNDS} replaced compiled backgrounds should enter the cache before sweep"
    );

    // Draw the final background B past the grace window: only output quad + B
    // remain.
    for _ in 0..GRACE + 4 {
        renderer.render(&scene, &mut cam);
    }
    assert_eq!(
        renderer.program_cache_lens().0,
        output_only.0 + 1,
        "replaced dropped compiled backgrounds must evict while B draws"
    );

    // Clear the background and keep rendering the live scene: back to output
    // quad only.
    scene.background = None;
    for _ in 0..GRACE + 4 {
        renderer.render(&scene, &mut cam);
    }
    assert_eq!(
        renderer.program_cache_lens(),
        output_only,
        "clearing the background on a live scene must evict its program"
    );
}
