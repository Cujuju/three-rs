//! Port of `three.js/examples/webgpu_cubemap_dynamic.html` (r188).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A metal sphere reflects a box and a torus knot circling it. Every frame a
//! `CubeCamera` captures the scene without the sphere into a half-float cube,
//! and the sphere's `envMap` is the PMREM of that capture: `CubeCamera.update()`
//! sets `needsPMREMUpdate`, so the PMREM is filtered again each frame.
//!
//! The first version of this port is Kam's, from #367.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{icosahedron_geometry, torus_knot_geometry};
use three_rs::loaders::HdrCubeTextureLoader;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::{
    box_geometry, Background, Color, CubeCamera, CubeRenderTarget, Mesh, MeshStandardNodeMaterial,
    MinFilter, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene, TextureFilter,
    TextureLoader, TextureType, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`, which `animate` turns.
    pub controls: OrbitControls,
    pub sphere: ObjectRef,
    pub cube: ObjectRef,
    pub torus: ObjectRef,
    pub cube_camera: CubeCamera,
    /// The PMREM of the pisa cube: `scene.environment` and `material2.envMap`.
    pub environment: PmremEnvironment,
    /// The PMREM of `cubeRenderTarget.texture`: `material.envMap`.
    pub reflection: PmremEnvironment,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.z = 75.0;

    let mut scene = Scene::new();

    let textures = three_rs::testing::three_js_dir().join("examples/textures");
    let uv_texture = TextureLoader::new()
        .load(textures.join("uv_grid_opengl.jpg"))
        .unwrap();

    let texture = HdrCubeTextureLoader::new()
        .set_path(textures.join("cube/pisaHDR"))
        .load(["px.hdr", "nx.hdr", "py.hdr", "ny.hdr", "pz.hdr", "nz.hdr"])
        .unwrap();
    texture.set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);

    let environment = PmremEnvironment::new(&texture);
    scene.background = Some(Background::CubeTexture(texture));
    scene.environment = Some(environment.handle());

    let cube_render_target = CubeRenderTarget::new(256, TextureType::HalfFloat).unwrap();
    cube_render_target
        .texture
        .set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);
    cube_render_target.texture.set_generate_mipmaps(true);
    let reflection = PmremEnvironment::new(&cube_render_target.texture);
    let cube_camera = CubeCamera::new(1.0, 1000.0, cube_render_target);

    let white = Color::from_hex(0xffffff);
    let mut material = MeshStandardNodeMaterial::standard(white, 0.05, 1.0);
    material.pmrem_env = Some(reflection.handle());

    let sphere = Mesh::new(Rc::new(icosahedron_geometry(15.0, 8)), material);
    scene.add(&sphere);

    let mut material1 = MeshStandardNodeMaterial::standard(white, 0.1, 0.0);
    material1.map = Some(uv_texture.clone());

    let mut material2 = MeshStandardNodeMaterial::standard(white, 0.1, 0.0);
    material2.map = Some(uv_texture);
    material2.pmrem_env = Some(environment.handle());

    let cube = Mesh::new(Rc::new(box_geometry(15.0, 15.0, 15.0, 1, 1, 1)), material1);
    scene.add(&cube);

    let torus = Mesh::new(
        Rc::new(torus_knot_geometry(8.0, 3.0, 128, 16, 2.0, 3.0)),
        material2,
    );
    scene.add(&torus);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.auto_rotate = true;

    App {
        renderer,
        scene,
        camera,
        controls,
        sphere,
        cube,
        torus,
        cube_camera,
        environment,
        reflection,
    }
}

/// The page's `cubeCamera.update( renderer, scene )` between
/// `material.visible = false` and `true`, with the `PMREMNode.updateBefore()`s
/// around it: the pisa cube's before the first face reads it, the capture's
/// once there is one.
pub fn capture(app: &mut App) {
    app.environment.update(&mut app.renderer).unwrap();

    set_material_visible(&app.sphere, false);
    app.cube_camera.update(&mut app.renderer, &mut app.scene);
    set_material_visible(&app.sphere, true);

    app.reflection.update(&mut app.renderer).unwrap();
}

/// `material.visible = value`, on the sphere's material.
fn set_material_visible(object: &ObjectRef, visible: bool) {
    let mut object = object.borrow_mut();
    let material = object.payload.material_mut().expect("the sphere is a mesh");
    material.visible = visible;
}

/// The page's `animation( msTime )`.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms() / 1000.0;

    for (object, time) in [(&app.cube, time), (&app.torus, time + 10.0)] {
        let mut object = object.borrow_mut();
        object
            .position
            .set(time.cos() * 30.0, time.sin() * 30.0, time.sin() * 30.0);
        let rotation = object.rotation;
        object.set_rotation(rotation.x + 0.02, rotation.y + 0.03, rotation.z);
    }

    capture(app);

    app.controls.update(&mut app.camera, None);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResized()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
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
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_cubemap_dynamic.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
