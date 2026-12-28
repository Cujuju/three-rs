//! Port of `three.js/examples/webgpu_materials_envmaps_bpcem.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Box projected cube environment mapping: a polished lava floor in a room of
//! brick walls and two area lights. The room is captured once by a
//! `CubeCamera`, and the floor reads its PMREM along
//! `getParallaxCorrectNormal( reflectVector, … )`, which bends the lookup so
//! that the reflection meets the walls where they stand.
//!
//! The page's panel is [`set_box_projected`] and [`App::roughness`].
//!
//! Things the page does that are easy to lose:
//!
//! * **The capture is taken from the floor's own position, with the floor
//!   hidden**, once, before the first frame. The position `init()` first gives
//!   the camera, `( 0, -100, 0 )`, is never used.
//! * **The PMREM is read along one direction for both terms.** The `uvNode`
//!   given to `pmremTexture()` replaces the direction `EnvironmentNode` would
//!   have used, for the radiance and for the irradiance; only the level is
//!   still the material's.

use std::f64::consts::{FRAC_PI_2, PI};
use std::path::PathBuf;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::RectAreaLightHelper;
use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::lights::RectAreaLightNode;
use three_rs::materials::environment::EnvironmentNode;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    bump_map, float, get_parallax_correct_normal, reflect_vector, texture, uniform_value, vec3,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::{MinFilter, Texture, TextureFilter, TextureType, Wrapping};
use three_rs::{
    plane_geometry, Color, ColorSpace, CubeCamera, CubeRenderTarget, Mesh,
    MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, RectAreaLight, Renderer,
    RendererParameters, Scene, TextureLoader, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub cube_camera: CubeCamera,
    /// The PMREM of the cube camera's render target.
    pub environment: PmremEnvironment,
    pub ground_plane: ObjectRef,
    /// `roughnessUniform`.
    pub roughness: NodeRef,
    /// `params[ 'box projected' ]`.
    box_projected: bool,
    /// Whichever of `defaultMat` and `boxProjectedMat` the floor is not
    /// wearing.
    other_material: Option<MeshStandardNodeMaterial>,
}

fn examples_dir() -> PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's `defaultMat`, or its `boxProjectedMat`.
pub fn ground_material(
    environment: &PmremEnvironment,
    r_map: &Texture,
    roughness: &NodeRef,
    box_projected: bool,
) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let pmrem = environment.handle();
    material.env_node = Some(EnvironmentNode::new(move |uv, level| {
        let uv = match box_projected {
            true => get_parallax_correct_normal(
                reflect_vector(),
                vec3(200.0, 200.0, 100.0),
                vec3(0.0, -50.0, 0.0),
            ),
            false => uv,
        };
        pmrem.sample(uv, level)
    }));
    material.roughness_node = Some(texture(r_map).mul(roughness.clone()));
    material.metalness_node = Some(float(1.0));
    material
}

pub fn init() -> App {
    RectAreaLightNode::set_ltc(RectAreaLightTexturesLib::init());

    // scene
    let scene = Scene::new();

    // camera
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 200.0, -200.0);

    // cube camera for environment map
    let render_target = CubeRenderTarget::new(512, TextureType::HalfFloat).unwrap();
    render_target
        .texture
        .set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);
    render_target.texture.set_generate_mipmaps(true);

    let environment = PmremEnvironment::new(&render_target.texture);
    let cube_camera = CubeCamera::new(1.0, 1000.0, render_target);
    cube_camera.node.borrow_mut().position.set(0.0, -100.0, 0.0);

    // ground floor ( with box projected environment mapping )
    let loader = TextureLoader::new();
    let load = |path: &str| loader.load(examples_dir().join(path)).unwrap();
    let r_map = load("textures/lava/lavatile.jpg");
    r_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    r_map.set_repeat(2.0, 1.0);

    let roughness = uniform_value(Type::F32, vec![0.25]);

    let default_mat = ground_material(&environment, &r_map, &roughness, false);
    let box_projected_mat = ground_material(&environment, &r_map, &roughness, true);

    let ground_plane = Mesh::new(
        Rc::new(plane_geometry(200.0, 100.0, 100, 1)),
        box_projected_mat,
    );
    ground_plane.borrow_mut().rotate_x(-FRAC_PI_2);
    ground_plane.borrow_mut().position.set(0.0, -49.0, 0.0);
    scene.add(&ground_plane);

    // walls
    let diffuse_tex = load("textures/brick_diffuse.jpg");
    let bump_tex = load("textures/brick_bump.jpg");
    diffuse_tex.set_color_space(ColorSpace::Srgb);

    let wall_mat = wall_material(&diffuse_tex, &bump_tex);
    let plane_geo = Rc::new(plane_geometry(100.0, 100.0, 1, 1));

    for (x, z, rotation) in [
        (-50.0, -50.0, 0.0),      // planeBack1
        (50.0, -50.0, 0.0),       // planeBack2
        (-50.0, 50.0, PI),        // planeFront1
        (50.0, 50.0, PI),         // planeFront2
        (100.0, 0.0, -FRAC_PI_2), // planeRight
        (-100.0, 0.0, FRAC_PI_2), // planeLeft
    ] {
        let plane = Mesh::new(plane_geo.clone(), wall_mat.clone());
        plane.borrow_mut().position.x = x;
        plane.borrow_mut().position.z = z;
        if rotation != 0.0 {
            plane.borrow_mut().rotate_y(rotation);
        }
        scene.add(&plane);
    }

    // area lights
    let (width, height, intensity) = (50.0, 50.0, 5.0);

    // blueRectLight, redRectLight
    for (hex, x) in [(0x9aaeff, -99.0), (0xf3aaaa, 99.0)] {
        let light = RectAreaLight::new(Color::from_hex(hex), intensity, width, height);
        light.borrow_mut().position.set(x, 5.0, 0.0);
        light.look_at(&Vector3::new(0.0, 5.0, 0.0));
        scene.add(&light);

        // The lights never move, so the matrices the helper writes when it is
        // made are the ones its `updateMatrixWorld()` would write each frame.
        let helper = RectAreaLightHelper::new(&light, Some(Color::from_hex(0xffffff)));
        light.add(&helper.node);
    }

    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, -10.0, 0.0);
    controls.max_distance = 400.0;
    controls.min_distance = 10.0;

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        cube_camera,
        environment,
        ground_plane,
        roughness,
        box_projected: true,
        other_material: Some(default_mat),
    };

    update_cube_map(&mut app);
    app.controls.update(&mut app.camera, None);

    app
}

/// The page's `wallMat`.
pub fn wall_material(diffuse_tex: &Texture, bump_tex: &Texture) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.color_node = Some(texture(diffuse_tex));
    material.normal_node = Some(bump_map(bump_tex, float(5.0)));
    material
}

/// The page's `updateCubeMap()`.
fn update_cube_map(app: &mut App) {
    app.ground_plane.borrow_mut().visible = false;

    app.cube_camera.node.borrow_mut().position = app.ground_plane.borrow().position;

    app.cube_camera.update(&mut app.renderer, &mut app.scene);

    app.ground_plane.borrow_mut().visible = true;
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    // `PMREMNode.updateBefore()`, which three's renderer calls for the floor.
    app.environment.update(&mut app.renderer).unwrap();

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The panel's 'box projected'.
pub fn set_box_projected(app: &mut App, value: bool) {
    if value != app.box_projected {
        app.box_projected = value;
        let mut ground_plane = app.ground_plane.borrow_mut();
        let mesh = ground_plane.mesh_mut().expect("the floor is a mesh");
        std::mem::swap(&mut mesh.material, &mut app.other_material);
    }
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

/// The controls and the camera at once, which the controls' event handlers
/// need and a host holding only `&mut App` cannot borrow.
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
        .unwrap_or_else(|| "target/webgpu_materials_envmaps_bpcem.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
