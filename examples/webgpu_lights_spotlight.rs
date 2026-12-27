//! Port of `three.js/examples/webgpu_lights_spotlight.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do: a
//! shadow-casting spot light that projects `disturb.jpg` over a statue and the
//! ground.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! `performance.now()` is pinned to 0, so `animate()` puts the light at
//! `( 2.5, 5, 0 )`. Both helpers are hidden, as the page's `helpers` box is
//! off. `renderer.inspector` does not touch the frame, so the GUI built on it
//! is left out.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::helpers::{CameraHelper, SpotLightHelper};
use three_rs::lights::ShadowCamera;
use three_rs::loaders::PlyLoader;
use three_rs::math::ColorSpace;
use three_rs::textures::{MinFilter, Texture, TextureFilter};
use three_rs::utils::now_ms;
use three_rs::{
    plane_geometry, Color, HemisphereLight, Mesh, MeshPhongNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, SpotLight, TextureLoader, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// The page's `filenames`: what its GUI can project.
const FILENAMES: [&str; 3] = ["disturb.jpg", "colors.png", "uv_grid_opengl.jpg"];

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub spot_light: ObjectRef,
    /// `spotLight.lightHelper`.
    pub light_helper: SpotLightHelper,
    /// `spotLight.shadowCameraHelper`.
    pub shadow_camera_helper: CameraHelper,
    /// The page's `textures`, in [`FILENAMES`] order.
    pub textures: Vec<Texture>,
}

pub fn init() -> App {
    let examples = three_rs::testing::three_js_dir().join("examples");

    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.0;
    renderer.shadow_map_enabled = true;

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(7.0, 4.0, 1.0);

    // Controls

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = PI / 2.0;
    controls.target.set(0.0, 1.0, 0.0);
    let _ = controls.update(&mut camera, None);

    // Textures

    let loader = TextureLoader::new();
    let textures: Vec<Texture> = FILENAMES
        .iter()
        .map(|filename| {
            let texture = loader
                .load(examples.join("textures").join(filename))
                .unwrap();
            texture.set_min_filter(MinFilter::Linear);
            texture.set_mag_filter(TextureFilter::Linear);
            texture.set_generate_mipmaps(false);
            texture.set_color_space(ColorSpace::Srgb);
            texture
        })
        .collect();

    // Lights

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xffffff),
        Color::from_hex(0x8d8d8d),
        0.25,
    ));

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 100.0);
    let shadow_camera_helper;
    {
        let mut object = spot_light.borrow_mut();
        object.name = "spotLight".to_string();
        object.position.set(2.5, 5.0, 2.5);
        object.cast_shadow = true;

        let light = object.light_mut().unwrap();
        light.map = Some(textures[0].clone());
        light.angle = PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;

        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_size.set(1024.0, 1024.0);
        shadow.camera.set_near(2.0);
        shadow.camera.set_far(10.0);
        shadow.focus = 1.0;
        shadow.intensity = 1.0;
        // colored lines
        let ShadowCamera::Perspective(shadow_camera) = &shadow.camera else {
            unreachable!("a spot light's shadow camera is a PerspectiveCamera")
        };
        shadow_camera_helper = CameraHelper::new(shadow_camera);
    }
    scene.add(&spot_light);

    let light_helper = SpotLightHelper::new(&spot_light, None);
    light_helper.node.borrow_mut().visible = false;
    scene.add(&light_helper.node);

    shadow_camera_helper.node.borrow_mut().visible = false;
    scene.add(&shadow_camera_helper.node);

    //

    let geometry = Rc::new(plane_geometry(10.0, 10.0, 1, 1));
    let material = MeshPhongNodeMaterial::lambert(Color::from_hex(0xbcbcbc));

    let mesh = Mesh::new(geometry, material);
    {
        let mut object = mesh.borrow_mut();
        object.position.set(0.0, -1.0, 0.0);
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&mesh);

    // Model

    let mut geometry = PlyLoader::new()
        .load(examples.join("models/ply/binary/Lucy100k.ply"))
        .unwrap();
    geometry.scale(0.0024, 0.0024, 0.0024);
    geometry.compute_vertex_normals();

    let material = MeshPhongNodeMaterial::lambert(Color::from_hex(0xffffff));

    let mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut object = mesh.borrow_mut();
        object.set_rotation(0.0, -PI / 2.0, 0.0);
        object.position.y = 0.8;
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        spot_light,
        light_helper,
        shadow_camera_helper,
        textures,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let time = now_ms() / 3000.0;

    {
        let mut object = app.spot_light.borrow_mut();
        object.position.x = time.cos() * 2.5;
        object.position.z = time.sin() * 2.5;
    }

    app.light_helper.update();

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` when the
/// page creates none — the signature is the same for every example so the
/// viewer and the browser shell can drive any of them through one call.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lights_spotlight.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
