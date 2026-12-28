//! Port of `three.js/examples/webgpu_reflection_roughness.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! A uv-grid box over a metallic floor. The floor's colour is its mirror
//! image, `reflector( { resolutionScale: .5, bounces: false, generateMipmaps:
//! true } )`, read by `textureBicubic()` at a mip level that a scrolling Perlin
//! texture picks, so the floor looks polished in some places and worn in
//! others. The same texture, scaled down, is the floor's roughness under the
//! environment map.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Things the page does that are easy to lose:
//!
//! * **The Perlin map is tagged sRGB**, though it is read as data, so
//!   `roughness` is the decoded value.
//! * **`uvMap` is the box's roughness map as well**, and its emissive map under
//!   a white `emissive`.
//! * **`controls.autoRotate` is on**: each `update()` turns the camera a little,
//!   the one in `init()` included.
//!
//! `UltraHDRLoader.load()` is asynchronous on the page, but the harness renders
//! its one frame once the network is idle, so the environment is in the graded
//! frame. Here the load is synchronous.
//!
//! The page's structure follows Kam's sketch of it in pull request #367.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{TextureLoader, UltraHdrLoader};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::reflector_node::{reflector, ReflectorNode, ReflectorParameters};
use three_rs::nodes::tsl::{range_fog_factor, texture_uv, time, uv, vec2_join, vec4_join};
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, Background, Color, ColorSpace, Mesh, MeshStandardNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Texture, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub reflection: ReflectorNode,
    pub environment: PmremEnvironment,
}

/// The page's `reflection` and `floorMaterial`.
pub fn create_floor_material(perlin_map: &Texture) -> (ReflectorNode, MeshStandardNodeMaterial) {
    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5; // 0.5 is half of the rendering view
    parameters.bounces = false;
    parameters.generate_mipmaps = true;
    let reflection = reflector(parameters);
    reflection.target().borrow_mut().rotate_x(-FRAC_PI_2);

    let animated_uv = uv()
        .mul(10.0)
        .add(vec2_join(vec![time().mul(0.1), 0.0.into()]));
    let roughness = texture_uv(perlin_map, animated_uv).x().mul(2.0).saturate();

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 1.0);
    material.transparent = true;
    material.roughness_node = Some(roughness.mul(0.2));
    material.color_node = Some({
        // blur reflection using textureBicubic()
        let dirty_reflection = reflection.bicubic(roughness.mul(0.9));

        // falloff opacity by distance like an opacity-fog
        let opacity = range_fog_factor(7.0, 25.0).one_minus();

        vec4_join(vec![dirty_reflection.rgb(), opacity])
    });

    (reflection, material)
}

pub fn init() -> App {
    let assets = three_rs::testing::three_js_dir().join("examples");

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 30.0);
    camera.node.borrow_mut().position.set(-4.0, 1.0, 4.0);

    let mut scene = Scene::new();

    let texture = UltraHdrLoader::new()
        .load(assets.join("textures/equirectangular/spruit_sunrise_2k.hdr.jpg"))
        .expect("three-rs: spruit_sunrise_2k.hdr.jpg loads");
    scene.background = Some(Background::Equirectangular(texture.clone()));

    // textures

    let uv_map = TextureLoader::new()
        .load(assets.join("textures/uv_grid_directx.jpg"))
        .expect("three-rs: the uv grid loads");
    uv_map.set_color_space(ColorSpace::Srgb);

    let perlin_map = TextureLoader::new()
        .load(assets.join("textures/noises/perlin/rgb-256x256.png"))
        .expect("three-rs: the Perlin noise loads");
    perlin_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    perlin_map.set_color_space(ColorSpace::Srgb);

    // uv box for debugging

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.map = Some(uv_map.clone());
    material.roughness_map = Some(uv_map.clone());
    material.emissive_map = Some(uv_map);
    material.emissive = Color::from_hex(0xffffff);

    let mesh = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material);
    {
        let mut mesh = mesh.borrow_mut();
        mesh.position.set(0.0, 1.25, 0.0);
        mesh.scale.set(2.0, 2.0, 2.0);
    }
    scene.add(&mesh);

    // reflection

    let (reflection, floor_material) = create_floor_material(&perlin_map);
    scene.add(&reflection.target());

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    scene.add(&floor);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.5;

    // `scene.environment = texture` in the loader's callback: the renderer
    // prefilters it, so here it waits for the renderer.
    let mut environment = PmremEnvironment::from_equirectangular(&texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = FRAC_PI_2;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = -0.1;
    controls.target.set(0.0, 0.75, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        reflection,
        environment,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_reflection_roughness.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
}
