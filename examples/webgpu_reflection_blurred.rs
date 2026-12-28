//! Port of `three.js/examples/webgpu_reflection_blurred.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Michelle dances on a floor that mirrors her through `reflector( {
//! resolutionScale: .5, depth: true, bounces: false } )`. `hashBlur()` smears
//! the reflection, weighted by the reflection's own depth, so what is far from
//! the floor blurs and what touches it stays sharp. Rings of colour run over
//! the floor, and the same rings are the `colorNode` of the point light that
//! falls on everything else.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Things the page does that are easy to lose:
//!
//! * **The floor is a `MeshLambertNodeMaterial`**, and transparent, so it is
//!   drawn after everything it reflects.
//! * **`reflectionDepth` is read three ways**: as the mask of each of the blur's
//!   forty taps, at `reflection.uvNode`, and once more as the plain node in the
//!   composite.
//! * **`floorLight.colorNode` replaces the light's `color * intensity`**, and it
//!   is evaluated at the lit fragment: Michelle is lit by the ring that would
//!   pass through her, faded by her height.
//! * **`controls.autoRotate` is commented out**; only its speed is set.
//!
//! `GLTFLoader.load()` is asynchronous on the page, but the harness renders its
//! one frame once the network is idle, so Michelle is in the graded frame. Here
//! the load is synchronous, and she joins the scene last, as she does there.
//!
//! The page's structure and several helpers follow Kam's sketch of it in pull
//! request #367.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::loaders::{GltfLoader, TextureLoader};
use three_rs::materials::Side;
use three_rs::nodes::display::{hash_blur_with, HashBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::reflector_node::{reflector, ReflectorNode, ReflectorParameters};
use three_rs::nodes::tsl::{
    block, call, distance, float, hue, inline_fn, mix, normal_world, position_world,
    range_fog_factor, sample, time, to_const, to_var, uniform_settable, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::{
    box_geometry, plane_geometry, Background, Color, ColorSpace, HemisphereLight, Mesh,
    MeshLambertNodeMaterial, MeshStandardNodeMaterial, PerspectiveCamera, PointLight, Renderer,
    RendererParameters, Scene, Timer, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub reflection: ReflectorNode,
    /// The page's `roughness` and `radius` uniforms, its GUI's first two rows.
    pub roughness: SettableValue,
    pub radius: SettableValue,
    pub mixer: AnimationMixer,
    pub timer: Timer,
}

/// The page's `drawCircle( pos, radius, width, power, color )`, with `timer` at
/// its default of `time.mul( .5 )`: <https://www.shadertoy.com/view/3tdSRn>.
fn draw_circle(pos: NodeRef, radius: f64, width: f64, power: f64, color: NodeRef) -> NodeRef {
    let timer = time().mul(0.5);

    let dist1 = to_var(None, pos.length());
    let repeat = dist1.assign(dist1.mul(5.0).sub(timer.fract()).fract());
    let dist2 = to_const(None, dist1.sub(radius));
    let intensity = float(radius).div(dist2.abs()).pow(width);
    let col = color
        .rgb()
        .mul(intensity)
        .mul(power)
        .mul(float(0.8).sub(dist2.abs()).max(0.0));

    block(vec![dist1, repeat, dist2], col)
}

/// The page's `animatedCircle`: the floor's own colour and, times 50, the
/// point light's.
pub fn animated_circle() -> NodeRef {
    let circle_fade_y = position_world().y().mul(0.7).one_minus().max(0.0);
    let animated_color = mix(
        Color::from_hex(0x74ccf4),
        Color::from_hex(0x7f00c5),
        distance(position_world().xz(), float(0.0))
            .div(10.0)
            .saturate(),
    );
    hue(
        draw_circle(
            position_world().xz().mul(0.1),
            0.5,
            0.8,
            0.01,
            animated_color,
        )
        .mul(circle_fade_y),
        time(),
    )
}

/// The page's `scene.backgroundNode`. It is held in an argument-less inline
/// `Fn()` call so that it is built inside the skybox's material, which is
/// `BackSide`: `normalWorld` there is the negated normal, and the blue is below
/// the horizon, where the floor fades into it.
pub fn background_node() -> NodeRef {
    call(
        &inline_fn(0, Type::Vec3, |_| {
            hue(
                normal_world()
                    .y()
                    .mix(0.0, Color::from_hex(0x0066ff))
                    .mul(0.1),
                time(),
            )
        }),
        Vec::new(),
    )
}

/// The page's `reflection` and `floorMaterial`.
pub fn create_floor_material(
    animated_circle: &NodeRef,
    roughness: &NodeRef,
    radius: &NodeRef,
) -> (ReflectorNode, MeshLambertNodeMaterial) {
    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5; // 0.5 is half of the rendering view
    parameters.depth = true;
    parameters.bounces = false;
    let reflection = reflector(parameters);
    let reflection_depth = reflection.depth_node();
    reflection.target().borrow_mut().rotate_x(-FRAC_PI_2);

    let color_node = {
        // ranges adjustment

        let radius_range = mix(0.01, 0.1, radius.clone()); // range [ 0.01, 0.1 ]
        let roughness_range = mix(0.3, 0.03, roughness.clone()); // range [ 0.03, 0.3 ]

        // mask the sample

        let mask_reflection = {
            let (reflection, reflection_depth) = (reflection.clone(), reflection_depth.clone());
            sample(move |uv| {
                let sample = reflection.sample(uv.clone());
                let mask = reflection_depth.sample(uv);
                vec4_join(vec![sample.rgb(), sample.a().mul(mask)])
            })
        };

        // blur the reflection

        let mut options = HashBlurOptions::default();
        options.repeats = float(40.0);
        options.premultiplied_alpha = true;
        let reflection_blurred = hash_blur_with(
            move |uv| mask_reflection.sample(uv),
            reflection.uv_node.clone(),
            radius_range,
            options,
        );

        // reflection composite

        let reflection_mask = reflection_blurred
            .a()
            .mul(reflection_depth.node())
            .remap_clamp(0.0, roughness_range, 0.0, 1.0);
        let reflection_intensity = 0.1;
        let reflection_mix_factor = reflection_mask.mul(roughness.mul(2.0).min(1.0));
        let reflection_final = mix(
            reflection.node().rgb(),
            reflection_blurred.rgb(),
            reflection_mix_factor,
        )
        .mul(reflection_intensity);

        // mix reflection with animated circle

        let output = animated_circle.add(reflection_final);

        // falloff opacity by distance like an opacity-fog

        let opacity = range_fog_factor(7.0, 25.0).one_minus();

        // final output

        vec4_join(vec![output, opacity])
    };

    let mut material = MeshLambertNodeMaterial::lambert(Color::from_hex(0xffffff));
    material.transparent = true;
    material.color_node = Some(color_node);

    (reflection, material)
}

pub fn init() -> App {
    let assets = three_rs::testing::three_js_dir().join("examples");

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 30.0);
    camera.node.borrow_mut().position.set(-2.5, 2.0, 2.5);
    camera.look_at(&Vector3::new(0.0, 0.4, 0.0));

    let mut scene = Scene::new();
    scene.background = Some(Background::Node(background_node()));

    let water_ambient_light =
        HemisphereLight::new(Color::from_hex(0xffffff), Color::from_hex(0x0066ff), 10.0);
    scene.add(&water_ambient_light);

    let timer = Timer::new();

    // textures

    let uv_map = TextureLoader::new()
        .load(assets.join("textures/uv_grid_directx.jpg"))
        .expect("three-rs: the uv grid loads");
    uv_map.set_color_space(ColorSpace::Srgb);

    // uv map for debugging

    let mut uv_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    uv_material.map = Some(uv_map);
    uv_material.side = Side::Double;

    let uv_mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), uv_material);
    uv_mesh.borrow_mut().position.set(0.0, 1.0, -3.0);
    scene.add(&uv_mesh);

    // circle effect

    let animated_circle = animated_circle();

    let floor_light = PointLight::new(Color::from_hex(0xffffff), 1.0, 0.0);
    floor_light.borrow_mut().light_mut().unwrap().color_node =
        Some(animated_circle.mul(50.0).into());
    scene.add(&floor_light);

    // reflection

    let (roughness_node, roughness) = uniform_settable(Type::F32, vec![0.9]);
    let (radius_node, radius) = uniform_settable(Type::F32, vec![0.2]);

    let (reflection, floor_material) =
        create_floor_material(&animated_circle, &roughness_node, &radius_node);
    scene.add(&reflection.target());

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    scene.add(&floor);

    // animated model

    let gltf = GltfLoader::load(assets.join("models/gltf/Michelle.glb"))
        .expect("three-rs: Michelle.glb loads");
    gltf.scene.children()[0].children()[0]
        .borrow_mut()
        .cast_shadow = true;

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    scene.add(&gltf.scene);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.3;

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = FRAC_PI_2;
    controls.auto_rotate_speed = -0.1;
    controls.target.set(0.0, 0.5, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        reflection,
        roughness,
        radius,
        mixer,
        timer,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();
    app.controls.update(&mut app.camera, None);
    app.mixer.update(app.timer.get_delta());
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
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_reflection_blurred.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
}
