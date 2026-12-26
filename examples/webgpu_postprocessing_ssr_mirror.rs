//! Port of `three.js/examples/webgpu_postprocessing_ssr_mirror.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! The steampunk camera on a mirror-metal disc. A pre-pass draws packed
//! normals, metalness/roughness and velocity; [`ssr`] traces the previous
//! frame's beauty through [`reprojected_beauty`]; the beauty pass's materials
//! then shade that reflection in place of the environment they would have
//! sampled (`builtinIndirectSpecularContext()`), and [`smaa`] anti-aliases
//! the result.
//!
//! The reflection is of the *previous* frame, so the first frame, which is
//! the one three's e2e harness takes, reflects a beauty pass nothing has
//! drawn yet. `docs/webgpu_postprocessing_ssr_mirror-progress.md` has what
//! that means for the grade.
//!
//! The page loads the model asynchronously; the port loads it synchronously,
//! after the floor is added, where the callback would run. The GUI is not
//! ported; its defaults are, through the page's own `updateParameters()` and
//! `updateOutput()`.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::circle_geometry;
use three_rs::loaders::GltfLoader;
use three_rs::materials::{MeshStandardNodeMaterial, Side, ToneMapping};
use three_rs::nodes::display::{reprojected_beauty, smaa, ssr, SmaaNode, SsrNode, SsrOptions};
use three_rs::nodes::mrt;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    distance, float, metalness, mix, normal_view, pack_normal_to_octahedral, roughness, sample,
    screen_uv, texture_uv, uniform_value, unpack_octahedral_to_normal, vec2_join, vec3_join,
};
use three_rs::nodes::velocity::{velocity, velocity_view_z};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::Background;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    pass, Color, Mesh, PassNode, PerspectiveCamera, RenderPipeline, Renderer, RendererParameters,
    RoomEnvironment, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `// renderer.setPixelRatio( window.devicePixelRatio )` — commented out on
/// the page, so the canvas is at CSS size.
pub const DPR: f64 = 1.0;

/// The page's `params`, the GUI's starting values. `roughness` (the model
/// folder's slider) is only read by the GUI, which is not ported.
pub struct Params {
    pub quality: f64,
    pub blur: bool,
    pub blur_quality: u32,
    pub max_distance: f64,
    pub intensity: f64,
    pub thickness: f64,
    pub binary_refine: bool,
    pub roughness: f64,
    pub enabled: bool,
}

pub const PARAMS: Params = Params {
    quality: 0.5,
    blur: true,
    blur_quality: 1,
    max_distance: 1.0,
    intensity: 1.0,
    thickness: 0.03,
    binary_refine: false,
    roughness: 1.0,
    enabled: true,
};

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub pre_pass: PassNode,
    pub beauty_pass: PassNode,
    pub reflection: SsrNode,
    /// The node `builtinIndirectSpecularContext()` is given.
    pub ssr_context: NodeRef,
    pub spatial_aa: SmaaNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(3.0, 2.0, 3.0);

    let mut scene = Scene::new();
    // `screenUV.distance( .5 ).remap( 0, 0.5 ).mix( color( 0x888877 ),
    // color( 0x776666 ) )`.
    let t = distance(screen_uv(), float(0.5)).remap(0.0, 0.5, 0.0, 1.0);
    scene.background = Some(Background::Node(mix(
        Color::from_hex(0x888877),
        Color::from_hex(0x776666),
        t,
    )));

    // Add a reflective plane under the camera.
    let floor_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 1.0);
    let floor = Mesh::new(Rc::new(circle_geometry(2.0, 64)), floor_material);
    {
        let mut object = floor.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(-std::f64::consts::FRAC_PI_2, rotation.y, rotation.z);
        object.position.y = -0.8;
    }
    scene.add(&floor);

    // `loader.load( 'models/gltf/steampunk_camera.glb', … )`: every material
    // is `FrontSide` to avoid overdraw.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/steampunk_camera.glb"))
        .expect("steampunk_camera.glb");
    for primitive in &gltf.primitives {
        if let Some(material) = primitive
            .node
            .borrow_mut()
            .mesh_mut()
            .and_then(|mesh| mesh.material.as_mut())
        {
            material.side = Side::Front;
        }
    }
    gltf.scene.borrow_mut().position.y = 0.1;
    scene.add(&gltf.scene);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.04).unwrap();
    scene.environment = Some(environment.handle());
    scene.environment_intensity = 1.25;

    // `new OrbitControls( camera, … )` is created after the pipeline on the
    // page; nothing between reads the camera's orientation, so the order of
    // the two is immaterial and the controls are made here, where the camera
    // is still unshared.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.update(&mut camera, None);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let render_pipeline = RenderPipeline::new();

    // The execution order for this pipeline is: Pre-Pass -> SSR -> Beauty ->
    // SMAA.

    // Pre-pass: provides the data SSR needs. The normals take the color
    // attachment, so the pre-pass does not compute lighting. `normalView`,
    // `metalness` and `roughness` are per-material expressions, so deferred
    // (`docs/nodes.md` §23).
    let mut pre_pass = pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_octahedral(normal_view()));
    pre_pass_mrt.set_deferred("metalrough", || vec2_join(vec![metalness(), roughness()]));
    pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
    pre_pass.set_mrt(pre_pass_mrt);

    // An attachment is a clone of the output as it is when first asked for,
    // so this order is the page's: `metalrough` before the output is made
    // nearest-filtered, `velocity` after it.
    let _ = pre_pass.texture_node("output");
    let _ = pre_pass.texture_node("depth");
    let pre_pass_metal_rough = pre_pass.texture_node("metalrough");

    // Octahedral normals can't be filtered across their folds.
    let normal_texture = pre_pass.texture_named("output");
    normal_texture.set_format(wgpu::TextureFormat::Rg16Float);
    normal_texture.set_min_filter(MinFilter::Nearest);
    normal_texture.set_mag_filter(TextureFilter::Nearest);

    // Optimize bandwidth: `UnsignedByteType`, `RGFormat`.
    pre_pass
        .texture_named("metalrough")
        .set_format(wgpu::TextureFormat::Rg8Unorm);

    pre_pass
        .texture_named("velocity")
        .set_format(wgpu::TextureFormat::Rgba16Float);

    let scene_normal = sample(move |uv| {
        unpack_octahedral_to_normal(texture_uv(&normal_texture, uv).swizzle("rg"))
    });

    // Beauty, defined before SSR since SSR needs it as a parameter.
    let beauty_pass = pass(scene.clone(), camera.clone());
    let _ = beauty_pass.texture_node("output");

    let reflection = ssr(
        &reprojected_beauty(&beauty_pass, &pre_pass),
        &pre_pass.depth_texture(),
        &scene_normal,
        SsrOptions::new()
            .with_metalness(pre_pass_metal_rough.x())
            .with_binary_refine(PARAMS.binary_refine),
        camera.clone(),
    );

    // The materials shade the reflection with their BRDF, blurred by their
    // own roughness, and fill the remaining coverage with the environment.
    let blur_enabled = uniform_value(Type::F32, vec![f64::from(u8::from(PARAMS.blur))]);
    let ssr_context = mix(
        reflection.sample(screen_uv()),
        reflection
            .blurred_texture_node(roughness())
            .sample(screen_uv()),
        blur_enabled,
    );

    let spatial_aa = smaa(&beauty_pass.texture());

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        pre_pass,
        beauty_pass,
        reflection,
        ssr_context,
        spatial_aa,
        render_pipeline,
    };
    update_parameters(&app);
    update_output(&mut app, PARAMS.enabled);
    app
}

/// The page's `updateParameters()`, with `params` as the GUI leaves them.
pub fn update_parameters(app: &App) {
    app.reflection.quality().set(vec![PARAMS.quality]);
    app.reflection.set_blur_quality(PARAMS.blur_quality);
    app.reflection.max_distance().set(vec![PARAMS.max_distance]);
    app.reflection.intensity().set(vec![PARAMS.intensity]);
    app.reflection.thickness().set(vec![PARAMS.thickness]);
    app.reflection.set_binary_refine(PARAMS.binary_refine);
}

/// The page's `updateOutput()`, for its `Beauty` view and its `enabled` box.
pub fn update_output(app: &mut App, enabled: bool) {
    if enabled {
        app.beauty_pass
            .set_context_indirect_specular(app.ssr_context.clone());
        app.render_pipeline.output_node = Some(app.spatial_aa.node());
    } else {
        app.beauty_pass.clear_context_indirect_specular();
        app.render_pipeline.output_node = Some(app.beauty_pass.node());
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);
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

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so the frame this writes does not depend on how long
    // `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_postprocessing_ssr_mirror.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
