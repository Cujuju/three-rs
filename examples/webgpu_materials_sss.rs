//! Port of `three.js/examples/webgpu_materials_sss.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `performance.now()` is pinned
//! to 0.
//!
//! The Stanford bunny in a [`MeshSSSNodeMaterial`]: a physical material whose
//! `thicknessColorNode` lets the light behind it through, tinted by a baked
//! thickness map. An ambient light, a weak directional light and two
//! decay-free point lights, each on a small sphere, light it.
//!
//! Differences from the page:
//!
//! * `FBXLoader.load()` is asynchronous on the page and adds the model
//!   whenever it arrives; the port loads it synchronously, so the model is in
//!   the first frame.
//! * `models/fbx/white.jpg` is loaded and configured but never used, on the
//!   page as here.
//! * The inspector GUI is not ported: the example runs in the page's initial
//!   state. The GUI drives the uniforms in the material's
//!   `thickness_*_node` fields.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::geometries::sphere_geometry;
use three_rs::lights::{AmbientLight, DirectionalLight, PointLight};
use three_rs::loaders::{FbxLoader, TextureLoader};
use three_rs::math::ColorSpace;
use three_rs::nodes::tsl::{texture, uniform_value, vec3};
use three_rs::nodes::Type;
use three_rs::objects::Payload;
use three_rs::textures::Wrapping;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, MeshSSSNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub model: ObjectRef,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 5000.0);
    camera
        .node
        .borrow_mut()
        .position
        .set(0.0, 300.0, 400.0 * 4.0);

    let scene = Scene::new();

    // Lights

    scene.add(&AmbientLight::new(Color::from_hex(0xc1c1c1), 1.0));

    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 0.03);
    directional_light
        .borrow_mut()
        .position
        .set(0.0, 0.5, 0.5)
        .normalize();
    scene.add(&directional_light);

    let point_light1 = point_light(0xc1c1c1, 4.0, 300.0);
    scene.add(&point_light1);
    point_light1.borrow_mut().position.set(0.0, -50.0, 350.0);

    let point_light2 = point_light(0xc1c100, 0.75, 500.0);
    scene.add(&point_light2);
    point_light2.borrow_mut().position.set(-100.0, 20.0, -260.0);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 500.0;
    controls.max_distance = 3000.0;

    let model = init_material(&scene);

    App {
        renderer,
        scene,
        camera,
        controls,
        model,
    }
}

/// A sphere of `color` with a `new THREE.PointLight( color, intensity,
/// distance, 0 )` in it: no decay, so the light only falls off through the
/// window of its cutoff distance.
fn point_light(color: u32, intensity: f64, distance: f64) -> ObjectRef {
    let mesh = Mesh::new(
        Rc::new(sphere_geometry(4.0, 8, 8)),
        MeshBasicNodeMaterial {
            color: Color::from_hex(color),
            ..MeshBasicNodeMaterial::default()
        },
    );
    let light = PointLight::new(Color::from_hex(color), intensity, distance);
    light
        .borrow_mut()
        .light_mut()
        .expect("three-rs: a PointLight is a light")
        .decay = 0.0;
    mesh.add(&light);
    mesh
}

/// The page's `initMaterial()`, returning the model its loader callback adds.
fn init_material(scene: &Scene) -> ObjectRef {
    let loader = TextureLoader::new();
    let img_texture = loader
        .load(examples_dir().join("models/fbx/white.jpg"))
        .unwrap();
    img_texture.set_color_space(ColorSpace::Srgb);

    let thickness_texture = loader
        .load(examples_dir().join("models/fbx/bunny_thickness.jpg"))
        .unwrap();
    img_texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);

    let mut material = MeshSSSNodeMaterial::physical(Color::new(1.0, 0.2, 0.2), 0.3, 0.0);
    material.thickness_color_node = Some(texture(&thickness_texture).mul(vec3(0.5, 0.3, 0.0)));
    material.thickness_distortion_node = Some(uniform_value(Type::F32, vec![0.1]));
    material.thickness_ambient_node = Some(uniform_value(Type::F32, vec![0.4]));
    material.thickness_attenuation_node = Some(uniform_value(Type::F32, vec![0.8]));
    material.thickness_power_node = Some(uniform_value(Type::F32, vec![2.0]));
    material.thickness_scale_node = Some(uniform_value(Type::F32, vec![16.0]));

    // LOADER

    let object = FbxLoader::new()
        .load(examples_dir().join("models/fbx/stanford-bunny.fbx"))
        .unwrap()
        .scene;

    let model = object.borrow().children[0].clone();
    {
        let mut model = model.borrow_mut();
        model.position.set(0.0, 0.0, 10.0);
        model.scale.set(1.0, 1.0, 1.0);
        let Payload::Mesh(mesh) = &mut model.payload else {
            panic!("three-rs: the bunny is a mesh");
        };
        mesh.material = Some(material);
    }
    scene.add(&model);
    model
}

/// The page's `render()`, run once by the harness's single RAF.
pub fn animate(app: &mut App) {
    {
        let mut model = app.model.borrow_mut();
        let rotation = model.rotation;
        model.set_rotation(rotation.x, three_rs::utils::now_ms() / 5000.0, rotation.z);
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this (the graded frame is always
/// 800 x 500), but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` when the
/// page creates none; the signature is the same for every example so the
/// viewer and the browser shell can drive any of them through one call.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_sss.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
