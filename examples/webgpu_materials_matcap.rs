//! Port of `three.js/examples/webgpu_materials_matcap.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Lee Perry-Smith's head in a `MeshMatcapNodeMaterial`: an OpenEXR picture of
//! a lit sphere, read at the normal-mapped view-space normal, is the whole of
//! the shading. The scene has no light and no background.
//!
//! The three loads are asynchronous on the page, but the grader waits for the
//! network to settle before its single RAF, so here they are synchronous.
//!
//! The page's drag and drop (a picture of the user's own as the matcap) and
//! its two GUI parameters, the colour and the exposure, have no host here.

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{ExrLoader, GltfLoader};
use three_rs::{
    Color, MeshMatcapNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters,
    Scene, TextureLoader, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `API.color`, sRGB.
const COLOR: u32 = 0xffffff;
/// The page's `API.exposure`.
const EXPOSURE: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub mesh: ObjectRef,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub fn init() -> App {
    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // tone mapping
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = EXPOSURE;

    // scene
    let scene = Scene::new();

    // camera
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 13.0);

    // controls
    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_zoom = false;
    controls.enable_pan = false;

    // matcap
    let matcap = ExrLoader::new()
        .load(examples_dir().join("textures/matcaps/040full.exr"))
        .unwrap();

    // normalmap
    let normal_map = TextureLoader::new()
        .load(
            examples_dir().join("models/gltf/LeePerrySmith/Infinite-Level_02_Tangent_SmoothUV.jpg"),
        )
        .unwrap();

    // model
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/LeePerrySmith/LeePerrySmith.glb"))
        .expect("LeePerrySmith.glb");

    let mesh = gltf.scene.children()[0].clone();
    {
        let mut mesh = mesh.borrow_mut();
        mesh.position.y = -0.25;

        let mut material = MeshMatcapNodeMaterial::matcap(Color::from_hex(COLOR), Some(matcap));
        material.normal_map = Some(normal_map);
        mesh.mesh_mut().expect("the head is a mesh").material = Some(material);
    }
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        mesh,
    }
}

/// The page's `animate()`, run once by the harness's single RAF.
pub fn animate(app: &mut App) {
    app.renderer.render(&mut app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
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
        .unwrap_or_else(|| "target/webgpu_materials_matcap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
