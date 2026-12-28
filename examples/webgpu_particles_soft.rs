//! Port of `three.js/examples/webgpu_particles_soft.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a pixel ratio of 1, and
//! `performance.now()` is pinned, so `time` is 0 on the graded frame.
//!
//! The page adds the statue from its `PLYLoader` callback, after everything
//! `init()` adds. The port loads synchronously, so [`init`] does that part
//! last: `range()` hashes the smoke's `Object3D.id`, and the statue's must
//! come after it.
//!
//! `new Inspector()` is not ported: its three settings are hidden by
//! `clean-page.js` and stay at the values the page starts with.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::PlyLoader;
use three_rs::nodes::tsl::{
    float, mix, mod_float, position_local, range, rotate_uv, soft_particles, texture_uv, time,
    uniform_value, uv, vec3, SoftParticlesOptions,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Texture;
use three_rs::{
    plane_geometry, AmbientLight, Color, ColorSpace, FogExp2, Mesh, MeshBasicNodeMaterial,
    PerspectiveCamera, Renderer, RendererParameters, Scene, SpotLight, Sprite, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `smoke.count = 50;`
pub const SMOKE_COUNT: usize = 50;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `color( hex )` — a linear-sRGB `vec3` constant.
fn color(hex: u32) -> NodeRef {
    let c = Color::from_hex(hex);
    vec3(c.r, c.g, c.b)
}

/// The page's `SpriteNodeMaterial`, from `const lifeRange = range( 0.1, 1 );`
/// down to `smokeMaterial.depthWrite = false`. Split out so
/// `tests/nodes_display_wgsl.rs` builds the graph the frame draws without a
/// GPU.
pub fn smoke_material(map: &Texture) -> MeshBasicNodeMaterial {
    // simple smoke particle system

    let life_range = range(0.1, 1.0);
    let offset_range = range(Vector3::new(-2.0, 0.0, -2.0), Vector3::new(2.0, 7.0, 2.0));

    let speed = float(0.2);
    let scaled_time = time().add(20.0).mul(speed);

    let life_time = mod_float(scaled_time.mul(life_range.clone()), 1.0);
    let scale_range = range(6.0, 8.0);
    let rotate_range = range(0.1, 2.0);

    let life = life_time.div(life_range);

    let texture_node = texture_uv(map, rotate_uv(uv(), scaled_time.mul(rotate_range)));

    let fade = life.smoothstep(0.0, 0.3).mul(life.smoothstep(1.0, 0.7));

    // soft particles

    let soft_enabled = uniform_value(Type::F32, vec![1.0]); // 0 = hard particles, 1 = soft particles
    let soft_distance = uniform_value(Type::F32, vec![1.0]); // world-space fade distance
    let soft_contrast = uniform_value(Type::F32, vec![2.0]);

    let base_opacity = texture_node.w().mul(fade);

    let smoke_opacity = mix(
        base_opacity.clone(),
        soft_particles(SoftParticlesOptions {
            opacity: base_opacity,
            distance: soft_distance,
            contrast: soft_contrast,
            ..Default::default()
        }),
        soft_enabled,
    );

    let smoke_color = mix(
        color(0x6f6f6f),
        color(0x303030),
        position_local().y().mul(0.1).clamp(0.0, 1.0),
    );

    // instanced sprites

    let mut material = MeshBasicNodeMaterial::sprite();
    material.color_node = Some(smoke_color);
    material.opacity_node = Some(smoke_opacity);
    material.position_node = Some(offset_range.mul(life_time.clone()));
    material.scale_node = Some(scale_range.mul(life_time.max(0.3)));
    material.depth_write = false;
    material
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(6.0, 8.0, 8.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.fog = Some(FogExp2::new(Color::from_hex(0x000000), 0.025).into());

    // lights

    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 0.25));

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 800.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(10.0, 15.0, 8.0);
        let light = object.light_mut().unwrap();
        light
            .target
            .as_ref()
            .unwrap()
            .borrow_mut()
            .position
            .set(0.0, 4.0, 0.0);
        light.angle = 0.5;
        light.penumbra = 0.7;
        light.distance = 0.0;
    }

    scene.add(&spot_light);

    let ground_material = MeshBasicNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    let ground = Mesh::new(Rc::new(plane_geometry(100.0, 100.0, 1, 1)), ground_material);
    ground.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
    scene.add(&ground);

    // smoke texture

    let map = three_rs::TextureLoader::new()
        .load(examples_dir().join("textures/opengameart/smoke1.png"))
        .unwrap();
    map.set_color_space(ColorSpace::Srgb);

    let smoke = Sprite::new(smoke_material(&map));
    {
        let mut smoke = smoke.borrow_mut();
        smoke.payload.sprite_mut().unwrap().count = SMOKE_COUNT;
        smoke.frustum_culled = false;
    }
    scene.add(&smoke);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 6.0;
    controls.max_distance = 20.0;
    controls.target.set(0.0, 4.0, 0.0);
    controls.enable_damping = true;
    controls.update(&mut camera, None);

    // the PLYLoader's callback

    let mut geometry = PlyLoader::new()
        .load(examples_dir().join("models/ply/binary/Lucy100k.ply"))
        .unwrap();
    geometry.compute_vertex_normals();

    let material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut mesh = mesh.borrow_mut();
        mesh.position.y = 4.0;
        mesh.set_rotation(0.0, PI, 0.0);
        mesh.scale.multiply_scalar(0.005);
    }
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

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

/// The controls and the camera at once; see `webgpu_tsl_galaxy`.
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
        .unwrap_or_else(|| "target/webgpu_particles_soft.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
