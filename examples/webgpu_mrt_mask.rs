//! Port of `three.js/examples/webgpu_mrt_mask.html`, calling the three-rs API
//! in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a pixel ratio of 1.
//!
//! The scene pass draws two attachments, `output` and `mask`. The mask is
//! empty unless a material's own `mrtNode` fills it: Michelle writes her
//! colour plus one, the blue sphere its colour, the other three spheres
//! nothing. The mask is blurred and added to the picture, so only those two
//! glow.
//!
//! * **`output.renderOutput()` in the pass's MRT.** It takes the tone mapping
//!   and colour space of the builder it is built in, and a pass draws in the
//!   working colour space without tone mapping, so all it does there is clamp
//!   the alpha. The port names the two ([`render_output_to`]).
//! * **`gaussianBlur( maskPass, 1, 20 )`.** [`GaussianBlurNode`] is not one of
//!   the nodes the renderer runs on its own, so `animate()` draws it before
//!   the pipeline; its first pass renders the scene pass.
//! * **The graded time is zero**, as in `webgpu_backdrop`: Michelle stands in
//!   her first keyframe and the spheres have not turned.
//! * The controls' `start` / `end` listeners stop and restart the spheres'
//!   rotation while dragging; no host here sends them, so `rotate` stays true.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::core::{Object3D, ObjectRef};
use three_rs::geometries::sphere_geometry;
use three_rs::loaders::GltfLoader;
use three_rs::materials::{render_output, render_output_to};
use three_rs::math::math_utils::deg_to_rad;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{output_property, screen_uv, vec4};
use three_rs::nodes::{mrt, MrtNode, NodeRef};
use three_rs::renderer::{pass, PassNode, RenderPipeline};
use three_rs::{
    Background, Color, ColorSpace, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, SpotLight, Timer, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub scene_pass: PassNode,
    pub blur_pass: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
    /// The page's module-level `spheres` group.
    pub spheres: ObjectRef,
    /// The page's module-level `mixer`.
    pub mixer: AnimationMixer,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// The page's module-level `rotate`: false while the controls are dragged.
    pub rotate: bool,
}

/// `scenePass.setMRT( mrt( { output: output.renderOutput(), mask: vec4( 0 ) } ) )`.
pub fn scene_mrt() -> MrtNode {
    mrt(vec![
        (
            "output",
            render_output_to(
                output_property(),
                ToneMapping::None,
                ColorSpace::LinearSrgb,
                true,
                false,
            ),
        ),
        // empty as default, custom materials can set this
        ("mask", vec4(0.0, 0.0, 0.0, 0.0)),
    ])
}

/// Michelle's `material.mrtNode = mrt( { mask: output.add( 1 ) } )`.
pub fn michelle_mrt() -> MrtNode {
    mrt(vec![("mask", output_property().add(1.0))])
}

/// `addSphere( color, mrtNode )` for each of the four, in the page's order.
pub fn sphere_materials() -> Vec<MeshBasicNodeMaterial> {
    [
        (0x0000ff, Some(mrt(vec![("mask", output_property())]))),
        (0x00ff00, None),
        (0xff0000, None),
        (0x00ffff, None),
    ]
    .into_iter()
    .map(|(color, mrt_node)| {
        let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(color), 1.0, 0.0);
        material.mrt_node = mrt_node;
        material
    })
    .collect()
}

/// `colorPass.add( gaussianBlur( maskPass, 1, 20 ).mul( .3 ) ).renderOutput()`,
/// whose context is the pipeline's: the renderer's tone mapping, and sRGB.
pub fn output_node(color_pass: NodeRef, blur: NodeRef, tone_mapping: ToneMapping) -> NodeRef {
    render_output(color_pass.add(blur.mul(0.3)), tone_mapping)
}

pub fn init() -> App {
    let three = three_rs::testing::three_js_dir();

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 100.0);
    camera.node.borrow_mut().position.set(1.0, 2.0, 3.0);

    let mut scene = Scene::new();
    // `screenUV.y.mix( color( 0x66bbff ), color( 0x4466ff ) ).mul( .05 )`
    scene.background = Some(Background::Node(
        screen_uv()
            .y()
            .mix(Color::from_hex(0x66bbff), Color::from_hex(0x4466ff))
            .mul(0.05),
    ));
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    let timer = Timer::new();

    // lights
    //
    // `light.power = 2000` is `SpotLight`'s setter for
    // `intensity = power / PI`; the division is here.
    let light = SpotLight::new(Color::from_hex(0xffffff), 2000.0 / PI);
    camera.node.add(&light);
    scene.add(&camera.node);

    let gltf = GltfLoader::load(three.join("examples/models/gltf/Michelle.glb"))
        .expect("three-rs: Michelle.glb loads");

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));

    // `object.children[ 0 ].children[ 0 ].material`.
    let body = gltf.scene.children()[0].children()[0].clone();
    {
        let mut body = body.borrow_mut();
        let mesh = body
            .mesh_mut()
            .expect("Michelle's first child's child is a mesh");
        let material = mesh.material.as_mut().expect("a mesh material");
        // add glow effect
        material.mrt_node = Some(michelle_mrt());
    }

    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    scene.add(&gltf.scene);

    // spheres

    let geometry = Rc::new(sphere_geometry(0.3, 32, 16));

    let spheres = Object3D::default().into_node();
    scene.add(&spheres);

    for material in sphere_materials() {
        let distance = 1.0;
        let id = spheres.children().len();
        let rotation = deg_to_rad(id as f64 * 90.0);

        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut()
            .position
            .set(rotation.cos() * distance, 1.0, rotation.sin() * distance);

        spheres.add(&mesh);
    }

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 0.4;

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    scene_pass.set_mrt(scene_mrt());

    let color_pass = scene_pass.node();
    // `getTextureNode( 'mask' )` makes the pass render for whoever samples the
    // texture; the port's blur takes the texture itself.
    scene_pass.texture_node("mask");
    let mask_pass = scene_pass.texture_named("mask");

    // The direction `1` is `None`: see [`gaussian_blur`].
    let blur_pass = gaussian_blur(&mask_pass, None, 20, GaussianBlurOptions::default());

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_color_transform = false;
    render_pipeline.output_node = Some(output_node(
        color_pass,
        blur_pass.node(),
        renderer.tone_mapping,
    ));

    // controls

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 1.0, 0.0);
    controls.update(&mut camera.borrow_mut(), None);

    App {
        renderer,
        scene,
        camera,
        controls,
        scene_pass,
        blur_pass,
        render_pipeline,
        spheres,
        mixer,
        timer,
        rotate: true,
    }
}

/// The page's `animate()`. `timer.getDelta()` is 0 on the graded frame and on
/// the steady frames, so the pose and the spheres do not move.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    app.mixer.update(delta);

    if app.rotate {
        let mut spheres = app.spheres.borrow_mut();
        let r = spheres.rotation;
        spheres.set_rotation(r.x, r.y + delta * 0.5, r.z);
    }

    app.blur_pass.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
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
        .unwrap_or_else(|| "target/webgpu_mrt_mask.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
