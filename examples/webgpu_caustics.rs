//! Port of `three.js/examples/webgpu_caustics.html`, calling the three-rs API
//! in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A golden glass duck throws its caustics on a wooden floor. They are the
//! duck's `cast_shadow_node`: a photograph of some, looked up along the
//! refracted view ray and drawn from the light into the shadow map's colour
//! target, up to 26 times brighter than white, so that target is half float.
//! The floor is lit in that colour where it receives the shadow.
//!
//! `castShadowNode` is an `Fn()` on the page and here, so `normalView` is
//! made when the material is built. The duck's two sides are drawn apart, and
//! their normals point apart too.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::GltfLoader;
use three_rs::materials::Side;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    call, float, inline_fn, normal_view, position_local, position_view_direction, refract, texture,
    texture_uv, uniform_settable, vec2_join, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::{TextureType, Wrapping};
use three_rs::{
    plane_geometry, Color, ColorSpace, Mesh, MeshPhysicalNodeMaterial, MeshStandardNodeMaterial,
    ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene, SpotLight, Texture,
    TextureLoader,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `new TextureLoader().load( ... )` with `wrapS = wrapT = RepeatWrapping`.
fn load(file: &str) -> Texture {
    let map = TextureLoader::new()
        .load(examples_dir().join("textures").join(file))
        .unwrap_or_else(|error| panic!("{file}: {error}"));
    map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    map
}

/// `causticMap`
pub fn load_caustic_map() -> Texture {
    let map = load("opengameart/Caustic_Free.jpg");
    map.set_color_space(ColorSpace::Srgb);
    map
}

/// The page's `duck.material`, with the settable `causticOcclusion` and
/// caustic colour.
pub fn duck_material(caustic_map: &Texture) -> (MeshPhysicalNodeMaterial, [SettableValue; 2]) {
    let color = Color::from_hex(0xffd700);
    let ior = 1.5;

    let mut material = MeshPhysicalNodeMaterial::physical(color, 0.1, 0.0);
    material.side = Side::Double;
    material.transparent = true;
    material.transmission = 1.0;
    material.thickness = 0.25;
    material.ior = ior;

    // tsl shader

    let (caustic_occlusion, caustic_occlusion_value) = uniform_settable(Type::F32, vec![20.0]);
    let (caustic_color, caustic_color_value) =
        uniform_settable(Type::Vec3, color.to_array().to_vec());

    // optional: add some distortion to the geometry shadow position if needed
    let cast_shadow_position = inline_fn(0, Type::Vec3, |_| position_local());
    material.cast_shadow_position_node = Some(call(&cast_shadow_position, vec![]));

    let caustic_map = caustic_map.clone();
    let cast_shadow = inline_fn(0, Type::Vec3, move |_| {
        let refraction_vector = refract(
            position_view_direction().negate(),
            normal_view(),
            float(1.0).div(ior),
        )
        .normalize();
        let view_z = normal_view().z().pow(caustic_occlusion.clone());

        let texture_uv_node = refraction_vector.xy().mul(0.6);

        let offset = normal_view().z().pow(-0.9).mul(0.004);
        let at = |x: NodeRef, y: NodeRef| {
            texture_uv(&caustic_map, texture_uv_node.add(vec2_join(vec![x, y])))
        };

        let caustic_projection = vec3_join(vec![
            at(offset.negate(), float(0.0)).x(),
            at(float(0.0), offset.negate()).y(),
            at(offset.clone(), offset.clone()).z(),
        ]);

        caustic_projection
            .mul(view_z.mul(25.0))
            .add(view_z)
            .mul(caustic_color.clone())
    });
    material.cast_shadow_node = Some(call(&cast_shadow, vec![]));

    (material, [caustic_occlusion_value, caustic_color_value])
}

/// The page's `glassMaterial`.
pub fn glass_material(color_map: &Texture) -> MeshPhysicalNodeMaterial {
    let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 0.1, 0.0);
    material.map = Some(color_map.clone());
    material.side = Side::Double;
    material.transparent = true;
    material.transmission = 1.0;
    material.ior = 1.5;
    material.cast_shadow_node = Some(vec4_join(vec![texture(color_map).rgb(), float(0.8)]));
    material
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// `gltf`, the duck file's scene.
    pub gltf: ObjectRef,
    pub glass: ObjectRef,
    /// "caustic occlusion", 0 to 20.
    pub caustic_occlusion: SettableValue,
    /// The caustics' copy of the duck's colour. Change it with
    /// [`set_material_color`].
    pub caustic_color: SettableValue,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.025, 5.0);
    camera.node.borrow_mut().position.set(-0.5, 0.35, 0.2);

    let scene = Scene::new();

    // light

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(0.2, 0.3, 0.2);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.angle = std::f64::consts::PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_type = TextureType::HalfFloat; // For HDR Caustics
        shadow.map_size.set(1024.0, 1024.0);
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(1.0);
        shadow.intensity = 0.95;
    }
    scene.add(&spot_light);

    // model / textures

    // The loader decodes the file's Draco meshes itself.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/duck.glb"))
        .expect("duck.glb")
        .scene;
    gltf.borrow_mut().scale.set(0.5, 0.5, 0.5);
    scene.add(&gltf);

    let caustic_map = load_caustic_map();

    // objects / material

    let (material, [caustic_occlusion, caustic_color]) = duck_material(&caustic_map);
    {
        let duck = gltf.children()[0].clone();
        let mut duck = duck.borrow_mut();
        duck.mesh_mut().expect("a mesh").material = Some(material);
        duck.cast_shadow = true;
    }

    // glass

    let color_map = load("colors.png");
    color_map.set_color_space(ColorSpace::Srgb);

    let glass = Mesh::new(
        Rc::new(plane_geometry(0.2, 0.2, 1, 1)),
        glass_material(&color_map),
    );
    {
        let mut glass = glass.borrow_mut();
        glass.position.y = 0.1;
        glass.cast_shadow = true;
        glass.visible = false;
    }
    scene.add(&glass);

    // ground

    let map = load("hardwood2_diffuse.jpg");
    map.set_repeat(10.0, 10.0);

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0x999999), 1.0, 0.0);
    material.map = Some(map);

    let ground = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    {
        let mut ground = ground.borrow_mut();
        ground.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        ground.receive_shadow = true;
    }
    scene.add(&ground);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_transmitted = true;

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_distance = 3.0;
    controls.max_polar_angle = std::f64::consts::FRAC_PI_2;

    App {
        renderer,
        scene,
        camera: Rc::new(RefCell::new(camera)),
        controls,
        gltf,
        glass,
        caustic_occlusion,
        caustic_color,
    }
}

/// The "material color" control. The page's `uniform( duck.material.color )`
/// holds the material's own colour object; here the caustics have a copy.
pub fn set_material_color(app: &mut App, color: Color) {
    app.caustic_color.set(color.to_array().to_vec());
    let duck = app.gltf.children()[0].clone();
    let mut duck = duck.borrow_mut();
    duck.payload.material_mut().expect("a mesh").color = color;
}

/// The "model" control: the glass pane, or the duck.
pub fn show_glass(app: &mut App, glass: bool) {
    app.gltf.children()[0].borrow_mut().visible = !glass;
    app.glass.borrow_mut().visible = glass;
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for mesh in app.gltf.children() {
        let mut mesh = mesh.borrow_mut();
        let rotation = mesh.rotation;
        mesh.set_rotation(rotation.x, rotation.y - 0.01, rotation.z);
    }

    app.controls.update(&mut app.camera.borrow_mut(), None);

    app.renderer.render(&app.scene, &app.camera);
}

/// The page's `onWindowResize()`.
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

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_caustics.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
