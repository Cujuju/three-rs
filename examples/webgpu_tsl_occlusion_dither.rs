//! Port of `three.js/examples/webgpu_tsl_occlusion_dither.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A character walks behind walls and pillars. Every fragment inside the cone
//! from the camera to the character is dithered away with a Bayer matrix
//! (`maskNode`), and `maskShadowNode` keeps the shadows whole.
//!
//! `bayer16()` reads zero on the first frame, as three's does while its image
//! loads, so the first frame cuts the whole inside of the cone: the dither
//! shows from the second frame on.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::{AnimationClip, AnimationMixer};
use three_rs::core::{ObjectRef, Timer};
use three_rs::geometries::{circle_geometry, rounded_box_geometry};
use three_rs::lights::DirectionalLight;
use three_rs::loaders::{GltfLoader, TextureLoader};
use three_rs::materials::{MeshToonNodeMaterial, ToneMapping};
use three_rs::nodes::display::bayer16;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, boolean, camera_position, distance, length, position_world, screen_coordinate,
    smoothstep, to_const, uniform_settable,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    Background, Color, Fog, HemisphereLight, Mesh, PerspectiveCamera, Renderer, RendererParameters,
    Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

const WALK_RADIUS: f64 = 3.8;
const WALK_SPEED: f64 = 0.35;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's uniforms. The panel writes the last three.
pub struct Uniforms {
    pub target: SettableValue,
    pub radius: SettableValue,
    pub stop_distance: SettableValue,
    pub dither_scale: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub model: ObjectRef,
    pub mixer: AnimationMixer,
    pub timer: Timer,
    pub uniforms: Uniforms,
    /// `params.paused`.
    pub paused: bool,
    walk_angle: f64,
}

/// The walls' `maskNode`, and what it reads.
pub fn mask() -> (NodeRef, Uniforms) {
    let (target, target_value) = uniform_settable(Type::Vec3, vec![WALK_RADIUS, 1.0, 0.0]);
    let (radius, radius_value) = uniform_settable(Type::F32, vec![1.6]);
    let (stop_distance, stop_distance_value) = uniform_settable(Type::F32, vec![0.5]);
    let (dither_scale, dither_scale_value) = uniform_settable(Type::F32, vec![1.0]);

    // occlusion cone from the camera to the target

    let occlusion_cut = {
        let to_target = target.sub(camera_position());

        let t = to_const(
            None,
            position_world()
                .sub(camera_position())
                .dot(to_target.clone())
                .div(to_target.dot(to_target.clone())),
        );
        let progress = to_const(None, t.clamp(0.0, 1.0));
        let closest = camera_position().add(to_target.mul(progress.clone()));

        let cone_radius = radius.mul(progress.mul(0.75).add(0.25));
        let inside = smoothstep(
            cone_radius.mul(0.5),
            cone_radius,
            distance(position_world(), closest),
        )
        .one_minus();

        let in_front = t.less_than(stop_distance.div(length(to_target)).one_minus());

        // The `Fn` declares its two `toConst()`s before the `select()` reads
        // them, whichever branch does.
        block(vec![t, progress], in_front.select(inside, 0.0))
    };

    // dither

    // remap to [0, 1) so a full cut removes every fragment
    let threshold = bayer16(screen_coordinate().div(dither_scale))
        .x()
        .mul(255.0 / 256.0);

    (
        threshold.greater_than_equal(occlusion_cut),
        Uniforms {
            target: target_value,
            radius: radius_value,
            stop_distance: stop_distance_value,
            dither_scale: dither_scale_value,
        },
    )
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(4.0, 7.0, 14.0);

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0xc4d0dd), 20.0, 50.0).into());
    scene.background = Some(Background::Color(Color::from_hex(0xc4d0dd)));

    // lights

    let sun = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    {
        let mut object = sun.borrow_mut();
        object.position.set(-8.0, 10.0, 6.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 2048.0;
        shadow.map_size.y = 2048.0;
        shadow.camera.set_bounds(-8.0, 8.0, 8.0, -8.0);
        shadow.camera.set_near(6.0);
        shadow.camera.set_far(25.0);
        shadow.intensity = 0.8;
        shadow.radius = 2.5;
        shadow.normal_bias = 0.03;
    }
    scene.add(&sun);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xb4c9e4),
        Color::from_hex(0xffffff),
        1.5,
    ));

    let (mask_node, uniforms) = mask();

    // materials

    let gradient_map = TextureLoader::new()
        .load(examples_dir().join("textures/gradientMaps/threeTone.jpg"))
        .unwrap();
    gradient_map.set_min_filter(MinFilter::Nearest);
    gradient_map.set_mag_filter(TextureFilter::Nearest);
    gradient_map.set_generate_mipmaps(false);

    let toon =
        |hex: u32| MeshToonNodeMaterial::toon(Color::from_hex(hex), Some(gradient_map.clone()));

    let wall_material = |hex: u32| {
        let mut material = toon(hex);
        material.mask_node = Some(mask_node.clone());
        // keep full shadows
        material.mask_shadow_node = Some(boolean(true));
        material
    };

    let wall_materials = [0x9fb2c6, 0x8aa0b8, 0xb3c2d2].map(wall_material);
    let pillar_material = wall_material(0x5f7690);

    // walls

    let add_wall = |x: f64,
                    z: f64,
                    [width, height, depth]: [f64; 3],
                    rotation: f64,
                    material: &MeshToonNodeMaterial| {
        let wall = Mesh::new(
            Rc::new(rounded_box_geometry(width, height, depth, 3, 0.12)),
            material.clone(),
        );
        {
            let mut wall = wall.borrow_mut();
            wall.position.set(x, height / 2.0, z);
            wall.set_rotation(0.0, rotation, 0.0);
            wall.cast_shadow = true;
            wall.receive_shadow = true;
        }
        scene.add(&wall);
    };

    let heights = [3.2, 4.4, 3.6, 5.0, 3.0, 4.2, 3.4, 4.8, 3.8, 3.1, 4.6, 3.5];

    for (i, &height) in heights.iter().enumerate() {
        let angle = (i as f64 / heights.len() as f64) * PI * 2.0;
        add_wall(
            angle.cos() * 6.5,
            angle.sin() * 6.5,
            [2.6, height, 0.6],
            PI / 2.0 - angle,
            &wall_materials[i % wall_materials.len()],
        );
    }

    for i in 0..5 {
        let angle = (f64::from(i) / 5.0) * PI * 2.0 + 0.3;
        add_wall(
            angle.cos() * 1.6,
            angle.sin() * 1.6,
            [0.8, 4.0, 0.8],
            -angle,
            &pillar_material,
        );
    }

    // ground

    let ground = Mesh::new(Rc::new(circle_geometry(50.0, 64)), toon(0xc4d0dd));
    {
        let mut ground = ground.borrow_mut();
        ground.set_rotation(-PI / 2.0, 0.0, 0.0);
        ground.receive_shadow = true;
    }
    scene.add(&ground);

    // character
    //
    // The page loads it asynchronously, but the harness draws its frame once
    // the network is idle, with the model in the scene.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/Xbot.glb"))
        .expect("three-rs: Xbot.glb loads");
    let model = gltf.scene.clone();
    model.traverse(&mut |child| {
        let mut object = child.borrow_mut();
        if !object.is_mesh() {
            return;
        }
        object.cast_shadow = true;
        let color = match object.name.as_str() {
            "Beta_Joints" => 0x2a2d33,
            "Beta_Surface" => 0xff5a1f,
            name => panic!("three-rs: Xbot.glb has no mesh called {name}"),
        };
        object.mesh_mut().unwrap().material = Some(toon(color));
    });

    scene.add(&model);

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let clip = AnimationClip::find_by_name(&gltf.animations, "walk").expect("the walk");
    let action = mixer.clip_action(clip, None, None);
    mixer.play(action);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.shadow_map_enabled = true;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 1.0, 0.0);
    controls.enable_damping = true;
    controls.min_distance = 6.0;
    controls.max_distance = 25.0;
    controls.max_polar_angle = PI * 0.45;

    App {
        renderer,
        scene,
        camera,
        controls,
        model,
        mixer,
        timer: Timer::new(),
        uniforms,
        paused: false,
        walk_angle: 0.0,
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    if !app.paused {
        app.walk_angle += delta * WALK_SPEED;

        let (x, z) = (
            app.walk_angle.cos() * WALK_RADIUS,
            app.walk_angle.sin() * WALK_RADIUS,
        );
        {
            let mut model = app.model.borrow_mut();
            model.position.set(x, 0.0, z);
            model.set_rotation(0.0, -app.walk_angle, 0.0);
        }

        app.mixer.update(delta);

        app.uniforms.target.set(vec![x, 1.0, z]);
    }

    app.controls.update(&mut app.camera, None);

    app.renderer.render(&app.scene, &mut app.camera);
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    let frames = std::env::args()
        .nth(2)
        .map_or(1, |n| n.parse::<u32>().expect("a number of frames"));
    for _ in 0..frames {
        animate(&mut app);
    }

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_occlusion_dither.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
