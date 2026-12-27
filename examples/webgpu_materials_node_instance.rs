//! Port of `three.js/examples/webgpu_materials_node_instance.html` (r188):
//! 1600 spheres, each with a material of its own, riding a wave. Every
//! material is a `NodeMaterialInstance` of one node material, so the 1600
//! share one shader build and differ in a colour and a phase their shared
//! graph reads with `materialReference()`.
//!
//! Under the e2e harness the viewport is 800x500 with a `devicePixelRatio` of
//! 1 and `time` is 0.
//!
//! The page's 'Settings' panel is [`App::set_materials`] and
//! [`App::randomize_colors`]. Its status line counts the builds of
//! `compileAsync()`; the port builds at the first draw and counts them in
//! `renderer.info`.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::icosahedron_geometry;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    float, material_reference, position_local, time, uniform_settable, vec3_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, ColorSpace, Mesh, MeshStandardNodeMaterial, NodeMaterialInstance, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, RoomEnvironment, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const amount = 40`: spheres along each side.
pub const AMOUNT: usize = 40;

/// The page's `params.material`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Materials {
    /// 'Node Material Instance', the page's default.
    NodeMaterialInstance,
    /// 'Node Material per Mesh'.
    NodeMaterialPerMesh,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    pub meshes: Vec<ObjectRef>,
    pub colors: Vec<Color>,
    pub phases: Vec<f64>,
    /// The per-mesh materials' `uniform( colors[ i ] )`; empty with instances.
    color_uniforms: Vec<SettableValue>,
    random: DeterministicRandom,
}

/// The page's `createNodes( colorNode, phaseNode )`: the graph both kinds of
/// material use.
pub fn create_material(color_node: NodeRef, phase_node: NodeRef) -> MeshStandardNodeMaterial {
    let wave = time().mul(float(2.0)).add(phase_node).sin();

    let mut material = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 0.25, 0.1);
    material.color_node = Some(color_node.clone());
    material.emissive_node =
        Some(color_node.mul(wave.clone().mul(float(0.5)).add(float(0.5)).pow(float(6.0))));
    material.position_node = Some(position_local().add(vec3_join(vec![
        float(0.0),
        wave.mul(float(0.5)),
        float(0.0),
    ])));
    material
}

/// The node material every instance shares.
pub fn create_node_material() -> MeshStandardNodeMaterial {
    create_material(
        material_reference("myColor", Type::Vec3),
        material_reference("userData.phase", Type::F32),
    )
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 200.0);
    camera.node.borrow_mut().position.set(0.0, 30.0, 42.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x111111));

    // one mesh and one material per sphere, each with its own color and wave phase

    let geometry = Rc::new(icosahedron_geometry(0.4, 3));
    let offset = (AMOUNT - 1) as f64 / 2.0;
    let mut meshes = Vec::new();
    let mut phases = Vec::new();
    for x in 0..AMOUNT {
        for z in 0..AMOUNT {
            let (x, z) = (x as f64 - offset, z as f64 - offset);
            let mesh = Mesh::new(geometry.clone(), None);
            mesh.borrow_mut().position.set(x, 0.0, z);
            scene.add(&mesh);
            meshes.push(mesh);
            phases.push(x.hypot(z) * -0.5);
        }
    }

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `scene.environment = pmremGenerator.fromScene( new RoomEnvironment(), 0.04 ).texture`.
    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.04).unwrap();
    scene.environment = Some(environment.handle());

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.max_polar_angle = PI / 2.2;

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        colors: vec![Color::new(1.0, 1.0, 1.0); meshes.len()],
        meshes,
        phases,
        color_uniforms: Vec::new(),
        random: DeterministicRandom::new(),
    };
    app.randomize_colors();
    app.set_materials(Materials::NodeMaterialInstance);
    app
}

impl App {
    /// The page's `setMaterials()`. The materials it replaces are dropped,
    /// which is its `dispose()` loop.
    pub fn set_materials(&mut self, materials: Materials) {
        self.color_uniforms.clear();
        let values = self.meshes.iter().zip(&self.colors).zip(&self.phases);
        match materials {
            Materials::NodeMaterialPerMesh => {
                // each node material has its own uniforms, so each one builds its own shader
                for ((mesh, color), &phase) in values {
                    let (color_node, color) =
                        uniform_settable(Type::Vec3, vec![color.r, color.g, color.b]);
                    let (phase_node, _) = uniform_settable(Type::F32, vec![phase]);
                    self.color_uniforms.push(color);
                    mesh.borrow_mut().mesh_mut().expect("a mesh").material =
                        Some(create_material(color_node, phase_node));
                }
            }
            Materials::NodeMaterialInstance => {
                // one node material defines the shader, each instance only stores its values
                let node_material = Rc::new(RefCell::new(create_node_material()));
                for ((mesh, color), &phase) in values {
                    let mut material = NodeMaterialInstance::instance(&node_material);
                    material
                        .properties
                        .insert("myColor".into(), (*color).into());
                    material.user_data.insert("phase".into(), phase.into());
                    mesh.borrow_mut().mesh_mut().expect("a mesh").material = Some(material);
                }
            }
        }
    }

    /// The page's `randomizeColors()`. Its materials hold the very `Color`s it
    /// writes; the port's hold values, so each is written where it is read.
    pub fn randomize_colors(&mut self) {
        let hue = self.random.next();
        for (i, color) in self.colors.iter_mut().enumerate() {
            color.set_hsl(
                (hue + self.random.next() * 0.25) % 1.0,
                0.75,
                0.55,
                ColorSpace::LinearSrgb,
            );
            if let Some(uniform) = self.color_uniforms.get(i) {
                uniform.set(vec![color.r, color.g, color.b]);
            } else if let Some(material) = self.meshes[i].borrow_mut().payload.material_mut() {
                material
                    .properties
                    .insert("myColor".into(), (*color).into());
            }
        }
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The example's controls.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_node_instance.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
