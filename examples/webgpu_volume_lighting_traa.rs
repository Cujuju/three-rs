//! Port of `three.js/examples/webgpu_volume_lighting_traa.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2`, so
//! `window.innerWidth` / `innerHeight` are 800 and 500.
//!
//! The scene of `webgpu_volume_lighting`, with its fog drawn at full size
//! among the other objects. Few steps leave the march banded, so each pixel
//! starts its ray at an offset that changes with the frame, and [`traa`]
//! averages the frames. The rays stop at the depth of a pre pass, which draws
//! the opaque objects alone; the anti-aliasing reprojects by that depth too.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::halton::halton_sequence;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::Side;
use three_rs::nodes::display::{traa, TraaNode};
use three_rs::nodes::mrt;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    depth_texture_sample, float, fract, interleaved_gradient_noise, mix, output_property,
    screen_coordinate, screen_uv, texture_3d, uniform_settable, vec2_join, vec3_join,
};
use three_rs::nodes::velocity::velocity;
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::depth_pass;
use three_rs::textures::{DepthTexture, Wrapping};
use three_rs::utils::now_ms;
use three_rs::{
    box_geometry, pass, plane_geometry, teapot_geometry, Background, Color, Data3DTexture, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, MinFilter, ObjectRef, PassNode,
    PerspectiveCamera, PointLight, RenderPipeline, Renderer, RendererParameters, Scene, SpotLight,
    TextureFilter, TextureLoader, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// The page leaves `setPixelRatio()` commented out, so its ratio is 1. The
/// browser shell reads this.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `const size = 128;`
pub const SIZE: u32 = 128;

/// The page's Perlin noise, x fastest. The store into a `Uint8Array`
/// truncates; the value never leaves `[ 0, 256 )` here.
pub fn volume_data() -> Vec<u8> {
    let size = f64::from(SIZE);
    let scale = 10.0;
    let repeat_factor = 5.0;
    let perlin = ImprovedNoise::new();
    let at = |i: u32| f64::from(i) / size * repeat_factor * scale;
    let mut data = Vec::with_capacity((SIZE * SIZE * SIZE) as usize);
    for z in 0..SIZE {
        for y in 0..SIZE {
            for x in 0..SIZE {
                data.push((128.0 + 128.0 * perlin.noise(at(x), at(y), at(z))) as u8);
            }
        }
    }
    data
}

/// `createTexture3D()`. `wrapR` is not set on the page, so the volume repeats
/// across and up but clamps in depth.
pub fn create_texture_3d() -> Data3DTexture {
    let texture = Data3DTexture::new(
        volume_data(),
        SIZE,
        SIZE,
        SIZE,
        wgpu::TextureFormat::R8Unorm,
    );
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat, Wrapping::ClampToEdge);
    texture.set_needs_update();
    texture
}

/// What the page and its sliders write in the volume's material.
pub struct Parameters {
    /// "step count".
    pub steps: SettableValue,
    /// "smoke amount".
    pub smoke_amount: SettableValue,
    /// `temporalOffset`.
    temporal_offset: SettableValue,
    /// `temporalRotation`.
    temporal_rotation: SettableValue,
    /// `shaderTime`.
    shader_time: SettableValue,
    /// "animated".
    pub animated: bool,
    /// "TRAA". Change it with [`set_traa`].
    pub traa: bool,
}

/// The page's `volumetricMaterial` and the values it is given each frame.
pub fn volumetric_material(
    noise_texture_3d: &Data3DTexture,
    pre_pass_depth: &DepthTexture,
) -> (MeshBasicNodeMaterial, Parameters) {
    let (smoke_amount, smoke_amount_value) = uniform_settable(Type::F32, vec![2.0]);
    let steps = SettableValue::new(vec![12.0]);

    // Temporal dithering using Interleaved Gradient Noise (IGN) + Halton sequence
    let (temporal_offset, temporal_offset_value) = uniform_settable(Type::F32, vec![0.0]);
    let (temporal_rotation, temporal_rotation_value) = uniform_settable(Type::F32, vec![0.0]);
    let (shader_time, shader_time_value) = uniform_settable(Type::F32, vec![0.0]);

    let temporal_jitter_2d = vec2_join(vec![temporal_offset.clone(), temporal_rotation]);

    let noise = texture_3d(noise_texture_3d, float(0.0));
    let material = VolumeNodeMaterial {
        steps: steps.clone(),
        offset_node: Some(fract(
            interleaved_gradient_noise(screen_coordinate().add(temporal_jitter_2d.mul(100.0)))
                .add(temporal_offset),
        )),
        scattering_node: Some(Rc::new(move |position_ray: &NodeRef| {
            let time_scaled =
                vec3_join(vec![shader_time.clone(), float(0.0), shader_time.mul(0.3)]);
            let sample_grain = |scale: f64, time_scale: f64| {
                let at = position_ray.add(time_scaled.mul(time_scale)).mul(scale);
                noise.sample(at.modulo(1.0)).x().add(0.5)
            };
            let density = sample_grain(0.1, 1.0)
                .mul(sample_grain(0.05, 1.0))
                .mul(sample_grain(0.02, 2.0));
            // `smokeAmount.mix( 1, density )`
            mix(1.0, density, smoke_amount.clone())
        })),
        // Apply depth to volumetric material for proper occlusion
        depth_node: Some(depth_texture_sample(pre_pass_depth, screen_uv())),
        ..VolumeNodeMaterial::default()
    };
    (
        material.build(),
        Parameters {
            steps,
            smoke_amount: smoke_amount_value,
            temporal_offset: temporal_offset_value,
            temporal_rotation: temporal_rotation_value,
            shader_time: shader_time_value,
            animated: true,
            traa: true,
        },
    )
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub volumetric_mesh: ObjectRef,
    pub teapot: ObjectRef,
    pub point_light: ObjectRef,
    pub spot_light: ObjectRef,
    pub parameters: Parameters,
    pub pre_pass: PassNode,
    pub scene_pass: PassNode,
    pub traa_pass: TraaNode,
    pub render_pipeline: RenderPipeline,
    /// `_haltonOffsets`: Halton(2, 3) offsets, the same 32 as TRAA's jitter.
    halton_offsets: Vec<[f64; 2]>,
    frame_count: usize,
    animation_time: f64,
    last_time: f64,
}

pub fn init() -> App {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    // The page leaves the pixel ratio at 1, for speed.
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 2.0;
    renderer.shadow_map_enabled = true;

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(-8.0, 1.0, -6.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_distance = 40.0;
    controls.min_distance = 2.0;

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    // Pre-Pass: Opaque objects only (volumetric is transparent, excluded automatically)
    //
    // The page makes this pass after the scene and only then gives the
    // material its `depthNode`; here a material's nodes are fixed when it is
    // built.
    let mut pre_pass = depth_pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);
    let pre_pass_depth = pre_pass.depth_texture();

    // Volumetric Fog Area

    let noise_texture_3d = create_texture_3d();
    let (material, parameters) = volumetric_material(&noise_texture_3d, &pre_pass_depth);

    let volumetric_mesh = Mesh::new(Rc::new(box_geometry(20.0, 10.0, 20.0, 1, 1, 1)), material);
    {
        let mut mesh = volumetric_mesh.borrow_mut();
        mesh.receive_shadow = true;
        mesh.position.y = 2.0;
    }
    scene.borrow().add(&volumetric_mesh);

    // Objects

    let white = || MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let mut teapot_material = white();
    teapot_material.side = Side::Double;
    let teapot = Mesh::new(Rc::new(teapot_geometry(0.8, 18)), teapot_material);
    teapot.borrow_mut().cast_shadow = true;
    scene.borrow().add(&teapot);

    let floor = Mesh::new(Rc::new(plane_geometry(100.0, 100.0, 1, 1)), white());
    {
        let mut floor = floor.borrow_mut();
        floor.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        floor.position.y = -3.0;
        floor.receive_shadow = true;
    }
    scene.borrow().add(&floor);

    // Lights

    let point_light = PointLight::new(Color::from_hex(0xf9bb50), 3.0, 100.0);
    {
        let mut object = point_light.borrow_mut();
        object.cast_shadow = true;
        object.position.set(0.0, 1.4, 0.0);
    }
    scene.borrow().add(&point_light);

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 100.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(2.5, 5.0, 2.5);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.angle = std::f64::consts::PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        light.map = Some(
            TextureLoader::new()
                .load(examples_dir().join("textures/colors.png"))
                .unwrap(),
        );
        let shadow = light.shadow.as_mut().unwrap();
        shadow.intensity = 0.98;
        shadow.map_size.set(1024.0, 1024.0);
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(15.0);
        shadow.focus = 1.0;
    }
    scene.borrow().add(&spot_light);

    // Render Pipeline

    let mut render_pipeline = RenderPipeline::new();

    // Scene Pass: Full scene including volumetric with MRT

    let scene_pass = pass(scene.clone(), camera.clone());
    scene_pass.set_mrt(mrt(vec![
        ("output", output_property()),
        ("velocity", velocity()),
    ]));

    // A texture node takes its type from the format, so it is set before
    // the node is made.
    let velocity_texture = scene_pass.texture_named("velocity");
    velocity_texture.set_format(wgpu::TextureFormat::Rg16Float);
    let _ = scene_pass.texture_node("velocity");

    let traa_pass = traa(
        &scene_pass.texture(),
        &pre_pass_depth,
        &velocity_texture,
        camera.clone(),
    );
    traa_pass.attach(&mut render_pipeline);

    render_pipeline.output_node = Some(traa_pass.node());

    App {
        renderer,
        scene,
        camera,
        controls,
        volumetric_mesh,
        teapot,
        point_light,
        spot_light,
        parameters,
        pre_pass,
        scene_pass,
        traa_pass,
        render_pipeline,
        halton_offsets: halton_sequence(2, 3, 32),
        frame_count: 0,
        animation_time: 0.0,
        last_time: now_ms(),
    }
}

/// The "TRAA" checkbox: show the averaged frames, or the scene pass as drawn.
pub fn set_traa(app: &mut App, traa: bool) {
    app.parameters.traa = traa;
    app.render_pipeline.output_node = Some(if traa {
        app.traa_pass.node()
    } else {
        app.scene_pass.texture_node("output")
    });
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let current_time = now_ms();
    let delta = (current_time - app.last_time) * 0.001;
    app.last_time = current_time;

    // Update temporal uniforms - synced with TRAA's Halton sequence for optimal accumulation
    let [offset, rotation] = app.halton_offsets[app.frame_count % app.halton_offsets.len()];
    app.parameters.temporal_offset.set(vec![offset]);
    app.parameters.temporal_rotation.set(vec![rotation]);
    app.frame_count += 1;

    if app.parameters.animated {
        app.animation_time += delta;
    }
    let time = app.animation_time;
    app.parameters.shader_time.set(vec![time]);

    let scale = 2.4;

    app.point_light.borrow_mut().position.set(
        (time * 0.7).sin() * scale,
        (time * 0.5).cos() * scale,
        (time * 0.3).cos() * scale,
    );

    app.spot_light.borrow_mut().position.x = (time * 0.3).cos() * scale;
    app.spot_light.look_at(&Vector3::ZERO);

    app.teapot.borrow_mut().set_rotation(0.0, time * 0.2, 0.0);

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_volume_lighting_traa.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
