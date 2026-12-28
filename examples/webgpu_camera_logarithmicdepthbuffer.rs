//! Port of `three.js/examples/webgpu_camera_logarithmicdepthbuffer.html`,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the clock is pinned to zero.
//!
//! Fifteen labels from a micrometre to a thousand light years in one scene,
//! between a near plane of 1e-6 and a far plane of 1e27. The left quarter of
//! the window is drawn with the usual depth buffer, the rest with
//! `logarithmicDepthBuffer: true`. The bar between them can be dragged
//! ([`set_split`]), the pointer turns the camera ([`pointer_move`]) and the
//! wheel changes how fast it zooms ([`wheel`]).
//!
//! # Two canvases, two renderers
//!
//! `logarithmicDepthBuffer` is a parameter of the renderer, so the page has
//! two of them, and so does this port. They share the device, and each draws
//! the same scene into a render target that stands for its canvas: four
//! samples (`antialias: true`), in the half-float format of the frame buffer
//! three draws a canvas's scene into. One quad then lays the canvases out as
//! the page's CSS does, applies the output transform and draws the bar.
//!
//! The captions at the bottom of the panels are HTML and are not drawn.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::text_geometry::{text_geometry, TextGeometryOptions};
use three_rs::loaders::FontLoader;
use three_rs::materials::render_output;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    float, mix, screen_coordinate, screen_size, texture_load, uniform_settable, vec2_join, vec3s,
    vec4_join,
};
use three_rs::nodes::Type;
use three_rs::renderer::RenderTargetOptions;
use three_rs::testing::DeterministicRandom;
use three_rs::textures::TextureType;
use three_rs::{
    sphere_geometry, AmbientLight, Color, ColorSpace, DirectionalLight, Group, Mesh,
    MeshBasicNodeMaterial, MeshPhongNodeMaterial, PerspectiveCamera, QuadMesh, RenderTarget,
    Renderer, RendererParameters, Scene, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

const NEAR: f64 = 1e-6;
const FAR: f64 = 1e27;

/// `#renderer_border`: 2px between two borders of 1px.
pub const BORDER_WIDTH: f64 = 4.0;

/// `labeldata`: `size`, `scale`, `label`.
const LABEL_DATA: [(f64, f64, &str); 15] = [
    (0.01, 0.0001, "microscopic (1µm)"),
    (0.01, 0.1, "minuscule (1mm)"),
    (0.01, 1.0, "tiny (1cm)"),
    (1.0, 1.0, "child-sized (1m)"),
    (10.0, 1.0, "tree-sized (10m)"),
    (100.0, 1.0, "building-sized (100m)"),
    (1000.0, 1.0, "medium (1km)"),
    (10000.0, 1.0, "city-sized (10km)"),
    (3400000.0, 1.0, "moon-sized (3,400 Km)"),
    (12000000.0, 1.0, "planet-sized (12,000 km)"),
    (1400000000.0, 1.0, "sun-sized (1,400,000 km)"),
    (7.47e12, 1.0, "solar system-sized (50Au)"),
    (9.4605284e15, 1.0, "gargantuan (1 light year)"),
    (3.08567758e16, 1.0, "ludicrous (1 parsec)"),
    (1e19, 1.0, "mind boggling (1000 light years)"),
];

pub struct App {
    /// `objects.normal.renderer`, which also draws the page around the two
    /// canvases.
    pub renderer: Renderer,
    /// `objects.logzbuf.renderer`, made on the device of [`App::renderer`] by
    /// the first frame: a host with a window replaces that renderer after
    /// `init()`.
    pub log_renderer: Option<Renderer>,
    /// `objects.normal.camera`, `objects.logzbuf.camera`.
    pub cameras: [PerspectiveCamera; 2],
    pub scene: Scene,
    /// The canvases: `normal`, then `logzbuf`.
    pub canvases: [RenderTarget; 2],
    /// `screensplit`.
    pub screen_split: f64,
    pub mouse: [f64; 2],
    pub zoom_pos: f64,
    pub zoom_speed: f64,
    pub min_zoom_speed: f64,
    /// The width of the first canvas, in the page quad.
    split_pixels: SettableValue,
    page: QuadMesh,
}

fn init_scene() -> Scene {
    let font = FontLoader::new()
        .load(
            three_rs::testing::three_js_dir()
                .join("examples/fonts/helvetiker_regular.typeface.json"),
        )
        .unwrap();

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    scene.add(&AmbientLight::new(Color::from_hex(0x777777), 1.0));

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    light.borrow_mut().position.set(100.0, 100.0, 100.0);
    scene.add(&light);

    let geometry = Rc::new(sphere_geometry(0.5, 24, 12));

    let mut random = DeterministicRandom::new();
    for (size, scale, label) in LABEL_DATA {
        let mut parameters = TextGeometryOptions::new();
        parameters.size = size;
        parameters.extrude.depth = size / 2.0;
        let mut label_geo = text_geometry(label, &font, &parameters);

        // center text
        let radius = label_geo.compute_bounding_sphere().unwrap().radius;
        label_geo.translate(-radius, 0.0, 0.0);

        let mut color = Color::default();
        color.set_hsl(random.next(), 0.5, 0.5, ColorSpace::LinearSrgb);
        let mut material = MeshPhongNodeMaterial::phong(color);
        material.specular = Color::from_hex(0x050505);
        material.shininess = 50.0;

        let group = Group::new();
        group.borrow_mut().position.z = -size * scale;
        scene.add(&group);

        let text_mesh = Mesh::new(Rc::new(label_geo), material.clone());
        {
            let mut text_mesh = text_mesh.borrow_mut();
            text_mesh.scale.set_scalar(scale);
            text_mesh.position.z = -size * scale;
            text_mesh.position.y = size / 4.0 * scale;
        }
        group.add(&text_mesh);

        let dot_mesh = Mesh::new(geometry.clone(), material);
        {
            let mut dot_mesh = dot_mesh.borrow_mut();
            dot_mesh.position.y = -size / 4.0 * scale;
            dot_mesh.scale.set_scalar(size * scale);
        }
        group.add(&dot_mesh);
    }

    scene
}

/// The page around its two canvases: the canvas under each pixel of the
/// window, and `#renderer_border` over both, `#ccc` in a one-pixel inset
/// border with an opacity of 0.8. CSS composites in sRGB, so the canvases go
/// through the output transform here and not in the renderer.
fn page_quad(canvases: &[RenderTarget; 2]) -> (QuadMesh, SettableValue) {
    let (split, split_pixels) = uniform_settable(Type::F32, vec![0.0]);
    let pixel = screen_coordinate().floor();
    // From the left edge of the second canvas.
    let x = pixel.x().sub(split.clone());

    let canvas = |index: usize, x| {
        let local = vec2_join(vec![x, pixel.y()]);
        render_output(
            texture_load(&canvases[index].texture(), local),
            ToneMapping::None,
        )
        .rgb()
    };
    let color = x.greater_than_equal(0.0).select(
        canvas(1, x.max(0.0)),
        canvas(0, pixel.x().min(split.sub(1.0).max(0.0))),
    );

    let dark = x.equal(0.0).or(pixel.y().equal(0.0));
    let light = x
        .equal(BORDER_WIDTH - 1.0)
        .or(pixel.y().equal(screen_size().y().sub(1.0)));
    let shade = dark.select(vec3s(0.47), light.select(vec3s(1.0), vec3s(0.8)));
    let border = x
        .greater_than_equal(0.0)
        .and(x.less_than(BORDER_WIDTH))
        .select(mix(color.clone(), shade, 0.8), color);

    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![border, float(1.0)]));
    (QuadMesh::new(material), split_pixels)
}

pub fn init() -> App {
    let scene = init_scene();

    let screen_split = 0.25;
    let cameras = [(); 2].map(|()| {
        PerspectiveCamera::new(50.0, screen_split * INNER_WIDTH / INNER_HEIGHT, NEAR, FAR)
    });

    // `antialias: true`, which is four samples.
    let canvases = [(); 2].map(|()| {
        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::HalfFloat;
        options.samples = 4;
        RenderTarget::new_with_options(1, 1, options).unwrap()
    });
    let (page, split_pixels) = page_quad(&canvases);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    // The page quad encodes the canvases itself, under the bar.
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    // Two passes a frame, so the counts are reset once, in `animate()`.
    renderer.info_mut().auto_reset = false;

    let mut app = App {
        renderer,
        log_renderer: None,
        cameras,
        scene,
        canvases,
        screen_split,
        mouse: [0.5, 0.5],
        zoom_pos: -100.0,
        zoom_speed: 0.015,
        min_zoom_speed: 0.015,
        split_pixels,
        page,
    };
    resize(&mut app, INNER_WIDTH, INNER_HEIGHT);

    // `init().then( animate )`: the page's first `animate()` is not an
    // animation frame, so the harness's one frame is its second. Only what the
    // first leaves behind is done here.
    update_camera(&mut app);
    app
}

/// `updateRendererSizes()`, at the window's size.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let (width, height) = (width.max(1.0), height.max(1.0));
    app.renderer.set_size(width, height);

    let left = (width * app.screen_split).floor();
    app.split_pixels.set(vec![left]);
    for (index, (x, canvas_width)) in [(0.0, left), (left, width - left)].into_iter().enumerate() {
        app.canvases[index].set_size((canvas_width as u32).max(1), height as u32);
        app.cameras[index].set_view_offset(width, height, x, 0.0, canvas_width.max(1.0), height);
    }
}

/// `onBorderPointerMove()`, with `ev.clientX / window.innerWidth`.
pub fn set_split(app: &mut App, fraction: f64) {
    app.screen_split = fraction.clamp(0.0, 1.0);
    let (width, height) = app.renderer.size();
    resize(app, width, height);
}

/// `onMouseMove()`.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64) {
    let (width, height) = app.renderer.size();
    app.mouse = [client_x / width, client_y / height];
}

/// `onMouseWheel()`.
pub fn wheel(app: &mut App, delta_y: f64) {
    if delta_y == 0.0 {
        return;
    }
    app.zoom_speed = delta_y.signum() / 10.0;

    // Slow down default zoom speed after user starts zooming, to give them
    // more control.
    app.min_zoom_speed = 0.001;
}

/// `animate()` up to its two `render()` calls.
fn update_camera(app: &mut App) {
    // Put some limits on zooming.
    let (min_size, min_scale, _) = LABEL_DATA[0];
    let (max_size, max_scale, _) = LABEL_DATA[LABEL_DATA.len() - 1];
    let min_zoom = min_size * min_scale;
    let max_zoom = max_size * max_scale * 100.0;
    let mut damping = if app.zoom_speed.abs() > app.min_zoom_speed {
        0.95
    } else {
        1.0
    };

    // Zoom out faster the further out you go.
    let zoom = app.zoom_pos.exp().clamp(min_zoom, max_zoom);
    app.zoom_pos = zoom.ln();

    // Slow down quickly at the zoom limits.
    if (zoom == min_zoom && app.zoom_speed < 0.0) || (zoom == max_zoom && app.zoom_speed > 0.0) {
        damping = 0.85;
    }

    app.zoom_pos += app.zoom_speed;
    app.zoom_speed *= damping;

    let [mouse_x, mouse_y] = app.mouse;
    for camera in &mut app.cameras {
        camera.node.borrow_mut().position.set(
            (0.5 * PI * (mouse_x - 0.5)).sin() * zoom,
            (0.25 * PI * (mouse_y - 0.5)).sin() * zoom,
            (0.5 * PI * (mouse_x - 0.5)).cos() * zoom,
        );
        camera.look_at(&Vector3::ZERO);
    }
}

/// The page's `animate()`, then the page around the two canvases.
pub fn animate(app: &mut App) {
    update_camera(app);

    let renderer = &mut app.renderer;
    let log_renderer = app.log_renderer.get_or_insert_with(|| {
        let mut parameters = RendererParameters::default();
        parameters.logarithmic_depth_buffer = true;
        let mut log_renderer = Renderer::with_device(
            parameters,
            renderer.adapter().clone(),
            renderer.device().clone(),
            renderer.queue().clone(),
        );
        log_renderer.info_mut().auto_reset = false;
        log_renderer
    });
    renderer.info_mut().reset();
    log_renderer.info_mut().reset();

    renderer.set_render_target(Some(app.canvases[0].clone()));
    renderer.render(&app.scene, &mut app.cameras[0]);
    log_renderer.set_render_target(Some(app.canvases[1].clone()));
    log_renderer.render(&app.scene, &mut app.cameras[1]);

    renderer.set_render_target(None);
    renderer.render_quad(&app.page);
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

/// `webgpu_camera_logarithmicdepthbuffer [out.png] [zoom]`: the first frame,
/// or the frame at a distance of `zoom` metres.
fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/webgpu_camera_logarithmicdepthbuffer.png".to_string());
    if let Some(zoom) = args.next() {
        app.zoom_pos = zoom.parse::<f64>().expect("a distance in metres").ln();
    }
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
