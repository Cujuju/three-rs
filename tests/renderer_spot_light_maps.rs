//! GPU verification for `SpotLight.map`, `spotLight.colorNode`, `IESSpotLight`
//! and `ProjectorLight`, and for the helpers whose `updateMatrixWorld`
//! override the renderer's own traversal runs.
//!
//! `tests/nodes_spot_light_maps_wgsl.rs` compares the lights' WGSL with
//! three's; `tests/helpers_core.rs` compares the helpers with three's classes.

use std::cell::RefCell;
use std::f64::consts::{FRAC_PI_6, PI};
use std::rc::Rc;
use std::sync::Mutex;

use three_rs::addons::helpers::RectAreaLightHelper;
use three_rs::core::ObjectRef;
use three_rs::geometries::plane_geometry;
use three_rs::helpers::{Box3Helper, PlaneHelper, SkeletonHelper};
use three_rs::lights::{IESSpotLight, LightKind, ProjectorLight, SpotLight, SpotLightColorNode};
use three_rs::math::{Box3, Plane};
use three_rs::nodes::tsl::{lights, vec3};
use three_rs::nodes::LightsNode;
use three_rs::objects::{Bone, Group};
use three_rs::renderer::pass;
use three_rs::textures::{MinFilter, Texture, TextureFilter};
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, RectAreaLight, Renderer,
    RendererParameters, Scene, ToneMapping, Vector3,
};

const SIZE: u32 = 64;
const CACHE_GRACE_FRAMES: usize = 4;
/// Half the width of the square of world space the camera sees.
const VIEW: f64 = 2.0;
/// The light's height over the plane; its frame reaches `4 tan( 30° ) = 2.31`
/// there, so the frame's corners are in view and outside the round cone.
const LIGHT_Z: f64 = 4.0;

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];

/// One device at a time, so a threaded `cargo test` does not contend for it.
static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    renderer.tone_mapping = ToneMapping::None;
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-VIEW, VIEW, VIEW, -VIEW, 0.1, 20.0);
    camera.node.borrow_mut().position.z = 10.0;
    camera.update_matrix_world();
    camera
}

fn render(renderer: &mut Renderer, scene: &Scene) -> Vec<u8> {
    renderer.render(scene, &mut camera());
    renderer.read_canvas_pixels().unwrap().2
}

/// The pixel over the world point `( x, y )`.
fn at(pixels: &[u8], x: f64, y: f64) -> [u8; 3] {
    let texel = |v: f64| ((v / VIEW + 1.0) * 0.5 * f64::from(SIZE)) as usize;
    let i = (texel(-y) * SIZE as usize + texel(x)) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// Enough to saturate a white surface at any angle in view.
const INTENSITY: f64 = 2.0 * PI;

/// A white plane under `light`.
fn lit_scene(light: &ObjectRef) -> Scene {
    let scene = lit_plane(light, None);
    scene.add(light);
    scene
}

fn aim_at_plane(light: &ObjectRef) {
    let mut object = light.borrow_mut();
    object.position.set(0.0, 0.0, LIGHT_Z);
    let light = object.light_mut().unwrap();
    light.angle = FRAC_PI_6;
    light.decay = 0.0;
}

fn lit_plane(light: &ObjectRef, lights_node: Option<LightsNode>) -> Scene {
    aim_at_plane(light);
    let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    material.lights_node = lights_node;
    material.specular = Color::from_hex(0x000000);
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0 * VIEW, 2.0 * VIEW, 1, 1)),
        material,
    ));
    scene
}

/// Red and green in the first row, blue and white in the second.
fn four_colors() -> Texture {
    #[rustfmt::skip]
    let texels = vec![
        255, 0, 0, 255,  0, 255, 0, 255,
        0, 0, 255, 255,  255, 255, 255, 255,
    ];
    Texture::data_rgba8(2, 2, texels)
}

#[test]
fn a_spot_light_projects_its_map_and_a_color_node_wins_over_it() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let light = SpotLight::new(Color::from_hex(0xffffff), INTENSITY);
    let scene = lit_scene(&light);

    let plain = render(&mut renderer, &scene);
    assert_eq!(at(&plain, 0.5, 0.5), WHITE, "no map");

    // `v` grows upwards in the light's frame, so the first row is the lower one.
    light.borrow_mut().light_mut().unwrap().map = Some(four_colors());
    let mapped = render(&mut renderer, &scene);
    assert_eq!(at(&mapped, -0.5, -0.5), [255, 0, 0], "lower left");
    assert_eq!(at(&mapped, 0.5, -0.5), [0, 255, 0], "lower right");
    assert_eq!(at(&mapped, -0.5, 0.5), [0, 0, 255], "upper left");
    assert_eq!(at(&mapped, 0.5, 0.5), WHITE, "upper right");

    light.borrow_mut().light_mut().unwrap().color_node =
        Some(SpotLightColorNode::new(|_| vec3(1.0, 0.0, 1.0)));
    let noded = render(&mut renderer, &scene);
    assert_eq!(at(&noded, -0.5, -0.5), [255, 0, 255], "colorNode");
}

#[test]
fn a_changed_filter_rebuilds_the_lit_program() {
    let _gpu = gpu();
    let mut renderer = renderer();
    // Flat colours when nearest, a gradient when linear. The profile is too dim
    // to saturate the surface, which would hide its gradient.
    let map = Texture::data_rgba8(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]);
    let profile = Texture::data_r8(4, 1, &[100, 0, 0, 0]);
    for (light, texture) in [
        (SpotLight::new(Color::from_hex(0xffffff), INTENSITY), map),
        (
            IESSpotLight::new(Color::from_hex(0xffffff), INTENSITY),
            profile,
        ),
    ] {
        {
            let mut object = light.borrow_mut();
            let light = object.light_mut().unwrap();
            match light.kind {
                LightKind::IesSpot => light.ies_map = Some(texture.clone()),
                _ => light.map = Some(texture.clone()),
            }
        }
        let scene = lit_scene(&light);
        let nearest = render(&mut renderer, &scene);
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        texture.set_needs_update();
        let linear = render(&mut renderer, &scene);
        assert_ne!(nearest, linear, "{:?}", light.borrow().object_type);
    }
}

#[test]
fn a_projector_outside_the_scene_follows_its_map_without_casting_shadows() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let light = ProjectorLight::new(Color::default(), INTENSITY);
    light.borrow_mut().light_mut().unwrap().penumbra = 1.0;
    let scene = lit_plane(&light, Some(lights([&light])));
    light.update_matrix_world(true);

    light.borrow_mut().light_mut().unwrap().map = Some(four_colors());
    let square = render(&mut renderer, &scene);
    assert_eq!(at(&square, -0.5, -0.5), [255, 0, 0]);
    // The projected frame narrows with the replacement texture.
    light.borrow_mut().light_mut().unwrap().map = Some(Texture::data_rgba8(1, 2, vec![255; 8]));
    let narrow = render(&mut renderer, &scene);
    assert_eq!(at(&narrow, -0.5, -0.5), WHITE);
    assert_eq!(at(&narrow, 1.5, 0.0), BLACK);
    scene.add(&light);
    assert_eq!(render(&mut renderer, &scene), narrow);
}

fn replace_color_shadow(spot: &ObjectRef) -> ObjectRef {
    use three_rs::lights::{DirectionalLight, LightShadow};
    use three_rs::nodes::tsl::shadow;

    let lamp = DirectionalLight::new(Color::default(), 1.0);
    let graph = shadow(&lamp, Some(LightShadow::directional()));
    spot.borrow_mut().light_mut().unwrap().color_node =
        Some(SpotLightColorNode::new(move |_| graph.clone()));
    lamp
}

#[test]
fn a_replaced_spot_graph_can_be_borrowed_during_a_draw() {
    let _gpu = gpu();
    let mut renderer = renderer();
    renderer.shadow_map_enabled = true;
    let spot = SpotLight::new(Color::default(), INTENSITY);
    let scene = lit_plane(&spot, Some(lights([&spot])));
    let old = replace_color_shadow(&spot);
    render(&mut renderer, &scene);
    replace_color_shadow(&spot);
    let _borrow = old.borrow_mut();
    render(&mut renderer, &scene);
    render(&mut renderer, &scene);
    assert_eq!(renderer.info().build.programs_compiled, 0);
}

#[test]
fn replaced_spot_color_nodes_release_their_shadow_graphs() {
    let _gpu = gpu();
    let mut renderer = renderer();
    renderer.shadow_map_enabled = true;
    let spot = SpotLight::new(Color::default(), INTENSITY);
    let scene = lit_scene(&spot);
    let loading = Scene::new();
    for compile in [true, false] {
        let mut owners = Vec::new();
        for _ in 0..CACHE_GRACE_FRAMES + 2 {
            owners.push(replace_color_shadow(&spot).downgrade());
            if compile {
                renderer.compile(&scene, &mut camera());
                render(&mut renderer, &loading);
            } else {
                render(&mut renderer, &scene);
            }
        }
        assert!(
            owners[0].upgrade().is_none(),
            "oldest variant, compile={compile}"
        );
        assert!(owners.last().unwrap().upgrade().is_some(), "current graph");
        if compile {
            for _ in 0..=CACHE_GRACE_FRAMES {
                render(&mut renderer, &loading);
            }
            render(&mut renderer, &scene);
            assert_eq!(renderer.info().build.programs_compiled, 0);
            assert_eq!(renderer.info().build.pipelines_built, 0);
        }
    }
}

#[test]
fn either_light_can_keep_a_shared_color_node_warm() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let loading = Scene::new();
    let projected = SpotLightColorNode::new(|_| vec3(1.0, 0.0, 0.0));
    let spot = || {
        let node = SpotLight::new(Color::default(), INTENSITY);
        node.borrow_mut().light_mut().unwrap().color_node = Some(projected.clone());
        node
    };
    for keep_first in [false, true] {
        let first = spot();
        let second = spot();
        let scene = lit_plane(&first, None);
        aim_at_plane(&second);
        for light in [&first, &second] {
            scene.add(light);
            renderer.compile(&scene, &mut camera());
            scene.remove(light);
        }
        scene.add(if keep_first { &first } else { &second });
        drop((first, second));
        for _ in 0..=CACHE_GRACE_FRAMES {
            render(&mut renderer, &loading);
        }
        render(&mut renderer, &scene);
        assert_eq!(
            renderer.info().build.programs_compiled,
            0,
            "keep_first={keep_first}"
        );
        assert_eq!(renderer.info().build.pipelines_built, 0);
    }
}

#[test]
fn replaced_maps_are_released_while_the_material_stays_in_use() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let light = SpotLight::new(Color::from_hex(0xffffff), INTENSITY);
    for scene in [lit_scene(&light), lit_plane(&light, Some(lights([&light])))] {
        // Longer than the renderer keeps an unused entry, twice over.
        let mut held = Vec::new();
        for _ in 0..24 {
            light.borrow_mut().light_mut().unwrap().map = Some(four_colors());
            render(&mut renderer, &scene);
            held.push(renderer.texture_cache_lens().0);
        }
        assert_eq!(
            held[11], held[23],
            "textures held after each frame: {held:?}"
        );
    }
}

#[test]
fn a_hidden_light_keeps_the_pass_behind_its_map() {
    let _gpu = gpu();
    let mut renderer = renderer();

    let mut inner = Scene::new();
    inner.set_background(Color::from_hex(0xff0000));
    let inner = Rc::new(RefCell::new(inner));
    let inner_camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    let scene_pass = pass(inner.clone(), Rc::new(RefCell::new(inner_camera)));

    let light = SpotLight::new(Color::from_hex(0xffffff), INTENSITY);
    light.borrow_mut().light_mut().unwrap().map = Some(scene_pass.texture());
    let scene = lit_scene(&light);
    let red = render(&mut renderer, &scene);
    assert_eq!(at(&red, 0.5, 0.5), [255, 0, 0]);
    drop(scene_pass);

    // The plane is drawn without the light for longer than an unused entry
    // is kept.
    light.borrow_mut().visible = false;
    for _ in 0..10 {
        render(&mut renderer, &scene);
    }
    inner.borrow_mut().set_background(Color::from_hex(0x00ff00));
    light.borrow_mut().visible = true;
    let green = render(&mut renderer, &scene);
    assert_eq!(at(&green, 0.5, 0.5), [0, 255, 0], "the pass still updates");
}

#[test]
fn a_detached_light_may_stay_borrowed_across_renders() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let light = SpotLight::new(Color::from_hex(0xffffff), INTENSITY);
    light.borrow_mut().light_mut().unwrap().map = Some(four_colors());
    let scene = lit_scene(&light);
    render(&mut renderer, &scene);

    scene.remove(&light);
    let _editing = light.borrow_mut();
    for _ in 0..10 {
        render(&mut renderer, &scene);
    }
}

#[test]
fn an_ies_profile_shapes_the_cone() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let light = IESSpotLight::new(Color::from_hex(0xffffff), INTENSITY);
    let scene = lit_scene(&light);

    // Tilt 20° off the axis, inside the 30° cone.
    let tilted = LIGHT_Z * 20.0_f64.to_radians().tan();
    let cone = render(&mut renderer, &scene);
    assert_eq!(at(&cone, tilted, 0.0), WHITE, "no profile: the cone");

    // One texel per degree of tilt: lit below 10°, dark above.
    let profile: Vec<u8> = (0..180).map(|deg| if deg < 10 { 255 } else { 0 }).collect();
    light.borrow_mut().light_mut().unwrap().ies_map = Some(Texture::data_r8(180, 1, &profile));
    let shaped = render(&mut renderer, &scene);
    assert_eq!(at(&shaped, 0.1, 0.1), WHITE, "on the axis");
    assert_eq!(at(&shaped, tilted, 0.0), BLACK, "20° off it");
}

#[test]
fn a_projector_light_fills_a_frame_of_its_aspect() {
    let _gpu = gpu();
    let mut renderer = renderer();
    let corner = 1.8;

    let spot = SpotLight::new(Color::from_hex(0xffffff), INTENSITY);
    let round = render(&mut renderer, &lit_scene(&spot));
    assert_eq!(at(&round, corner, corner), BLACK, "outside the cone");

    let light = ProjectorLight::new(Color::from_hex(0xffffff), INTENSITY);
    // The sharpest edge: `penumbraCos` is capped just below 1.
    light.borrow_mut().light_mut().unwrap().penumbra = 1.0;
    let scene = lit_scene(&light);
    let square = render(&mut renderer, &scene);
    let lit = |pixel: [u8; 3]| pixel[0] > 128;
    for (x, y) in [
        (corner, corner),
        (-corner, corner),
        (corner, -corner),
        (-corner, -corner),
    ] {
        assert!(lit(at(&square, x, y)), "corner ( {x}, {y} ) of the frame");
    }

    // Half as wide as high: the frame ends at x = ±1.15.
    light.borrow_mut().light_mut().unwrap().aspect = Some(0.5);
    let narrow = render(&mut renderer, &scene);
    assert_eq!(at(&narrow, 1.5, 0.0), BLACK, "beside the narrow frame");
    assert!(lit(at(&narrow, 0.9, corner)), "its corner");

    // With no aspect of its own the frame takes the map's.
    {
        let mut object = light.borrow_mut();
        let light = object.light_mut().unwrap();
        light.aspect = None;
        light.map = Some(Texture::data_rgba8(1, 2, vec![255; 8]));
    }
    let mapped = render(&mut renderer, &scene);
    assert_eq!(mapped, narrow, "a 1×2 map gives aspect 0.5");
}

/// Renders `helper`, applies `change`, renders again, and compares the second
/// frame with `fresh`, a helper built after the change.
fn assert_follows(name: &str, helper: &ObjectRef, change: impl FnOnce(), fresh: ObjectRef) {
    let mut renderer = renderer();
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(helper);
    let before = render(&mut renderer, &scene);
    let drawn = before.as_chunks::<4>().0.iter().any(|p| p[..3] != BLACK);
    assert!(drawn, "{name} draws");

    change();
    let after = render(&mut renderer, &scene);
    assert_ne!(before, after, "{name} follows a change by itself");

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&fresh);
    assert_eq!(
        after,
        render(&mut renderer, &scene),
        "{name} is where a new one is"
    );
}

#[test]
fn helpers_follow_what_they_show_with_no_manual_update() {
    let _gpu = gpu();
    let yellow = Color::from_hex(0xffff00);

    let small = Box3::new(Vector3::new(-0.5, -0.5, -0.5), Vector3::new(0.5, 0.5, 0.5));
    let large = Box3::new(Vector3::new(-1.5, -1.0, -0.5), Vector3::new(1.0, 1.5, 0.5));
    let helper = Box3Helper::new(small, yellow);
    let shared = Rc::clone(&helper.box3);
    assert_follows(
        "Box3Helper",
        &helper.node,
        || *shared.borrow_mut() = large,
        Box3Helper::new(large, yellow).node,
    );

    let facing = |x: f64| Plane::new(Vector3::new(x, 0.2, 1.0).normalized(), -0.2);
    let helper = PlaneHelper::new(facing(0.0), 1.0, yellow);
    let (plane, size) = (Rc::clone(&helper.plane), Rc::clone(&helper.size));
    assert_follows(
        "PlaneHelper",
        &helper.node,
        || {
            *plane.borrow_mut() = facing(0.6);
            size.set(2.5);
        },
        PlaneHelper::new(facing(0.6), 2.5, yellow).node,
    );

    let arm = |angle: f64| {
        let root = Group::new();
        let shoulder = Bone::new();
        let hand = Bone::new();
        hand.borrow_mut().position.set(0.0, 1.5, 0.0);
        shoulder.borrow_mut().set_rotation(0.0, 0.0, angle);
        shoulder.add(&hand);
        root.add(&shoulder);
        (root, shoulder)
    };
    // The helper draws over its root: both are in the tree the renderer walks.
    let with_helper = |root: &ObjectRef| {
        let holder = Group::new();
        holder.add(root);
        holder.add(&SkeletonHelper::new(root).node);
        holder
    };
    let ((root, shoulder), (bent, _bent_shoulder)) = (arm(0.3), arm(-1.2));
    assert_follows(
        "SkeletonHelper",
        &with_helper(&root),
        || shoulder.borrow_mut().set_rotation(0.0, 0.0, -1.2),
        with_helper(&bent),
    );

    let area = |width: f64, color: u32| {
        let light = RectAreaLight::new(Color::from_hex(color), 1.0, width, 1.0);
        // Turned so that the camera sees the filled back.
        light.borrow_mut().set_rotation(0.0, PI, 0.0);
        light.add(&RectAreaLightHelper::new(&light, None).node);
        light
    };
    let light = area(1.0, 0xff0000);
    assert_follows(
        "RectAreaLightHelper",
        &light,
        || {
            let mut object = light.borrow_mut();
            let light = object.light_mut().unwrap();
            light.width = 3.0;
            light.light.color = Color::from_hex(0x00ff00);
        },
        area(3.0, 0x00ff00),
    );
}
