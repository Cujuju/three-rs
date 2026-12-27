//! Port of `three.js/examples/webgpu_lightprobes.html`, calling the three-rs
//! API in the same order the page's `init()` / `animate()` do.
//!
//! A Cornell box under one point light. A [`LightProbeGrid`] of 6x6x6 probes is
//! baked from the scene before the first frame, three bounces deep, and the
//! light the red and green walls throw on the boxes is what the probes hold.
//!
//! The page's `Light Probes` panel is [`App::params`]: `enabled` and
//! `show_probes` are read by every frame, and [`bake`] applies the others.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::LightProbeGridHelper;
use three_rs::addons::lighting::{LightProbeGrid, LightProbeGridBakeOptions};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry};
use three_rs::lights::PointLight;
use three_rs::materials::ToneMapping;
use three_rs::{
    Background, Color, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

/// The page's `params`.
pub struct Params {
    pub enabled: bool,
    pub show_probes: bool,
    pub resolution: u32,
    pub bounces: u32,
    pub light_intensity: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub light: ObjectRef,
    pub probes: Option<LightProbeGrid>,
    pub probes_helper: Option<LightProbeGridHelper>,
    pub params: Params,
}

/// `new THREE.MeshStandardMaterial( { color } )`.
fn standard(color: u32) -> MeshBasicNodeMaterial {
    MeshStandardNodeMaterial::standard(Color::from_hex(color), 1.0, 0.0)
}

fn wall(
    scene: &Scene,
    geometry: BufferGeometry,
    material: &MeshBasicNodeMaterial,
    position: (f64, f64, f64),
    rotation: (f64, f64),
) {
    let mesh = Mesh::new(Rc::new(geometry), material.clone());
    {
        let mut object = mesh.borrow_mut();
        object.position.set(position.0, position.1, position.2);
        object.set_rotation(rotation.0, rotation.1, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&mesh);
}

fn object(
    scene: &Scene,
    geometry: BufferGeometry,
    material: MeshBasicNodeMaterial,
    position: (f64, f64, f64),
    rotation_y: f64,
) {
    let mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut object = mesh.borrow_mut();
        object.position.set(position.0, position.1, position.2);
        object.set_rotation(0.0, rotation_y, 0.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&mesh);
}

pub fn init() -> App {
    use std::f64::consts::{FRAC_PI_2, PI};

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 2.5, 8.0);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x111111)));

    // Cornell box

    let wall_material = standard(0xcccccc);
    let red_material = standard(0xff0000);
    let green_material = standard(0x00ff00);

    // Floor, ceiling, back wall, front wall, left wall (red), right wall (green)
    let floor = || plane_geometry(6.0, 6.0, 1, 1);
    let side = || plane_geometry(6.0, 5.0, 1, 1);
    let gray = &wall_material;
    wall(&scene, floor(), gray, (0.0, 0.0, 0.0), (-FRAC_PI_2, 0.0));
    wall(&scene, floor(), gray, (0.0, 5.0, 0.0), (FRAC_PI_2, 0.0));
    wall(&scene, side(), gray, (0.0, 2.5, -3.0), (0.0, 0.0));
    wall(&scene, side(), gray, (0.0, 2.5, 3.0), (0.0, PI));
    let (red, green) = (&red_material, &green_material);
    wall(&scene, side(), red, (-3.0, 2.5, 0.0), (0.0, FRAC_PI_2));
    wall(&scene, side(), green, (3.0, 2.5, 0.0), (0.0, -FRAC_PI_2));

    // Objects inside the box

    let object_material = standard(0xeeeeee);

    // Tall box
    object(
        &scene,
        box_geometry(1.2, 2.5, 1.2, 1, 1, 1),
        object_material.clone(),
        (-0.8, 1.25, -0.8),
        PI / 8.0,
    );
    // Short box
    object(
        &scene,
        box_geometry(1.2, 1.2, 1.2, 1, 1, 1),
        object_material,
        (1.0, 0.6, 0.5),
        -PI / 6.0,
    );
    // Sphere (to show smooth GI variation), with `objectMaterial.clone()`
    object(
        &scene,
        sphere_geometry(0.5, 32, 32),
        standard(0xeeeeee),
        (1.0, 1.9, 0.5),
        0.0,
    );

    // Light
    let light = PointLight::new(Color::from_hex(0xffffff), 20.0, 0.0);
    {
        let mut object = light.borrow_mut();
        object.position.set(0.0, 4.5, 0.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(256.0, 256.0);
        shadow.radius = 10.0;
        shadow.normal_bias = -0.02;
    }
    scene.add(&light);

    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;

    // Controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 2.5, 0.0);
    let _ = controls.update(&mut camera, None);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        light,
        probes: None,
        probes_helper: None,
        params: Params {
            enabled: true,
            show_probes: false,
            resolution: 6,
            bounces: 3,
            light_intensity: 20.0,
        },
    };
    bake(&mut app);
    app
}

/// The page's `bake( resolution )`: a new grid of `params.resolution` probes a
/// side.
pub fn bake(app: &mut App) {
    let params = &app.params;
    if let Some(light) = app.light.borrow_mut().light_mut() {
        light.light.intensity = params.light_intensity;
    }
    if let Some(probes) = app.probes.take() {
        app.scene.remove(&probes.object());
    }

    let resolution = params.resolution;
    let probes =
        LightProbeGrid::with_resolution(6.0, 5.0, 6.0, (resolution, resolution, resolution))
            .unwrap();
    probes.object().borrow_mut().position.set(0.0, 2.5, 0.0);

    // Keep the helper spheres out of the cubemap captures.
    if let Some(helper) = &app.probes_helper {
        helper.node.borrow_mut().visible = false;
    }

    // Each bounce pass captures the light of the previous pass.
    let mut options = LightProbeGridBakeOptions::default();
    options.cubemap_size = 32;
    options.near = 0.05;
    options.far = 20.0;
    options.bounces = params.bounces;
    probes
        .bake(&mut app.renderer, &app.scene, &options)
        .unwrap();
    probes.object().borrow_mut().visible = params.enabled;
    app.scene.add(&probes.object());

    // Update debug visualization
    match &mut app.probes_helper {
        Some(helper) => {
            helper.probes = probes.clone();
            helper.update();
            helper.node.borrow_mut().visible = params.show_probes;
        }
        None => {
            let helper = LightProbeGridHelper::new(&probes);
            helper.node.borrow_mut().visible = params.show_probes;
            app.scene.add(&helper.node);
            app.probes_helper = Some(helper);
        }
    }
    app.probes = Some(probes);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    if let Some(probes) = &app.probes {
        probes.object().borrow_mut().visible = app.params.enabled;
    }
    if let Some(helper) = &app.probes_helper {
        helper.node.borrow_mut().visible = app.params.show_probes;
    }
    app.renderer.render(&mut app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // A second argument shows the probes.
    app.params.show_probes = std::env::args().nth(2).is_some();
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lightprobes.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
