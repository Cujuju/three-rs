//! Port of `three.js/examples/webgpu_materials_displacementmap.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A low-polygon ninja head whose vertices a displacement map moves along
//! their normals, under a normal map, an ambient-occlusion map, a cube
//! environment map and three point lights, through an orthographic camera
//! that `OrbitControls` turns with damping.
//!
//! The loads are asynchronous on the page, but the grader waits for the
//! network to settle before its single RAF, so here they are synchronous.
//!
//! The page adds its camera to the scene so that one light can hang off it.
//! An [`OrthographicCamera`] is not a scene-graph node here, so a [`Group`]
//! stands in for it, given the camera's transform before every render.
//!
//! The page's GUI parameters are material fields and one light's intensity;
//! they have no host here.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::ObjLoader;
use three_rs::materials::Side;
use three_rs::math::Vector2;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::{
    AmbientLight, Color, CubeTextureLoader, Group, Mesh, MeshStandardNodeMaterial, ObjectRef,
    OrthographicCamera, PointLight, Renderer, RendererParameters, Scene, TextureLoader,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `settings`.
const METALNESS: f64 = 1.0;
const ROUGHNESS: f64 = 0.4;
const AMBIENT_INTENSITY: f64 = 0.0;
const AO_MAP_INTENSITY: f64 = 1.0;
/// From the original model.
const DISPLACEMENT_SCALE: f64 = 2.436143;
/// From the original model.
const DISPLACEMENT_BIAS: f64 = -0.428408;

/// Half the height of the camera's frustum.
const HEIGHT: f64 = 500.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    pub mesh: ObjectRef,
    /// The camera as a scene-graph node; see the module docs.
    camera_node: ObjectRef,
    point_light: ObjectRef,
    r: f64,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub fn init() -> App {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    let scene = Scene::new();

    let aspect = INNER_WIDTH / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(
        -HEIGHT * aspect,
        HEIGHT * aspect,
        HEIGHT,
        -HEIGHT,
        1.0,
        10000.0,
    );
    camera.object.position.z = 1500.0;
    // `scene.add( camera )`.
    let camera_node = Group::new();
    scene.add(&camera_node);

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_zoom = false;
    controls.enable_damping = true;

    // lights

    scene.add(&AmbientLight::new(
        Color::from_hex(0xffffff),
        AMBIENT_INTENSITY,
    ));

    let point_light = point_light(0xff0000, 1.5);
    point_light.borrow_mut().position.z = 2500.0;
    scene.add(&point_light);

    // `camera.add( pointLight2 )`.
    camera_node.add(&self::point_light(0xff6666, 3.0));

    let point_light3 = self::point_light(0x0000ff, 1.5);
    {
        let mut light = point_light3.borrow_mut();
        light.position.x = -1000.0;
        light.position.z = 1000.0;
    }
    scene.add(&point_light3);

    // env map

    let path = examples_dir().join("textures/cube/SwedishRoyalCastle");
    let urls = ["px", "nx", "py", "ny", "pz", "nz"].map(|face| path.join(format!("{face}.jpg")));
    let reflection_cube = CubeTextureLoader::new().load(urls).unwrap();
    let environment = PmremEnvironment::new(&reflection_cube);

    // textures

    let ninja = examples_dir().join("models/obj/ninja");
    let texture_loader = TextureLoader::new();
    let normal_map = texture_loader.load(ninja.join("normal.png")).unwrap();
    let ao_map = texture_loader.load(ninja.join("ao.jpg")).unwrap();
    let displacement_map = texture_loader.load(ninja.join("displacement.jpg")).unwrap();

    // material

    let mut material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xc1c1c1), ROUGHNESS, METALNESS);

    material.normal_map = Some(normal_map);
    // why does the normal map require negation in this case?
    material.normal_scale = Vector2::new(1.0, -1.0);

    material.ao_map = Some(ao_map);
    material.ao_map_intensity = AO_MAP_INTENSITY;

    material.displacement_map = Some(displacement_map);
    material.displacement_scale = DISPLACEMENT_SCALE;
    material.displacement_bias = DISPLACEMENT_BIAS;

    // `envMap: reflectionCube, envMapIntensity: 1`.
    material.pmrem_env = Some(environment.handle());

    material.side = Side::Double;

    //

    let group = ObjLoader::new()
        .load(ninja.join("ninjaHead_Low.obj"))
        .expect("ninjaHead_Low.obj")
        .group;
    let mut geometry = {
        let head = group.children()[0].clone();
        let head = head.borrow();
        head.mesh().expect("the head is a mesh").geometry.clone()
    };
    Rc::make_mut(&mut geometry).center();

    let mesh = Mesh::new(geometry, material);
    mesh.borrow_mut().scale.multiply_scalar(25.0);
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        mesh,
        camera_node,
        point_light,
        r: 0.0,
    }
}

/// `new THREE.PointLight( color, intensity, 0, 0 )`: no cutoff and no decay.
fn point_light(color: u32, intensity: f64) -> ObjectRef {
    let light = PointLight::new(Color::from_hex(color), intensity, 0.0);
    light.borrow_mut().light_mut().expect("a light").decay = 0.0;
    light
}

/// The page's `animate()`, run once by the harness's single RAF.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    render(app);
}

/// The page's `render()`.
fn render(app: &mut App) {
    {
        let mut light = app.point_light.borrow_mut();
        light.position.x = 2500.0 * app.r.cos();
        light.position.z = 2500.0 * app.r.sin();
    }

    app.r += 0.01;

    {
        let mut node = app.camera_node.borrow_mut();
        node.position = app.camera.object.position;
        node.quaternion = app.camera.object.quaternion;
        node.rotation = app.camera.object.rotation;
    }

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let aspect = width / height;

    app.camera.left = -HEIGHT * aspect;
    app.camera.right = HEIGHT * aspect;
    app.camera.top = HEIGHT;
    app.camera.bottom = -HEIGHT;

    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut OrthographicCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_displacementmap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
