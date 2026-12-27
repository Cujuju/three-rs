//! Port of `three.js/examples/webgpu_volume_caustics.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A golden glass duck throws its caustics on a black floor and through a box
//! of fog. The caustics are the duck's `cast_shadow_node`: a photograph of
//! some, looked up along the refracted view ray and drawn from the light into
//! the shadow map's colour target, up to 61 times brighter than white, so that
//! target is half float. Whatever receives the shadow is lit in that colour.
//! The fog is marched at half resolution and bloomed over the scene.
//!
//! The page also loads `hardwood2_diffuse.jpg` and gives it to nothing, so
//! this does not.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::core::Layers;
use three_rs::loaders::GltfLoader;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::Side;
use three_rs::nodes::display::{bayer16, bloom, BloomNode};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    depth_texture_sample, float, frame_id, light_view_position, mix, normal_view, position_view,
    position_view_direction, refract, screen_coordinate, screen_uv, texture_3d, texture_uv, time,
    to_var, uniform_settable, vec2_join, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::PassOptions;
use three_rs::textures::{DepthTexture, TextureType, Wrapping};
use three_rs::{
    box_geometry, pass, plane_geometry, Color, ColorSpace, Data3DTexture, Mesh,
    MeshBasicNodeMaterial, MeshPhysicalNodeMaterial, MeshStandardNodeMaterial, MinFilter,
    ObjectRef, PassNode, PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene,
    SpotLight, Texture, TextureFilter, TextureLoader,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

const LAYER_VOLUMETRIC_LIGHTING: u32 = 10;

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

/// The page's Inspector controls, and its two uniforms with none.
pub struct Parameters {
    /// "caustic occlusion", 0 to 20.
    pub caustic_occlusion: SettableValue,
    /// The caustics' copy of the duck's colour. Change it with
    /// [`set_material_color`].
    pub caustic_color: SettableValue,
    pub smoke_amount: SettableValue,
    pub volumetric_lighting_intensity: SettableValue,
}

/// `loader.load( './textures/opengameart/Caustic_Free.jpg' )`
pub fn load_caustic_map() -> Texture {
    let map = TextureLoader::new()
        .load(examples_dir().join("textures/opengameart/Caustic_Free.jpg"))
        .unwrap();
    map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    map.set_color_space(ColorSpace::Srgb);
    map
}

/// The page's `duck.material`, with the settable `causticOcclusion` and
/// caustic colour. `light` is the spot light's place among the scene's
/// lights, which is what `lightViewPosition( spotLight )` takes here.
pub fn duck_material(
    caustic_map: &Texture,
    light: usize,
) -> (MeshPhysicalNodeMaterial, [SettableValue; 2]) {
    let color = Color::from_hex(0xffd700);
    let ior = 1.5;

    let mut material = MeshPhysicalNodeMaterial::physical(color, 0.1, 0.0);
    material.side = Side::Double;
    material.transparent = true;
    material.transmission = 1.0;
    material.thickness = 0.25;
    material.ior = ior;

    // TSL Shader

    let (caustic_occlusion, caustic_occlusion_value) = uniform_settable(Type::F32, vec![1.0]);
    let (caustic_color, caustic_color_value) =
        uniform_settable(Type::Vec3, color.to_array().to_vec());

    let caustic_effect = {
        let refraction_vector = refract(
            position_view_direction().negate(),
            normal_view(),
            float(1.0).div(ior),
        )
        .normalize();
        let view_z = normal_view().z().pow(caustic_occlusion);

        let texture_uv_node = refraction_vector.xy().mul(0.6);

        let offset = normal_view().z().pow(-0.9).mul(0.004);
        let at = |x: NodeRef, y: NodeRef| {
            texture_uv(caustic_map, texture_uv_node.add(vec2_join(vec![x, y])))
        };

        let caustic_projection = vec3_join(vec![
            at(offset.negate(), float(0.0)).x(),
            at(float(0.0), offset.negate()).y(),
            at(offset.clone(), offset.clone()).z(),
        ]);

        let caustic = caustic_projection
            .mul(view_z.mul(60.0))
            .add(view_z)
            .mul(caustic_color);
        to_var(None, caustic)
    };

    material.cast_shadow_node = Some(caustic_effect.clone());

    // Custom emissive for illuminating backside of the mesh based on the
    // caustic effect and light direction
    let scattering_half = light_view_position(light).sub(position_view()).normalize();
    let scattering_dot = position_view_direction()
        .dot(scattering_half.negate())
        .saturate()
        .pow(3.0);
    material.emissive_node = Some(caustic_effect.mul(scattering_dot.add(0.1)).mul(0.02));

    (material, [caustic_occlusion_value, caustic_color_value])
}

/// The page's `volumetricMaterial`, with the settable `smokeAmount`.
pub fn volumetric_material(
    noise_texture_3d: &Data3DTexture,
    scene_depth: &DepthTexture,
) -> (MeshBasicNodeMaterial, SettableValue) {
    let (smoke_amount, smoke_amount_value) = uniform_settable(Type::F32, vec![3.0]);

    let noise = texture_3d(noise_texture_3d, float(0.0));
    let material = VolumeNodeMaterial {
        steps: SettableValue::new(vec![20.0]),
        // Add dithering to reduce banding
        offset_node: Some(bayer16(screen_coordinate().add(frame_id())).x()),
        // Return the amount of fog based on the noise texture
        scattering_node: Some(Rc::new(move |position_ray: &NodeRef| {
            let time_scaled = vec3_join(vec![time().mul(0.01), float(0.0), time().mul(0.03)]);
            let sample_grain = |scale: f64, time_scale: f64| {
                let at = position_ray.add(time_scaled.mul(time_scale)).mul(scale);
                noise.sample(at.modulo(1.0)).x().add(0.5)
            };
            let density = sample_grain(1.0, 1.0)
                .mul(sample_grain(0.5, 1.0))
                .mul(sample_grain(0.2, 2.0));
            // `smokeAmount.mix( 1, density )`
            mix(1.0, density, smoke_amount.clone())
        })),
        // Apply occlusion depth of volumetric lighting based on the scene depth
        depth_node: Some(depth_texture_sample(scene_depth, screen_uv())),
        ..VolumeNodeMaterial::default()
    };
    (material.build(), smoke_amount_value)
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// `gltf`, the duck file's scene.
    pub gltf: ObjectRef,
    pub spot_light: ObjectRef,
    pub parameters: Parameters,
    pub scene_pass: PassNode,
    pub volumetric_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.025, 5.0);
    camera.node.borrow_mut().position.set(-0.7, 0.2, 0.2);

    let scene = Scene::new();

    // Light

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(0.2, 0.3, 0.2);
        object.cast_shadow = true;
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
        let light = object.light_mut().unwrap();
        light.angle = std::f64::consts::PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_type = TextureType::HalfFloat; // For HDR Caustics
        shadow.map_size.set(1024.0, 1024.0);
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(1.0);
        shadow.intensity = 0.95;
    }
    scene.add(&spot_light);

    // Model / Textures

    // The loader decodes the file's Draco meshes itself.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/duck.glb"))
        .expect("duck.glb")
        .scene;
    gltf.borrow_mut().scale.set(0.5, 0.5, 0.5);
    scene.add(&gltf);

    let caustic_map = load_caustic_map();

    // Material

    let (material, [caustic_occlusion, caustic_color]) = duck_material(&caustic_map, 0);
    {
        let duck = gltf.children()[0].clone();
        let mut duck = duck.borrow_mut();
        duck.mesh_mut().expect("a mesh").material = Some(material);
        duck.cast_shadow = true;
    }

    // Ground

    let ground = Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0), 1.0, 0.0),
    );
    {
        let mut ground = ground.borrow_mut();
        ground.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        ground.receive_shadow = true;
    }
    scene.add(&ground);

    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_transmitted = true;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // Post-Processing

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.z = -0.05;
    controls.target.y = 0.02;
    controls.max_distance = 1.0;

    // Layers

    let (volumetric_lighting_intensity, volumetric_lighting_intensity_value) =
        uniform_settable(Type::F32, vec![0.7]);

    let mut volumetric_layer = Layers::new();
    volumetric_layer.disable_all();
    volumetric_layer.enable(LAYER_VOLUMETRIC_LIGHTING);

    // Scene Pass
    //
    // The page makes this pass after the fog and only then gives the material
    // its `depthNode`; here a material's nodes are fixed when it is built.

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());

    // Volumetric Fog Area

    let noise_texture_3d = create_texture_3d();
    let (material, smoke_amount) =
        volumetric_material(&noise_texture_3d, &scene_pass.depth_texture());

    let volumetric_mesh = Mesh::new(Rc::new(box_geometry(1.5, 0.5, 1.5, 1, 1, 1)), material);
    {
        let mut mesh = volumetric_mesh.borrow_mut();
        mesh.receive_shadow = true;
        mesh.position.y = 0.25;
        mesh.layers.disable_all();
        mesh.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
    }
    scene.borrow().add(&volumetric_mesh);

    // Volumetric Lighting Pass

    let mut options = PassOptions::default();
    options.depth_buffer = false;
    options.samples = Some(0);
    let volumetric_pass = PassNode::new_with_options(options);
    volumetric_pass.set_scene(scene.clone(), camera.clone());
    volumetric_pass.set_layers(volumetric_layer);
    volumetric_pass.set_resolution_scale(0.5);

    // Compose and Denoise

    // `bloom( volumetricPass, 1, 1, 0 )`
    let bloom_pass = bloom(volumetric_pass.node());
    bloom_pass.strength.set(vec![1.0]);
    bloom_pass.radius.set(vec![1.0]);
    bloom_pass.threshold.set(vec![0.0]);

    let scene_pass_color = scene_pass
        .node()
        .add(bloom_pass.node().mul(volumetric_lighting_intensity));

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color);

    App {
        renderer,
        scene,
        camera,
        controls,
        gltf,
        spot_light,
        parameters: Parameters {
            caustic_occlusion,
            caustic_color,
            smoke_amount,
            volumetric_lighting_intensity: volumetric_lighting_intensity_value,
        },
        scene_pass,
        volumetric_pass,
        bloom_pass,
        render_pipeline,
    }
}

/// The "material color" control. The page's `uniform( duck.material.color )`
/// holds the material's own colour object; here the caustics have a copy.
pub fn set_material_color(app: &mut App, color: Color) {
    app.parameters.caustic_color.set(color.to_array().to_vec());
    let duck = app.gltf.children()[0].clone();
    let mut duck = duck.borrow_mut();
    duck.payload.material_mut().expect("a mesh").color = color;
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for mesh in app.gltf.children() {
        let mut mesh = mesh.borrow_mut();
        let rotation = mesh.rotation;
        mesh.set_rotation(rotation.x, rotation.y - 0.01, rotation.z);
    }

    app.controls.update(&mut app.camera.borrow_mut(), None);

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
        .unwrap_or_else(|| "target/webgpu_volume_caustics.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
