//! Port of `three.js/examples/webgpu_materials_video.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! `sintel.mp4` cut into 20 x 10 cubes, each a `MeshPhongMaterial` of its own
//! hue whose `map` is the one `VideoTexture`; after 200 frames the cubes start
//! to drift apart, and every 1000 they turn back.
//!
//! The page seeks to 3 s when the video starts to play, and the e2e harness'
//! clock stands still, so the graded frame shows the video's frame at 3 s,
//! frame 72. [`Video`] decodes it from the file; see [`three_rs::media`].
//!
//! The page draws two `Math.random()`s per cube, `dx` then `dy`, and nothing
//! before them, so the port draws them in that order from the harness' seeded
//! sequence. The graded frame does not use them: `counter` is 1.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::math::{ColorSpace as Working, Vector3};
use three_rs::media::Video;
use three_rs::testing::DeterministicRandom;
use three_rs::utils::date_now_ms;
use three_rs::{
    box_geometry, BufferGeometry, Color, ColorSpace, DirectionalLight, Mesh, MeshPhongNodeMaterial,
    PerspectiveCamera, Renderer, RendererParameters, Scene, VideoTexture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

const XGRID: usize = 20;
const YGRID: usize = 10;

/// One of the page's `meshes` with what it hangs on the mesh and its material.
pub struct Cube {
    pub mesh: ObjectRef,
    pub dx: f64,
    pub dy: f64,
    /// `material.hue`.
    pub hue: f64,
    /// `material.saturation`.
    pub saturation: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub video: Rc<RefCell<Video>>,
    pub texture: VideoTexture,
    pub cubes: Vec<Cube>,
    pub mouse_x: f64,
    pub mouse_y: f64,
    pub window_half_x: f64,
    pub window_half_y: f64,
    pub counter: u32,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 10000.0);
    camera.node.borrow_mut().position.z = 500.0;

    let scene = Scene::new();

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 7.0);
    light.borrow_mut().position.set(0.5, 1.0, 1.0).normalize();
    scene.add(&light);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `<video id="video" loop muted …><source src="textures/sintel.mp4">`; the
    // page's `play` listener does the seek.
    let mut video =
        Video::load(three_rs::testing::three_js_dir().join("examples/textures/sintel.mp4"))
            .expect("sintel.mp4");
    video.looping = true;
    video.play();
    video.set_current_time(3.0);
    let video = Rc::new(RefCell::new(video));

    let texture = VideoTexture::new(&video);
    texture.set_color_space(ColorSpace::Srgb);

    //

    let ux = 1.0 / XGRID as f64;
    let uy = 1.0 / YGRID as f64;

    let xsize = 480.0 / XGRID as f64;
    let ysize = 204.0 / YGRID as f64;

    let mut random = DeterministicRandom::new();
    let mut cubes = Vec::with_capacity(XGRID * YGRID);

    for i in 0..XGRID {
        for j in 0..YGRID {
            let (ox, oy) = (i as f64, j as f64);

            let mut geometry = box_geometry(xsize, ysize, xsize, 1, 1, 1);
            change_uvs(&mut geometry, ux, uy, ox, oy);

            let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
            material.map = Some(texture.clone());

            let hue = ox / XGRID as f64;
            let saturation = 1.0 - oy / YGRID as f64;
            material.color.set_hsl(hue, saturation, 0.5, WORKING);

            let mesh = Mesh::new(Rc::new(geometry), material);
            mesh.borrow_mut().position.set(
                (ox - XGRID as f64 / 2.0) * xsize,
                (oy - YGRID as f64 / 2.0) * ysize,
                0.0,
            );
            scene.add(&mesh);

            let dx = 0.001 * (0.5 - random.next());
            let dy = 0.001 * (0.5 - random.next());

            cubes.push(Cube {
                mesh,
                dx,
                dy,
                hue,
                saturation,
            });
        }
    }

    App {
        renderer,
        scene,
        camera,
        video,
        texture,
        cubes,
        mouse_x: 0.0,
        mouse_y: 0.0,
        window_half_x: INNER_WIDTH / 2.0,
        window_half_y: INNER_HEIGHT / 2.0,
        counter: 1,
    }
}

/// `setHSL()`'s default colour space, the working one.
const WORKING: Working = Working::LinearSrgb;

/// The page's `change_uvs()`.
fn change_uvs(
    geometry: &mut BufferGeometry,
    unit_x: f64,
    unit_y: f64,
    offset_x: f64,
    offset_y: f64,
) {
    let uvs = geometry.get_attribute_mut("uv").unwrap();
    for i in 0..uvs.count() {
        uvs.set_x(i, (uvs.get_x(i) + offset_x) * unit_x);
        uvs.set_y(i, (uvs.get_y(i) + offset_y) * unit_y);
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    // The browser's `requestVideoFrameCallback()`.
    app.texture.update().expect("a frame of sintel.mp4");

    let time = date_now_ms() * 0.00005;

    {
        let mut camera = app.camera.node.borrow_mut();
        camera.position.x += (app.mouse_x - camera.position.x) * 0.05;
        camera.position.y += (-app.mouse_y - camera.position.y) * 0.05;
    }

    // `camera.lookAt( scene.position )`
    app.camera.look_at(&Vector3::ZERO);

    for cube in &app.cubes {
        let h = (360.0 * (cube.hue + time) % 360.0) / 360.0;
        cube.mesh
            .borrow_mut()
            .payload
            .material_mut()
            .expect("a mesh has a material")
            .color
            .set_hsl(h, cube.saturation, 0.5, WORKING);
    }

    if app.counter % 1000 > 200 {
        for Cube { mesh, dx, dy, .. } in &app.cubes {
            let mut mesh = mesh.borrow_mut();

            let rotation = mesh.rotation;
            mesh.set_rotation(rotation.x + 10.0 * dx, rotation.y + 10.0 * dy, rotation.z);

            mesh.position.x -= 150.0 * dx;
            mesh.position.y += 150.0 * dy;
            mesh.position.z += 300.0 * dx;
        }
    }

    if app.counter.is_multiple_of(1000) {
        for cube in &mut app.cubes {
            cube.dx *= -1.0;
            cube.dy *= -1.0;
        }
    }

    app.counter += 1;

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onDocumentMouseMove()`, for a host that has a pointer.
pub fn mouse_move(app: &mut App, client_x: f64, client_y: f64) {
    app.mouse_x = client_x - app.window_half_x;
    app.mouse_y = (client_y - app.window_half_y) * 0.3;
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.window_half_x = width / 2.0;
    app.window_half_y = height / 2.0;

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
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_video.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
