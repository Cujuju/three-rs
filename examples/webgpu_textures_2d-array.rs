//! Port of `three.js/examples/webgpu_textures_2d-array.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the clock is pinned to zero.
//!
//! A CT scan of a head, 109 slices of 256 x 256 one-byte texels in a zip, is a
//! `DataArrayTexture`, and a plane shows one slice of it. The slice goes up
//! and down the head with `oscTriangle( time * 0.5 )`, on the GPU: nothing is
//! written per frame but `time`.
//!
//! The page leaves the texture at `DataArrayTexture`'s `NearestFilter`s, so it
//! has no sampler and the material reads it with `textureLoad`.
//!
//! `FileLoader.load()` is asynchronous on the page, and the mesh is added in
//! its callback. The harness only draws once the network is idle; here the
//! file is read synchronously.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::libs::fflate::unzip_sync;
use three_rs::loaders::FileLoader;
use three_rs::nodes::tsl::{osc_triangle, texture_array, time, to_const, uv, vec2_join};
use three_rs::nodes::NodeRef;
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

const PLANE_WIDTH: f64 = 50.0;
const PLANE_HEIGHT: f64 = 50.0;

/// width 256, height 256, depth 109, 8-bit.
const SIZE: (u32, u32, u32) = (256, 256, 109);

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
}

/// The page's `material.colorNode`.
pub fn color_node(map: &Texture) -> NodeRef {
    // `coord.setY( coord.y.oneMinus() )`: flip y.
    let coord = to_const(None, vec2_join(vec![uv().x(), uv().y().one_minus()]));

    // [ /\/ ] triangle osc animation
    let osc_layers = osc_triangle(time().mul(0.5));
    // convert osc range of [ -1, 1 ] to [ 0, 1 ]
    let osc_layers = osc_layers.add(1.0).mul(0.5);
    // scale osc range to texture depth
    let osc_layers = osc_layers.mul(f64::from(map.borrow().depth));

    // remap to make it more visible
    texture_array(map, coord, osc_layers)
        .x()
        .remap(0.0, 1.0, -0.1, 1.8)
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 2000.0);
    camera.node.borrow_mut().position.z = 70.0;

    let scene = Scene::new();

    // width 256, height 256, depth 109, 8-bit, zip archived raw data
    let data = FileLoader::new()
        .load(three_rs::testing::three_js_dir().join("examples/textures/3d/head256x256x109.zip"))
        .unwrap();
    let mut zip = unzip_sync(&data).unwrap();
    let array = zip.remove("head256x256x109").unwrap();

    // `map.format = THREE.RedFormat`.
    let (width, height, depth) = SIZE;
    let map = Texture::data_array(width, height, depth, wgpu::TextureFormat::R8Unorm, array);

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(color_node(&map));

    let geometry = Rc::new(plane_geometry(PLANE_WIDTH, PLANE_HEIGHT, 1, 1));

    let mesh = Mesh::new(geometry, material);

    scene.add(&mesh);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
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
        .unwrap_or_else(|| "target/webgpu_textures_2d-array.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
