//! Port of `three.js/examples/webgpu_skinning_instancing.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Things the page does that are easy to lose:
//!
//! * **One skeleton poses all thirty copies.** The page sets
//!   `isInstancedMesh`, `instanceMatrix` and `count` on the glTF's
//!   `SkinnedMesh`, so the vertex stage skins first and places the instance
//!   second. The offsets are in the mesh's own space, in centimetres and with
//!   z up, which is why the rows go *down* `y` by 200.
//! * **`range()` hashes `Object3D.id`** into the colours and the metalness, so
//!   they depend on how many objects the page made before Michelle. The glTF
//!   arrives after `init()` has returned, so the renderer and the pipeline
//!   have taken their ids first; `three_objects()` takes them here.
//! * **The blur is depth-directed.** `directionNode` is the pass's linear
//!   depth through `remapClamp( .15, .3 )`: the near copies are sharp and the
//!   far ones a full texel step a tap. The page assigns it after the
//!   constructor, which is the same graph.
//! * **The graded time is zero**, so `oscSine( time * .1 )` is zero: every copy
//!   is white with no metalness, and the pose is the clip's first keyframe (see
//!   `webgpu_skinning`). The random colours only show in later frames.
//!
//! The `resize` listener does not fire.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::core::Object3D;
use three_rs::loaders::GltfLoader;
use three_rs::materials::MeshStandardNodeMaterial;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{color, mix, osc_sine, range, time};
use three_rs::objects::InstancedBufferAttribute;
use three_rs::Timer;
use three_rs::{
    pass, plane_geometry, Color, Matrix4, Mesh, MeshBasicNodeMaterial, PassNode, PerspectiveCamera,
    PointLight, RenderPipeline, Renderer, RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const instanceCount = 30;`
pub const INSTANCE_COUNT: usize = 30;

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's module-level `mixer`.
    pub mixer: AnimationMixer,
    /// The page's module-level `timer`.
    pub timer: Timer,
    pub scene_pass: PassNode,
    pub scene_pass_color_blurred: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// Takes the ids of `count` `Object3D`s that three.js constructs and the port
/// has no counterpart of, so that the next one made has three's number.
fn three_objects(count: usize) {
    for _ in 0..count {
        let _ = Object3D::default();
    }
}

/// `child.material = new THREE.MeshStandardNodeMaterial();` and the lines that
/// fill it. Split out so `tests/nodes_display_wgsl.rs` builds the graph the
/// frame draws without a GPU.
pub fn material() -> MeshBasicNodeMaterial {
    let osc_node = osc_sine(time().mul(0.1));

    // random colors between instances from 0x000000 to 0xFFFFFF
    let random_colors = range(Color::from_hex(0x000000), Color::from_hex(0xffffff));

    // random [ 0, 1 ] values between instances
    let random_metalness = range(0.0, 1.0);

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.1, 0.0);
    material.metalness_node = Some(mix(0.0, random_metalness, osc_node.clone()));
    material.color_node = Some(mix(color(0xffffff), random_colors, osc_node));
    material
}

/// `child.instanceMatrix`: the `dummy`'s matrix for each of the instances.
fn instance_matrix() -> InstancedBufferAttribute {
    let mut array = Vec::with_capacity(INSTANCE_COUNT * 16);
    for i in 0..INSTANCE_COUNT {
        let mut matrix = Matrix4::identity();
        matrix.make_translation(-200.0 + (i % 5) as f64 * 70.0, (i / 5) as f64 * -200.0, 0.0);
        array.extend(matrix.elements.iter().map(|&v| v as f32));
    }
    InstancedBufferAttribute::new(array, 16)
}

/// The page's `gaussianBlur( scenePassColor )` and the `directionNode` it
/// assigns.
pub fn blur(scene_pass: &PassNode) -> GaussianBlurNode {
    let scene_pass_depth = scene_pass
        .linear_depth_node("depth")
        .remap_clamp(0.15, 0.3, 0.0, 1.0);

    gaussian_blur(
        &scene_pass.texture(),
        Some(scene_pass_depth),
        4,
        GaussianBlurOptions::default(),
    )
}

pub fn init() -> App {
    // `GaussianBlurNode.js`' module-level `_quadMesh`.
    three_objects(1);

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 40.0);
    camera.node.borrow_mut().position.set(1.0, 2.0, 3.0);

    let scene = Scene::new();
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    let timer = Timer::new();

    // lights
    //
    // `light.power = 400` is `PointLight`'s setter for
    // `intensity = power / ( 4 * PI )`.
    let center_light = PointLight::new(Color::from_hex(0xff9900), 400.0 / (4.0 * PI), 100.0);
    center_light.borrow_mut().position.y = 4.5;
    center_light.borrow_mut().position.z = -2.0;
    scene.add(&center_light);

    let camera_light = PointLight::new(Color::from_hex(0x0099ff), 400.0 / (4.0 * PI), 100.0);
    camera.node.add(&camera_light);
    scene.add(&camera.node);

    let mut geometry = plane_geometry(1000.0, 1000.0, 1, 1);
    geometry.rotate_x(-PI / 2.0);

    let mut plane_material = MeshBasicNodeMaterial::new();
    plane_material.color = Color::from_hex(0x000000);
    let plane = Mesh::new(Rc::new(geometry), plane_material);
    scene.add(&plane);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // post processing

    let camera = Rc::new(RefCell::new(camera));
    let scene = Rc::new(RefCell::new(scene));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color_blurred = blur(&scene_pass);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color_blurred.node());

    // `loader.load( 'models/gltf/Michelle.glb', function ( gltf ) { … } )`: the
    // callback runs once the file is in, after all of the above.

    // Three has made five objects the port has not: the camera in each of the
    // two `PointLightShadow`s, the renderer's `XRManager`'s two eyes and the
    // `RenderPipeline`'s quad. With them the skin is object 86, as on the page.
    three_objects(5);
    let gltf = GltfLoader::load(
        three_rs::testing::three_js_dir().join("examples/models/gltf/Michelle.glb"),
    )
    .expect("three-rs: Michelle.glb loads");
    let object = gltf.scene.clone();

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));

    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    object.traverse(&mut |child| {
        let mut child = child.borrow_mut();
        let Some(skin) = child.payload.skinned_mesh_mut() else {
            return;
        };

        skin.mesh.material = Some(material());

        // `isInstancedMesh`, `instanceMatrix`, `instanceColor` and `count`.
        skin.instance_matrix = Some(instance_matrix());
        skin.mesh.count = Some(INSTANCE_COUNT);
    });

    scene.borrow_mut().add(&object);

    App {
        renderer,
        scene,
        camera,
        mixer,
        timer,
        scene_pass,
        scene_pass_color_blurred,
        render_pipeline,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    app.mixer.update(delta);

    app.scene_pass_color_blurred.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_skinning_instancing.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
