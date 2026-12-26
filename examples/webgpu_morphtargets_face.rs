//! Port of `three.js/examples/webgpu_morphtargets_face.html`, calling the
//! three-rs API in the same order the page's `init()` and its loader callback
//! do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! `facecap.glb`: a head with 52 blend shapes, two eyes and teeth, recorded
//! with Face Cap. Its geometry and its animation are
//! `EXT_meshopt_compression` bufferViews over `KHR_mesh_quantization`
//! accessors, and its one map is a `KHR_texture_basisu` KTX 2.0 image. The
//! head's targets carry positions and normals, relative to the base mesh, and
//! the clip drives all 52 influences at once.
//!
//! The only light is a `RoomEnvironment` PMREM, the background a flat
//! `0x666666`, and the output goes through `ACESFilmicToneMapping`.
//!
//! # The graded frame
//!
//! `animate()` renders before it calls `controls.update()`, and the page sets
//! `controls.target` after the constructor's own `update()`. So the first
//! frame, the graded one, still looks at the origin; every later frame looks
//! at the target. `timer.getDelta()` is 0, so the face holds the clip's first
//! key.
//!
//! `renderer.inspector` and its 52 sliders do not reach the image and are not
//! ported.

use std::f64::consts::PI;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::core::Timer;
use three_rs::loaders::{GltfLoader, Ktx2Loader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::{Color, PerspectiveCamera, Renderer, RendererParameters, RoomEnvironment, Scene};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `mixer`.
    pub mixer: AnimationMixer,
    /// The page's `timer`.
    pub timer: Timer,
}

pub fn init() -> App {
    let timer = Timer::new();

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 20.0);
    camera.node.borrow_mut().position.set(-1.8, 0.8, 3.0);

    let mut scene = Scene::new();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // `pmremGenerator.fromScene( environment, 0.04 ).texture`.
    let mut environment = RoomEnvironment::new();
    let pmrem = PmremEnvironment::from_scene(&mut renderer, &mut environment, 0.04).unwrap();

    scene.background = Some(Background::Color(Color::from_hex(0x666666)));
    scene.environment = Some(pmrem.handle());

    // `await new KTX2Loader().detectSupport( renderer )`.
    let ktx2_loader = Ktx2Loader::new().detect_support(&renderer);

    // The meshopt decoder is built into the port's loader.
    let gltf =
        GltfLoader::load_with_ktx2(examples_dir().join("models/gltf/facecap.glb"), &ktx2_loader)
            .expect("facecap.glb");

    // `const mesh = gltf.scene.children[ 0 ]; scene.add( mesh );` takes the
    // subtree out of `gltf.scene`, so the mixer's root is `mesh`.
    let mesh = gltf.scene.children()[0].clone();

    scene.add(&mesh);

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver_for(&mesh)));

    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 2.5;
    controls.max_distance = 5.0;
    controls.min_azimuth_angle = -PI / 2.0;
    controls.max_azimuth_angle = PI / 2.0;
    controls.max_polar_angle = PI / 1.8;
    controls.target.set(0.0, 0.15, -0.2);

    App {
        renderer,
        scene,
        camera,
        controls,
        mixer,
        timer,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    app.mixer.update(delta);

    app.renderer.render(&app.scene, &mut app.camera);

    app.controls.update(&mut app.camera, None);
}

/// The page's `resize` listener.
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
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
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
        .unwrap_or_else(|| "target/webgpu_morphtargets_face.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
