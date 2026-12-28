//! Port of `three.js/examples/webgpu_performance_renderbundle.html` (r188),
//! calling the three-rs API in the order the page's `init()` and `animate()`
//! do.
//!
//! 4000 toon meshes, each with a material of its own, and an instanced mesh,
//! below one [`BundleGroup`]: their draws are recorded into a render bundle on
//! the first frame and replayed on the others, while the controls turn the
//! camera.
//!
//! The page's inspector is HTML and has no counterpart; [`App::set_dynamic`]
//! is its `dynamic` option. Its other two reload the page: [`RENDER_BUNDLE`]
//! is the first, and the second picks the WebGL backend.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{
    box_geometry, capsule_geometry, circle_geometry, cone_geometry, cylinder_geometry,
    dodecahedron_geometry, icosahedron_geometry, octahedron_geometry, plane_geometry,
    polyhedron_geometry, ring_geometry, sphere_geometry, tetrahedron_geometry, torus_geometry,
    torus_knot_geometry,
};
use three_rs::materials::Side;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    BufferGeometry, BundleGroup, Color, DirectionalLight, Euler, Group, InstancedMesh, Matrix4,
    Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Quaternion, Renderer,
    RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `api.count`.
pub const COUNT: usize = 4000;
/// `api.renderBundle`.
pub const RENDER_BUNDLE: bool = true;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `group`.
    pub group: ObjectRef,
    instanced_mesh: ObjectRef,
    /// `child.userData.rotationSpeed` of each of the group's meshes.
    rotation_speeds: Vec<Euler>,
    /// `instancedMesh.userData.rotationSpeeds`.
    instance_rotation_speeds: Vec<Euler>,
    /// `api.dynamic`.
    dynamic: bool,
}

/// `randomizeMatrix( matrix )`.
fn randomize_matrix(random: &mut DeterministicRandom) -> Matrix4 {
    let position = Vector3::new(
        random.next() * 80.0 - 40.0,
        random.next() * 80.0 - 40.0,
        random.next() * 80.0 - 40.0,
    );
    let rotation = Euler::new(
        random.next() * 2.0 * PI,
        random.next() * 2.0 * PI,
        random.next() * 2.0 * PI,
    );
    let mut quaternion = Quaternion::default();
    quaternion.set_from_euler(&rotation);
    let s = 0.35 + random.next() * 0.5;

    let mut matrix = Matrix4::identity();
    matrix.compose(&position, &quaternion, &Vector3::new(s, s, s));
    matrix
}

/// `randomizeRotationSpeed( rotation )`.
fn randomize_rotation_speed(random: &mut DeterministicRandom) -> Euler {
    Euler::new(
        random.next() * 0.05,
        random.next() * 0.05,
        random.next() * 0.05,
    )
}

/// `initGeometries()`.
fn init_geometries() -> [Rc<BufferGeometry>; 15] {
    [
        cone_geometry(1.0, 2.0, 3, 1),
        box_geometry(2.0, 2.0, 2.0, 1, 1, 1),
        plane_geometry(2.0, 2.0, 1, 1),
        capsule_geometry(1.0, 1.0, 4, 8, 1),
        circle_geometry(1.0, 3),
        cylinder_geometry(1.0, 1.0, 2.0, 3),
        dodecahedron_geometry(1.0, 0),
        icosahedron_geometry(1.0, 0),
        octahedron_geometry(1.0, 0),
        polyhedron_geometry(&[0.0, 0.0, 0.0], &[0, 0, 0], 1.0, 0),
        ring_geometry(1.0, 1.5, 3, 1),
        sphere_geometry(1.0, 3, 2),
        tetrahedron_geometry(1.0, 0),
        torus_geometry(1.0, 0.5, 3, 3),
        torus_knot_geometry(1.0, 0.5, 20, 3, 1.0, 1.0),
    ]
    .map(Rc::new)
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(70.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 100.0);
    camera.node.borrow_mut().position.z = 50.0;

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0xc1c1c1));

    scene.add(&DirectionalLight::new(Color::from_hex(0xffffff), 3.4));

    let geometries = init_geometries();

    // `initMesh( count )`.
    let mut random = DeterministicRandom::new();
    let group = if RENDER_BUNDLE {
        BundleGroup::new()
    } else {
        Group::new()
    };

    let mut rotation_speeds = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        // `new THREE.Color( Math.random() * 0xffffff )`: `setHex()` floors.
        let color = Color::from_hex((random.next() * 0xffffff as f64).floor() as u32);
        let mut material = MeshBasicNodeMaterial::toon(color, None);
        material.side = Side::Double;

        let child = Mesh::new(geometries[i % geometries.len()].clone(), material);
        let matrix = randomize_matrix(&mut random);
        {
            let mut child = child.borrow_mut();
            let (mut position, mut quaternion, mut scale) = Default::default();
            matrix.decompose(&mut position, &mut quaternion, &mut scale);
            child.position = position;
            child.set_rotation_from_quaternion(&quaternion);
            child.scale = scale;
            child.frustum_culled = false;
        }
        rotation_speeds.push(randomize_rotation_speed(&mut random));
        group.add(&child);
    }

    // Instanced meshes are supported inside a bundle group, too.
    let instanced_mesh = InstancedMesh::new(
        geometries[0].clone(),
        MeshBasicNodeMaterial::toon(Color::from_hex(0xffffff), None),
        10,
    );
    let mut instance_rotation_speeds = Vec::new();
    {
        let mut object = instanced_mesh.borrow_mut();
        let instanced = object.payload.instanced_mesh_mut().unwrap();
        for i in 0..instanced.count {
            instanced.set_matrix_at(i, &randomize_matrix(&mut random));
            instance_rotation_speeds.push(randomize_rotation_speed(&mut random));
        }
    }
    group.add(&instanced_mesh);

    scene.add(&group);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        group,
        instanced_mesh,
        rotation_speeds,
        instance_rotation_speeds,
        dynamic: false,
    }
}

impl App {
    /// The inspector's `dynamic` option: `group.static = ! group.static`.
    pub fn set_dynamic(&mut self, dynamic: bool) {
        self.dynamic = dynamic;
        self.group.borrow_mut().is_static = !dynamic;
    }
}

/// `animateMeshes()`.
fn animate_meshes(app: &mut App) {
    if !app.dynamic {
        return;
    }

    // Rotate the regular meshes.
    let children = app.group.borrow().children.clone();
    for (child, speed) in children.iter().zip(&app.rotation_speeds) {
        let mut child = child.borrow_mut();
        let (x, y, z) = (child.rotation.x, child.rotation.y, child.rotation.z);
        child.set_rotation(x + speed.x, y + speed.y, z + speed.z);
    }

    // Rotate each instance of the instanced mesh.
    let mut object = app.instanced_mesh.borrow_mut();
    let instanced = object.payload.instanced_mesh_mut().unwrap();
    for (i, speed) in app.instance_rotation_speeds.iter().enumerate() {
        let mut rotation = Matrix4::identity();
        rotation.make_rotation_from_euler(speed);
        let mut matrix = instanced.matrix_at(i);
        matrix.multiply(&rotation);
        instanced.set_matrix_at(i, &matrix);
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    animate_meshes(app);

    app.controls.update(&mut app.camera, None);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
    if let Some(bundle) = app.group.borrow_mut().payload.bundle_group_mut() {
        bundle.set_needs_update();
    }
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, as the controls' event handlers need
/// them.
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
        .unwrap_or_else(|| "target/webgpu_performance_renderbundle.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
