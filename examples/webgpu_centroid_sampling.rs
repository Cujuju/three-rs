//! Port of `three.js/examples/webgpu_centroid_sampling.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate*()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the clock is pinned to zero.
//!
//! A hundred squares, each showing one of the four 8 x 8 tiles of a 16 x 16
//! atlas. Their uvs end exactly on the tile's edge, so where a multisampled
//! fragment is shaded outside its triangle the uv lands in the next tile.
//! The page's selector changes how the uv is interpolated: `normal`,
//! `centroid`, `sample`, `flat first` or `flat either`.
//!
//! # Two canvases, one renderer
//!
//! The page has two renderers side by side, without antialiasing on the left
//! and with it on the right. A renderer has one sample count, so here each
//! canvas is a render target of its own, 1 sample and 4, of the half-float
//! format of the frame buffer three draws a canvas's scene into. One quad
//! then lays them out as the page's CSS does and applies the output transform:
//! each canvas under a 24px line that holds its caption, and a 1px border
//! between the two.
//!
//! The captions themselves are HTML and are not drawn.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::BufferAttribute;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::tsl::{
    screen_coordinate, screen_size, texture_load, texture_uv, to_varying_with_interpolation, uv,
    vec2_join, vec4, Interpolation,
};
use three_rs::nodes::NodeRef;
use three_rs::renderer::RenderTargetOptions;
use three_rs::testing::DeterministicRandom;
use three_rs::textures::{MinFilter, TextureFilter, TextureType, Wrapping};
use three_rs::{
    BufferGeometry, ColorSpace, Mesh, ObjectRef, PerspectiveCamera, QuadMesh, RenderTarget,
    Renderer, RendererParameters, Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The caption's line above each canvas: `line-height: 24px` in `main.css`.
pub const CAPTION_HEIGHT: f64 = 24.0;

/// `effectController.sampling`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    Normal,
    Centroid,
    Sample,
    FlatFirst,
    FlatEither,
}

impl Sampling {
    /// The options of the page's selector, in its order.
    pub const ALL: [(&'static str, Self); 5] = [
        ("normal", Self::Normal),
        ("centroid", Self::Centroid),
        ("sample", Self::Sample),
        ("flat first", Self::FlatFirst),
        ("flat either", Self::FlatEither),
    ];
}

/// `atlasCanvas`, as the `CanvasTexture` over it. CSS `green` is `#008000`.
pub fn canvas_texture() -> Texture {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            pixels.extend(match (x < 8, y < 8) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 128, 0, 255],
                (true, false) => [0, 0, 255, 255],
                (false, false) => [255, 255, 0, 255],
            });
        }
    }
    let texture = Texture::new(16, 16, Some(pixels));
    texture.set_color_space(ColorSpace::Srgb);
    texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    texture.set_mag_filter(TextureFilter::Nearest);
    texture.set_min_filter(MinFilter::Nearest);
    texture
}

/// `faces`: `redUVs`, `greenUVs`, `blueUVs`, `yellowUVs`.
const FACES: [[f32; 8]; 4] = [
    [0.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.0, 0.5],
    [1.0, 1.0, 0.5, 1.0, 0.5, 0.5, 1.0, 0.5],
    [0.0, 0.0, 0.5, 0.0, 0.5, 0.5, 0.0, 0.5],
    [1.0, 0.0, 0.5, 0.0, 0.5, 0.5, 1.0, 0.5],
];

fn make_face_geometry(uvs: &[f32; 8]) -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    let positions = vec![
        -1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0,
    ];
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_index(&[0, 1, 2, 2, 3, 0]);
    geometry.set_attribute("uv", BufferAttribute::new(uvs.to_vec(), 2));
    geometry
}

/// `interpolationShaderLib[ sampling ]()`. The page keeps one `testUV` and
/// calls `setInterpolation()` on it as each shader is built; a varying here is
/// given its interpolation when it is made.
pub fn color_node(map: &Texture, sampling: Sampling) -> NodeRef {
    let interpolation = match sampling {
        Sampling::Normal => return texture_uv(map, uv()).rgb(),
        Sampling::Centroid => Interpolation::PerspectiveCentroid,
        Sampling::Sample => Interpolation::PerspectiveSample,
        Sampling::FlatFirst => Interpolation::FlatFirst,
        Sampling::FlatEither => Interpolation::FlatEither,
    };
    let test_uv = to_varying_with_interpolation(Some("testUV"), uv(), interpolation);
    texture_uv(map, test_uv).rgb()
}

pub struct App {
    pub renderer: Renderer,
    pub camera: PerspectiveCamera,
    pub scene: Scene,
    pub face_meshes: Vec<ObjectRef>,
    /// The canvases: antialiasing disabled, then enabled.
    pub canvases: [RenderTarget; 2],
    canvas_texture: Texture,
    page: QuadMesh,
}

/// The page around its two canvases: which of them, if either, is under each
/// pixel of the window.
fn page_quad(canvases: &[RenderTarget; 2]) -> QuadMesh {
    let pixel = screen_coordinate().floor();
    let canvas_width = screen_size().x().div(2.0).floor();

    let right = pixel.x().greater_than(canvas_width.clone());
    let local = vec2_join(vec![
        right
            .select(pixel.x().sub(canvas_width.clone()).sub(1.0), pixel.x())
            .min(canvas_width.sub(1.0)),
        pixel.y().sub(CAPTION_HEIGHT).max(0.0),
    ]);
    let canvas = right.select(
        texture_load(&canvases[1].texture(), local.clone()),
        texture_load(&canvases[0].texture(), local),
    );
    let outside = pixel
        .y()
        .less_than(CAPTION_HEIGHT)
        .or(pixel.x().equal(canvas_width));

    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(outside.select(vec4(0.0, 0.0, 0.0, 1.0), canvas));
    QuadMesh::new(material)
}

pub fn init() -> App {
    let canvas_texture = canvas_texture();

    let aspect = (INNER_WIDTH / 2.0) / INNER_HEIGHT;
    let camera = PerspectiveCamera::new(60.0, aspect, 1.0, 2100.0);
    camera.node.borrow_mut().position.z = 50.0;

    let scene = Scene::new();

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(color_node(&canvas_texture, Sampling::Normal));

    let mut random = DeterministicRandom::new();
    let mut face_meshes = Vec::with_capacity(100);
    for x in -5..5 {
        for y in -5..5 {
            let face = &FACES[(random.next() * FACES.len() as f64).floor() as usize];
            let geometry = make_face_geometry(face);
            let mesh = Mesh::new(Rc::new(geometry), material.clone());
            mesh.borrow_mut()
                .position
                .set(f64::from(x * 2), f64::from(y * 2), 0.0);
            scene.add(&mesh);
            face_meshes.push(mesh);
        }
    }

    // `antialias: false`, and `antialias: true`, which is four samples.
    let canvases = [1, 4].map(|samples| {
        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::HalfFloat;
        options.samples = samples;
        let (width, height) = canvas_size(INNER_WIDTH, INNER_HEIGHT);
        RenderTarget::new_with_options(width, height, options).unwrap()
    });
    let page = page_quad(&canvases);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // Three passes a frame, so the counts are reset once, in `animate()`.
    renderer.info_mut().auto_reset = false;

    App {
        renderer,
        camera,
        scene,
        face_meshes,
        canvases,
        canvas_texture,
        page,
    }
}

/// The selector's `onChange()`.
pub fn set_sampling(app: &mut App, sampling: Sampling) {
    let color = color_node(&app.canvas_texture, sampling);
    for mesh in &app.face_meshes {
        let mut mesh = mesh.borrow_mut();
        let material = mesh.payload.material_mut().expect("a face is a mesh");
        material.color_node = Some(color.clone());
        material.set_needs_update();
    }
}

/// `animateStandard()` and `animateAliased()`, then the page around them.
pub fn animate(app: &mut App) {
    app.renderer.info_mut().reset();
    for canvas in &app.canvases {
        app.renderer.set_render_target(Some(canvas.clone()));
        app.renderer.render(&app.scene, &mut app.camera);
    }
    app.renderer.set_render_target(None);
    app.renderer.render_quad(&app.page);
}

/// Half the window each, the whole of its height.
fn canvas_size(width: f64, height: f64) -> (u32, u32) {
    (((width / 2.0) as u32).max(1), (height as u32).max(1))
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    let (canvas_width, canvas_height) = canvas_size(width, height);
    for canvas in &app.canvases {
        canvas.set_size(canvas_width, canvas_height);
    }

    app.camera.aspect = (width / 2.0) / height;
    app.camera.update_projection_matrix();
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

/// `webgpu_centroid_sampling [out.png] [sampling]`: `sampling` is an option of
/// the page's selector, `normal` unless given.
fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/webgpu_centroid_sampling.png".to_string());
    if let Some(wanted) = args.next() {
        let (_, sampling) = Sampling::ALL
            .into_iter()
            .find(|(name, _)| *name == wanted)
            .expect("normal, centroid, sample, \"flat first\" or \"flat either\"");
        set_sampling(&mut app, sampling);
    }
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
