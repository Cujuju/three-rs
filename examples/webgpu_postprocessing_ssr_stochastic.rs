//! Port of `three.js/examples/webgpu_postprocessing_ssr_stochastic.html`,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! The Warkarma dungeon, lit by a shadowed sun and the quarry HDR. A pre-pass
//! draws octahedral normals, metalness/roughness and velocity; stochastic
//! [`ssr`] traces one jittered ray per pixel through the previous frame's
//! beauty ([`reprojected_beauty`]); [`temporal_reproject`] reprojects the
//! denoised history onto it and [`recurrent_denoise`] filters the result and
//! feeds it back. The beauty pass's materials then shade that reflection in
//! place of the environment they would have sampled
//! (`builtinIndirectSpecularContext()`). The beauty is graded (AgX, contrast,
//! saturation, gamma) and resolved by [`traa`] and [`sharpen`].
//!
//! The reflection is of the *previous* frame, and three draws the first one,
//! which is the one its e2e harness takes, before the reprojection has been
//! set up: the denoised reflection is black with full coverage, so the
//! materials get no environment specular at all.
//! `docs/webgpu_postprocessing_ssr_stochastic-progress.md` has what is gated
//! past it.
//!
//! Differences from the page:
//!
//! - The model and the HDR load synchronously, where the callbacks would run.
//! - `directionalLight.shadow.autoUpdate = false` has no counterpart: the
//!   shadow map is re-rendered every frame, to the same result.
//! - `plainPass`, the reference without SSR, is not built: only the
//!   comparison view renders it.
//! - The GUI and the other outputs are not ported; the defaults are, through
//!   the page's own `applyParams()`, `applyPost()` and `updateOutputNode()`.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::{render_output, ToneMapping};
use three_rs::nodes::display::{
    convert_to_texture, recurrent_denoise, reprojected_beauty, sharpen, ssr, temporal_reproject,
    traa, DenoiseMode, RecurrentDenoiseNode, RecurrentDenoiseOptions, RttNode, SharpenNode,
    SsrNode, SsrOptions, TemporalReprojectMode, TemporalReprojectNode, TemporalReprojectOptions,
    TraaNode,
};
use three_rs::nodes::mrt;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    float, metalness, mix, normal_view, pack_normal_to_octahedral, roughness, sample, saturation,
    screen_uv, texture_uv, uniform_settable, unpack_octahedral_to_normal, vec2_join, vec3_join,
    vec4_join,
};
use three_rs::nodes::velocity::{velocity, velocity_view_z};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::Background;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    pass, Color, DirectionalLight, PassNode, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene,
};

/// `window.innerWidth` of three's e2e harness.
pub const INNER_WIDTH: f64 = 800.0;
/// `window.innerHeight` of three's e2e harness.
pub const INNER_HEIGHT: f64 = 500.0;
/// The page never calls `renderer.setPixelRatio()`, so the canvas is at CSS
/// size.
pub const DPR: f64 = 1.0;

/// `params.ssr`, the GUI's starting values.
pub struct SsrParams {
    pub enabled: bool,
    pub resolution_scale: f64,
    pub quality: f64,
    pub mirror_bias: f64,
    pub max_distance: f64,
    pub intensity: f64,
    pub thickness: f64,
    pub max_luminance: f64,
    pub binary_refine: bool,
    pub step_exponent: f64,
    pub screen_edge_fade: f64,
}

/// `params.temporalReproject`.
pub struct TemporalReprojectParams {
    pub max_frames: f64,
    pub clamp_intensity: f64,
    pub flicker_suppression: f64,
    pub hit_point_reprojection: bool,
}

/// `params.denoise`.
pub struct DenoiseParams {
    pub enabled: bool,
    pub luma_phi: f64,
    pub depth_phi: f64,
    pub normal_phi: f64,
    pub roughness_phi: f64,
    pub radius: f64,
    pub alpha_phi: f64,
    pub strength: f64,
    pub adapt: f64,
    pub smooth_disocclusions: bool,
    pub flicker_suppression: f64,
    pub adaptive_trust: f64,
}

/// `params.post.grading`. `toneMapping` is always `'AgX'`.
pub struct GradingParams {
    pub exposure: f64,
    pub gamma: f64,
    pub contrast: f64,
    pub saturation: f64,
}

/// The page's `params`. `output` is 0 (`Beauty`), the only output ported,
/// and `post.traa` is on.
pub struct Params {
    pub roughness: f64,
    pub environment_intensity: f64,
    pub ssr: SsrParams,
    pub temporal_reproject: TemporalReprojectParams,
    pub denoise: DenoiseParams,
    pub grading: GradingParams,
}

pub const PARAMS: Params = Params {
    roughness: 0.3,
    environment_intensity: 1.0,
    ssr: SsrParams {
        enabled: true,
        resolution_scale: 1.0,
        quality: 0.25,
        mirror_bias: 0.0,
        max_distance: 0.4,
        intensity: 1.0,
        thickness: 0.1,
        max_luminance: 35.0,
        binary_refine: false,
        step_exponent: 3.0,
        screen_edge_fade: 0.2,
    },
    temporal_reproject: TemporalReprojectParams {
        max_frames: 16.0,
        clamp_intensity: 0.25,
        flicker_suppression: 1.0,
        hit_point_reprojection: true,
    },
    denoise: DenoiseParams {
        enabled: true,
        luma_phi: 0.75,
        depth_phi: 20.0,
        normal_phi: 0.3,
        roughness_phi: 100.0,
        radius: 1.5,
        alpha_phi: 5.0,
        strength: 0.725,
        adapt: 0.5,
        smooth_disocclusions: true,
        flicker_suppression: 1.0,
        adaptive_trust: 1.0,
    },
    grading: GradingParams {
        exposure: 1.57,
        gamma: 0.89,
        contrast: 1.31,
        saturation: 1.0,
    },
};

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

fn flag(value: bool) -> Vec<f64> {
    vec![f64::from(u8::from(value))]
}

/// Everything `init()` builds and `animate()` uses.
pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with the passes and every node of the chain; `traa_node`
    /// jitters it.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// `scene.environment`, the HDR PMREM-filtered.
    pub environment: PmremEnvironment,
    pub pre_pass: PassNode,
    pub beauty_pass: PassNode,
    pub ssr_node: SsrNode,
    pub temporal_reproject_node: TemporalReprojectNode,
    pub denoise_node: RecurrentDenoiseNode,
    /// The node `builtinIndirectSpecularContext()` is given.
    pub ssr_context: NodeRef,
    /// `denoiseEnabled`: 0 shades the raw rays, 1 the denoised reflection.
    pub denoise_enabled: SettableValue,
    /// `applyGrading( beautyPassColor )` as a texture, TRAA's beauty.
    pub graded: RttNode,
    /// `traa( … )`, which owns the pipeline's view offset.
    pub traa_node: TraaNode,
    /// `sharpen( temporal, 0 )`, the output node.
    pub sharpen_node: SharpenNode,
    pub gamma: SettableValue,
    pub contrast: SettableValue,
    pub saturation: SettableValue,
    pub render_pipeline: RenderPipeline,
}

/// `applyGrading( source )`: AgX through `renderOutput()`, then contrast
/// about mid-grey, saturation and gamma.
fn apply_grading(
    source: NodeRef,
    contrast: NodeRef,
    saturation_adjustment: NodeRef,
    gamma: NodeRef,
) -> NodeRef {
    let rgb = source.rgb();
    let rgb = render_output(vec4_join(vec![rgb, float(1.0)]), ToneMapping::AgX).rgb();
    let rgb = rgb.sub(0.5).mul(contrast).add(0.5);
    let rgb = saturation(rgb, saturation_adjustment);
    let rgb = rgb.max(0.0).pow(float(1.0).div(gamma));
    vec4_join(vec![rgb, float(1.0)])
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 8.0);
    camera.node.borrow_mut().position.set(
        0.9210513838983053,
        0.16195074025403253,
        0.431687274895316,
    );

    let mut scene = Scene::new();

    // `loader.load( 'models/gltf/dungeon_warkarma.glb', … )`. The callback
    // scales the model down, makes everything cast and receive shadows,
    // flattens the roughness and drops the normal maps.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/dungeon_warkarma.glb"))
        .expect("dungeon_warkarma.glb");
    gltf.scene.borrow_mut().scale.multiply_scalar(0.1);
    gltf.scene.traverse(&mut |child| {
        let mut object = child.borrow_mut();
        let Some(mesh) = object.mesh_mut() else {
            return;
        };
        if mesh.material.is_none() && mesh.materials.is_empty() {
            return;
        }
        for material in mesh.material.iter_mut().chain(mesh.materials.iter_mut()) {
            material.roughness = PARAMS.roughness;
            material.normal_map = None;
        }
        object.cast_shadow = true;
        object.receive_shadow = true;
    });
    scene.add(&gltf.scene);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AgX;
    renderer.tone_mapping_exposure = PARAMS.grading.exposure;
    renderer.shadow_map_enabled = true;

    // `new HDRLoader().setPath( 'textures/equirectangular/' ).loadAsync(
    // 'quarry_01_1k.hdr' )`: the background and the environment.
    let hdr_texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/quarry_01_1k.hdr"))
        .expect("quarry_01_1k.hdr");
    scene.background = Some(Background::Equirectangular(hdr_texture.clone()));
    let mut environment = PmremEnvironment::from_equirectangular(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());
    scene.environment_intensity = PARAMS.environment_intensity;

    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 20.0);
    {
        let mut object = directional_light.borrow_mut();
        object.position.set(-10.9, 2.2, 10.75);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 4096.0;
        shadow.map_size.y = 4096.0;
        shadow.camera.set_bounds(-1.75, 1.75, 1.75, -1.75);
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(50.0);
        shadow.bias = -0.0005;
    }
    scene.add(&directional_light);

    // The controls are made before the pipeline here, where the camera is
    // still unshared; nothing in between reads its orientation. Then the
    // page's initial camera transform: `animate()`'s first
    // `controls.update()` turns the camera to the new target, so the
    // rotation set here is overridden, as on the page.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.update(&mut camera, None);
    {
        let mut node = camera.node.borrow_mut();
        node.position
            .set(1.259878548682251, 0.5391287340899181, -0.27217301481427114);
        node.set_rotation(
            -0.3158233106804791,
            0.26820684188431526,
            0.08637696823742165,
        );
    }
    controls
        .target
        .set(1.0258536154689288, 0.2746440590977971, -1.0815876858987743);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let mut render_pipeline = RenderPipeline::new();

    // The execution order for this pipeline is: Pre-Pass -> SSR -> Temporal
    // Reprojection -> Denoise -> Beauty -> TRAA.

    // Pre-pass: provides the data SSR and the denoiser need. The normals take
    // the color attachment, so the pre-pass does not compute lighting.
    // `normalView`, `metalness` and `roughness` are per-material expressions,
    // so deferred (`docs/nodes.md` §23).
    let mut pre_pass = pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_octahedral(normal_view()));
    pre_pass_mrt.set_deferred("metalrough", || vec2_join(vec![metalness(), roughness()]));
    pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
    pre_pass.set_mrt(pre_pass_mrt);

    // An attachment is a clone of the output as it is when first asked for,
    // so this order is the page's: `velocity` before the output is made
    // nearest-filtered, `metalrough` after it.
    let _ = pre_pass.texture_node("output");
    let pre_pass_depth = pre_pass.depth_texture();
    let velocity_texture = pre_pass.texture_named("velocity");

    // Octahedral normals can't be filtered across their folds.
    let normal_texture = pre_pass.texture_named("output");
    normal_texture.set_format(wgpu::TextureFormat::Rg16Float);
    normal_texture.set_min_filter(MinFilter::Nearest);
    normal_texture.set_mag_filter(TextureFilter::Nearest);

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
    let beauty_pass_color = beauty_pass.texture_node("output");

    // SSR traces the reprojected beauty of the previous frame and outputs
    // radiance with coverage.
    let ssr_node = ssr(
        &reprojected_beauty(&beauty_pass, &pre_pass),
        &pre_pass_depth,
        &scene_normal,
        SsrOptions::new()
            .with_stochastic(true)
            .with_roughness(pre_pass_metal_rough.y())
            .with_binary_refine(PARAMS.ssr.binary_refine),
        camera.clone(),
    );
    let ssr_texture = ssr_node.render_target().texture();
    let ssr_hit_distance = ssr_node
        .hit_distance_texture()
        .expect("a stochastic SSR has a hit distance");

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
    temporal_reproject_node.set_history_texture(Some(denoise_node.render_target()));

    // The materials shade the reflection with their BRDF and fill the
    // remaining coverage with the environment.
    let (denoise_enabled_uniform, denoise_enabled) = uniform_settable(Type::F32, vec![1.0]);
    let ssr_context = mix(
        ssr_node.sample(screen_uv()),
        texture_uv(&denoise_node.texture(), screen_uv()),
        denoise_enabled_uniform,
    );

    let (gamma_uniform, gamma) = uniform_settable(Type::F32, vec![PARAMS.grading.gamma]);
    let (contrast_uniform, contrast) = uniform_settable(Type::F32, vec![PARAMS.grading.contrast]);
    let (saturation_uniform, saturation) =
        uniform_settable(Type::F32, vec![PARAMS.grading.saturation]);

    // `applyPostProcessing( beautyPassColor )`: `sharpen( traa( applyGrading(
    // source ), prePassDepth, prePassVelocity, camera ), 0 )`. TRAA's beauty
    // is a texture here, so its `convertToTexture()` is explicit.
    let graded = convert_to_texture(apply_grading(
        beauty_pass_color,
        contrast_uniform,
        saturation_uniform,
        gamma_uniform,
    ));
    let traa_node = traa(
        &graded.texture(),
        &pre_pass_depth,
        &velocity_texture,
        camera.clone(),
    );
    // TRAA claims the pipeline's view offset, as it does on the page, where
    // the output node's setup reaches it first; the reprojection then stands
    // down.
    traa_node.attach(&mut render_pipeline);
    temporal_reproject_node.attach(&mut render_pipeline);
    let sharpen_node = sharpen(traa_node.node(), 0.0, false);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        pre_pass,
        beauty_pass,
        ssr_node,
        temporal_reproject_node,
        denoise_node,
        ssr_context,
        denoise_enabled,
        graded,
        traa_node,
        sharpen_node,
        gamma,
        contrast,
        saturation,
        render_pipeline,
    };
    apply_params(&app);
    apply_post(&mut app);
    update_output_node(&mut app, PARAMS.ssr.enabled);
    app
}

/// The page's `applyParams()`, with `params` as the GUI leaves them.
pub fn apply_params(app: &App) {
    let ssr = &PARAMS.ssr;
    let node = &app.ssr_node;
    node.set_resolution_scale(ssr.resolution_scale);
    node.quality().set(vec![ssr.quality]);
    node.mirror_bias().set(vec![ssr.mirror_bias]);
    node.set_step_exponent(ssr.step_exponent);
    node.set_binary_refine(ssr.binary_refine);
    node.max_distance().set(vec![ssr.max_distance]);
    node.intensity().set(vec![ssr.intensity]);
    node.thickness().set(vec![ssr.thickness]);
    node.max_luminance().set(vec![ssr.max_luminance]);
    node.screen_edge_fade().set(vec![ssr.screen_edge_fade]);

    let reproject = &PARAMS.temporal_reproject;
    let node = &app.temporal_reproject_node;
    node.max_frames().set(vec![reproject.max_frames]);
    node.clamp_intensity().set(vec![reproject.clamp_intensity]);
    node.flicker_suppression()
        .set(vec![reproject.flicker_suppression]);
    node.hit_point_reprojection()
        .set(flag(reproject.hit_point_reprojection));

    let denoise = &PARAMS.denoise;
    let node = &app.denoise_node;
    node.luma_phi().set(vec![denoise.luma_phi]);
    node.depth_phi().set(vec![denoise.depth_phi]);
    node.normal_phi().set(vec![denoise.normal_phi]);
    node.roughness_phi().set(vec![denoise.roughness_phi]);
    node.radius().set(vec![denoise.radius]);
    app.denoise_enabled.set(flag(denoise.enabled));
    node.alpha_phi().set(vec![denoise.alpha_phi]);
    node.strength().set(vec![denoise.strength]);
    node.adapt().set(vec![denoise.adapt]);
    node.smooth_disocclusions()
        .set(flag(denoise.smooth_disocclusions));
    node.flicker_suppression()
        .set(vec![denoise.flicker_suppression]);
    node.adaptive_trust().set(vec![denoise.adaptive_trust]);
}

/// The page's `applyPost()`.
pub fn apply_post(app: &mut App) {
    let grading = &PARAMS.grading;
    app.gamma.set(vec![grading.gamma]);
    app.contrast.set(vec![grading.contrast]);
    app.saturation.set(vec![grading.saturation]);
    app.renderer.tone_mapping = ToneMapping::AgX;
    app.renderer.tone_mapping_exposure = grading.exposure;
}

/// The page's `updateOutputNode()`, for its `Beauty` output and its SSR
/// `Enabled` box.
pub fn update_output_node(app: &mut App, ssr_enabled: bool) {
    if ssr_enabled {
        app.beauty_pass
            .set_context_indirect_specular(app.ssr_context.clone());
    } else {
        app.beauty_pass.clear_context_indirect_specular();
    }
    app.render_pipeline.output_color_transform = false;
    app.render_pipeline.output_node = Some(app.sharpen_node.node());
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);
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
        .unwrap_or_else(|| "target/webgpu_postprocessing_ssr_stochastic.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
