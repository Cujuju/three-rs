//! Port of `three.js/examples/webgpu_shadow_contact.html`, calling the
//! three-rs API the way the page calls three.js.
//!
//! A contact shadow with no light in the scene. An orthographic camera under
//! the meshes looks up and draws how near each is to the floor into the alpha
//! of a 512² target, with `scene.overrideMaterial`. `gaussianBlur()` softens
//! it, and a plane shows it.
//!
//! The settings are fields of [`App`], where the page has a panel for them.
//!
//! Divergence: the page puts `shadowCamera` in `shadowGroup`. An
//! [`OrthographicCamera`] here has no parent, so it is given the group's
//! height itself; the group has no rotation or scale.

use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::icosahedron_geometry;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{depth, float, uniform_settable, vec3};
use three_rs::nodes::Type;
use three_rs::objects::Background;
use three_rs::{
    box_geometry, plane_geometry, torus_knot_geometry, CameraHelper, Color, Group, Mesh,
    MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, PerspectiveCamera, RenderTarget,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

const PLANE_WIDTH: f64 = 2.5;
const PLANE_HEIGHT: f64 = 2.5;
const CAMERA_HEIGHT: f64 = 0.3;
/// `uPlaneY`.
const PLANE_Y: f64 = -0.3;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub meshes: Vec<ObjectRef>,
    pub shadow_camera: OrthographicCamera,
    pub render_target: RenderTarget,
    pub depth_material: MeshBasicNodeMaterial,
    pub blurred_shadow: GaussianBlurNode,
    /// Not in the scene until "showWireframe" adds it.
    pub camera_helper: CameraHelper,
    pub u_blur: SettableValue,
    pub u_darkness: SettableValue,
    pub u_shadow_opacity: SettableValue,
    pub u_plane_opacity: SettableValue,
    pub u_plane_color: SettableValue,
}

pub fn init() -> App {
    let (blur, u_blur) = uniform_settable(Type::F32, vec![3.5]);
    let (darkness, u_darkness) = uniform_settable(Type::F32, vec![1.0]);
    let (shadow_opacity, u_shadow_opacity) = uniform_settable(Type::F32, vec![1.0]);
    let (plane_opacity, u_plane_opacity) = uniform_settable(Type::F32, vec![1.0]);
    let (plane_color, u_plane_color) = uniform_settable(Type::Vec3, vec![1.0; 3]);

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.5, 1.0, 2.0);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0xffffff)));

    let geometries = [
        box_geometry(0.4, 0.4, 0.4, 1, 1, 1),
        icosahedron_geometry(0.3, 0),
        torus_knot_geometry(0.4, 0.05, 256, 24, 1.0, 3.0),
    ];

    let material = MeshBasicNodeMaterial::normal();

    let mut meshes = Vec::new();
    let l = geometries.len() as f64;
    for (i, geometry) in geometries.into_iter().enumerate() {
        let angle = (i as f64 / l) * PI * 2.0;
        let mesh = Mesh::new(Rc::new(geometry), material.clone());
        mesh.borrow_mut()
            .position
            .set(angle.cos() / 2.0, 0.1, angle.sin() / 2.0);
        scene.add(&mesh);
        meshes.push(mesh);
    }

    let shadow_group = Group::new();
    shadow_group.borrow_mut().position.y = PLANE_Y;
    scene.add(&shadow_group);

    let render_target = RenderTarget::new(512, 512);

    let mut plane = plane_geometry(PLANE_WIDTH, PLANE_HEIGHT, 1, 1);
    plane.rotate_x(FRAC_PI_2);
    let plane_geometry = Rc::new(plane);

    let mut depth_material = MeshBasicNodeMaterial::new();
    let alpha_depth = float(1.0).sub(depth()).mul(darkness);
    depth_material.color_node = Some(vec3(0.0, 0.0, 0.0));
    depth_material.opacity_node = Some(alpha_depth);
    depth_material.depth_test = false;
    depth_material.depth_write = false;

    let mut shadow_plane_material = MeshBasicNodeMaterial::new();
    shadow_plane_material.transparent = true;
    shadow_plane_material.depth_write = false;

    let blurred_shadow = gaussian_blur(
        &render_target.texture(),
        Some(blur),
        4,
        GaussianBlurOptions::default(),
    );
    shadow_plane_material.color_node = Some(vec3(0.0, 0.0, 0.0));
    shadow_plane_material.opacity_node = Some(blurred_shadow.node().w().mul(shadow_opacity));

    let plane = Mesh::new(plane_geometry.clone(), shadow_plane_material);
    {
        let mut plane = plane.borrow_mut();
        plane.render_order = 1.0;
        plane.scale.y = -1.0;
        plane.scale.z = -1.0;
    }
    shadow_group.add(&plane);

    let mut fill_plane_material = MeshBasicNodeMaterial::new();
    fill_plane_material.transparent = true;
    fill_plane_material.depth_write = false;
    fill_plane_material.color_node = Some(plane_color);
    fill_plane_material.opacity_node = Some(plane_opacity);
    let fill_plane = Mesh::new(plane_geometry, fill_plane_material);
    fill_plane.borrow_mut().set_rotation(PI, 0.0, 0.0);
    shadow_group.add(&fill_plane);

    let mut shadow_camera = OrthographicCamera::new(
        -PLANE_WIDTH / 2.0,
        PLANE_WIDTH / 2.0,
        PLANE_HEIGHT / 2.0,
        -PLANE_HEIGHT / 2.0,
        0.0,
        CAMERA_HEIGHT,
    );
    shadow_camera.object.set_rotation(FRAC_PI_2, 0.0, 0.0);
    shadow_camera.object.position.y = PLANE_Y;
    shadow_camera.update_matrix_world();

    // Its matrix is the camera's `matrixWorld`, which never changes here.
    let camera_helper = CameraHelper::new(&shadow_camera);
    camera_helper.node.borrow_mut().matrix = shadow_camera.object.matrix_world;

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        controls,
        meshes,
        shadow_camera,
        render_target,
        depth_material,
        blurred_shadow,
        camera_helper,
        u_blur,
        u_darkness,
        u_shadow_opacity,
        u_plane_opacity,
        u_plane_color,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for m in &app.meshes {
        let mut m = m.borrow_mut();
        let r = m.rotation;
        m.set_rotation(r.x + 0.01, r.y + 0.02, r.z);
    }
    render(app);
}

/// `animate()` after its rotations.
pub fn render(app: &mut App) {
    let renderer = &mut app.renderer;

    let initial_background = app.scene.background.take();

    let prev_helper_visible = app.camera_helper.node.borrow().visible;
    app.camera_helper.node.borrow_mut().visible = false;
    // The same material goes in every frame and comes out again: a clone would
    // be a new material, and build its programs again.
    let prev_override = app
        .scene
        .override_material
        .replace(std::mem::take(&mut app.depth_material));
    let initial_auto_clear = renderer.auto_clear;
    renderer.auto_clear = true;
    let (clear_color, initial_clear_alpha) = (renderer.clear_color(), renderer.clear_alpha());
    renderer.set_clear_color(clear_color, 0.0);

    renderer.set_render_target(Some(app.render_target.clone()));
    renderer.clear(true, true);
    renderer.render(&app.scene, &mut app.shadow_camera);

    app.depth_material = std::mem::replace(&mut app.scene.override_material, prev_override)
        .expect("the override material set above");
    renderer.set_render_target(None);
    renderer.auto_clear = initial_auto_clear;
    renderer.set_clear_color(clear_color, initial_clear_alpha);
    app.scene.background = initial_background;
    app.camera_helper.node.borrow_mut().visible = prev_helper_visible;

    // `GaussianBlurNode.updateBefore()`, which the render below calls in three.
    app.blurred_shadow.render(renderer);
    renderer.render(&app.scene, &mut app.camera);
}

/// The page's `resize` listener.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_shadow_contact.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
