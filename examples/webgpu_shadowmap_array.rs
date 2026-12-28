//! Port of `three.js/examples/webgpu_shadowmap_array.html`, calling the
//! three-rs API the way the page calls three.js.
//!
//! A sun circles over scattered columns, cubes, spheres, trees and rings. Its
//! shadow is a `TileShadowNode`: a grid of two by two maps of 4096², the layers
//! of one depth array texture, drawn by one render through an `ArrayCamera`
//! (see `docs/nodes.md` §102.4).

use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::shadows::{TileShadowNode, TileShadowNodeHelper, TileShadowParameters};
use three_rs::geometries::{cone_geometry, cylinder_geometry, torus_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::nodes::materialx::mx_fractal_noise_vec3;
use three_rs::nodes::tsl::{position_world, vec3};
use three_rs::objects::BatchedMesh;
use three_rs::testing::DeterministicRandom;
use three_rs::utils::now_ms;
use three_rs::{
    box_geometry, plane_geometry, sphere_geometry, torus_knot_geometry, AmbientLight, Background,
    BufferGeometry, Color, DirectionalLight, Fog, Group, InstancedMesh, Matrix4, Mesh,
    MeshPhongNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Timer, ToneMapping,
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
    pub dir_light: ObjectRef,
    pub torus_knot: ObjectRef,
    pub tsm: Rc<TileShadowNode>,
    pub tsm_helper: TileShadowNodeHelper,
    timer: Timer,
}

/// `new THREE.MeshPhongMaterial( { color, shininess } )`.
fn phong(color: u32, shininess: f64) -> MeshPhongNodeMaterial {
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(color));
    material.shininess = shininess;
    material
}

/// An `InstancedMesh` of `matrices` that casts and receives shadows.
fn add_instances(
    scene: &mut Scene,
    geometry: Rc<BufferGeometry>,
    material: MeshPhongNodeMaterial,
    matrices: &[Matrix4],
) {
    let mesh = InstancedMesh::new(geometry, material, matrices.len());
    {
        let mut object = mesh.borrow_mut();
        for (i, matrix) in matrices.iter().enumerate() {
            object.set_matrix_at(i, matrix);
        }
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&mesh);
}

/// The page's `createScenery()`; returns the torus knot.
fn create_scenery(scene: &mut Scene) -> ObjectRef {
    let mut random = DeterministicRandom::new();
    let mut matrix = Matrix4::identity();

    // 1. Columns using instanced mesh
    let mut columns = Vec::new();
    for x in (-100..=100).step_by(40) {
        for z in (-100..=100).step_by(40) {
            if random.next() > 0.3 {
                let height = 5.0 + random.next() * 10.0;
                let x = f64::from(x) + (random.next() * 10.0 - 5.0);
                let z = f64::from(z) + (random.next() * 10.0 - 5.0);
                matrix
                    .make_scale(1.0, height, 1.0)
                    .set_position(x, height / 2.0, z);
                columns.push(matrix);
            }
        }
    }
    add_instances(
        scene,
        Rc::new(cylinder_geometry(0.8, 1.0, 1.0, 16)),
        phong(0xdddddd, 20.0),
        &columns,
    );

    // 2. Add a central feature - the torus knot (kept as regular mesh for
    // animation)
    let torus_knot = Mesh::new(
        Rc::new(torus_knot_geometry(25.0, 8.0, 100, 30, 2.0, 3.0)),
        phong(0xff6347, 30.0),
    );
    {
        let mut object = torus_knot.borrow_mut();
        object.scale.multiply_scalar(1.0 / 18.0);
        object.position.x = 5.0;
        object.position.y = 5.0;
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&torus_knot);

    // 3. Cubes using instanced mesh
    let cube_geometry = Rc::new(box_geometry(3.0, 3.0, 3.0, 1, 1, 1));
    let mut cubes = [Vec::new(), Vec::new(), Vec::new()];
    for i in 0..30 {
        let x = random.next() * 300.0 - 150.0;
        let z = random.next() * 300.0 - 150.0;
        let rot_y = random.next() * PI * 2.0;
        matrix.make_rotation_y(rot_y).set_position(x, 1.5, z);
        cubes[i % 3].push(matrix);
    }
    for (matrices, color) in cubes.iter().zip([0x6699cc, 0xcc6666, 0xcccc66]) {
        add_instances(scene, cube_geometry.clone(), phong(color, 20.0), matrices);
    }

    // 4. Spheres using instanced mesh
    let spheres: Vec<Matrix4> = (0..25)
        .map(|_| {
            let x = random.next() * 180.0 - 90.0;
            let z = random.next() * 180.0 - 90.0;
            *matrix.make_translation(x, 2.0, z)
        })
        .collect();
    add_instances(
        scene,
        Rc::new(sphere_geometry(2.0, 32, 32)),
        phong(0x88ccaa, 40.0),
        &spheres,
    );

    // 5. Trees using instanced mesh for trunks and tops separately
    let trunk_geometry = cylinder_geometry(0.5, 0.5, 2.0, 8);
    let top_geometry = cone_geometry(2.0, 8.0, 8, 1);
    let vertex_count = |g: &BufferGeometry| g.get_attribute("position").unwrap().count();
    let index_count = |g: &BufferGeometry| g.index.as_ref().unwrap().count();
    let mut tree_material = phong(0xffffff, 5.0);
    tree_material.vertex_colors = true;

    let tree_count = 40;
    let trees = BatchedMesh::new(
        tree_count * 2,
        // Multiple for safety
        (vertex_count(&trunk_geometry) + vertex_count(&top_geometry)) * 2,
        (index_count(&trunk_geometry) + index_count(&top_geometry)) * 2,
        tree_material,
    );
    {
        let mut object = trees.borrow_mut();
        object.cast_shadow = true;
        let batch = object.payload.batched_mesh_mut().unwrap();
        batch.per_object_frustum_culled = false;
        let trunk = batch.add_geometry(&trunk_geometry);
        let top = batch.add_geometry(&top_geometry);
        for _ in 0..tree_count {
            let x = random.next() * 300.0 - 150.0;
            let z = random.next() * 300.0 - 150.0;
            for (geometry, y, color) in [(trunk, 1.0, 0x8b4513), (top, 6.0, 0x336633)] {
                let instance = batch.add_instance(geometry);
                batch.set_matrix_at(instance, matrix.make_translation(x, y, z));
                batch.set_color_at(instance, &Color::from_hex(color));
            }
        }
    }
    scene.add(&trees);

    // 6. Torus shapes using instanced mesh
    let tori: Vec<Matrix4> = (0..15)
        .map(|_| {
            let x = random.next() * 320.0 - 160.0;
            let z = random.next() * 320.0 - 160.0;
            let rot_z = random.next() * PI * 2.0;
            // Apply rotation (PI/2 on X-axis and random on Z-axis)
            let mut rot_matrix = Matrix4::identity();
            rot_matrix.make_rotation_z(rot_z);
            *matrix
                .make_rotation_x(FRAC_PI_2)
                .multiply(&rot_matrix)
                .set_position(x, 2.0, z)
        })
        .collect();
    add_instances(
        scene,
        Rc::new(torus_geometry(3.0, 1.0, 16, 50)),
        phong(0xff99cc, 30.0),
        &tori,
    );

    torus_knot
}

pub fn init() -> App {
    // Renderer setup
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = ShadowMapType::Basic;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.2;

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(45.0, 60.0, 100.0);

    let mut scene = Scene::new();
    let sky = Color::from_hex(0xccccff); // Brighter blue sky
    scene.background = Some(Background::Node(sky.into()));
    scene.fog = Some(Fog::new(sky, 700.0, 1000.0).into());

    // Enhanced lighting for a brighter scene
    scene.add(&AmbientLight::new(sky, 3.0));

    // Main directional light (sun)
    let dir_light = DirectionalLight::new(Color::from_hex(0xffffaa), 5.0);

    // Set up the tile shadow mapping
    let tsm = TileShadowNode::new(
        &dir_light,
        TileShadowParameters {
            tiles_x: 2,
            tiles_y: 2,
        },
    );
    {
        let mut object = dir_light.borrow_mut();
        object.position.set(0.0, 80.0, 30.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(200.0);
        shadow.camera.set_bounds(-180.0, 180.0, 180.0, -160.0);
        shadow.map_size.set(4096.0, 4096.0);
        shadow.radius = 1.0;
        shadow.shadow_base_node = Some(tsm.clone());
    }

    let tsm_helper = TileShadowNodeHelper::new(&tsm);
    scene.add(&tsm_helper.node);

    let dir_group = Group::new();
    dir_group.add(&dir_light);
    scene.add(&dir_group);

    // Create the ground with enhanced texture
    let mut plane_material = phong(0x88aa44, 5.0);
    plane_material.specular = Color::from_hex(0x222222);
    plane_material.color_node = Some({
        let noise = mx_fractal_noise_vec3(position_world().mul(0.05), 3, 2.0, 0.5, 1.0).saturate();
        // Mix of greens and browns for a more natural ground
        let green = vec3(0.4, 0.7, 0.3);
        let brown = vec3(0.6, 0.5, 0.3);
        noise.x().mix(green, brown)
    });
    let ground = Mesh::new(
        Rc::new(plane_geometry(1500.0, 1500.0, 2, 2)),
        plane_material,
    );
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-FRAC_PI_2, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // Spread various objects across the scene
    let torus_knot = create_scenery(&mut scene);

    // Camera controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 5.0, 0.0);
    controls.min_distance = 0.01;
    controls.max_distance = 400.0;
    controls.max_polar_angle = FRAC_PI_2 - 0.1; // Prevent camera from going below ground
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        dir_light,
        torus_knot,
        tsm,
        tsm_helper,
        timer: Timer::new(),
    }
}

/// The page's `animate( time )`.
pub fn animate(app: &mut App) {
    let time = now_ms();
    app.timer.update();
    let delta = app.timer.get_delta();

    // Rotate the central torus knot
    {
        let mut object = app.torus_knot.borrow_mut();
        let r = object.rotation;
        object.set_rotation(r.x + 0.25 * delta, r.y + 0.5 * delta, r.z + delta);
    }
    {
        let mut object = app.dir_light.borrow_mut();
        object.position.x = (time * 0.0001).sin() * 30.0;
        object.position.z = (time * 0.0001).cos() * 30.0;
    }

    app.renderer.render(&app.scene, &mut app.camera);

    app.tsm_helper.update();
}

/// The page's `resize` listener.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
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
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_shadowmap_array.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
