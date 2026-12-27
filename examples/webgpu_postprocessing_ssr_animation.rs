//! Port of `three.js/examples/webgpu_postprocessing_ssr_animation.html`,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! Three striped spheres turning and bobbing over a polished floor, with a
//! glowing torus knot sliding behind them, which is what SSR's temporal
//! filters find hardest. The chain is
//! `webgpu_postprocessing_ssr_stochastic`'s: an octahedral-normal pre-pass,
//! stochastic [`ssr`] through the previous frame's beauty
//! ([`reprojected_beauty`]), [`temporal_reproject`] and [`recurrent_denoise`]
//! feeding each other, and the reflection shaded by the materials themselves
//! (`builtinIndirectSpecularContext()`). [`traa`] resolves the beauty.
//!
//! The reflection is of the *previous* frame, and three draws the first one,
//! which is the one its e2e harness takes, before the reprojection has been
//! set up: the denoised reflection is black with full coverage, so the
//! materials get no environment specular at all.
//! `docs/webgpu_postprocessing_ssr_animation-progress.md` has what is gated
//! past it.
//!
//! Differences from the page:
//!
//! - `spatialAA`, the `smaa()` shown with TRAA off, is not built.
//! - The GUI and the other outputs are not ported; the defaults are, through
//!   the page's own `updateParameters()` and `updateOutput()`.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::Timer;
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry, torus_knot_geometry};
use three_rs::materials::{MeshStandardNodeMaterial, ToneMapping};
use three_rs::nodes::display::{
    recurrent_denoise, reprojected_beauty, ssr, temporal_reproject, traa, DenoiseMode,
    RecurrentDenoiseNode, RecurrentDenoiseOptions, SsrNode, SsrOptions, TemporalReprojectMode,
    TemporalReprojectNode, TemporalReprojectOptions, TraaNode,
};
use three_rs::nodes::mrt;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    metalness, mix, normal_view, pack_normal_to_octahedral, position_local, roughness, sample,
    screen_uv, texture_uv, uniform_settable, unpack_octahedral_to_normal, vec2_join, vec3_join,
};
use three_rs::nodes::velocity::{velocity, velocity_view_z};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::Background;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    pass, Color, DirectionalLight, HemisphereLight, Mesh, ObjectRef, PassNode, PerspectiveCamera,
    RenderPipeline, Renderer, RendererParameters, RoomEnvironment, Scene,
};

/// `window.innerWidth` of three's e2e harness.
pub const INNER_WIDTH: f64 = 800.0;
/// `window.innerHeight` of three's e2e harness.
pub const INNER_HEIGHT: f64 = 500.0;
/// The page never calls `renderer.setPixelRatio()`, so the canvas is at CSS
/// size.
pub const DPR: f64 = 1.0;

/// The page's `params`, the GUI's starting values. `output` is `'Beauty'`,
/// the only output ported, and `traa` is on.
pub struct Params {
    pub quality: f64,
    pub binary_refine: bool,
    pub max_distance: f64,
    pub thickness: f64,
    pub denoise: bool,
    pub luma_phi: f64,
    pub roughness: f64,
    pub animate: bool,
    pub orbit: bool,
}

pub const PARAMS: Params = Params {
    quality: 0.5,
    binary_refine: false,
    max_distance: 20.0,
    thickness: 0.12,
    denoise: true,
    luma_phi: 0.75,
    roughness: 0.18,
    animate: true,
    orbit: false,
};

/// Everything `init()` builds and `animate()` uses.
pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with the passes and every node of the chain; `temporal_aa`
    /// jitters it.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub timer: Timer,
    /// The page's `time`: the sum of the clamped deltas.
    pub time: f64,
    pub floor: ObjectRef,
    pub spheres: Vec<ObjectRef>,
    pub torus_knot: ObjectRef,
    pub pre_pass: PassNode,
    pub beauty_pass: PassNode,
    pub ssr_node: SsrNode,
    pub temporal_reproject_node: TemporalReprojectNode,
    pub denoise_node: RecurrentDenoiseNode,
    /// `denoiseEnabled`: 0 shades the raw rays, 1 the denoised reflection.
    pub denoise_enabled: SettableValue,
    /// `traa( … )`, the output node, which owns the pipeline's view offset.
    pub temporal_aa: TraaNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 60.0);
    camera.node.borrow_mut().position.set(7.0, 4.8, 9.0);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x18212c)));

    let timer = Timer::new();

    // lights

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xddeeff),
        Color::from_hex(0x3b2620),
        1.5,
    ));

    let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), 4.0);
    dir_light.borrow_mut().position.set(4.0, 8.0, 4.0);
    scene.add(&dir_light);

    // floor

    let floor = Mesh::new(
        Rc::new(plane_geometry(18.0, 18.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xb8c4d5), PARAMS.roughness, 0.85),
    );
    floor
        .borrow_mut()
        .set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
    scene.add(&floor);

    // walls

    let wall_geometry = Rc::new(box_geometry(1.0, 5.0, 0.25, 1, 1, 1));
    for i in 0..11 {
        let hex = if i % 2 == 1 { 0xdacbbb } else { 0x183444 };
        let wall = Mesh::new(
            wall_geometry.clone(),
            MeshStandardNodeMaterial::standard(Color::from_hex(hex), 0.8, 0.0),
        );
        wall.borrow_mut()
            .position
            .set(f64::from(i) - 5.0, 2.5, -4.0);
        scene.add(&wall);
    }

    // spheres

    let sphere_geometry = Rc::new(sphere_geometry(0.9, 64, 32));
    let mut spheres = Vec::new();
    for (i, tint) in [0xff4030, 0x30e0a0, 0x4080ff].into_iter().enumerate() {
        let stripe = position_local()
            .y()
            .mul(12.0)
            .add(position_local().x().mul(8.0))
            .sin()
            .smoothstep(-0.1, 0.1);

        let mut sphere_material =
            MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), PARAMS.roughness, 0.9);
        sphere_material.color_node = Some(mix(
            Color::from_hex(tint),
            Color::from_hex(0xffffff),
            stripe.mul(0.35),
        ));

        let sphere = Mesh::new(sphere_geometry.clone(), sphere_material);
        sphere
            .borrow_mut()
            .position
            .set((i as f64 - 1.0) * 2.5, 1.1, 0.0);
        scene.add(&sphere);
        spheres.push(sphere);
    }

    // torus knot

    let mut torus_knot_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffb020), 0.35, 0.0);
    torus_knot_material.emissive = Color::from_hex(0xff5000);
    torus_knot_material.emissive_intensity = 1.5;
    let torus_knot = Mesh::new(
        Rc::new(torus_knot_geometry(0.45, 0.16, 96, 16, 2.0, 3.0)),
        torus_knot_material,
    );
    scene.add(&torus_knot);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AgX;
    renderer.tone_mapping_exposure = 1.2;

    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.0).unwrap();
    scene.environment = Some(environment.handle());
    scene.environment_intensity = 0.6;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 1.0, 0.0);
    controls.enable_damping = true;
    controls.auto_rotate_speed = 0.8;
    controls.update(&mut camera, None);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    // post processing

    let mut render_pipeline = RenderPipeline::new();

    // The execution order for this pipeline is: Pre-Pass -> SSR -> Temporal
    // Reprojection -> Denoise -> Beauty -> AA.

    // The normals take the color attachment, so the pre-pass does not compute
    // lighting. `normalView`, `metalness` and `roughness` are per-material
    // expressions, so deferred (`docs/nodes.md` §23).
    let mut pre_pass = pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_octahedral(normal_view()));
    pre_pass_mrt.set_deferred("metalrough", || vec2_join(vec![metalness(), roughness()]));
    pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
    pre_pass.set_mrt(pre_pass_mrt);

    // Octahedral normals can't be filtered across their folds. An attachment
    // is a clone of the output as it is when first asked for, so `velocity`
    // and `metalrough`, asked for after this, are nearest-filtered too.
    let normal_texture = pre_pass.texture_named("output");
    normal_texture.set_format(wgpu::TextureFormat::Rg16Float);
    normal_texture.set_min_filter(MinFilter::Nearest);
    normal_texture.set_mag_filter(TextureFilter::Nearest);

    let pre_pass_depth = pre_pass.depth_texture();
    let velocity_texture = pre_pass.texture_named("velocity");

    let normal_decode = |value: NodeRef| unpack_octahedral_to_normal(value.swizzle("rg"));
    let scene_normal = {
        let normal_texture = normal_texture.clone();
        sample(move |uv| normal_decode(texture_uv(&normal_texture, uv)))
    };
    let pre_pass_metal_rough = pre_pass.texture_node("metalrough");

    // Optimize bandwidth: `UnsignedByteType`, `RGFormat`.
    let metal_rough_texture = pre_pass.texture_named("metalrough");
    metal_rough_texture.set_format(wgpu::TextureFormat::Rg8Unorm);

    velocity_texture.set_format(wgpu::TextureFormat::Rgba16Float);

    // Beauty, defined before SSR since SSR traces the previous frame of it.
    let beauty_pass = pass(scene.clone(), camera.clone());

    // ssr

    let ssr_node = ssr(
        &reprojected_beauty(&beauty_pass, &pre_pass),
        &pre_pass_depth,
        &scene_normal,
        SsrOptions::new()
            .with_stochastic(true)
            .with_roughness(pre_pass_metal_rough.y())
            .with_binary_refine(PARAMS.binary_refine),
        camera.clone(),
    );
    let ssr_texture = ssr_node.render_target().texture();
    let ssr_hit_distance = ssr_node
        .hit_distance_texture()
        .expect("a stochastic SSR has a hit distance");

    // denoise

    let temporal_reproject_node = temporal_reproject(
        &ssr_texture,
        &pre_pass_depth,
        &normal_texture,
        &velocity_texture,
        camera.clone(),
        TemporalReprojectOptions {
            mode: TemporalReprojectMode::Specular,
            accumulate: false,
            normal_decode: Some(Rc::new(normal_decode)),
            hit_distance: Some(ssr_hit_distance.clone()),
            ..TemporalReprojectOptions::default()
        },
    );
    temporal_reproject_node.max_frames().set(vec![16.0]);
    temporal_reproject_node.clamp_intensity().set(vec![0.25]);

    let denoise_node = recurrent_denoise(
        &temporal_reproject_node.texture(),
        camera.clone(),
        RecurrentDenoiseOptions {
            depth: Some(pre_pass_depth.clone()),
            normal: Some(Rc::new(move |uv| scene_normal.sample(uv))),
            raw: Some(ssr_texture),
            hit_distance: Some(Rc::new(move |uv| texture_uv(&ssr_hit_distance, uv))),
            metal_roughness: Some(Rc::new(move |uv| texture_uv(&metal_rough_texture, uv))),
            // `inputTexture.passNode.getFrameWeightNode()`.
            frame_weight: Some(temporal_reproject_node.frame_weight_texture()),
            mode: DenoiseMode::Specular,
            accumulate: true,
            ..RecurrentDenoiseOptions::default()
        },
    );
    denoise_node.depth_phi().set(vec![20.0]);
    denoise_node.normal_phi().set(vec![0.3]);
    denoise_node.radius().set(vec![1.5]);
    denoise_node.alpha_phi().set(vec![5.0]);
    denoise_node.strength().set(vec![0.725]);
    denoise_node.adaptive_trust().set(vec![1.0]);

    temporal_reproject_node.set_history_texture(Some(denoise_node.render_target()));

    // The materials shade the reflection with their BRDF and fill the
    // remaining coverage with the environment.
    let (denoise_enabled_uniform, denoise_enabled) =
        uniform_settable(Type::F32, vec![f64::from(u8::from(PARAMS.denoise))]);
    beauty_pass.set_context_indirect_specular(mix(
        ssr_node.sample(screen_uv()),
        texture_uv(&denoise_node.texture(), screen_uv()),
        denoise_enabled_uniform,
    ));

    let temporal_aa = traa(
        &beauty_pass.texture(),
        &pre_pass_depth,
        &velocity_texture,
        camera.clone(),
    );
    // TRAA claims the pipeline's view offset, as it does on the page, where
    // the output node's setup reaches it first; the reprojection then stands
    // down.
    temporal_aa.attach(&mut render_pipeline);
    temporal_reproject_node.attach(&mut render_pipeline);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        time: 0.0,
        floor,
        spheres,
        torus_knot,
        pre_pass,
        beauty_pass,
        ssr_node,
        temporal_reproject_node,
        denoise_node,
        denoise_enabled,
        temporal_aa,
        render_pipeline,
    };
    update_parameters(&app);
    update_output(&mut app);
    app
}

/// The page's `updateParameters()`, with `params` as the GUI leaves them.
pub fn update_parameters(app: &App) {
    app.ssr_node.quality().set(vec![PARAMS.quality]);
    app.ssr_node.set_binary_refine(PARAMS.binary_refine);
    app.ssr_node.max_distance().set(vec![PARAMS.max_distance]);
    app.ssr_node.thickness().set(vec![PARAMS.thickness]);

    app.denoise_node.luma_phi().set(vec![PARAMS.luma_phi]);
}

/// The page's `updateOutput()`, for its `Beauty` output with TRAA on.
pub fn update_output(app: &mut App) {
    app.render_pipeline.output_node = Some(app.temporal_aa.node());
    app.render_pipeline.output_color_transform = true;
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta().min(0.05);

    if PARAMS.animate {
        app.time += delta;
    }
    let time = app.time;

    for (i, sphere) in app.spheres.iter().enumerate() {
        let i = i as f64;
        let mut sphere = sphere.borrow_mut();
        sphere.set_rotation(time * 0.35, time * (0.7 + i * 0.2), 0.25);
        sphere.position.y = 1.1 + (time * 1.4 + i).sin() * 0.18;
    }

    {
        let mut torus_knot = app.torus_knot.borrow_mut();
        torus_knot.position.set(time.sin() * 3.5, 1.3, -1.5);
        torus_knot.set_rotation(time * 0.5, time, 0.0);
    }

    app.controls.auto_rotate = PARAMS.orbit;
    app.controls
        .update(&mut app.camera.borrow_mut(), Some(delta));

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`. Every history restarts at the new size on
/// the next frame.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The orbit controls, for a host delivering pointer events.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so the frame this writes does not depend on how long
    // `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_postprocessing_ssr_animation.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
