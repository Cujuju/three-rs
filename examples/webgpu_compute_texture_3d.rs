//! Port of `three.js/examples/webgpu_compute_texture_3d.html` at r188,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A kernel fills a 200³ `Storage3DTexture` with MaterialX noise that drifts
//! with `time`, every frame, and a box of raymarched cloud samples it. 200³
//! invocations are more workgroups than one dimension may hold, so the
//! dispatch is `[ 65535, 2, 1 ]` and `instanceIndex` counts through both.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::raymarching::raymarching_box;
use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::nodes::materialx::mx_noise_vec3;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, break_loop, float, if_then, instance_index, smoothstep, storage_texture_3d, texture_3d,
    texture_store, time, to_const, to_var, uint, uniform_settable, uniform_value, vec3_join, vec3s,
    vec4, vec4_join, Texture3DNode,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    box_geometry, Color, ColorSpace, Data3DTexture, Mesh, MeshBasicNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const size = 200;`
pub const SIZE: u32 = 200;

/// The page's canvas: 1 x 32, filled with a vertical gradient through three
/// stops at 0, 0.5 and 1. A 2D canvas interpolates the stops in sRGB, at the
/// centre of each pixel.
fn sky_texture() -> Texture {
    // `#014a84`, `#0561a0`, `#437ab6`
    let stops = [[1.0, 74.0, 132.0], [5.0, 97.0, 160.0], [67.0, 122.0, 182.0]];
    let mut pixels = Vec::with_capacity(32 * 4);
    for row in 0..32 {
        let span = row / 16;
        let t = (f64::from(row as u32 % 16) + 0.5) / 16.0;
        for (a, b) in stops[span].into_iter().zip(stops[span + 1]) {
            let value: f64 = a + (b - a) * t;
            pixels.push(value.round() as u8);
        }
        pixels.push(255);
    }
    let texture = Texture::new(1, 32, Some(pixels));
    texture.set_color_space(ColorSpace::Srgb);
    texture
}

/// `computeCloud( { storageTexture } ).compute( size * size * size )`.
///
/// A function of its own so `tests/nodes_texture_wgsl.rs` builds exactly what
/// the example runs. The unnamed `to_const`s are the temporaries three
/// promotes to a `let` because they are read more than once.
pub fn compute_cloud(texture: &Data3DTexture) -> ComputeFlow {
    let size = f64::from(SIZE);

    let scale = float(0.05);
    let id = instance_index();

    let x = to_const(None, id.modulo(uint(SIZE)));
    let y = to_const(None, id.div(uint(SIZE)).modulo(uint(SIZE)));
    let z = to_const(None, id.div(uint(SIZE * SIZE)));

    let coord3d = to_const(None, vec3_join(vec![x.clone(), y.clone(), z.clone()]));
    let centered = coord3d.sub(size / 2.0).div(size);
    let d = to_const(None, float(1.0).sub(centered.length()));

    let noise_coord = coord3d.mul(scale.div(1.5)).add(time());

    let noise = to_const(Some("noise"), mx_noise_vec3(noise_coord, 1.0, 0.0));

    let data = to_const(Some("data"), noise.mul(&d).mul(&d));

    let store = texture_store(
        &storage_texture_3d(texture),
        vec3_join(vec![x, y, z]),
        vec4_join(vec![data.x().to(Type::Vec3), float(1.0)]),
    );

    let mut kernel = ComputeFlow::new(vec![store], (SIZE * SIZE * SIZE) as usize);
    kernel.name = Some("Cloud / Generate".into());
    kernel
}

/// `transparentRaymarchingTexture( { texture, range, threshold, opacity,
/// steps } )`: the page's `Fn()`, which has no layout, so three inlines it
/// into the fragment flow. Returns the statements and `finalColor`.
fn transparent_raymarching_texture(
    texture: &Texture3DNode,
    range: &NodeRef,
    threshold: &NodeRef,
    opacity: &NodeRef,
    steps: &NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    let final_color = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));

    let mut statements = vec![final_color.clone()];

    statements.extend(raymarching_box(steps, |position_ray, _step_size| {
        let map_value = to_var(None, texture.sample(position_ray.add(0.5)).x());

        let shaped = smoothstep(threshold.sub(range), threshold.add(range), &map_value);

        // Neither shading tap has the density tap's 0.5, so on most of the
        // box they read the clamped border.
        let shading = texture
            .sample(position_ray.add(vec3s(-0.01)))
            .x()
            .sub(texture.sample(position_ray.add(vec3s(0.01))).x());

        let col = shading
            .mul(4.0)
            .add(position_ray.x().add(position_ray.y()).mul(0.5))
            .add(0.3);

        let weight = || final_color.a().one_minus().mul(&map_value);

        vec![
            map_value.clone(),
            map_value.assign(shaped.mul(opacity)),
            final_color.rgb().add_assign(weight().mul(col)),
            final_color.a().add_assign(weight()),
            if_then(final_color.a().greater_than_equal(0.95), vec![break_loop()]),
        ]
    }));

    (statements, final_color)
}

/// The page's uniforms, which its GUI writes.
pub struct Settings {
    pub threshold: SettableValue,
    pub opacity: SettableValue,
    pub range: SettableValue,
    pub steps: SettableValue,
}

/// The page's `NodeMaterial`. The port's basic material stands in for the
/// plain one: with a `colorNode`, no maps and no lights the two build the same
/// fragment, as on `webgpu_volume_perlin`.
pub fn material(texture: &Data3DTexture) -> (MeshBasicNodeMaterial, Settings) {
    let base = Color::from_hex(0x798aa0);
    let base_color = uniform_value(Type::Vec3, vec![base.r, base.g, base.b]);
    let (range, range_value) = uniform_settable(Type::F32, vec![0.1]);
    let (threshold, threshold_value) = uniform_settable(Type::F32, vec![0.08]);
    let (opacity, opacity_value) = uniform_settable(Type::F32, vec![0.08]);
    let (steps, steps_value) = uniform_settable(Type::F32, vec![100.0]);

    // `texture3D( storageTexture, null, 0 )`
    let (statements, cloud3d) = transparent_raymarching_texture(
        &texture_3d(texture, float(0.0)),
        &range,
        &threshold,
        &opacity,
        &steps,
    );

    // `cloud3d.setRGB( cloud3d.rgb.add( baseColor ) )`
    let final_cloud = vec4_join(vec![cloud3d.rgb().add(base_color), cloud3d.a()]);

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(block(statements, final_cloud));
    material.side = Side::Back;
    material.transparent = true;
    material.name = "transparentRaymarchingMaterial";

    let settings = Settings {
        threshold: threshold_value,
        opacity: opacity_value,
        range: range_value,
        steps: steps_value,
    };
    (material, settings)
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub mesh: ObjectRef,
    pub storage_texture: Data3DTexture,
    pub compute_node: ComputeFlow,
    pub settings: Settings,
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 1.0, 1.5);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    // Sky

    let mut sky_material = MeshBasicNodeMaterial::new();
    sky_material.map = Some(sky_texture());
    sky_material.side = Side::Back;
    let sky = Mesh::new(Rc::new(sphere_geometry(10.0, 32, 16)), sky_material);
    scene.add(&sky);

    // Texture. `Storage3DTexture` filters linearly and has one mip.

    let storage_texture = Data3DTexture::storage(SIZE, SIZE, SIZE);

    let compute_node = compute_cloud(&storage_texture);

    // Shader and material

    let (material, settings) = material(&storage_texture);

    let mesh = Mesh::new(Rc::new(box_geometry(10.0, 10.0, 10.0, 1, 1, 1)), material);
    scene.add(&mesh);

    mesh.borrow_mut()
        .set_rotation(0.0, std::f64::consts::PI / 2.0, 0.0);

    //

    renderer.compute(&compute_node).unwrap();

    App {
        renderer,
        scene,
        camera,
        controls,
        mesh,
        storage_texture,
        compute_node,
        settings,
    }
}

/// The page's `animate()`. Three's animation loop updates the frame before it
/// calls this, so the kernel, which runs before the render, already reads
/// this frame's `time`.
pub fn animate(app: &mut App) {
    app.renderer.update_frame(None);

    app.renderer.compute(&app.compute_node).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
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
        .unwrap_or_else(|| "target/webgpu_compute_texture_3d.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
