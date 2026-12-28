//! Port of `three.js/examples/webgpu_volume_aurora.html`, calling the three-rs
//! API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A `VolumeNodeMaterial` that only glows marches the curtains of an aurora
//! over a mountain lake. It has a scene of its own, drawn at 0.4 of the
//! resolution, blurred and added to the scene pass.
//!
//! Things the page does that are easy to lose:
//!
//! * **The lake shows the aurora at full resolution.** A clone of the volume
//!   is in the main scene on a layer only the reflection's virtual camera has.
//! * **`range()` hashes the sprite's `Object3D.id` and its own count**, so the
//!   camera, the scene and the stars are made in the page's order, after the
//!   one object `GaussianBlurNode.js` makes when it is imported.
//! * **`gaussianBlur( auroraPass, 0.5, 1 )`** is a direction of 0.5 and a sigma
//!   of 1: the taps are half a texel apart.

use std::cell::{RefCell, RefMut};
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::core::Object3D;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::Blending;
use three_rs::math::math_utils;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::reflector_node::{reflector, ReflectorNode, ReflectorParameters};
use three_rs::nodes::tsl::{
    block, camera_position, color, distance, exp, float, floor, fract, interleaved_gradient_noise,
    mix, normal_world, normal_world_geometry, position_world, range, screen_coordinate, smoothstep,
    texture_level, time, to_var, uniform_settable, uv, vec2, vec2_join, vec3,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, pass, plane_geometry, Background, BufferGeometry, Mesh, MeshBasicNodeMaterial,
    PassNode, PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene, Sprite,
    Texture, TextureLoader, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

const LAYER_REFLECTION: u32 = 1;

const BOTTOM: f64 = 55.0;
const HEIGHT: f64 = 70.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// What the page's sliders write, but for the resolution, which is
/// `aurora_pass.set_resolution_scale()`.
pub struct Parameters {
    pub intensity: SettableValue,
    pub speed: SettableValue,
    pub steps: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub aurora_scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// The page's `reflection`.
    pub reflection: ReflectorNode,
    pub parameters: Parameters,
    pub scene_pass: PassNode,
    pub aurora_pass: PassNode,
    pub aurora_blur: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// The page's `noise( position )`.
fn noise(texture: &Texture, position: NodeRef) -> NodeRef {
    texture_level(texture, position, float(0.0)).rgb()
}

fn horizon_color() -> NodeRef {
    color(0x123238)
}

/// The page's `starMaterial`.
pub fn star_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.depth_write = false;
    material.blending = Blending::Additive;
    material.position_node = Some(
        range(Vector3::new(-1.0, 0.0, -1.0), Vector3::new(1.0, 1.0, 1.0))
            .normalize()
            .mul(700.0),
    );
    material.scale_node = Some(range(1.0, 2.6));
    material.color_node = Some(
        mix(color(0x9dbcff), color(0xffe2c4), range(0.0, 1.0))
            .mul(range(0.1, 1.0).pow(3.0))
            .mul(2.0),
    );
    material.opacity_node = Some(smoothstep(0.5, 0.0, distance(uv(), vec2(0.5, 0.5))));
    material
}

/// The page's `auroraMaterial`.
pub fn aurora_material(noise_texture: &Texture) -> (MeshBasicNodeMaterial, Parameters) {
    let (intensity, intensity_value) = uniform_settable(Type::F32, vec![1.0]);
    let (speed, speed_value) = uniform_settable(Type::F32, vec![2.0]);
    let steps = SettableValue::new(vec![80.0]);

    let noise_texture = noise_texture.clone();
    let glow = move |position_ray: &NodeRef| {
        let noise = |position: NodeRef| noise(&noise_texture, position);
        let drift = time().mul(speed.clone()).mul(0.004);

        // Parallel arcs, bent into folds

        let xz = position_ray.xz();
        let bend = noise(xz.mul(0.0011).add(drift.clone()))
            .x()
            .sub(0.5)
            .mul(2.2)
            .add(
                noise(xz.mul(0.005).sub(drift.mul(2.0)))
                    .y()
                    .sub(0.5)
                    .mul(0.35),
            );

        let arcs = to_var(None, position_ray.x().div(110.0).add(bend));
        let arc = floor(arcs.clone());
        let curtain = exp(fract(arcs.clone()).sub(0.5).abs().mul(-26.0));

        // Brighter patches and thin vertical rays run along them

        let z = position_ray.z();
        let patches = smoothstep(
            0.35,
            0.7,
            noise(vec2_join(vec![
                z.mul(0.0017).add(drift.clone()),
                arc.mul(0.37),
            ]))
            .z(),
        );
        let rays = noise(vec2_join(vec![
            z.mul(0.012).sub(drift.mul(3.0)),
            arc.mul(0.13).add(drift.clone()),
        ]))
        .x();

        // Sharp at the bottom, fading towards the top

        let height = to_var(None, position_ray.y().sub(BOTTOM).div(HEIGHT));
        let fade = smoothstep(0.0, 0.08, height.clone())
            .mul(exp(height.mul(-4.0).div(rays.mul(1.4).add(0.3))))
            .mul(smoothstep(1.0, 0.7, height.clone()));

        let green = mix(
            color(0xff3f8f),
            color(0x2bff88),
            smoothstep(0.0, 0.12, height.clone()),
        );
        let tint = mix(green, color(0x6a3cff), smoothstep(0.2, 0.8, height.clone()));

        block(
            vec![arcs, height],
            tint.mul(curtain)
                .mul(patches)
                .mul(fade)
                .mul(rays.mul(1.5).add(0.2))
                .mul(intensity.clone())
                .mul(16.0),
        )
    };

    let mut material = VolumeNodeMaterial {
        steps: steps.clone(),
        offset_node: Some(interleaved_gradient_noise(screen_coordinate())),
        // It neither scatters nor absorbs light, it only glows
        scattering_node: Some(Rc::new(|_: &NodeRef| float(0.0))),
        scattering_emissive_node: Some(Rc::new(glow)),
        ..VolumeNodeMaterial::default()
    }
    .build();
    material.blending = Blending::Additive;
    material.depth_test = true;

    (
        material,
        Parameters {
            intensity: intensity_value,
            speed: speed_value,
            steps,
        },
    )
}

/// The page's `mountainMaterial`.
pub fn mountain_material() -> MeshBasicNodeMaterial {
    let snow =
        smoothstep(0.55, 0.9, normal_world().y()).mul(smoothstep(0.0, 25.0, position_world().y()));
    let haze = smoothstep(100.0, 900.0, distance(position_world(), camera_position()));

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(mix(
        mix(color(0x010306), color(0x1c5a50), snow),
        horizon_color(),
        haze,
    ));
    material
}

/// The page's `reflection` and `lakeMaterial`.
pub fn lake_material(noise_texture: &Texture) -> (ReflectorNode, MeshBasicNodeMaterial) {
    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5;
    let mut reflection = reflector(parameters);
    reflection.target().borrow_mut().rotate_x(-FRAC_PI_2);

    let noise = |position: NodeRef| noise(noise_texture, position);
    let view = camera_position().sub(position_world());
    let ripples = noise(position_world().xz().mul(0.03).add(time().mul(0.006)))
        .xy()
        .add(noise(position_world().xz().mul(0.11).sub(time().mul(0.01))).yz())
        .sub(1.0);

    reflection.uv_node = reflection.uv_node.add(ripples.mul(vec2(0.012, 0.05)));

    let fresnel = view.normalize().y().one_minus().pow(4.0);

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(
        vec3(0.001, 0.004, 0.008).add(reflection.node().rgb().mul(fresnel.mul(0.85).add(0.05))),
    );
    (reflection, material)
}

/// The page's `createMountains()`.
pub fn create_mountains() -> BufferGeometry {
    let mut geometry = plane_geometry(1000.0, 1000.0, 255, 255);
    geometry.rotate_x(-FRAC_PI_2);
    let perlin = ImprovedNoise::new();

    let position = geometry.get_attribute_mut("position").unwrap();
    for i in 0..position.count() {
        let x = position.get_x(i);
        let z = position.get_z(i);

        let mut ridges = 0.0;
        let (mut scale, mut amplitude) = (0.008, 1.0);
        for octave in 0..6 {
            let noise = perlin.noise(x * scale, f64::from(octave) * 7.3, z * scale);
            ridges += (1.0 - noise.abs() * 2.4) * amplitude;
            scale *= 2.1;
            amplitude *= 0.42;
        }

        // Leave room for the lake

        let shore = math_utils::smoothstep(x.hypot(z), 170.0, 400.0);

        position.set_y(i, shore * ridges.max(0.0).powf(1.5) * 26.0 - 3.0);
    }

    geometry.compute_vertex_normals();
    geometry
}

pub fn init() -> App {
    // `GaussianBlurNode.js` makes a `_quadMesh` when the page imports it. It
    // takes an `Object3D.id` before the page's own objects, and `range()`
    // hashes the id of the stars.
    let _ = Object3D::default();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.5, 1500.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, 120.0);

    let mut scene = Scene::new();

    let noise_texture = TextureLoader::new()
        .load(examples_dir().join("textures/noises/perlin/rgb-256x256.png"))
        .unwrap();
    noise_texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);

    // Sky

    scene.background = Some(Background::Node(mix(
        horizon_color(),
        color(0x02040c),
        smoothstep(0.0, 0.5, normal_world_geometry().y()),
    )));

    let stars = Sprite::new(star_material());
    {
        let mut stars = stars.borrow_mut();
        stars.payload.sprite_mut().unwrap().count = 4000;
        stars.frustum_culled = false;
    }
    scene.add(&stars);

    // Aurora

    let (aurora_material, parameters) = aurora_material(&noise_texture);

    let aurora = Mesh::new(
        Rc::new(box_geometry(700.0, HEIGHT, 700.0, 1, 1, 1)),
        aurora_material,
    );
    aurora.borrow_mut().position.y = BOTTOM + HEIGHT / 2.0;

    // The aurora has its own scene, rendered at a lower resolution

    let aurora_scene = Scene::new();
    aurora_scene.add(&aurora);

    // Mountains

    scene.add(&Mesh::new(Rc::new(create_mountains()), mountain_material()));

    // Lake

    let (reflection, lake_material) = lake_material(&noise_texture);
    scene.add(&reflection.target());

    let lake = Mesh::new(Rc::new(plane_geometry(1000.0, 1000.0, 1, 1)), lake_material);
    lake.borrow_mut().set_rotation(-FRAC_PI_2, 0.0, 0.0);
    scene.add(&lake);

    // Only the camera of the reflection sees the aurora in the scene

    let mut aurora_reflection = aurora.borrow().clone();
    aurora_reflection.layers.set(LAYER_REFLECTION);
    scene.add(&aurora_reflection.into_node());

    reflection
        .reflector()
        .virtual_camera(&camera)
        .node
        .borrow_mut()
        .layers
        .enable(LAYER_REFLECTION);

    // Renderer

    let mut renderer_parameters = RendererParameters::default();
    renderer_parameters.antialias = true;
    let mut renderer = Renderer::new(renderer_parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // Controls: the page makes these last.

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 32.0, 0.0);
    controls.enable_damping = true;
    controls.min_distance = 60.0;
    controls.max_distance = 200.0;
    controls.max_polar_angle = PI * 0.55;
    controls.update(&mut camera, None);

    // Render Pipeline

    let scene = Rc::new(RefCell::new(scene));
    let aurora_scene = Rc::new(RefCell::new(aurora_scene));
    let camera = Rc::new(RefCell::new(camera));

    let scene_pass = pass(scene.clone(), camera.clone());

    let aurora_pass = pass(aurora_scene.clone(), camera.clone());
    aurora_pass.set_resolution_scale(0.4);

    // A light blur hides the dithering of the low resolution

    let aurora_blur = gaussian_blur(
        &aurora_pass.texture(),
        Some(float(0.5)),
        1,
        Default::default(),
    );
    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass.node().add(aurora_blur.node()));

    App {
        renderer,
        scene,
        aurora_scene,
        camera,
        controls,
        reflection,
        parameters,
        scene_pass,
        aurora_pass,
        aurora_blur,
        render_pipeline,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);

    // `GaussianBlurNode` is not one of the nodes the renderer finds by itself.
    // Drawing it renders the aurora's pass.
    app.aurora_blur.render(&mut app.renderer);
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
        .unwrap_or_else(|| "target/webgpu_volume_aurora.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
