//! Port of `three.js/examples/webgpu_loader_texture_ktx2.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Sixteen KTX2 files, one for each way a texture can be stored: six
//! uncompressed, eight block-compressed, two Basis Universal. The page is a
//! document with one full-window canvas behind it: each file has a scene of
//! its own, drawn with a scissored viewport wherever the document has put that
//! file's 200 by 200 `<div>`.
//!
//! The port has no document. [`Layout`] stands in for it with the rectangles
//! the browser gives those `<div>`s, and [`App::scroll_y`] for
//! `window.scrollY`; the headings, descriptions, labels and card shadows
//! around the pictures are the page's HTML, not three.js, and are not drawn.
//!
//! A file whose format the device cannot sample is reported and left out, as
//! the page leaves it out.

use std::path::PathBuf;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::{
    plane_geometry, BufferGeometry, Color, Ktx2Loader, Mesh, MeshBasicNodeMaterial,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const sections`: each section's files.
const SECTIONS: [&[&str]; 3] = [
    // Uncompressed
    &[
        "2d_rgba8.ktx2",
        "2d_rgba8_linear.ktx2",
        "2d_rgba16_linear.ktx2",
        "2d_rgba32_linear.ktx2",
        "2d_rgb9e5_linear.ktx2",
        "2d_r11g11b10_linear.ktx2",
    ],
    // Compressed
    &[
        "2d_astc4x4.ktx2",
        "2d_etc1.ktx2",
        "2d_etc2.ktx2",
        "2d_bc1.ktx2",
        "2d_bc3.ktx2",
        "2d_bc4.ktx2",
        "2d_bc5.ktx2",
        "2d_bc7.ktx2",
    ],
    // Universal
    &["2d_etc1s.ktx2", "2d_uastc.ktx2"],
];

/// Where the page's stylesheet puts a section's pictures, in CSS pixels, as
/// Chrome reports them for an 800-pixel window. The heights of the lines of
/// text are the browser's default font's; a window narrow enough to wrap a
/// description onto another line would push the sections below it down.
struct Layout;

impl Layout {
    /// `.list-item > div:nth-child( 1 )`.
    const SIZE: f64 = 200.0;
    /// The section's padding, and an item's margin and padding: `1em` each
    /// at `main.css`'s 13px.
    const LEFT: f64 = 39.0;
    /// One item and the space that separates two inline blocks.
    const COLUMN: f64 = 252.0;
    /// The picture, its two lines of label, and the item's box.
    const ROW: f64 = 306.5;
    /// The top of the first section's box to its first picture, less the
    /// previous section's last row: heading, description and padding.
    const HEADER: f64 = 167.34375;
    /// `#content`'s padding, `3em`, and a section's `1em`.
    const TOP: f64 = 52.0;
    /// `1em`.
    const MARGIN: f64 = 13.0;

    /// Each file's `( left, top )`, unscrolled, and the document's height.
    fn rects(inner_width: f64) -> (Vec<(f64, f64)>, f64) {
        let columns = (((inner_width - 26.0) / Self::COLUMN) as usize).max(1);
        let mut rects = Vec::new();
        let mut top = Self::TOP;
        for files in SECTIONS {
            top += Self::HEADER;
            for i in 0..files.len() {
                rects.push((
                    Self::LEFT + (i % columns) as f64 * Self::COLUMN,
                    top + (i / columns) as f64 * Self::ROW,
                ));
            }
            top += files.len().div_ceil(columns) as f64 * Self::ROW;
        }
        // The page ends at the last section's box, above the next one's margin.
        (rects, (top - Self::MARGIN).round())
    }
}

/// One entry of the page's `scenes`: `scene.userData` is `element` and
/// `camera` there.
pub struct Item {
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The file's place in [`Layout::rects`]'s list.
    element: usize,
    pub path: &'static str,
}

pub struct App {
    pub renderer: Renderer,
    pub scenes: Vec<Item>,
    /// `window.scrollY`.
    pub scroll_y: f64,
    /// `canvas.clientWidth`, `canvas.clientHeight`.
    size: (f64, f64),
}

fn textures_dir() -> PathBuf {
    three_rs::testing::three_js_dir().join("examples/textures/ktx2")
}

/// `flipY( geometry )`: rewrite UVs for `flipY=false` textures.
fn flip_y(mut geometry: BufferGeometry) -> BufferGeometry {
    let uv = geometry
        .get_attribute_mut("uv")
        .expect("a plane has texture coordinates");
    for i in 0..uv.count() {
        let y = 1.0 - uv.get_y(i);
        uv.set_y(i, y);
    }
    geometry
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_clear_color(Color::from_hex(0xffffff), 1.0);
    renderer.set_pixel_ratio(DPR);

    let loader = Ktx2Loader::new().detect_support(&renderer);

    let geometry = Rc::new(flip_y(plane_geometry(1.0, 1.0, 1, 1)));

    let mut scenes = Vec::new();
    for (element, &path) in SECTIONS.iter().copied().flatten().enumerate() {
        let scene = Scene::new();

        let camera = PerspectiveCamera::new(50.0, 1.0, 1.0, 10.0);
        camera.node.borrow_mut().position.z = 2.0;

        let texture = loader
            .load(textures_dir().join(path))
            .and_then(|texture| texture.into_texture());
        match texture {
            Ok(texture) => {
                let mut material = MeshBasicNodeMaterial::new();
                material.map = Some(texture);
                scene.add(&Mesh::new(geometry.clone(), material));
                scenes.push(Item {
                    scene,
                    camera,
                    element,
                    path,
                });
            }
            Err(error) => eprintln!("Failed to load {path}: {error}"),
        }
    }

    // `updateSize()`, which the page's first `animate()` runs.
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scenes,
        scroll_y: 0.0,
        size: (INNER_WIDTH, INNER_HEIGHT),
    }
}

/// `window.scrollBy( 0, delta )`, which stops at the document's ends.
pub fn scroll_by(app: &mut App, delta: f64) {
    let (width, height) = app.size;
    let end = (Layout::rects(width).1 - height).max(0.0);
    app.scroll_y = (app.scroll_y + delta).clamp(0.0, end);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let (width, height) = app.size;
    let (rects, _) = Layout::rects(width);
    let renderer = &mut app.renderer;

    renderer.set_clear_color(Color::from_hex(0xffffff), 1.0);
    renderer.set_scissor_test(false);
    // The page leaves the viewport on the last picture it drew, so from its
    // second frame on this clear reaches the canvas only there. It gets away
    // with it because the browser hands it an empty canvas every frame, with
    // the white `<body>` behind. The port's canvas keeps the last frame.
    renderer.set_viewport(0.0, 0.0, width, height);
    renderer.clear(true, true);

    renderer.set_clear_color(Color::from_hex(0xe0e0e0), 1.0);
    renderer.set_scissor_test(true);

    for item in &mut app.scenes {
        // `element.getBoundingClientRect()`.
        let (left, top) = rects[item.element];
        let top = top - app.scroll_y;

        // check if it's offscreen. If so skip it
        if top < 0.0 || top + Layout::SIZE > height || left < 0.0 || left + Layout::SIZE > width {
            continue;
        }

        renderer.set_viewport(left, top, Layout::SIZE, Layout::SIZE);
        renderer.set_scissor(left, top, Layout::SIZE, Layout::SIZE);

        renderer.render(&item.scene, &mut item.camera);
    }
}

/// The page's `updateSize()`. A shorter document may end above where the
/// window was scrolled to.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.size = (width, height);
    app.renderer.set_size(width, height);
    scroll_by(app, 0.0);
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none, and scrolls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_loader_texture_ktx2.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
