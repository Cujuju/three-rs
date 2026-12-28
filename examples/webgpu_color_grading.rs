//! Port of `three.js/examples/webgpu_color_grading.html`, calling the
//! three-rs API the way the page calls three.js.
//!
//! Five spheres and a chart of gradients, graded by a table the Inspector's
//! Color Grading extension makes: the preset `Cinematic Teal & Orange`,
//! exported to `.cube` text, parsed back by [`LutCubeLoader`] as floats, and
//! applied by `lut3D()` after ACES tone mapping and the sRGB transfer.
//!
//! The page has a selector for the preset and one for the view. Here they are
//! [`load_preset`] and [`set_mode`].
//!
//! Divergence: the chart is a 2D canvas upstream. Its three rows are written
//! as pixels, each the colour the canvas stores for the page's `fillStyle`.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::inspector::color_grading::{export_cube_format, lut_preset, ColorGrading};
use three_rs::loaders::LutCubeLoader;
use three_rs::materials::render_output;
use three_rs::math::ColorSpace;
use three_rs::nodes::display::lut_3d;
use three_rs::nodes::tsl::{float, texture_3d_sampled};
use three_rs::textures::{Data3DTexture, Texture, TextureType};
use three_rs::{
    pass, plane_geometry, sphere_geometry, Color, DirectionalLight, HemisphereLight, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, PassNode, PerspectiveCamera, RenderPipeline,
    Renderer, RendererParameters, Scene, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `View` selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The scene, ungraded.
    Original,
    /// Through the exported `.cube` table.
    Cube,
    /// Through the extension's own table, on the pipeline directly.
    Live,
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub scene_pass: PassNode,
    pub render_pipeline: RenderPipeline,
    pub grading: ColorGrading,
    /// `exportedLUT.texture3D`.
    pub exported_lut: Option<Data3DTexture>,
    pub mode: Mode,
}

/// `chart`: grey, then `hsl( h, 80%, 50% )`, then `hsl( h, 45%, 65% )`, 64
/// rows of each, left to right.
fn chart_texture() -> Texture {
    const WIDTH: u32 = 512;

    let byte = |value: f64| (value * 255.0).round() as u8;
    let hsl = |x: u32, s: f64, l: f64| {
        let mut color = Color::default();
        // In the working space, so that no transfer function is applied.
        color.set_hsl(
            f64::from(x) / f64::from(WIDTH),
            s,
            l,
            ColorSpace::LinearSrgb,
        );
        [byte(color.r), byte(color.g), byte(color.b), 255]
    };

    let mut pixels = Vec::with_capacity((WIDTH * 192 * 4) as usize);
    for y in 0..192 {
        for x in 0..WIDTH {
            pixels.extend(match y / 64 {
                0 => {
                    let level = byte(f64::from(x) / f64::from(WIDTH - 1));
                    [level, level, level, 255]
                }
                1 => hsl(x, 0.8, 0.5),
                _ => hsl(x, 0.45, 0.65),
            });
        }
    }

    let texture = Texture::new(WIDTH, 192, Some(pixels));
    texture.set_color_space(ColorSpace::Srgb);
    texture
}

fn set_base_pipeline(app: &mut App) {
    app.render_pipeline.output_node = Some(app.scene_pass.node());
    app.render_pipeline.output_color_transform = true;
}

/// The page's `setMode()`.
pub fn set_mode(app: &mut App, mode: Mode) {
    // Remove Live Preview before applying the exported LUT.
    if app.grading.scene_grading_enabled() {
        app.grading
            .toggle_scene_grading(false, &mut app.renderer, &mut app.render_pipeline);
    }
    set_base_pipeline(app);
    app.mode = mode;
    let (tone_mapping, exposure) = app.grading.renderer_settings();
    app.renderer.tone_mapping = tone_mapping;
    app.renderer.tone_mapping_exposure = exposure;

    match mode {
        Mode::Original => {}
        Mode::Live => {
            app.grading
                .toggle_scene_grading(true, &mut app.renderer, &mut app.render_pipeline);
        }
        Mode::Cube => {
            let size = app.grading.lut_size;
            let cube = export_cube_format(
                &app.grading.generate_3d_lut_data(size),
                size,
                "LUT 3D Generator",
            );
            let exported_lut = LutCubeLoader::new()
                .set_type(TextureType::Float)
                .and_then(|loader| loader.parse(&cube))
                .expect("the exported table");

            // Exported LUTs operate on display colors, after tone mapping.
            app.render_pipeline.output_node = Some(
                lut_3d(
                    render_output(app.scene_pass.node(), tone_mapping),
                    &texture_3d_sampled(&exported_lut.texture_3d),
                    f64::from(exported_lut.size),
                    float(1.0),
                )
                .node(),
            );
            app.render_pipeline.output_color_transform = false;
            // The previous table goes with its last handle.
            app.exported_lut = Some(exported_lut.texture_3d);
        }
    }
}

/// The page's `loadPreset()`, with a key of `LUT_PRESETS`.
pub fn load_preset(app: &mut App, preset: &str) {
    app.grading.load(&lut_preset(preset).expect("a preset"));
    set_mode(app, app.mode);
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x404040));
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 1.6, 12.0);
    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 1.6, 0.0);
    controls.update(&mut camera, None);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xffffff),
        Color::from_hex(0x303030),
        2.0,
    ));
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 4.0);
    light.borrow_mut().position.set(-3.0, 6.0, 5.0);
    scene.add(&light);

    let geometry = Rc::new(sphere_geometry(0.5, 32, 24));
    for (index, color) in [0xe4523d, 0x3fbd80, 0x367de0, 0xf0c44a, 0xc368cb]
        .into_iter()
        .enumerate()
    {
        let index = index as f64;
        let sphere = Mesh::new(
            geometry.clone(),
            MeshStandardNodeMaterial::standard(Color::from_hex(color), index / 6.0 + 0.15, 0.0),
        );
        sphere
            .borrow_mut()
            .position
            .set((index - 2.0) * 1.45, 0.65, 0.0);
        scene.add(&sphere);
    }

    // Unlit gradients make changes to brightness and color easier to compare.
    let mut chart_material = MeshBasicNodeMaterial::new();
    chart_material.map = Some(chart_texture());
    let chart_mesh = Mesh::new(Rc::new(plane_geometry(6.8, 2.55, 1, 1)), chart_material);
    chart_mesh.borrow_mut().position.set(0.0, 2.6, -1.7);
    scene.add(&chart_mesh);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());

    let grading = ColorGrading::new(&renderer);
    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        scene_pass,
        render_pipeline: RenderPipeline::new(),
        grading,
        exported_lut: None,
        mode: Mode::Original,
    };
    // The page draws one frame here, ungraded, before its panel exists.
    load_preset(&mut app, "Cinematic Teal & Orange");
    set_mode(&mut app, Mode::Cube);
    app
}

/// The page's animation loop: `pipeline.render()`, after what the renderer's
/// loop has the Inspector do, `grading.update()`.
pub fn animate(app: &mut App) {
    app.grading
        .update(&mut app.renderer, &mut app.render_pipeline);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `resize` listener.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once; see `webgpu_postprocessing_ca`.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_color_grading.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
