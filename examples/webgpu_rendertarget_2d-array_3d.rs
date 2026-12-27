//! Port of `three.js/examples/webgpu_rendertarget_2d-array_3d.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the clock is pinned to zero.
//!
//! A CT scan of a head, 109 slices of 256 x 256, four times over, each as a
//! `TextureHelper`'s stack of translucent quads: a `DataArrayTexture` and a
//! `Data3DTexture` on the bottom row, and on the top row a `RenderTarget` with
//! 109 layers and a `RenderTarget3D`. A quad copies one slice of the scan into
//! both targets every 50 ms, so the two heads on the top fill up over five and
//! a half seconds.
//!
//! # One camera, one set of controls
//!
//! The page gives each view its own camera and `OrbitControls`. All four start
//! the same, have the same limits and listen to the same canvas, so they are
//! never apart; here there is one of each.
//!
//! The four captions are HTML over the canvas and are not drawn.

use std::f64::consts::PI;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::libs::fflate::unzip_sync;
use three_rs::addons::texture_helper::TextureHelper;
use three_rs::loaders::FileLoader;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    attribute, diffuse_color, distance, float, screen_uv, smoothstep, texture_layer,
    uniform_settable, vec2, vec3_join, vec4, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::textures::{Data3DTexture, MinFilter, TextureFilter};
use three_rs::utils::now_ms;
use three_rs::{
    Background, Color, PerspectiveCamera, QuadMesh, RenderTarget, Renderer, RendererParameters,
    Scene, Texture, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const size = { width: 256, height: 256, depth: 109 }`.
pub const SIZE: (u32, u32, u32) = (256, 256, 109);

/// The page's `class View`, less its camera and controls.
pub struct View {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    pub scene: Scene,
}

impl View {
    fn new(name: &str, left: f64, top: f64, width: f64, height: f64) -> Self {
        let mut scene = Scene::new();
        scene.node.borrow_mut().name = name.to_string();
        scene.background = Some(Background::Node(background_node(left, top, width, height)));
        Self {
            left,
            top,
            width,
            height,
            scene,
        }
    }
}

/// `backgroundEffect`: a grey that darkens away from the middle of the view.
pub fn background_node(left: f64, top: f64, width: f64, height: f64) -> NodeRef {
    // Flip Y and offset
    let normalized_uv = screen_uv().mul(vec2(1.0, -1.0)).add(vec2(0.0, 1.0));

    // Calculate viewport center in normalized coordinates
    let viewport_center = vec2(left + width * 0.5, top + height * 0.5);

    let distance_effect = smoothstep(0.0, 0.2, distance(normalized_uv, viewport_center));

    let color = Color::from_hex(if top > 0.0 { 0x212121 } else { 0x616161 });
    NodeRef::from(color).sub(distance_effect.pow(0.3).mul(0.1))
}

/// `helper3D.material.outputNode`.
pub fn output_3d() -> NodeRef {
    data_output(attribute("uvw", Type::Vec3).z())
}

/// `helperArray.material.outputNode`.
pub fn output_array() -> NodeRef {
    data_output(attribute("uvw", Type::Vec3).z().div(f64::from(SIZE.2)))
}

fn data_output(slice: NodeRef) -> NodeRef {
    let r = || diffuse_color().x();
    vec4_join(vec![
        vec3_join(vec![r().mul(slice.mul(r()))]),
        r().mul(diffuse_color().w()),
    ])
}

/// `fbo3DHelper.material.outputNode`, and `fboArrayHelper`'s.
pub fn output_fbo() -> NodeRef {
    let r = || diffuse_color().x();
    vec4_join(vec![vec3_join(vec![r()]), r()])
}

/// `materialQuad.outputNode`: slice `z` of the scan.
pub fn output_quad(map: &Texture, z: NodeRef) -> NodeRef {
    vec4_join(vec![texture_layer(map, z).rgb(), float(1.0)])
}

/// `new TextureHelper( map, 10, 10, depth )` with its material's `outputNode`.
fn add_helper(view: &View, helper: TextureHelper, output: NodeRef) {
    helper
        .node
        .borrow_mut()
        .payload
        .material_mut()
        .expect("a TextureHelper is a mesh")
        .output_node = Some(output);
    view.scene.add(&helper.node);
}

pub struct App {
    pub renderer: Renderer,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub views: [View; 4],
    pub fbo_array: RenderTarget,
    pub fbo_3d: RenderTarget,
    quad_mesh: QuadMesh,
    u_z_coord: SettableValue,
    /// `let j`: the next slice to copy.
    j: u32,
    /// When the `setInterval()` fires next, on [`now_ms`]'s clock.
    next_loop_ms: f64,
    width: f64,
    height: f64,
}

pub fn init() -> App {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.auto_clear = false;

    // Create views after renderer initialization
    let views = [
        View::new("Texture View / Data Array", 0.0, 0.0, 0.5, 0.5),
        View::new("Texture View / 3D Data", 0.5, 0.0, 0.5, 0.5),
        View::new("Texture View / Array Render Target", 0.0, 0.5, 0.5, 0.5),
        View::new("Texture View / 3D Render Target", 0.5, 0.5, 0.5, 0.5),
    ];

    // Set up perspective camera
    let aspect = (INNER_WIDTH * 0.5) / (INNER_HEIGHT * 0.5);
    let mut camera = PerspectiveCamera::new(50.0, aspect, 0.1, 100.0);
    camera.node.borrow_mut().position.set(-7.0, 0.0, 10.0);
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    let mut controls = OrbitControls::new(&mut camera);
    controls.min_distance = 1.0;
    controls.max_distance = 20.0;
    controls.min_azimuth_angle = -PI / 3.0;
    controls.max_azimuth_angle = PI / 3.0;
    controls.min_polar_angle = PI / 4.0;
    controls.max_polar_angle = PI / 1.25;
    controls.enable_damping = true;

    let data = FileLoader::new()
        .load(three_rs::testing::three_js_dir().join("examples/textures/3d/head256x256x109.zip"))
        .unwrap();
    let mut zip = unzip_sync(&data).unwrap();
    let array = zip.remove("head256x256x109").unwrap();

    let (width, height, slices) = SIZE;
    // `format = THREE.RedFormat`.
    let format = wgpu::TextureFormat::R8Unorm;

    let map_3d = Data3DTexture::new(array.clone(), width, height, slices, format);
    map_3d.set_min_filter(MinFilter::Linear);
    map_3d.set_mag_filter(TextureFilter::Linear);

    let depth = f64::from(slices) / 20.0;

    // 3D
    let helper_3d = TextureHelper::new(&map_3d, 10.0, 10.0, depth);
    add_helper(&views[1], helper_3d, output_3d());

    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    // The page gives no `magFilter`, and a `Data3DTexture`'s is nearest.
    options.mag_filter = TextureFilter::Nearest;
    let fbo_3d = RenderTarget::new_3d(width, height, slices, options).unwrap();

    let fbo_3d_helper = TextureHelper::new(&fbo_3d.texture_3d().unwrap(), 10.0, 10.0, depth);
    add_helper(&views[3], fbo_3d_helper, output_fbo());

    // 2D Array
    let map_array = Texture::data_array(width, height, slices, format, array);
    map_array.set_min_filter(MinFilter::Linear);
    map_array.set_mag_filter(TextureFilter::Linear);

    let helper_array = TextureHelper::new(&map_array, 10.0, 10.0, depth);
    add_helper(&views[0], helper_array, output_array());

    // Setup render targets
    let mut material_quad = MeshBasicNodeMaterial::new();
    let (z_coord, u_z_coord) = uniform_settable(Type::F32, vec![0.0]);
    material_quad.depth_test = false;
    material_quad.output_node = Some(output_quad(&map_array, z_coord));

    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    let fbo_array = RenderTarget::new_with_options(width, height, options).unwrap();
    fbo_array.set_depth(slices);

    let fbo_array_helper = TextureHelper::new(&fbo_array.texture(), 10.0, 10.0, depth);
    add_helper(&views[2], fbo_array_helper, output_fbo());

    let quad_mesh = QuadMesh::new(material_quad);

    // In WebGPU we need to clear all the layers of the 3D render target before
    // rendering to it
    let mut material_clear = MeshBasicNodeMaterial::new();
    material_clear.output_node = Some(vec4(0.0, 0.0, 0.0, 0.0));
    let clear_quad_mesh = QuadMesh::new(material_clear);
    for i in 0..slices {
        renderer.set_render_target_layer(Some(fbo_3d.clone()), i);
        renderer.render_quad(&clear_quad_mesh);
    }
    renderer.set_render_target(None);

    let mut app = App {
        renderer,
        camera,
        controls,
        views,
        fbo_array,
        fbo_3d,
        quad_mesh,
        u_z_coord,
        j: 0,
        next_loop_ms: now_ms() + 50.0,
        width: INNER_WIDTH,
        height: INNER_HEIGHT,
    };
    write_slice(&mut app);
    app
}

/// The page's `loop()`: slice `j` of the scan into both targets.
pub fn write_slice(app: &mut App) {
    // The page sets the renderer's viewport and scissor to the target's size
    // here. Neither applies to a render target, and `animate()` sets both
    // again before it draws to the canvas.
    app.renderer.set_scissor_test(false);

    app.u_z_coord.set(vec![f64::from(app.j)]);

    for target in [&app.fbo_array, &app.fbo_3d] {
        app.renderer
            .set_render_target_layer(Some(target.clone()), app.j);
        app.renderer.clear(true, true);
        app.renderer.render_quad(&app.quad_mesh);
    }

    app.renderer.set_render_target(None);

    app.j = (app.j + 1) % SIZE.2;
}

/// The page's `animate()`, after the `setInterval( loop, 50 )` that fired
/// since the last frame.
pub fn animate(app: &mut App) {
    if now_ms() >= app.next_loop_ms {
        write_slice(app);
        app.next_loop_ms = now_ms() + 50.0;
    }

    app.controls.update(&mut app.camera, None);

    for view in &app.views {
        let left = (view.left * app.width).floor();
        let bottom = ((1.0 - view.top - view.height) * app.height).floor();
        let width = (view.width * app.width).floor();
        let height = (view.height * app.height).floor();

        app.renderer.set_viewport(left, bottom, width, height);
        app.renderer.set_scissor(left, bottom, width, height);
        app.renderer.set_scissor_test(true);

        app.renderer.clear(true, true);
        app.renderer.render(&view.scene, &mut app.camera);
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.width = width;
    app.height = height;
    app.renderer.set_size(width, height);

    // `View.updateSize()`: every view is half the window each way.
    app.camera.aspect = (width * 0.5) / (height * 0.5);
    app.camera.update_projection_matrix();
    app.controls.set_element_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

/// `webgpu_rendertarget_2d-array_3d [out.png] [slices]`: `slices` is how many
/// slices the targets hold when the frame is taken, 1 unless given.
fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/webgpu_rendertarget_2d-array_3d.png".to_string());
    let slices: u32 = args.next().map_or(1, |n| n.parse().unwrap());
    for _ in 1..slices {
        write_slice(&mut app);
    }
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
