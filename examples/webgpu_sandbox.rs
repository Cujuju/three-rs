//! Port of three.js/examples/webgpu_sandbox.html. Seven independent node
//! materials share one scene, including a vertex texture fetch, a compressed
//! texture with animated emission and alpha test, point and line draws, and a
//! box that morphs into a sphere while its vertex colours go from red to blue.

use std::rc::Rc;
use three_rs::addons::controls::OrbitControls;
use three_rs::core::BufferAttribute;
use three_rs::geometries::{box_geometry, box_geometry_default};
use three_rs::nodes::tsl::{
    attribute, checker, mix, normal_local, osc_sine, position_local, texture, texture_uv, time, uv,
    vec2,
};
use three_rs::nodes::Type;
use three_rs::testing::DeterministicRandom;
use three_rs::textures::{Texture, Wrapping};
use three_rs::utils::now_ms;
use three_rs::{
    plane_geometry, sphere_geometry, BufferGeometry, Color, Ktx2Loader, Line,
    LineBasicNodeMaterial, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Points,
    PointsNodeMaterial, Renderer, RendererParameters, Scene, TextureLoader, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
pub const DPR: f64 = 1.;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub cube: ObjectRef,
    pub morph_mesh: ObjectRef,
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(70., INNER_WIDTH / INNER_HEIGHT, 0.1, 10.);
    camera.node.borrow_mut().position.z = 4.;
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x222222));

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let textures = three_rs::testing::three_js_dir().join("examples/textures");
    let loader = TextureLoader::new();
    let grid = loader.load(textures.join("uv_grid_opengl.jpg")).unwrap();
    grid.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    let transition = loader
        .load(textures.join("transition/transition1.png"))
        .unwrap();
    transition.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    let compressed = Ktx2Loader::new()
        .detect_support(&renderer)
        .load(textures.join("ktx2/2d_uastc.ktx2"))
        .and_then(|ktx| ktx.into_texture())
        .unwrap();

    let animated_uv = uv().add(time().mul(vec2(-0.5, 0.1)));
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(mix(
        texture_uv(&grid, animated_uv.clone()),
        checker(animated_uv),
        0.5,
    ));
    let cube = Mesh::new(Rc::new(box_geometry_default()), material);
    cube.borrow_mut().position.set(-1., 1., 0.);
    scene.add(&cube);

    // One sample node supplies both the displacement distance in the vertex
    // shader and the surface brightness in the fragment shader.
    let mut material = MeshBasicNodeMaterial::new();
    let height = texture(&transition).x().mul(0.25);
    material.position_node = Some(position_local().add(normal_local().mul(height.clone())));
    material.color_node = Some(height);
    let sphere = Mesh::new(Rc::new(sphere_geometry(0.5, 64, 64)), material);
    sphere.borrow_mut().position.set(-3., -1., 0.);
    scene.add(&sphere);

    let data = Texture::data_rgba8(512, 512, [255, 0, 0, 255].repeat(512 * 512));
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(texture(&data).add(Color::from_hex(0x0000ff)));
    material.transparent = true;
    let plane = Mesh::new(Rc::new(plane_geometry(1., 1., 1, 1)), material);
    plane.borrow_mut().position.set(-1., -1., 0.);
    scene.add(&plane);

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(texture(&compressed));
    material.emissive_node =
        Some(osc_sine(time()).mix(Color::from_hex(0x663300), Color::from_hex(0x0000ff)));
    material.alpha_test_node = Some(osc_sine(time()));
    material.transparent = true;
    // KTX2 has flipY=false, so the page reverses the geometry's UVs.
    let mut geometry = plane_geometry(1., 1., 1, 1);
    let uvs = geometry.get_attribute_mut("uv").unwrap();
    for i in 0..uvs.count() {
        uvs.set_y(i, 1. - uvs.get_y(i));
    }
    let plate = Mesh::new(Rc::new(geometry), material);
    plate.borrow_mut().position.set(-3., 1., 0.);
    scene.add(&plate);

    let mut random = DeterministicRandom::new();
    let mut coord = || random.next() - 0.5;
    let points: Vec<_> = (0..1000)
        .map(|_| Vector3::new(coord(), coord(), coord()))
        .collect();
    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(&points);
    let mut material = PointsNodeMaterial::points();
    material.color_node = Some(position_local().mul(3.));
    let cloud = Points::new(Rc::new(geometry), material);
    cloud.borrow_mut().position.set(1., -1., 0.);
    scene.add(&cloud);

    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(&[
        Vector3::new(-0.5, -0.5, 0.),
        Vector3::new(0.5, -0.5, 0.),
        Vector3::new(0.5, 0.5, 0.),
        Vector3::new(-0.5, 0.5, 0.),
        Vector3::new(-0.5, -0.5, 0.),
    ]);
    geometry.set_attribute("color", geometry.get_attribute("position").unwrap().clone());
    let mut material = LineBasicNodeMaterial::line(Color::from_hex(0xffffff));
    material.color_node = Some(attribute("color", Type::Vec3));
    let line = Line::new(Rc::new(geometry), material);
    line.borrow_mut().position.set(1., 1., 0.);
    scene.add(&line);

    // The target pulls every vertex onto a sphere and swaps red for blue.
    let mut geometry = box_geometry(1., 1., 1., 8, 8, 8);
    let positions = geometry.get_attribute("position").unwrap();
    let count = positions.count();
    let mut morph_positions = Vec::with_capacity(count * 3);
    for i in 0..count {
        let mut vertex = positions.get_vector3(i);
        vertex.normalize().multiply_scalar(0.7);
        morph_positions.extend([vertex.x as f32, vertex.y as f32, vertex.z as f32]);
    }
    geometry.set_attribute(
        "color",
        BufferAttribute::new([1f32, 0., 0.].repeat(count), 3),
    );
    geometry.set_morph_attribute("position", vec![BufferAttribute::new(morph_positions, 3)]);
    geometry.set_morph_attribute(
        "color",
        vec![BufferAttribute::new([0f32, 0., 1.].repeat(count), 3)],
    );
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let morph_mesh = Mesh::new(Rc::new(geometry), material);
    morph_mesh.borrow_mut().position.set(3., 1., 0.);
    scene.add(&morph_mesh);

    App {
        renderer,
        scene,
        camera,
        cube,
        morph_mesh,
    }
}

pub fn animate(app: &mut App) {
    let rotation = app.cube.borrow().rotation;
    app.cube
        .borrow_mut()
        .set_rotation(rotation.x + 0.01, rotation.y + 0.02, rotation.z);
    // `Math.sin( performance.now() * 0.002 ) * 0.5 + 0.5`.
    let influence = (now_ms() * 0.002).sin() * 0.5 + 0.5;
    app.morph_mesh
        .borrow_mut()
        .payload
        .mesh_mut()
        .unwrap()
        .morph_target_influences[0] = influence;
    app.renderer.render(&app.scene, &mut app.camera);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.));
    let mut app = init();
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_sandbox.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
