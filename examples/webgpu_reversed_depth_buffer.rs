//! Port of `three.js/examples/webgpu_reversed_depth_buffer.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the clock is pinned to zero.
//!
//! Five pairs of overlapping squares, a red one 0.0002 units (times the
//! pair's scale) in front of a green one, up to 3200 units from the camera.
//! The scene is drawn three times side by side: with the usual depth buffer,
//! with `logarithmicDepthBuffer: true` and with `reversedDepthBuffer: true`.
//! Where the depth buffer cannot tell the two squares apart, the green one
//! shows through the red.
//!
//! # Three canvases, three renderers
//!
//! The kind of depth buffer is a parameter of the renderer, so the page has
//! three of them, and so does this port. Each runs its own `RenderPipeline`
//! into a render target that stands for its canvas. A fourth renderer, on the
//! same device, lays the canvases out in the window as the page's CSS does.
//!
//! The captions at the bottom of the panels are HTML and are not drawn.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::BufferAttribute;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    float, screen_coordinate, texture_load, uniform_settable, vec2_join, vec3s, vec4_join,
};
use three_rs::nodes::Type;
use three_rs::renderer::{pass, CameraRef, RenderTargetOptions, SceneRef};
use three_rs::{
    BufferGeometry, Mesh, MeshBasicNodeMaterial, ObjectRef, PassNode, PerspectiveCamera,
    RenderPipeline, RenderTarget, Renderer, RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    /// Draws the page around the canvases.
    pub renderer: Renderer,
    /// `normalRenderer`, `logarithmicRenderer` and `reverseRenderer`, made on
    /// the device of [`App::renderer`] by the first frame: a host with a
    /// window replaces that renderer after `init()`.
    pub renderers: Option<[Renderer; 3]>,
    /// `normalRenderPipeline`, `logarithmicRenderPipeline`,
    /// `reverseRenderPipeline`.
    pub render_pipelines: [RenderPipeline; 3],
    /// `pass( scene, camera )` of each pipeline: a graph does not keep the
    /// pass it samples.
    pub passes: [PassNode; 3],
    /// The three canvases.
    pub canvases: [RenderTarget; 3],
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The reversed renderer's own camera: a renderer with a reversed depth
    /// buffer reverses the projection of the camera it draws with.
    pub reversed_camera: Rc<RefCell<PerspectiveCamera>>,
    pub meshes: Vec<ObjectRef>,
    /// The width of a canvas, in the page quad.
    canvas_width: SettableValue,
    page: RenderPipeline,
}

/// Half the distance between the two planes.
const D: f64 = 0.0001;
/// Half the x offset that shifts them so they only partially overlap.
const O: f64 = 0.5;

fn planes() -> BufferGeometry {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for (x_offset, z, color) in [(-O, D, [1.0, 0.0, 0.0]), (O, -D, [0.0, 1.0, 0.0])] {
        for [x, y] in [
            [-1.0, -1.0],
            [1.0, -1.0],
            [-1.0, 1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
        ] {
            positions.extend([(x + x_offset) as f32, y as f32, z as f32]);
            colors.extend(color);
        }
    }
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_attribute("color", BufferAttribute::new(colors, 3));
    geometry
}

/// The page around its three canvases, each 33% of the window wide. What is
/// left on the right is the body, which is black.
fn page_pipeline(canvases: &[RenderTarget; 3]) -> (RenderPipeline, SettableValue) {
    let (width, canvas_width) = uniform_settable(Type::F32, vec![0.0]);
    let pixel = screen_coordinate().floor();
    let mut color = vec3s(0.0);
    for (index, canvas) in canvases.iter().enumerate() {
        let x = pixel.x().sub(width.mul(index as f64));
        let inside = x.greater_than_equal(0.0).and(x.less_than(width.clone()));
        let x = x.clamp(0.0, width.sub(1.0));
        let texel = texture_load(&canvas.texture(), vec2_join(vec![x, pixel.y()]));
        color = inside.select(texel.rgb(), color);
    }
    let mut page = RenderPipeline::new();
    page.output_node = Some(vec4_join(vec![color, float(1.0)]));
    // Each canvas has been through its own pipeline's output transform.
    page.output_color_transform = false;
    (page, canvas_width)
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(72.0, 0.33 * INNER_WIDTH / INNER_HEIGHT, 5.0, 9999.0);
    camera.node.borrow_mut().position.z = 12.0;

    let reversed_camera = camera.clone();
    let camera = Rc::new(RefCell::new(camera));
    let reversed_camera = Rc::new(RefCell::new(reversed_camera));

    let scene = Scene::new();

    let geometry = Rc::new(planes());

    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;

    let (x_count, y_count) = (1, 5);
    let mut meshes = Vec::new();
    for x in 0..x_count {
        for y in 0..y_count {
            let i = meshes.len() as f64;
            let z = -800.0 * i;
            let s = 1.0 + 50.0 * i;

            let mesh = Mesh::new(geometry.clone(), material.clone());
            {
                let mut mesh = mesh.borrow_mut();
                mesh.position.set(
                    f64::from(x) - f64::from(x_count) / 2.0 + 0.5,
                    (4.0 - 0.2 * z) * (f64::from(y) - f64::from(y_count) / 2.0 + 1.0),
                    z,
                );
                mesh.scale.set_scalar(s);
            }
            scene.add(&mesh);
            meshes.push(mesh);
        }
    }

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);

    let scene: SceneRef = Rc::new(RefCell::new(scene));
    let cameras: [CameraRef; 3] = [camera.clone(), camera.clone(), reversed_camera.clone()];
    let passes = cameras.map(|camera| pass(scene.clone(), camera));
    let render_pipelines = [0, 1, 2].map(|i| {
        let mut render_pipeline = RenderPipeline::new();
        render_pipeline.output_node = Some(passes[i].node());
        render_pipeline
    });

    // No `antialias` and no depth: only the pipelines' quads are drawn here.
    let canvases = [(); 3].map(|()| {
        let mut options = RenderTargetOptions::default();
        options.depth_buffer = false;
        RenderTarget::new_with_options(1, 1, options).unwrap()
    });
    let (page, canvas_width) = page_pipeline(&canvases);

    let mut app = App {
        renderer,
        renderers: None,
        render_pipelines,
        passes,
        canvases,
        camera,
        reversed_camera,
        meshes,
        canvas_width,
        page,
    };
    resize(&mut app, INNER_WIDTH, INNER_HEIGHT);
    app
}

/// `0.33 * window.innerWidth`, in the whole pixels a canvas has.
fn canvas_width(window_width: f64) -> f64 {
    (0.33 * window_width).floor().max(1.0)
}

/// `onWindowResize()`, at the window's size.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let (width, height) = (width.max(1.0), height.max(1.0));
    app.renderer.set_size(width, height);

    let canvas_width = canvas_width(width);
    app.canvas_width.set(vec![canvas_width]);
    for canvas in &app.canvases {
        canvas.set_size(canvas_width as u32, height as u32);
    }
    for renderer in app.renderers.iter_mut().flatten() {
        renderer.set_size(canvas_width, height);
    }

    for camera in [&app.camera, &app.reversed_camera] {
        let mut camera = camera.borrow_mut();
        camera.aspect = 0.33 * width / height;
        camera.update_projection_matrix();
    }
}

fn create_renderers(renderer: &Renderer, canvas_width: f64) -> [Renderer; 3] {
    let normal = RendererParameters::default();
    let mut logarithmic = RendererParameters::default();
    logarithmic.logarithmic_depth_buffer = true;
    let mut reverse = RendererParameters::default();
    reverse.reversed_depth_buffer = true;
    [normal, logarithmic, reverse].map(|parameters| {
        let mut canvas_renderer = Renderer::with_device(
            parameters,
            renderer.adapter().clone(),
            renderer.device().clone(),
            renderer.queue().clone(),
        );
        canvas_renderer.set_pixel_ratio(DPR);
        canvas_renderer.set_size(canvas_width, renderer.size().1);
        canvas_renderer
    })
}

/// The page's `animate()`, then the page around the three canvases.
pub fn animate(app: &mut App) {
    let now = three_rs::utils::now_ms() / 1000.0;

    for mesh in &app.meshes {
        let angle = 30.0_f64.to_radians();
        let axis = Vector3::new(now.sin(), now.cos(), 0.0);
        mesh.borrow_mut().set_rotation_from_axis_angle(&axis, angle);
    }

    // `render()`
    let canvas_width = canvas_width(app.renderer.size().0);
    let renderers = app
        .renderers
        .get_or_insert_with(|| create_renderers(&app.renderer, canvas_width));
    for ((renderer, render_pipeline), canvas) in renderers
        .iter_mut()
        .zip(&mut app.render_pipelines)
        .zip(&app.canvases)
    {
        renderer.set_render_target(Some(canvas.clone()));
        render_pipeline.render(renderer);
    }

    app.page.render(&mut app.renderer);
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

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_reversed_depth_buffer.png".to_string());
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
