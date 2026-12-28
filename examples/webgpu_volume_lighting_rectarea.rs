//! Port of `three.js/examples/webgpu_volume_lighting_rectarea.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Three coloured `RectAreaLight`s turn above a floor of alternating
//! roughness, inside a box of noisy fog. A `VolumeNodeMaterial` marches the
//! fog in a quarter-size pass with no depth buffer, and stops its rays at the
//! scene pass's depth. That pass is blurred and laid over the scene.
//!
//! The clock is pinned under the harness, so `timer.getDelta()` is 0 and the
//! panels keep the pose `init()` gives them.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::core::Layers;
use three_rs::lights::RectAreaLightNode;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::Side;
use three_rs::nodes::display::{bayer16, gaussian_blur, GaussianBlurNode};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    checker, depth_texture_sample, float, mix, screen_coordinate, screen_uv, texture_3d, time,
    uniform_settable, uv, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::PassOptions;
use three_rs::textures::{DepthTexture, Wrapping};
use three_rs::{
    box_geometry, pass, plane_geometry, torus_knot_geometry, Color, Data3DTexture, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, MinFilter, ObjectRef, PassNode,
    PerspectiveCamera, RectAreaLight, RenderPipeline, Renderer, RendererParameters, Scene,
    TextureFilter, Timer, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

const LAYER_VOLUMETRIC_LIGHTING: u32 = 10;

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

/// What the page's sliders write, but for the resolution scale, which is on
/// [`App::volumetric_pass`].
pub struct Parameters {
    /// "step count".
    pub steps: SettableValue,
    /// "denoise strength".
    pub denoise_strength: SettableValue,
    /// "fog intensity".
    pub volumetric_lighting_intensity: SettableValue,
    /// "smoke amount".
    pub smoke_amount: SettableValue,
    /// "denoise". Change it with [`set_denoise`].
    pub denoise: bool,
}

/// The page's `volumetricMaterial`, with the settable `steps` and
/// `smokeAmount`.
pub fn volumetric_material(
    noise_texture_3d: &Data3DTexture,
    scene_depth: &DepthTexture,
) -> (MeshBasicNodeMaterial, [SettableValue; 2]) {
    let (smoke_amount, smoke_amount_value) = uniform_settable(Type::F32, vec![2.0]);
    let steps = SettableValue::new(vec![12.0]);

    let noise = texture_3d(noise_texture_3d, float(0.0));
    let material = VolumeNodeMaterial {
        steps: steps.clone(),
        // Add dithering to reduce banding
        offset_node: Some(bayer16(screen_coordinate()).x()),
        // Return the amount of fog based on the noise texture
        scattering_node: Some(Rc::new(move |position_ray: &NodeRef| {
            let time_scaled = vec3_join(vec![time(), float(0.0), time().mul(0.3)]);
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
        // Apply occlusion depth of volumetric lighting based on the scene depth
        depth_node: Some(depth_texture_sample(scene_depth, screen_uv())),
        ..VolumeNodeMaterial::default()
    };
    (material.build(), [steps, smoke_amount_value])
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub volumetric_mesh: ObjectRef,
    /// `rectLight1` to `rectLight3`.
    pub rect_lights: [ObjectRef; 3],
    timer: Timer,
    pub parameters: Parameters,
    pub scene_pass: PassNode,
    pub volumetric_pass: PassNode,
    pub blurred_volumetric_pass: GaussianBlurNode,
    volumetric_lighting_intensity: NodeRef,
    pub render_pipeline: RenderPipeline,
}

/// `createRectLightMesh( rectLight )`: a panel lit from the front and dark
/// behind, as children of the light.
fn create_rect_light_mesh(rect_light: &ObjectRef) {
    let geometry = Rc::new(plane_geometry(4.0, 10.0, 1, 1));
    let mut front_material = MeshBasicNodeMaterial::new();
    front_material.color = rect_light.borrow().light().unwrap().light.color;
    front_material.side = Side::Back;
    let back_material = MeshStandardNodeMaterial::standard(Color::from_hex(0x111111), 1.0, 0.0);

    let back_side = Mesh::new(geometry.clone(), back_material);
    back_side.borrow_mut().position.set(0.0, 0.0, 0.08);

    let front_side = Mesh::new(geometry, front_material);
    front_side.borrow_mut().position.set(0.0, 0.0, 0.01);

    rect_light.add(&back_side);
    rect_light.add(&front_side);
}

pub fn init() -> App {
    RectAreaLightNode::set_ltc(RectAreaLightTexturesLib::init());

    let timer = Timer::new();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 2.0;
    renderer.shadow_map_enabled = true;

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 250.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, -15.0);
    let mut controls = OrbitControls::new(&mut camera);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    // The page makes this pass last and only then gives the material its
    // `depthNode`; here a material's nodes are fixed when it is built.
    let scene_pass = pass(scene.clone(), camera.clone());

    // Volumetric Fog Area

    let noise_texture_3d = create_texture_3d();
    let (material, [steps, smoke_amount]) =
        volumetric_material(&noise_texture_3d, &scene_pass.depth_texture());

    let volumetric_mesh = Mesh::new(Rc::new(box_geometry(50.0, 40.0, 50.0, 1, 1, 1)), material);
    {
        let mut mesh = volumetric_mesh.borrow_mut();
        mesh.receive_shadow = true;
        mesh.position.y = 20.0;
        mesh.layers.disable_all();
        mesh.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
    }
    scene.borrow().add(&volumetric_mesh);

    // Objects

    let rect_lights = [(0xff0000, -5.0), (0x00ff00, 0.0), (0x0000ff, 5.0)].map(|(hex, x)| {
        let light = RectAreaLight::new(Color::from_hex(hex), 5.0, 4.0, 10.0);
        {
            let mut object = light.borrow_mut();
            object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
            object.position.set(x, 6.0, 5.0);
        }
        scene.borrow().add(&light);
        light
    });
    rect_lights.iter().for_each(create_rect_light_mesh);

    let geo_floor = Rc::new(box_geometry(2000.0, 0.1, 2000.0, 1, 1, 1));
    let mut mat_std_floor = MeshStandardNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    mat_std_floor.roughness_node = Some(checker(uv().mul(400.0)));
    let msh_std_floor = Mesh::new(geo_floor, mat_std_floor);
    scene.borrow().add(&msh_std_floor);

    let geo_knot = Rc::new(torus_knot_geometry(1.5, 0.5, 200, 16, 2.0, 3.0));
    let mat_knot = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 0.0);
    let mesh_knot = Mesh::new(geo_knot, mat_knot);
    mesh_knot.borrow_mut().position.set(0.0, 5.5, 0.0);
    scene.borrow().add(&mesh_knot);

    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 5.0;
    controls.max_distance = 200.0;
    controls.target = mesh_knot.borrow().position;
    controls.update(&mut camera.borrow_mut(), None);

    // Post-Processing

    let (volumetric_lighting_intensity, volumetric_lighting_intensity_value) =
        uniform_settable(Type::F32, vec![1.0]);

    // Layers

    let mut volumetric_layer = Layers::new();
    volumetric_layer.disable_all();
    volumetric_layer.enable(LAYER_VOLUMETRIC_LIGHTING);

    // Volumetric Lighting Pass

    let mut options = PassOptions::default();
    options.depth_buffer = false;
    let volumetric_pass = PassNode::new_with_options(options);
    volumetric_pass.set_scene(scene.clone(), camera.clone());
    volumetric_pass.set_layers(volumetric_layer);
    volumetric_pass.set_resolution_scale(0.25);

    // Compose and Denoise

    let (denoise_strength, denoise_strength_value) = uniform_settable(Type::F32, vec![0.6]);
    // `gaussianBlur( volumetricPass, denoiseStrength )`: `sigma` is 4 by default.
    let blurred_volumetric_pass = gaussian_blur(
        &volumetric_pass.texture(),
        Some(denoise_strength),
        4,
        Default::default(),
    );

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        volumetric_mesh,
        rect_lights,
        timer,
        parameters: Parameters {
            steps,
            denoise_strength: denoise_strength_value,
            volumetric_lighting_intensity: volumetric_lighting_intensity_value,
            smoke_amount,
            denoise: true,
        },
        scene_pass,
        volumetric_pass,
        blurred_volumetric_pass,
        volumetric_lighting_intensity,
        render_pipeline: RenderPipeline::new(),
    };
    set_denoise(&mut app, true);
    app
}

/// `compose( volumetricNode )`.
fn compose(scene_pass: &NodeRef, volumetric: &NodeRef, intensity: &NodeRef) -> NodeRef {
    let volumetric = volumetric.mul(intensity);

    // The alpha of the volume is how much of the scene it hides
    vec4_join(vec![
        scene_pass
            .rgb()
            .mul(volumetric.a().one_minus().max(0.0))
            .add(volumetric.rgb()),
        float(1.0),
    ])
}

/// The "denoise" checkbox: compose the blurred fog, or the pass as drawn.
pub fn set_denoise(app: &mut App, denoise: bool) {
    app.parameters.denoise = denoise;
    let volumetric = if denoise {
        app.blurred_volumetric_pass.node()
    } else {
        app.volumetric_pass.node()
    };
    app.render_pipeline.output_node = Some(compose(
        &app.scene_pass.node(),
        &volumetric,
        &app.volumetric_lighting_intensity,
    ));
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let delta = app.timer.update().get_delta();

    for (light, speed) in app.rect_lights.iter().zip([-1.0, 0.5, 1.0]) {
        let mut light = light.borrow_mut();
        let r = light.rotation;
        light.set_rotation(r.x, r.y + speed * delta, r.z);
    }

    // `GaussianBlurNode` is not one of the nodes the renderer finds by itself.
    // Drawing it renders the volumetric pass, whose material samples the scene
    // pass's depth, so that is rendered first, as in three.
    if app.parameters.denoise {
        app.blurred_volumetric_pass.render(&mut app.renderer);
    }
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
        .unwrap_or_else(|| "target/webgpu_volume_lighting_rectarea.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
