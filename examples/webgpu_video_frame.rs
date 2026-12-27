//! Port of `three.js/examples/webgpu_video_frame.html`, calling the three-rs
//! API in the same order the page's `init()` / `animate()` do.
//!
//! `sintel.mp4` demuxed by `MP4Demuxer`, decoded by a `VideoDecoder` and drawn
//! on a plane "as fast as possible" through a `VideoFrameTexture`. After the
//! last frame the page takes the plane out of the scene.
//!
//! The browser decodes on its own thread and calls `output( frame )` between
//! animation frames, however many frames that turns out to be. The port has no
//! such thread, so [`animate`] takes one decoded frame per rendered one.
//!
//! The e2e harness lets the page draw only once the network is idle, and by
//! then the whole video has been decoded and the plane removed: the graded
//! frame is black. [`finish_decoding`] is that wait.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::demuxer_mp4::MP4Demuxer;
use three_rs::core::ObjectRef;
use three_rs::media::VideoDecoder;
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, VideoFrameTexture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub decoder: VideoDecoder,
    pub video_texture: VideoFrameTexture,
    pub mesh: ObjectRef,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 1.0);

    let scene = Scene::new();

    let geometry = Rc::new(plane_geometry(1.0, 1.0, 1, 1));

    let video_texture = VideoFrameTexture::new();
    video_texture.set_color_space(ColorSpace::Srgb);

    // Both callbacks feed the decoder. `setStatus` only logs, but for the
    // `( 'fetch', 'Done' )` that flushes: the port's demuxer is done when its
    // constructor returns, and the flush is [`decode`]'s empty queue.
    let decoder = RefCell::new(VideoDecoder::new());
    MP4Demuxer::new(
        three_rs::testing::three_js_dir().join("examples/textures/sintel.mp4"),
        |config| decoder.borrow_mut().configure(&config).expect("sintel.mp4"),
        |chunk| decoder.borrow_mut().decode(chunk),
        |_kind, _status| {},
    )
    .expect("sintel.mp4");

    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(video_texture.clone());

    let mesh = Mesh::new(geometry, material);
    scene.add(&mesh);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        decoder: decoder.into_inner(),
        video_texture,
        mesh,
    }
}

/// Decode up to `count` frames before the next rendered one and run the page's
/// `output( frame )` on the last, the others being replaced unseen. With none
/// left, do what the page does when `decoder.flush()` resolves.
pub fn decode(app: &mut App, count: usize) {
    let frames = std::iter::from_fn(|| Some(app.decoder.next_frame()?.expect("sintel.mp4")));
    match frames.take(count).last() {
        Some(frame) => app.video_texture.set_frame(&frame),
        None => {
            app.decoder.close();
            app.scene.remove(&app.mesh);
        }
    }
}

/// Decode to the end, as the browser has by the time the e2e harness lets the
/// page draw. The next [`animate`] finds the decoder flushed.
pub fn finish_decoding(app: &mut App) {
    decode(app, usize::MAX);
}

/// The page's `animate()`, after one decoded frame.
pub fn animate(app: &mut App) {
    decode(app, 1);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The page creates no controls.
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
    finish_decoding(&mut app);
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_video_frame.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
