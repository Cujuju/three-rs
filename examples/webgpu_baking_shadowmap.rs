//! Port of `three.js/examples/webgpu_baking_shadowmap.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Four shadow-casting lights jump around every frame, and
//! [`ProgressiveLightMap`] averages what they do to the floor and the model
//! into a light map, so soft shadows and ambient occlusion build up over the
//! first few hundred frames. The scene itself has no lights: what is seen is
//! the light map and nothing else.
//!
//! The first frame, which is the one three's e2e harness takes, has one sample
//! in the map at a weight of 1/200, and is nearly black. `docs/webgpu_baking_shadowmap-progress.md` has what
//! that means for the grade.
//!
//! The page loads the model asynchronously; the port loads it synchronously,
//! at the end of `init()`, where the callback would run. Neither the GUI nor
//! the gizmos' pointer handling is wired up; both gizmos are drawn.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{OrbitControls, TransformControls};
use three_rs::addons::misc::ProgressiveLightMap;
use three_rs::core::ObjectRef;
use three_rs::geometries::plane_geometry;
use three_rs::loaders::GltfLoader;
use three_rs::materials::MeshPhongNodeMaterial;
use three_rs::objects::{Background, Fog};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, DirectionalLight, Group, Mesh, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`, 1 in the harness.
pub const DPR: f64 = 1.0;

/// ShadowMap + LightMap Res and Number of Directional Lights
const SHADOW_MAP_RES: f64 = 1024.0;
const LIGHT_MAP_RES: u32 = 1024;
const LIGHT_COUNT: usize = 4;

/// The page's `params`, which its GUI edits.
pub struct Params {
    pub enable: bool,
    pub blur_edges: bool,
    pub blend_window: f64,
    pub light_radius: f64,
    pub ambient_weight: f64,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub control: TransformControls,
    pub control2: TransformControls,
    pub progressive_surfacemap: ProgressiveLightMap,
    pub light_origin: ObjectRef,
    pub object: ObjectRef,
    pub dir_lights: Vec<ObjectRef>,
    pub params: Params,
    /// `Math.random`, as the harness seeds it.
    pub random: DeterministicRandom,
}

pub fn init() -> App {
    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;

    // camera
    let mut camera = PerspectiveCamera::new(70.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 100.0, 200.0);
    camera.node.borrow_mut().name = "Camera".to_string();

    // scene
    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x949494)));
    scene.fog = Some(Fog::new(Color::from_hex(0x949494), 1000.0, 3000.0).into());

    // progressive lightmap
    let mut progressive_surfacemap = ProgressiveLightMap::new(LIGHT_MAP_RES);

    // directional lighting "origin"
    let light_origin = Group::new();
    light_origin.borrow_mut().position.set(60.0, 150.0, 100.0);
    scene.add(&light_origin);

    // transform gizmo
    let mut control = TransformControls::new();
    control.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    control.attach(&light_origin);
    scene.add(control.get_helper());

    // create 8 directional lights to speed up the convergence
    let mut lightmap_objects = Vec::new();
    let mut dir_lights = Vec::new();
    for l in 0..LIGHT_COUNT {
        let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), PI / LIGHT_COUNT as f64);
        {
            let mut object = dir_light.borrow_mut();
            object.name = format!("Dir. Light {l}");
            object.position.set(200.0, 200.0, 200.0);
            object.cast_shadow = true;
            let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
            shadow.camera.set_near(100.0);
            shadow.camera.set_far(5000.0);
            shadow.camera.set_bounds(-150.0, 150.0, 150.0, -150.0);
            shadow.map_size.x = SHADOW_MAP_RES;
            shadow.map_size.y = SHADOW_MAP_RES;
        }
        lightmap_objects.push(dir_light.clone());
        dir_lights.push(dir_light);
    }

    // ground
    let ground_mesh = Mesh::new(
        Rc::new(plane_geometry(600.0, 600.0, 1, 1)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff)),
    );
    {
        let mut object = ground_mesh.borrow_mut();
        object.position.y = -0.1;
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.name = "Ground Mesh".to_string();
    }
    lightmap_objects.push(ground_mesh.clone());
    scene.add(&ground_mesh);

    // controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    // an animation loop is required when either damping or auto-rotation are enabled
    controls.enable_damping = true;
    controls.damping_factor = 0.05;
    controls.screen_space_panning = true;
    controls.min_distance = 100.0;
    controls.max_distance = 500.0;
    controls.max_polar_angle = PI / 1.5;
    controls.target.set(0.0, 100.0, 0.0);

    // model: the page's `loadModel()`
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/ShadowmappableMesh.glb"))
        .expect("ShadowmappableMesh.glb");
    let object = gltf.scene.children()[0].clone();

    object.traverse(&mut |child: &ObjectRef| {
        let is_mesh = child.borrow().mesh().is_some();
        if is_mesh {
            {
                let mut child = child.borrow_mut();
                child.name = "Loaded Mesh".to_string();
                child.cast_shadow = true;
                child.receive_shadow = true;
                child.mesh_mut().unwrap().material =
                    Some(MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff)));
            }

            // This adds the model to the lightmap
            lightmap_objects.push(child.clone());
            progressive_surfacemap.add_objects_to_light_map(&lightmap_objects);
        } else {
            child.borrow_mut().layers.disable_all(); // Disable Rendering for this
        }
    });
    scene.add(&object);
    object.borrow_mut().scale.set(2.0, 2.0, 2.0);
    object.borrow_mut().position.set(0.0, -16.0, 0.0);

    let mut control2 = TransformControls::new();
    control2.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    control2.attach(&object);
    scene.add(control2.get_helper());

    let light_target = Group::new();
    light_target.borrow_mut().position.set(0.0, 20.0, 0.0);
    for dir_light in &dir_lights {
        dir_light.borrow_mut().light_mut().unwrap().target = Some(light_target.clone());
    }
    object.add(&light_target);

    App {
        renderer,
        scene,
        camera,
        controls,
        control,
        control2,
        progressive_surfacemap,
        light_origin,
        object,
        dir_lights,
        params: Params {
            enable: true,
            blur_edges: true,
            blend_window: 200.0,
            light_radius: 50.0,
            ambient_weight: 0.5,
        },
        random: DeterministicRandom::new(),
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    // Update the inertia on the orbit controls
    app.controls.update(&mut app.camera, None);

    // Accumulate Surface Maps
    if app.params.enable {
        app.progressive_surfacemap.update(
            &mut app.renderer,
            &mut app.camera,
            app.params.blend_window,
            app.params.blur_edges,
        );
    }

    // Manually Update the Directional Lights
    let origin = app.light_origin.borrow().position;
    let object = app.object.borrow().position;
    let random = &mut app.random;
    for dir_light in &app.dir_lights {
        // Sometimes they will be sampled from the target direction
        // Sometimes they will be uniformly sampled from the upper hemisphere
        let (x, y, z) = if random.next() > app.params.ambient_weight {
            let radius = app.params.light_radius;
            (
                origin.x + random.next() * radius,
                origin.y + random.next() * radius,
                origin.z + random.next() * radius,
            )
        } else {
            // Uniform Hemispherical Surface Distribution for Ambient Occlusion.
            // The page writes pi as 3.14159.
            #[allow(clippy::approx_constant)]
            let pi = 3.14159;
            let lambda = (2.0 * random.next() - 1.0).acos() - (pi / 2.0);
            let phi = 2.0 * pi * random.next();
            (
                ((lambda.cos() * phi.cos()) * 300.0) + object.x,
                ((lambda.cos() * phi.sin()) * 300.0).abs() + object.y + 20.0,
                (lambda.sin() * 300.0) + object.z,
            )
        };
        dir_light.borrow_mut().position.set(x, y, z);
    }

    // `TransformControls.updateMatrixWorld()`, which `renderer.render()` calls
    // through the helper on the page.
    app.scene.node.update_matrix_world(false);
    app.control.update(&mut app.camera);
    app.control2.update(&mut app.camera);

    // Render Scene
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
    app.control.set_element_size(width, height);
    app.control2.set_element_size(width, height);
}

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // `[ path ] [ frames ]`: the light map needs a few hundred to settle.
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_baking_shadowmap.png".to_string());
    let frames = std::env::args()
        .nth(2)
        .map_or(1, |n| n.parse::<u32>().expect("a number of frames"));
    for _ in 0..frames {
        animate(&mut app);
    }

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
