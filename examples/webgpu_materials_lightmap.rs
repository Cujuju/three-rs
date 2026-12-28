//! Port of `three.js/examples/webgpu_materials_lightmap.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A model `ObjectLoader` reads: one mesh of three Phong materials, each with
//! a baked light map on its second uv set and a bump map that is its specular
//! map too, under one directional light and a gradient sky dome.
//!
//! The load is asynchronous on the page, but the grader waits for the network
//! to settle before its single RAF, so here it is synchronous.
//!
//! The page's one GUI parameter is every material's `light_map_intensity`; it
//! has no host here, and the frame keeps the 2.5 the file has.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::nodes::tsl::{float, mix, position_local, vec4_join};
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectLoader, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// The loaded model.
    pub object: ObjectRef,
}

/// The page's `skyMat`: white at the horizon, `top_color` overhead.
pub fn sky_material(top_color: Color) -> MeshBasicNodeMaterial {
    let bottom_color = Color::from_hex(0xffffff);
    let offset = 400.0;
    let exponent = 0.6;

    let h = position_local().add(offset).normalize().y();

    let mut sky_mat = MeshBasicNodeMaterial::new();
    sky_mat.color_node = Some(vec4_join(vec![
        mix(bottom_color, top_color, h.max(float(0.0)).pow(exponent)),
        float(1.0),
    ]));
    sky_mat.side = Side::Back;
    sky_mat
}

pub fn init() -> App {
    // CAMERA

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 10000.0);
    camera.node.borrow_mut().position.set(700.0, 200.0, -500.0);

    // SCENE

    let scene = Scene::new();

    // LIGHTS

    let light_color = Color::from_hex(0xd5deff);
    let light = DirectionalLight::new(light_color, 1.0);
    light.borrow_mut().position.set(300.0, 250.0, -500.0);
    scene.add(&light);

    // SKYDOME

    let sky = Mesh::new(
        Rc::new(sphere_geometry(4000.0, 32, 15)),
        sky_material(light_color),
    );
    scene.add(&sky);

    // MODEL

    let object = ObjectLoader::new()
        .load(three_rs::testing::three_js_dir().join("examples/models/json/lightmap/lightmap.json"))
        .unwrap();
    scene.add(&object);

    // RENDERER

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // CONTROLS

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_polar_angle = 0.9 * std::f64::consts::PI / 2.0;
    controls.enable_zoom = false;

    App {
        renderer,
        scene,
        camera,
        controls,
        object,
    }
}

/// The page's `animate()`, run once by the harness's single RAF.
pub fn animate(app: &mut App) {
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do.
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_lightmap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
