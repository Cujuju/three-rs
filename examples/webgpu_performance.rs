//! Port of `three.js/examples/webgpu_performance.html` (r188), calling the
//! three-rs API in the order the page's `init()` and its two nested loader
//! callbacks do.
//!
//! A glTF dungeon of 798 meshes, lit by an UltraHDR environment
//! alone, whose meshes are all [`Object3D::is_static`]: once each has been
//! drawn, the renderer looks at none of them again. Orbiting moves the camera
//! only, so the frame is the same with the option on or off. That is the
//! page's subject, and [`set_static`] is its one control.
//!
//! The page's `LoadingScreen` and `Inspector` are HTML and have no
//! counterpart. Neither changes a pixel of the canvas.
//!
//! [`Object3D::is_static`]: three_rs::core::Object3D::is_static

use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::loaders::{GltfLoader, UltraHdrLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Payload;
use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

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
    pub environment: PmremEnvironment,
    /// The page's `model`.
    pub model: ObjectRef,
    /// The page's `controls`.
    pub controls: OrbitControls,
}

/// `setStatic( object, value )`.
pub fn set_static(object: &ObjectRef, value: bool) {
    object.traverse(&mut |child| {
        let mut child = child.borrow_mut();
        if matches!(child.payload, Payload::Mesh(_)) {
            child.is_static = value;
        }
    });
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(60.0, 60.0, 60.0);

    let mut scene = Scene::new();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;

    // The page makes the controls after starting the two loads, which finish
    // later. `update()` brings the camera in to `maxDistance`.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 60.0;
    controls.target.set(0.0, 0.0, -0.2);
    controls.update(&mut camera, None);

    let texture = UltraHdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/royal_esplanade_2k.hdr.jpg"))
        .expect("royal_esplanade_2k.hdr.jpg");
    let mut environment = PmremEnvironment::from_equirectangular(&texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    // The page's `DRACOLoader` is the loader's built-in decoder here.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/dungeon_warkarma.glb"))
        .expect("dungeon_warkarma.glb");
    let model = gltf.scene.clone();

    // `await renderer.compileAsync( model, camera, scene )` makes the
    // pipelines before the first draw asks for them. Here the first draw does.
    scene.add(&model);

    // `options.static`.
    set_static(&model, true);

    App {
        renderer,
        scene,
        camera,
        environment,
        model,
        controls,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    app.environment.update(&mut app.renderer).unwrap();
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

/// The controls and the camera at once, as the controls' event handlers need
/// them.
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
        .unwrap_or_else(|| "target/webgpu_performance.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
