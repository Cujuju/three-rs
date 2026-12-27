//! Port of `three.js/examples/webgpu_lights_rectarealight.html`: three
//! coloured panels turning above a floor of alternating roughness, with a
//! polished torus knot in front of them.
//!
//! Under the e2e harness the viewport is 800x500 with no
//! `deviceScaleFactor`, and the clock is pinned, so `timer.getDelta()` is 0
//! and the panels keep the pose `init()` gives them.
//!
//! `renderer.inspector = new Inspector()` draws nothing into the frame and is
//! not ported.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::RectAreaLightHelper;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::lights::RectAreaLightNode;
use three_rs::nodes::tsl::{checker, uv};
use three_rs::{
    box_geometry, torus_knot_geometry, Color, Mesh, MeshStandardNodeMaterial, PerspectiveCamera,
    RectAreaLight, Renderer, RendererParameters, Scene, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// The page's three `RectAreaLightHelper`s, each holding its light
    /// (`rectLight1` to `rectLight3`).
    pub helpers: [RectAreaLightHelper; 3],
    timer: Timer,
}

/// `matStdFloor`.
pub fn floor_material() -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    material.roughness_node = Some(checker(uv().mul(400.0)));
    material
}

/// `matKnot`.
pub fn knot_material() -> MeshStandardNodeMaterial {
    MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 0.0)
}

pub fn init() -> App {
    RectAreaLightNode::set_ltc(RectAreaLightTexturesLib::init());

    let timer = Timer::new();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, -15.0);

    let scene = Scene::new();

    let lights = [(0xff0000, -5.0), (0x00ff00, 0.0), (0x0000ff, 5.0)].map(|(hex, x)| {
        let light = RectAreaLight::new(Color::from_hex(hex), 5.0, 4.0, 10.0);
        light.borrow_mut().position.set(x, 6.0, 5.0);
        scene.add(&light);
        light
    });

    let helpers = lights.map(|light| {
        let helper = RectAreaLightHelper::new(&light, None);
        scene.add(&helper.node);
        helper
    });

    let geo_floor = Rc::new(box_geometry(2000.0, 0.1, 2000.0, 1, 1, 1));
    let msh_std_floor = Mesh::new(geo_floor, floor_material());
    scene.add(&msh_std_floor);

    let geo_knot = Rc::new(torus_knot_geometry(1.5, 0.5, 200, 16, 2.0, 3.0));
    let mesh_knot = Mesh::new(geo_knot, knot_material());
    mesh_knot.borrow_mut().position.set(0.0, 5.5, 0.0);
    scene.add(&mesh_knot);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target = mesh_knot.borrow().position;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        helpers,
        timer,
    }
}

/// The page's `animation()`.
pub fn animate(app: &mut App) {
    let delta = app.timer.update().get_delta();

    for (helper, speed) in app.helpers.iter().zip([-1.0, 0.5, 1.0]) {
        {
            let mut light = helper.light.borrow_mut();
            let r = light.rotation;
            light.set_rotation(r.x, r.y + speed * delta, r.z);
        }
        // `RectAreaLightHelper.updateMatrixWorld()`, which three's traversal
        // calls inside `render()`.
        helper.update_matrix_world();
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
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
        .unwrap_or_else(|| "target/webgpu_lights_rectarealight.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path}");
}
