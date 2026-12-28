//! Port of `three.js/examples/webgpu_video_panorama.html`, calling the three-rs
//! API in the same order the page's `init()` / `update()` do.
//!
//! An equirectangular video on the inside of a sphere: a [`VideoTexture`] as
//! the map of a `MeshBasicMaterial`, and a camera half a unit from the middle
//! that a drag turns.
//!
//! The page offers `pano.webm` first and `pano.mp4` second, and Chrome takes the
//! first, which is VP8. [`Video`] decodes it from the file; see
//! [`three_rs::media`]. Its pixels are not square: 1920 by 1080 of them are
//! shown, and uploaded, at 2160 by 1080.
//!
//! [`three_rs::media`]: three_rs::media

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::math::Vector3;
use three_rs::media::Video;
use three_rs::{
    sphere_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, VideoTexture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `distance`, from the middle of the sphere to the camera.
const DISTANCE: f64 = 0.5;

/// Where a drag started, and where the camera looked then.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub pointer: (f64, f64),
    pub lon: f64,
    pub lat: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub video: Rc<RefCell<Video>>,
    pub texture: VideoTexture,
    /// The page's `isUserInteracting` and the four `onPointerDown…` numbers.
    pub drag: Option<Drag>,
    /// Degrees.
    pub lon: f64,
    pub lat: f64,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 10.0);

    let scene = Scene::new();

    let mut geometry = sphere_geometry(5.0, 60, 40);
    // invert the geometry on the x-axis so that all of the faces point inward
    geometry.scale(-1.0, 1.0, 1.0);

    // `<video id="video" loop muted …><source src="textures/pano.webm">`
    let mut video =
        Video::load(three_rs::testing::three_js_dir().join("examples/textures/pano.webm"))
            .expect("pano.webm");
    video.looping = true;
    video.play();
    let video = Rc::new(RefCell::new(video));

    let texture = VideoTexture::new(&video);
    texture.set_color_space(ColorSpace::Srgb);
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(texture.clone());

    let mesh = Mesh::new(Rc::new(geometry), material);
    scene.add(&mesh);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        video,
        texture,
        drag: None,
        lon: 0.0,
        lat: 0.0,
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The page's `onPointerDown()`.
pub fn pointer_down(app: &mut App, client_x: f64, client_y: f64) {
    app.drag = Some(Drag {
        pointer: (client_x, client_y),
        lon: app.lon,
        lat: app.lat,
    });
}

/// The page's `onPointerMove()`.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64) {
    if let Some(Drag { pointer, lon, lat }) = app.drag {
        app.lon = (pointer.0 - client_x) * 0.1 + lon;
        app.lat = (pointer.1 - client_y) * 0.1 + lat;
    }
}

/// The page's `onPointerUp()`.
pub fn pointer_up(app: &mut App) {
    app.drag = None;
}

/// The page's `animate()`, which is its `update()`.
pub fn animate(app: &mut App) {
    // The browser's `requestVideoFrameCallback()`.
    app.texture.update().expect("a frame of pano.webm");

    app.lat = app.lat.clamp(-85.0, 85.0);
    let phi = (90.0 - app.lat).to_radians();
    let theta = app.lon.to_radians();

    app.camera.node.borrow_mut().position.set(
        DISTANCE * phi.sin() * theta.cos(),
        DISTANCE * phi.cos(),
        DISTANCE * phi.sin() * theta.sin(),
    );

    app.camera.look_at(&Vector3::ZERO);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page turns the camera itself and creates no controls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// See [`controls`].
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
        .unwrap_or_else(|| "target/webgpu_video_panorama.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
