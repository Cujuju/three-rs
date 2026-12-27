//! Port of `three.js/examples/webgpu_lensflares.html`, calling the three-rs
//! API the way the page calls three.js.
//!
//! Three thousand boxes in fog around the camera, and three point lights, each
//! with a [`LensflareMesh`] of five elements.
//!
//! The page flies with `FlyControls`, which moves nothing until a key or the
//! pointer does.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{FlyControls, OrbitControls};
use three_rs::addons::objects::{LensflareColor, LensflareElement, LensflareMesh};
use three_rs::math::ColorSpace;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    box_geometry, Color, DirectionalLight, Fog, Mesh, MeshPhongNodeMaterial, PerspectiveCamera,
    PointLight, Renderer, RendererParameters, Scene, TextureLoader, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: FlyControls,
    pub timer: Timer,
    /// One for each light, in the page's order.
    pub lensflares: Vec<LensflareMesh>,
}

pub fn init() -> App {
    // camera

    let camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 15000.0);
    camera.node.borrow_mut().position.z = 250.0;

    // scene

    let mut scene = Scene::new();
    let mut background = Color::default();
    background.set_hsl(0.51, 0.4, 0.01, ColorSpace::Srgb);
    scene.set_background(background);
    scene.fog = Some(Fog::new(background, 3500.0, 15000.0).into());

    // world

    let s = 250.0;

    let geometry = Rc::new(box_geometry(s, s, s, 1, 1, 1));
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    material.specular = Color::from_hex(0xffffff);
    material.shininess = 50.0;

    let mut random = DeterministicRandom::new();
    for _ in 0..3000 {
        let mesh = Mesh::new(geometry.clone(), material.clone());
        {
            let mut mesh = mesh.borrow_mut();

            let x = 8000.0 * (2.0 * random.next() - 1.0);
            let y = 8000.0 * (2.0 * random.next() - 1.0);
            let z = 8000.0 * (2.0 * random.next() - 1.0);
            mesh.position.set(x, y, z);

            let x = random.next() * PI;
            let y = random.next() * PI;
            let z = random.next() * PI;
            mesh.set_rotation(x, y, z);

            mesh.matrix_auto_update = false;
            mesh.update_matrix();
        }
        scene.add(&mesh);
    }

    // lights

    let mut color = Color::default();
    color.set_hsl(0.1, 0.7, 0.5, ColorSpace::LinearSrgb);
    let dir_light = DirectionalLight::new(color, 0.15);
    dir_light.borrow_mut().position.set(0.0, -1.0, 0.0);
    scene.add(&dir_light);

    // lensflares

    let textures = three_rs::testing::three_js_dir().join("examples/textures/lensflare");
    let texture_loader = TextureLoader::new();

    let texture_flare0 = texture_loader
        .load(textures.join("lensflare0.png"))
        .unwrap();
    let texture_flare3 = texture_loader
        .load(textures.join("lensflare3.png"))
        .unwrap();

    texture_flare0.set_color_space(ColorSpace::Srgb);
    texture_flare3.set_color_space(ColorSpace::Srgb);

    let add_light = |h: f64, s: f64, l: f64, x: f64, y: f64, z: f64| {
        let mut color = Color::default();
        color.set_hsl(h, s, l, ColorSpace::LinearSrgb);
        let light = PointLight::new(color, 1.5, 2000.0);
        {
            let mut light = light.borrow_mut();
            light.light_mut().unwrap().decay = 0.0;
            light.position.set(x, y, z);
        }
        scene.add(&light);

        let lensflare = LensflareMesh::new();
        lensflare.add_element(LensflareElement {
            color: LensflareColor::Light(light.clone()),
            ..LensflareElement::new(texture_flare0.clone(), 700.0, 0.0)
        });
        for (size, distance) in [(60.0, 0.6), (70.0, 0.7), (120.0, 0.9), (70.0, 1.0)] {
            lensflare.add_element(LensflareElement::new(
                texture_flare3.clone(),
                size,
                distance,
            ));
        }
        light.add(&lensflare.mesh);
        lensflare
    };

    let lensflares = vec![
        add_light(0.55, 0.95, 0.6, 5000.0, 0.0, -1000.0),
        add_light(0.1, 0.85, 0.65, 0.0, 0.0, -1000.0),
        add_light(0.995, 0.5, 0.95, 5000.0, 5000.0, -1000.0),
    ];

    // renderer

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    let mut controls = FlyControls::new();
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.movement_speed = 2500.0;
    controls.roll_speed = PI / 6.0;
    controls.auto_forward = false;
    controls.drag_to_look = false;

    App {
        renderer,
        scene,
        camera,
        controls,
        timer: Timer::new(),
        lensflares,
    }
}

/// The page's `animate()` and `render()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();
    app.controls.update(&app.camera.node, delta);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.controls.set_element_size(width, height);
}

/// The page flies; it has no `OrbitControls`.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once; see `webgpu_postprocessing_ca`.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lensflares.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
