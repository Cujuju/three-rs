//! Port of `three.js/examples/webgpu_materials_envmaps_groundprojected.html`
//! (r188).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A car lit by the PMREM of a sunrise HDR. The same HDR, as a cube, covers a
//! sphere around it, looked up along `getGroundProjectedNormal()`, which lays
//! the lower half of the picture on the ground under the wheels.
//!
//! The page's `shadow` material also says `toneMapped: false`. Nothing in
//! r188's `WebGPURenderer` reads that flag, and the port has no field for it.
//!
//! The first version of this port is Kam's, from #367.

use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::grounded_skybox::get_ground_projected_normal;
use three_rs::geometries::icosahedron_geometry;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::{Blending, Side};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{cube_texture, float};
use three_rs::renderer::cube_render_target;
use three_rs::{
    plane_geometry, Background, Color, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial,
    MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Texture, TextureLoader, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub skybox: ObjectRef,
    /// The page's `envMap`.
    pub env_map: Texture,
    /// The PMREM of `env_map`: `scene.environment`.
    pub environment: PmremEnvironment,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(-20.0, 7.0, 20.0);
    camera.look_at(&Vector3::new(0.0, 4.0, 0.0));

    let mut scene = Scene::new();

    let examples = three_rs::testing::three_js_dir().join("examples");
    let env_map = HdrLoader::new()
        .load(examples.join("textures/equirectangular/blouberg_sunrise_2_1k.hdr"))
        .unwrap();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    let cube_map =
        cube_render_target::from_equirectangular_texture(&mut renderer, &env_map).unwrap();

    let environment = PmremEnvironment::from_equirectangular(&env_map);
    scene.environment = Some(environment.handle());

    let height = 15.0;
    let radius = 100.0;

    let geometry = icosahedron_geometry(1.0, 16);
    let mut material = MeshBasicNodeMaterial::new();
    material.side = Side::Double;
    material.color_node = Some(cube_texture(
        &cube_map,
        get_ground_projected_normal(float(radius), float(height)),
    ));

    let skybox = Mesh::new(Rc::new(geometry), material);
    skybox.borrow_mut().scale.set_scalar(radius);
    scene.add(&skybox);

    // The page's `loader.load()` callback, which runs after the rest.
    scene.add(&car(&examples.join("models/gltf")));

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 2.0, 0.0);
    controls.max_polar_angle = 90.0 * PI / 180.0;
    controls.max_distance = 80.0;
    controls.min_distance = 20.0;
    controls.enable_pan = false;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        skybox,
        env_map,
        environment,
    }
}

/// The page's `carModel`.
fn car(models: &std::path::Path) -> ObjectRef {
    let white = Color::from_hex(0xffffff);

    let mut body_material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0x000000), 0.8, 1.0);
    body_material.clearcoat = 1.0;
    body_material.clearcoat_roughness = 0.2;

    let details_material = MeshStandardNodeMaterial::standard(white, 0.5, 1.0);

    let mut glass_material = MeshPhysicalNodeMaterial::physical(white, 0.0, 0.25);
    glass_material.transmission = 1.0;

    let shadow = TextureLoader::new()
        .load(models.join("ferrari_ao.png"))
        .unwrap();

    let gltf = GltfLoader::load(models.join("ferrari.glb")).unwrap();
    let car_model = gltf.scene.children()[0].clone();
    {
        let mut car_model = car_model.borrow_mut();
        car_model.scale.multiply_scalar(4.0);
        car_model.set_rotation(0.0, PI, 0.0);
    }

    let set_material = |name: &str, material: &MeshStandardNodeMaterial| {
        let part = car_model.get_object_by_name(name).expect(name);
        let mut part = part.borrow_mut();
        part.mesh_mut().expect("a mesh").material = Some(material.clone());
    };
    set_material("body", &body_material);
    for name in ["rim_fl", "rim_fr", "rim_rr", "rim_rl", "trim"] {
        set_material(name, &details_material);
    }
    set_material("glass", &glass_material);

    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(shadow);
    material.blending = Blending::Multiply;
    material.transparent = true;
    material.premultiplied_alpha = true;
    let mesh = Mesh::new(
        Rc::new(plane_geometry(0.655 * 4.0, 1.3 * 4.0, 1, 1)),
        material,
    );
    mesh.borrow_mut().set_rotation(-FRAC_PI_2, 0.0, 0.0);
    car_model.add(&mesh);

    car_model
}

/// The GUI's `Grounded` checkbox.
pub fn set_grounded(app: &mut App, value: bool) {
    if value {
        app.scene.add(&app.skybox);
        app.scene.background = None;
    } else {
        app.scene.remove(&app.skybox);
        app.scene.background = Some(Background::Equirectangular(app.env_map.clone()));
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.environment.update(&mut app.renderer).unwrap();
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

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    let mut app = init();
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_envmaps_groundprojected.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
