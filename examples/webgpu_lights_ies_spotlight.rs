//! Port of `three.js/examples/webgpu_lights_ies_spotlight.html`: four spot
//! lights, each shaped by a measured photometric profile, sweeping a floor
//! around a box that casts their shadows.
//!
//! Under the e2e harness the viewport is 800x500 with no
//! `deviceScaleFactor`, and the clock is pinned at 0, so every light's target
//! sits where `render( 0 )` puts it.
//!
//! `renderer.inspector = new Inspector()` draws nothing into the frame
//! and is not ported; its `helper` checkbox is [`set_helper_visible`].

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::helpers::SpotLightHelper;
use three_rs::loaders::IesLoader;
use three_rs::math::math_utils::lerp;
use three_rs::{
    box_geometry, plane_geometry, Color, IesSpotLight, Mesh, MeshPhongNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// Each light's colour, x and z, and its file in `examples/ies`.
const LIGHTS: [(u32, f64, f64, &str); 4] = [
    (0xff0000, 6.5, 6.5, "007cfb11e343e2f42e3b476be4ab684e.ies"),
    (0x00ff00, -6.5, 6.5, "06b4cfdc8805709e767b5e2e904be8ad.ies"),
    (0x0000ff, -6.5, -6.5, "02a7562c650498ebb301153dbbf59207.ies"),
    (0xffffff, 6.5, -6.5, "1a936937a49c63374e6d4fbed9252b29.ies"),
];

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub lights: [ObjectRef; 4],
    /// The lights' `userData.helper`.
    pub helpers: [SpotLightHelper; 4],
}

/// The page's one `material`.
pub fn material() -> MeshPhongNodeMaterial {
    MeshPhongNodeMaterial::phong(Color::from_hex(0x999999))
}

pub fn init() -> App {
    let ies_loader = IesLoader::new();
    let ies = three_rs::testing::three_js_dir().join("examples/ies");

    let scene = Scene::new();

    let lights = LIGHTS.map(|(color, x, z, file)| {
        let ies_map = ies_loader
            .load(ies.join(file))
            .unwrap_or_else(|error| panic!("{file}: {error}"));
        let spot_light = IesSpotLight::new(Color::from_hex(color), 500.0);
        let mut object = spot_light.borrow_mut();
        object.position.set(x, 3.0, z);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.angle = PI / 8.0;
        light.penumbra = 0.7;
        light.distance = 20.0;
        light.ies_map = Some(ies_map);
        drop(object);
        spot_light
    });
    let helpers = lights.each_ref().map(|light| {
        let helper = SpotLightHelper::new(light, None);
        let target = light.borrow().light().unwrap().target.clone().unwrap();
        scene.add(light);
        scene.add(&target);
        scene.add(&helper.node);
        helper
    });

    let material = material();

    let geometry = Rc::new(plane_geometry(200.0, 200.0, 1, 1));
    let mesh = Mesh::new(geometry, material.clone());
    mesh.borrow_mut().set_rotation(-PI * 0.5, 0.0, 0.0);
    mesh.borrow_mut().receive_shadow = true;
    scene.add(&mesh);

    let geometry2 = Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1));
    let mesh2 = Mesh::new(geometry2, material);
    mesh2.borrow_mut().position.y = 1.0;
    mesh2.borrow_mut().cast_shadow = true;
    scene.add(&mesh2);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.dithering = true;

    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(16.0, 4.0, 1.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 50.0;
    controls.enable_pan = false;

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        lights,
        helpers,
    };
    set_helper_visible(&mut app, false);
    app
}

/// The page's `setHelperVisible()`.
pub fn set_helper_visible(app: &mut App, value: bool) {
    for helper in &app.helpers {
        helper.node.borrow_mut().visible = value;
    }
}

/// The page's `render( time )`.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms() / 1000.0;

    for (i, (light, helper)) in app.lights.iter().zip(&mut app.helpers).enumerate() {
        let t = (((time + i as f64) * (PI / 2.0)).sin() + 1.0) / 2.0;

        let position = light.borrow().position;
        let target = light.borrow().light().unwrap().target.clone().unwrap();
        target.borrow_mut().position.x = lerp(position.x, 0.0, t);
        target.borrow_mut().position.z = lerp(position.z, 0.0, t);
        helper.update();
    }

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

/// The controls and the camera at once, which the controls' event handlers
/// need and a host holding only `&mut App` cannot borrow.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lights_ies_spotlight.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path}");
}
