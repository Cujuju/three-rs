//! Port of `three.js/examples/webgpu_hdr.html`, calling the three-rs API in
//! the same order the page's module script does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws nothing from
//! `Math.random()` and reads no clock.
//!
//! # What this page is
//!
//! A soft additive brush over a white background, accumulated by
//! `afterImage()` and presented through a half-float canvas in extended sRGB.
//! White is already the brightest a standard-range display shows, so
//! everything the page draws is above 1 and only an HDR display shows it:
//! three's canvas context is configured with `toneMapping: { mode: 'extended'
//! }`, which is what [`RendererParameters::output_type`] of
//! [`TextureType::HalfFloat`] asks for. The canvas here is an offscreen
//! `rgba16float` texture holding the same values;
//! [`Renderer::read_canvas_pixels_rgba16f`] reads them, and
//! [`Renderer::read_canvas_pixels`] clamps them as an SDR screenshot does.
//!
//! The mesh starts at the world origin, which this page's camera puts at the
//! bottom-left corner of the canvas, and follows the pointer:
//! [`pointer_move`] is the page's `onPointerMove()`.
//!
//! `updateHDRWarning()` shows a DOM notice when the display is not HDR. It is
//! not in the canvas and is not ported, and neither is the inspector's panel;
//! the uniforms it edits are the [`App`]'s handles.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::plane_geometry;
use three_rs::materials::{Blending, MeshBasicNodeMaterial};
use three_rs::math::ColorSpace;
use three_rs::nodes::display::{after_image, AfterImageNode};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{float, uniform_settable, uv};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::TextureType;
use three_rs::{
    pass, Color, Mesh, ObjectRef, OrthographicCamera, PassNode, PerspectiveCamera, RenderPipeline,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    /// Shared with `brush_pass`, which renders it from `updateBefore()`.
    pub brush_scene: Rc<RefCell<Scene>>,
    /// Shared with `brush_pass`.
    pub camera: Rc<RefCell<OrthographicCamera>>,
    pub brush_mesh: ObjectRef,
    pub brush_pass: PassNode,
    pub after_image_pass: AfterImageNode,
    /// `params.intensity`.
    pub intensity: SettableValue,
    /// `params.hardness`.
    pub hardness: SettableValue,
    /// `params.radius`.
    pub radius: SettableValue,
    /// `params.afterImageDecay`.
    pub after_image_decay: SettableValue,
    pub render_pipeline: RenderPipeline,
}

/// The page's `brushMat`: a disc of `intensity * a`, where `a` falls from 1 at
/// the centre to 0 at `radius`, faster the higher `hardness`.
pub fn brush_material(
    u_color: NodeRef,
    u_hard: NodeRef,
    u_radius: NodeRef,
) -> MeshBasicNodeMaterial {
    let mut brush_mat = MeshBasicNodeMaterial::new();
    brush_mat.transparent = true;
    brush_mat.depth_test = false;
    brush_mat.depth_write = false;
    // Additive, to build HDR energy.
    brush_mat.blending = Blending::Additive;

    // Radial falloff in TSL
    let d = uv().sub(float(0.5)).length();
    let t = d.div(u_radius);
    let a = t
        .clamp(float(0.0), float(1.0))
        .one_minus()
        .pow(u_hard.mul(float(8.0)).add(float(1.0)));

    brush_mat.color_node = Some(u_color.mul(a.clone()));
    // Premultiplied style with additive blending.
    brush_mat.opacity_node = Some(a);

    brush_mat
}

pub fn init() -> App {
    // `uniform( value, 'float' ).setName( name )`.
    let (u_color, intensity) = uniform_settable(Type::F32, vec![4.0]);
    let u_color = u_color.set_name("intensity");
    let (u_hard, hardness) = uniform_settable(Type::F32, vec![0.4]);
    let u_hard = u_hard.set_name("hardness");
    let (u_radius, radius) = uniform_settable(Type::F32, vec![0.5]);
    let u_radius = u_radius.set_name("radius");
    let (decay, after_image_decay) = uniform_settable(Type::F32, vec![0.985]);
    let decay = decay.set_name("afterImageDecay");

    // Renderer (HalfFloat output + Extended sRGB)
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    parameters.output_type = Some(TextureType::HalfFloat);
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_output_color_space(ColorSpace::ExtendedSrgb);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut camera = OrthographicCamera::new(0.0, INNER_WIDTH, INNER_HEIGHT, 0.0, 1.0, 2.0);
    camera.object.position.z = 1.0;

    // Brush scene (rendered into drawTarget)
    let mut brush_scene = Scene::new();
    brush_scene.set_background(Color::from_hex(0xffffff));

    let brush_mat = brush_material(u_color, u_hard, u_radius);

    let brush_mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), brush_mat);
    // ~300px default brush size
    brush_mesh.borrow_mut().scale.set(300.0, 300.0, 1.0);
    brush_scene.add(&brush_mesh);

    let brush_scene = Rc::new(RefCell::new(brush_scene));
    let camera = Rc::new(RefCell::new(camera));

    // `pass( brushScene, camera, { type: HalfFloatType } )`: a pass' target is
    // half float already. `renderTarget.texture.colorSpace =
    // ExtendedSRGBColorSpace` has nothing to set here: a render target's
    // texture is sampled without a decode in both renderers.
    let brush_pass = pass(brush_scene.clone(), camera.clone());
    let after_image_pass = after_image(&brush_pass.texture(), decay);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(after_image_pass.node());

    App {
        renderer,
        brush_scene,
        camera,
        brush_mesh,
        brush_pass,
        after_image_pass,
        intensity,
        hardness,
        radius,
        after_image_decay,
        render_pipeline,
    }
}

/// The page's `onPointerMove()`, for a pointer at `( x, y )` of the canvas,
/// top-left origin.
pub fn pointer_move(app: &mut App, x: f64, y: f64) {
    let (_, height) = app.renderer.size();
    // The camera has its origin at the bottom left.
    app.brush_mesh.borrow_mut().position.set(x, height - y, 0.0);
}

/// The page's animation loop: `renderPipeline.render()`. `AfterImageNode` is
/// fired by hand, as `webgpu_postprocessing_afterimage` explains.
pub fn animate(app: &mut App) {
    app.after_image_pass.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    let mut camera = app.camera.borrow_mut();
    camera.right = width;
    camera.top = height;
    camera.update_projection_matrix();
}

/// The example's controls, for a host that has a pointer. `None` here: the
/// page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once. `None` here: the page creates none.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_hdr.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
