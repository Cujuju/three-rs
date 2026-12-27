//! Port of `three.js/examples/webgpu_instancing_morph.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Things the page does that are easy to lose:
//!
//! * **1024 poses, one draw.** Each frame sets the mixer to one horse's time
//!   after another and copies the influences the clip leaves on `dummy` into
//!   that horse's row of `morphTexture`. The shadow pass reads the same rows.
//! * **`dummy` is never in the scene.** It lends its geometry, its matrix and
//!   its influences; the mixer animates it inside the glTF's own scene.
//! * **The horse has no normals.** `flatShading` derives them, so nothing asks
//!   for the attribute.
//! * **The sun has no target and no shadow frustum to size.** Its two cascades
//!   follow the camera each frame; only `shadow.camera.far` is set.
//!
//! The glTF arrives after `init()` has returned, so it is loaded last here,
//! and its `Math.random()` calls come after the time offsets'. The `resize`
//! listener does not fire.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;
use three_rs::addons::controls::OrbitControls;
use three_rs::addons::lights::SunLight;
use three_rs::animation::AnimationMixer;
use three_rs::loaders::GltfLoader;
use three_rs::testing::{three_js_dir, DeterministicRandom};
use three_rs::{
    plane_geometry, Color, ColorSpace, Fog, HemisphereLight, InstancedMesh, Mesh,
    MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.;
/// `new THREE.InstancedMesh( ..., 1024 )`.
pub const COUNT: usize = 1024;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub mesh: ObjectRef,
    pub dummy: ObjectRef,
    pub mixer: AnimationMixer,
    pub time_offsets: Vec<f32>,
    pub timer: Timer,
}

/// The page's module scope and `init()`, then its glTF callback.
pub fn init() -> App {
    // `Math.random()` is the harness' deterministic sequence; the call order
    // is the page's.
    let mut random = DeterministicRandom::new();
    let time_offsets = (0..COUNT).map(|_| (random.next() * 3.) as f32).collect();
    let timer = Timer::new();

    let camera = PerspectiveCamera::new(60., INNER_WIDTH / INNER_HEIGHT, 100., 10000.);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x99ddff));
    scene.fog = Some(Fog::new(Color::from_hex(0x99ddff), 5000., 10000.).into());

    let light = SunLight::new(Color::from_hex(0xffffff), 1.);
    {
        let mut node = light.borrow_mut();
        node.position.set(200., 1000., 50.);
        node.cast_shadow = true;
        let shadow = node.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 2048.;
        shadow.map_size.y = 2048.;
        shadow.camera.set_far(10000.);
    }
    scene.add(&light);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0x99ddff),
        Color::from_hex(0x669933),
        1. / 3.,
    ));

    let ground = Mesh::new(
        Rc::new(plane_geometry(1_000_000., 1_000_000., 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x669933), 1., 0.),
    );
    ground.borrow_mut().set_rotation(-FRAC_PI_2, 0., 0.);
    ground.borrow_mut().receive_shadow = true;
    scene.add(&ground);

    let mut options = RendererParameters::default();
    options.antialias = true;
    let mut renderer = Renderer::new(options).expect("three-rs: no WebGPU adapter");
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;

    // `loader.load( 'models/gltf/Horse.glb', ... )`.
    let glb = GltfLoader::load(three_js_dir().join("examples/models/gltf/Horse.glb"))
        .expect("three-rs: failed to load Horse.glb");
    let dummy = glb.scene.borrow().children[0].clone();

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1., 0.);
    material.flat_shading = true;
    let geometry = dummy.borrow().mesh().unwrap().geometry.clone();
    let mesh = InstancedMesh::new(geometry, material, COUNT);
    {
        let mut node = mesh.borrow_mut();
        node.cast_shadow = true;
        let instances = node.payload.instanced_mesh_mut().unwrap();
        let mut dummy = dummy.borrow_mut();
        let offset = 5000.;
        for i in 0..COUNT {
            let (x, y) = ((i / 32) as f64, (i % 32) as f64);
            dummy.position.set(
                offset - 300. * x + 200. * random.next(),
                0.,
                offset - 300. * y,
            );
            dummy.update_matrix();
            instances.set_matrix_at(i, &dummy.matrix);

            // `hsl(${ Math.random() * 360 }, 50%, 66%)`.
            let mut color = Color::default();
            color.set_hsl(random.next(), 0.5, 0.66, ColorSpace::Srgb);
            instances.set_color_at(i, &color);
        }
    }
    scene.add(&mesh);

    let mut mixer = AnimationMixer::new(Box::new(glb.scene_resolver()));
    let action = mixer.clip_action(&glb.animations[0], None, None);
    mixer.play(action);

    App {
        renderer,
        scene,
        camera,
        mesh,
        dummy,
        mixer,
        time_offsets,
        timer,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();
    let time = app.timer.get_elapsed();

    let r = 3000.;
    app.camera.node.borrow_mut().position.set(
        (time / 10.).sin() * r,
        1500. + 1000. * (time / 5.).cos(),
        (time / 10.).cos() * r,
    );
    app.camera.look_at(&Vector3::ZERO);

    {
        let mut node = app.mesh.borrow_mut();
        let mesh = node.payload.instanced_mesh_mut().unwrap();
        for (i, &offset) in app.time_offsets.iter().enumerate() {
            app.mixer.set_time(time + f64::from(offset));
            // `morphTexture.needsUpdate = true` is `set_morph_at()`'s own.
            mesh.set_morph_at(
                i,
                &app.dummy.borrow().mesh().unwrap().morph_target_influences,
            );
        }
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this, but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The page has no controls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// See [`controls`].
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_instancing_morph.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
