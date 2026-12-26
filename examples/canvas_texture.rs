//! CPU-drawn texture updated every frame (`Texture::new` + `Texture::set_data`,
//! issue #13).
//!
//! Draws a live 256×256 RGBA8 screen on the CPU each frame — a scrolling colour
//! grid, a top orientation bar and a moving waveform — and uploads it in place
//! via [`Texture::set_data`] onto a rotating cube. No external assets or
//! `THREE_JS_DIR` required.
//!
//! Run standalone (`cargo run --example canvas_texture`) to render a PNG, or
//! interactively in the viewer (`cargo run --bin viewer -- canvas_texture`).

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::{
    box_geometry, Color, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Texture, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

const TEX_SIZE: u32 = 256;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub timer: Timer,
    pub mesh: ObjectRef,
    pub texture: Texture,
    pub pixels: Vec<u8>,
}

/// Paints one RGBA8 frame (top row first) into `buf`: a dark grid, a bright
/// top orientation stripe, and a scrolling sine wave whose phase advances with
/// `time`.
fn paint_frame(buf: &mut [u8], size: u32, time: f64) {
    let n = size as usize;
    let phase = time * 2.5;
    let bar_x = ((time * 90.0) as usize) % n;

    for y in 0..n {
        let ny = y as f64 / n as f64;
        for x in 0..n {
            let nx = x as f64 / n as f64;
            let mut rgb = if y < 18 {
                // Top orientation strip: warm amber with a moving white cursor.
                if x.abs_diff(bar_x) < 10 {
                    [255, 255, 255]
                } else {
                    [235, 160, 40]
                }
            } else {
                let grid = (x % 32 == 0) || (y % 32 == 0);
                if grid {
                    [44, 58, 76]
                } else {
                    [
                        (18.0 + 30.0 * nx) as u8,
                        (24.0 + 28.0 * (1.0 - ny)) as u8,
                        42,
                    ]
                }
            };

            let wave_y = 0.55 + 0.25 * (nx * std::f64::consts::TAU * 2.0 + phase).sin();
            let dist = (ny - wave_y).abs();
            if dist < 0.025 {
                let glow = 1.0 - dist / 0.025;
                rgb[0] = (rgb[0] as f64 + 60.0 * glow).min(255.0) as u8;
                rgb[1] = (rgb[1] as f64 + 230.0 * glow).min(255.0) as u8;
                rgb[2] = (rgb[2] as f64 + 255.0 * glow).min(255.0) as u8;
            }

            let i = (y * n + x) * 4;
            buf[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.8, 3.2);
    camera.look_at(&three_rs::Vector3::ZERO);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x10141c));

    let mut pixels = vec![0u8; (TEX_SIZE * TEX_SIZE * 4) as usize];
    paint_frame(&mut pixels, TEX_SIZE, 0.0);

    let texture = Texture::new(TEX_SIZE, TEX_SIZE, Some(pixels.clone()));
    texture.set_color_space(ColorSpace::Srgb);

    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(texture.clone());

    let mesh = Mesh::new(
        Rc::new(box_geometry(1.4, 1.4, 1.4, 1, 1, 1)),
        Some(material),
    );
    scene.add(&mesh);

    let mut controls = OrbitControls::new(&mut camera);
    controls.enable_damping = true;
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        controls,
        timer: Timer::new(),
        mesh,
        texture,
        pixels,
    }
}

pub fn animate(app: &mut App) {
    app.timer.update();
    let elapsed = app.timer.get_elapsed();

    paint_frame(&mut app.pixels, TEX_SIZE, elapsed);
    app.texture.set_data(app.pixels.clone());

    app.mesh
        .borrow_mut()
        .set_rotation(elapsed * 0.35, elapsed * 0.6, 0.0);
    app.controls.update(&mut app.camera, None);
    app.renderer.render(&app.scene, &mut app.camera);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.controls.set_element_size(width, height);
    app.renderer.set_size(width, height);
}

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    animate(&mut app);

    // Advance the clock to exercise a second per-frame CPU redraw.
    three_rs::testing::pin_time(Some(750.0));
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/canvas_texture.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
