//! Port of `three.js/examples/webgpu_lights_dynamic.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Things the page does that are easy to lose:
//!
//! * **The first two lights are drawn from `Math.random()` before the
//!   renderer exists**, and later ones continue the same sequence.
//! * **`Color.setHSL()` without a colour space is in the working space**,
//!   linear sRGB, unlike a hex colour.
//! * **Every light has a marker of its own**, a new geometry and material.
//!
//! `renderer.inspector` draws nothing into the canvas; its parameters are the
//! methods of [`App`].

use std::f64::consts::PI;
use std::rc::Rc;
use three_rs::addons::controls::OrbitControls;
use three_rs::addons::lighting::DynamicLighting;
use three_rs::geometries::{cone_geometry, cylinder_geometry_full, torus_geometry};
use three_rs::testing::DeterministicRandom;
use three_rs::utils::now_ms;
use three_rs::{
    box_geometry, plane_geometry, sphere_geometry, AmbientLight, Color, ColorSpace, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, PointLight,
    Renderer, RendererParameters, Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.;
/// The interval of `auto-add lights`, in milliseconds.
const AUTO_ADD_INTERVAL: f64 = 500.;

/// One of the page's `pointLights`, with its `userData`.
pub struct OrbitingLight {
    pub light: ObjectRef,
    angle: f64,
    radius: f64,
    speed: f64,
    base_y: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub timer: Timer,
    pub point_lights: Vec<OrbitingLight>,
    random: DeterministicRandom,
    /// When `auto-add lights` next adds one.
    auto_add_at: Option<f64>,
}

fn hsl(h: f64, s: f64, l: f64) -> Color {
    let mut color = Color::default();
    color.set_hsl(h, s, l, ColorSpace::LinearSrgb);
    color
}

/// `addLight()`.
fn new_light(random: &mut DeterministicRandom, scene: &Scene) -> OrbitingLight {
    let color = hsl(random.next(), 0.8, 0.5);
    let light = PointLight::new(color, 1000., 0.);

    let angle = random.next() * PI * 2.;
    let radius = 5. + random.next() * 20.;
    let base_y = 1. + random.next() * 6.;
    light
        .borrow_mut()
        .position
        .set(angle.cos() * radius, base_y, angle.sin() * radius);
    let speed = 0.2 + random.next() * 0.8;

    // Visual indicator
    let mut material = MeshBasicNodeMaterial::new();
    material.color = color;
    light.add(&Mesh::new(Rc::new(sphere_geometry(0.15, 8, 8)), material));

    scene.add(&light);

    OrbitingLight {
        light,
        angle,
        radius,
        speed,
        base_y,
    }
}

impl App {
    /// The `add light` button.
    pub fn add_light(&mut self) {
        let light = new_light(&mut self.random, &self.scene);
        self.point_lights.push(light);
    }

    /// The `remove light` button.
    pub fn remove_light(&mut self) {
        if let Some(light) = self.point_lights.pop() {
            self.scene.remove(&light.light);
        }
    }

    /// The `remove all lights` button.
    pub fn remove_all_lights(&mut self) {
        while !self.point_lights.is_empty() {
            self.remove_light();
        }
    }

    /// The `auto-add lights` control's `onChange`.
    pub fn set_auto_add(&mut self, value: bool) {
        self.auto_add_at = value.then(|| now_ms() + AUTO_ADD_INTERVAL);
    }

    /// The `dynamic mode` control's `onChange`. The page makes a renderer
    /// anew; the port's takes the other lighting as it is.
    pub fn set_dynamic(&mut self, value: bool) {
        self.set_auto_add(false);
        self.renderer.lighting = value.then(DynamicLighting::default);
    }
}

/// The page's `init()`.
pub fn init() -> App {
    // `Math.random()` is the harness' deterministic sequence; the call order
    // is the page's.
    let mut random = DeterministicRandom::new();

    let mut camera = PerspectiveCamera::new(50., INNER_WIDTH / INNER_HEIGHT, 0.1, 200.);
    camera.node.borrow_mut().position.set(0., 15., 30.);

    let scene = Scene::new();

    let timer = Timer::new();

    // Floor

    let floor = Mesh::new(
        Rc::new(plane_geometry(120., 120., 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x444444), 0.8, 0.),
    );
    floor.borrow_mut().set_rotation(-PI / 2., 0., 0.);
    scene.add(&floor);

    // Shared geometries

    let geometries = [
        sphere_geometry(0.8, 128, 128),
        box_geometry(1.2, 1.2, 1.2, 64, 64, 64),
        torus_geometry(0.6, 0.25, 128, 128),
        cylinder_geometry_full(0.5, 0.5, 1.4, 128, 64, false, 0., PI * 2.),
        cone_geometry(0.6, 1.4, 128, 64),
    ]
    .map(Rc::new);

    // 100 meshes, the first 50 with materials of their own that the others
    // reuse

    let unique_materials: Vec<_> = (0..50)
        .map(|i| {
            let color = hsl(
                i as f64 / 50.,
                0.6 + random.next() * 0.4,
                0.35 + random.next() * 0.3,
            );
            let roughness = random.next();
            let metalness = random.next();
            MeshStandardNodeMaterial::standard(color, roughness, metalness)
        })
        .collect();

    let meshes_per_ring = 10;

    for i in 0..100 {
        let mesh = Mesh::new(
            geometries[i % geometries.len()].clone(),
            unique_materials[i % 50].clone(),
        );

        let ring = (i / meshes_per_ring) as f64;
        let index_in_ring = (i % meshes_per_ring) as f64;
        let angle = (index_in_ring / meshes_per_ring as f64) * PI * 2. + ring * 0.3;
        let radius = 6. + ring * 4.;

        {
            let mut node = mesh.borrow_mut();
            node.position.set(
                angle.cos() * radius,
                0.7 + random.next() * 2.,
                angle.sin() * radius,
            );
            node.set_rotation(random.next() * PI, random.next() * PI, 0.);
        }

        scene.add(&mesh);
    }

    // Center sphere

    let center_sphere = Mesh::new(
        Rc::new(sphere_geometry(2., 128, 128)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.1, 0.9),
    );
    center_sphere.borrow_mut().position.y = 2.;
    scene.add(&center_sphere);

    // Ambient light

    scene.add(&AmbientLight::new(Color::from_hex(0x404040), 0.5));

    // Start with a couple point lights

    let point_lights = (0..2).map(|_| new_light(&mut random, &scene)).collect();

    // Renderer

    let mut options = RendererParameters::default();
    options.antialias = true;
    let mut renderer = Renderer::new(options).expect("three-rs: no WebGPU adapter");
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    renderer.lighting = Some(DynamicLighting::default());

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.target = Vector3::new(0., 2., 0.);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        point_lights,
        random,
        auto_add_at: None,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    // `setInterval( addLight, 500 )`.
    if let Some(at) = app.auto_add_at.filter(|&at| now_ms() >= at) {
        app.auto_add_at = Some(at.max(now_ms() - AUTO_ADD_INTERVAL) + AUTO_ADD_INTERVAL);
        app.add_light();
    }

    app.timer.update();

    let time = app.timer.get_elapsed();

    app.controls.update(&mut app.camera, None);

    // Animate lights

    for d in &app.point_lights {
        let t = time * d.speed + d.angle;

        d.light.borrow_mut().position.set(
            t.cos() * d.radius,
            d.base_y + (t * 2.).sin() * 0.5,
            t.sin() * d.radius,
        );
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this, but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The page's `OrbitControls`, for the viewer's input layer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// methods takes.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lights_dynamic.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
