//! Port of `three.js/examples/webgpu_backdrop_water.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Michelle dances on a pillar that stands in water among floating ice. The
//! water is a thin transparent box whose `backdropNode` reads the frame and
//! the depth behind it: the depth between the surface and what is under it
//! tints the backdrop, and the product of two [`voronoi2d`] layers bends it.
//! A bent sample that lands on something in front of the surface falls back to
//! the unbent one. The pillar's caustics are a [`voronoi3d`] of the same time.
//!
//! The scene is drawn by a pass and blurred by its own linear depth. Below the
//! waterline, which `objectPosition( camera ).y` places on the screen, the
//! blur is stronger and the image is tinted and vignetted.
//!
//! The inspector's `floor position` slider is [`App::floor_position`]. The
//! page's `toInspector()` calls return their node unchanged and are left out.
//!
//! `GLTFLoader.load()` and `TextureLoader.load()` are asynchronous on the
//! page, but the harness fires its single RAF only once the network is idle,
//! so both are in the scene for the graded frame. That frame is at time 0.

use std::cell::{RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::voronoi_noise::{voronoi2d, voronoi3d};
use three_rs::animation::AnimationMixer;
use three_rs::geometries::{cylinder_geometry, icosahedron_geometry};
use three_rs::loaders::{GltfLoader, TextureLoader};
use three_rs::nodes::display::{
    gaussian_blur, viewport_depth_texture_at, viewport_linear_depth, viewport_shared_texture,
    viewport_shared_texture_at, GaussianBlurNode, GaussianBlurOptions,
};
use three_rs::nodes::tsl::{
    call, distance, float, inline_fn, linear_depth, linear_depth_of, normal_world, object_position,
    position_world, screen_uv, time, triplanar_texture, vec2_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, pass, Background, Color, ColorSpace, DirectionalLight, Fog, Group,
    HemisphereLight, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PassNode,
    PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
pub const DPR: f64 = 1.;

/// `object.id` of the first ice mesh. The page adds the id to the time as each
/// mesh's wave phase, and three r188 numbers the hundred of them 16 to 115.
/// The port's own `Object3D.id` is one lower here, because it does not count
/// the `_quadMesh` that `GaussianBlurNode`'s module makes, and in a viewer it
/// depends on what was open before.
const FIRST_ICE_ID: usize = 16;

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// `floorPosition.y`, the inspector's slider, from -1 to 1.
    pub floor_position: f64,
    pub floor: ObjectRef,
    pub water: ObjectRef,
    pub objects: ObjectRef,
    pub model: ObjectRef,
    pub mixer: AnimationMixer,
    pub scene_pass: PassNode,
    pub blur_pass: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
    timer: Timer,
}

/// `waterMaterial`. `t` is the page's `time.mul( .8 )`.
pub fn water_material(t: NodeRef) -> MeshBasicNodeMaterial {
    let floor_uv = position_world().xz();

    let water_layer0 = voronoi2d(floor_uv.mul(6.), t.clone());
    let water_layer1 = voronoi2d(floor_uv.mul(3.), t);

    let intensity = water_layer0.mul(water_layer1);
    let water = intensity
        .mul(1.4)
        .mix(Color::from_hex(0x0487e2), Color::from_hex(0x74ccf4));

    // `linearDepth()` is the linear depth of the mesh, `linearDepth(
    // viewportDepthTexture( uv ) )` that of the scene behind it.
    let depth = linear_depth();
    let depth_effect = viewport_linear_depth()
        .sub(depth.clone())
        .remap_clamp(-0.002, 0.04, 0., 1.);
    let refracted = screen_uv().add(vec2_join(vec![float(0.), intensity.mul(0.1)]));
    let offset_depth = linear_depth_of(viewport_depth_texture_at(refracted.clone())).sub(depth);
    let refraction = offset_depth.remap_clamp(0., 0.1, 0., 1.);
    let sample_uv = offset_depth.less_than(0.).select(screen_uv(), refracted);
    let sample = viewport_shared_texture_at(sample_uv).mul(refraction.mix(1., water.clone()));
    MeshBasicNodeMaterial {
        color_node: Some(water),
        backdrop_node: Some(
            depth_effect
                .mix(viewport_shared_texture(), sample)
                .mul(Color::from_hex(0xd3ebf8)),
        ),
        backdrop_alpha_node: Some(refraction.one_minus()),
        transparent: true,
        ..Default::default()
    }
}

/// `objects`: a hundred icosahedra in a ten by ten grid, all one material.
fn floating_ice(ice: NodeRef) -> ObjectRef {
    let geometry = Rc::new(icosahedron_geometry(1., 3));
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1., 0.);
    material.color_node = Some(ice);
    let objects = Group::new();
    let mut random = DeterministicRandom::new();
    for i in 0..100 {
        let mesh = Mesh::new(geometry.clone(), material.clone());
        // The JS division in y = i / column is fractional, including within a row.
        mesh.borrow_mut()
            .position
            .set(f64::from(i % 10) * 3.5, 0., f64::from(i) / 10. * 3.5);
        mesh.borrow_mut()
            .set_rotation(random.next(), random.next(), random.next());
        objects.add(&mesh);
    }
    objects.borrow_mut().position.set(-15.75, -1., -17.5);
    objects
}

/// The page's `init()`.
pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50., INNER_WIDTH / INNER_HEIGHT, 0.25, 30.);
    camera.node.borrow_mut().position.set(3., 2., 4.);
    camera.look_at(&Vector3::new(0., 1., 0.));
    let mut scene = Scene::new();
    let blue = Color::from_hex(0x0487e2);
    let sky = Color::from_hex(0x74ccf4);
    scene.fog = Some(Fog::new(blue, 7., 25.).into());
    // `normalWorld` resolves while the skybox material builds, where `BackSide`
    // negates it. An argument-less `Fn` defers the node to that build (#352).
    scene.background = Some(Background::Node(call(
        &inline_fn(0, Type::Vec3, move |_| {
            normal_world().y().mix(blue, Color::from_hex(0x0066ff))
        }),
        Vec::new(),
    )));
    let sun = DirectionalLight::new(Color::from_hex(0xffe499), 5.);
    {
        let mut light = sun.borrow_mut();
        light.position.set(0.5, 3., 0.5);
        light.cast_shadow = true;
        let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(512., 512.);
        shadow.camera.set_near(0.5);
        shadow.camera.set_far(15.);
        shadow.camera.set_bounds(-1.5, 1.5, 1.5, -1.5);
        shadow.bias = -0.001;
    }
    scene.add(&sun);
    scene.add(&HemisphereLight::new(sky, Color::from_hex(0), 1.));
    scene.add(&HemisphereLight::new(Color::from_hex(0x333366), sky, 5.));
    let timer = Timer::new();

    let assets = three_rs::testing::three_js_dir().join("examples");
    let diffuse = TextureLoader::new()
        .load(assets.join("textures/water.jpg"))
        .unwrap();
    diffuse.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    diffuse.set_color_space(ColorSpace::NoColorSpace);
    let ice = triplanar_texture(&diffuse, None, None, float(1.))
        .add(Color::from_hex(0x0066ff))
        .mul(0.8);
    let objects = floating_ice(ice.clone());
    scene.add(&objects);
    let t = time().mul(0.8);
    let water = Mesh::new(
        Rc::new(box_geometry(50., 0.001, 50., 1, 1, 1)),
        water_material(t.clone()),
    );
    scene.add(&water);

    let fade = normal_world().y().mix(
        distance(position_world().y(), float(0.))
            .one_minus()
            .saturate(),
        0.,
    );
    let noise = voronoi3d(position_world().mul(6.), t);
    let mut pillar = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1., 0.);
    pillar.color_node = Some(fade.mix(ice.clone(), ice.add(noise)));
    let floor = Mesh::new(Rc::new(cylinder_geometry(1.1, 1.1, 10., 32)), pillar);
    floor.borrow_mut().position.y = -5.;
    floor.borrow_mut().receive_shadow = true;
    scene.add(&floor);

    let gltf = GltfLoader::load(assets.join("models/gltf/Michelle.glb")).expect("Michelle.glb");
    let model = gltf.scene.clone();
    model.traverse(&mut |node| {
        let mut object = node.borrow_mut();
        if object.is_mesh() {
            object.cast_shadow = true;
            object.receive_shadow = true;
        }
    });
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);
    scene.add(&model);

    // `new WebGPURenderer()`: no `antialias`.
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.;
    controls.max_distance = 10.;
    controls.max_polar_angle = PI * 0.9;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.;
    controls.target.set(0., 0.2, 0.);
    controls.update(&mut camera, None);

    // `waterMask`: whether the pixel is above the waterline.
    let water_mask = object_position(&camera.node)
        .y()
        .greater_than(screen_uv().y().sub(0.5).mul(camera.near));
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    scene_pass.texture_node("output");
    let depth = scene_pass.linear_depth_node("depth");
    let direction = water_mask.select(depth.remap_clamp(0.3, 0.5, 0., 1.), depth.mul(5.));
    // `gaussianBlur( scenePassColor )`, whose `directionNode` the page sets
    // afterwards. Its sigma is the default 4.
    let blur_pass = gaussian_blur(
        &scene_pass.texture(),
        Some(direction),
        4,
        GaussianBlurOptions::default(),
    );
    let vignette = distance(screen_uv(), float(0.5))
        .mul(1.35)
        .saturate()
        .one_minus();
    let image = blur_pass.node();
    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node =
        Some(water_mask.select(image.clone(), image.mul(sky).mul(vignette)));
    App {
        renderer,
        scene,
        camera,
        controls,
        objects,
        floor_position: 0.2,
        floor,
        water,
        model,
        mixer,
        scene_pass,
        blur_pass,
        render_pipeline,
        timer,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();
    app.controls.update(&mut app.camera.borrow_mut(), None);
    let delta = app.timer.get_delta();
    app.floor.borrow_mut().position.y = app.floor_position - 5.;
    app.mixer.update(delta);
    app.model.borrow_mut().position.y = app.floor_position;
    for (index, object) in app.objects.borrow().children.iter().enumerate() {
        let mut object = object.borrow_mut();
        object.position.y = (app.timer.get_elapsed() + (FIRST_ICE_ID + index) as f64).sin() * 0.3;
        let r = object.rotation;
        object.set_rotation(r.x, r.y + delta * 0.3, r.z);
    }
    // `GaussianBlurNode.updateBefore()`, which renders the scene pass on its
    // way, then the output quad.
    app.blur_pass.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.));
    let mut app = init();
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_backdrop_water.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
}
