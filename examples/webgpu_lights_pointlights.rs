//! Port of `three.js/examples/webgpu_lights_pointlights.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do: two
//! point lights circling a head whose every triangle is a tetrahedron, pushed
//! out along the triangle's normal the nearer a light is.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! `Math.random()` is the harness' seeded sequence. The page draws a time and
//! a seed per triangle, in that order, and nothing draws before it.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{BufferAttribute, ObjectRef};
use three_rs::loaders::ObjLoader;
use three_rs::math::Plane;
use three_rs::nodes::tsl::{
    abs, attribute, distance, float, max, model_world_matrix_inverse, position_local, time, to_var,
    uniform_object,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    sphere_geometry, AmbientLight, BufferGeometry, Color, Mesh, MeshBasicNodeMaterial,
    MeshPhongNodeMaterial, PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene,
    Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub timer: Timer,
    pub light1: ObjectRef,
    pub light2: ObjectRef,
}

/// A point light carrying a small ball of its own colour.
fn light(sphere: &Rc<BufferGeometry>, hex: u32) -> ObjectRef {
    let light = PointLight::new(Color::from_hex(hex), 2000.0, 0.0);
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(hex);
    light.add(&Mesh::new(sphere.clone(), material));
    light
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.z = 100.0;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let timer = Timer::new();

    let sphere = Rc::new(sphere_geometry(0.5, 16, 8));

    // lights

    let light1 = light(&sphere, 0xff0040);
    scene.add(&light1);

    let light2 = light(&sphere, 0x0040ff);
    scene.add(&light2);

    scene.add(&AmbientLight::new(Color::from_hex(0xaaaaaa), 0.1));

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;

    // model: the page starts this load first, and its callback runs once the
    // lights exist

    let obj = ObjLoader::new()
        .load(three_rs::testing::three_js_dir().join("examples/models/obj/walt/WaltHead.obj"))
        .unwrap();
    let head = obj.group.borrow().children[0].clone();
    let geometry = create_geometry(head.borrow().geometry().unwrap());

    let mesh = Mesh::new(Rc::new(geometry), create_material(&light1, &light2));
    {
        let mut object = mesh.borrow_mut();
        object.scale.multiply_scalar(0.8);
        object.position.y = -30.0;
    }
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        light1,
        light2,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let time = app.timer.get_elapsed() * 0.5;

    let _ = app.controls.update(&mut app.camera, None);

    app.light1.borrow_mut().position.set(
        time.sin() * 20.0,
        (time * 0.75).cos() * -30.0,
        (time * 0.5).cos() * 20.0,
    );

    app.light2.borrow_mut().position.set(
        (time * 0.5).cos() * 20.0,
        (time * 0.75).sin() * -30.0,
        time.sin() * 20.0,
    );

    app.renderer.render(&app.scene, &mut app.camera);
}

// helpers

/// The page's `createMaterial()`.
fn create_material(light1: &ObjectRef, light2: &ObjectRef) -> MeshPhongNodeMaterial {
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    material.position_node = Some(position_node([light1, light2].map(|light| {
        // `uniform( light.position )`: the live vector, read at each draw.
        let light = light.clone();
        uniform_object(Type::Vec3, move |_| {
            light.borrow().position.to_array().to_vec()
        })
    })));
    material
}

/// `material.positionNode`, from the uniforms holding the lights' positions.
pub fn position_node(positions: [NodeRef; 2]) -> NodeRef {
    let seed_attribute = attribute("seed", Type::F32);
    let displace_normal_attribute = attribute("displaceNormal", Type::Vec3);

    let local_time = attribute("time", Type::F32).add(time());

    let [effector1, effector2] = positions.map(|position| to_var(None, position));

    let distance1 = distance(
        position_local(),
        model_world_matrix_inverse().mul(effector1),
    );
    let distance2 = distance(
        position_local(),
        model_world_matrix_inverse().mul(effector2),
    );

    let inv_distance1 = max(0.0, float(20.0).sub(distance1)).div(2.0);
    let inv_distance2 = max(0.0, float(20.0).sub(distance2)).div(2.0);

    let s = abs(local_time.mul(2.0).add(seed_attribute).sin().mul(0.5))
        .add(inv_distance1)
        .add(inv_distance2);

    position_local().add(displace_normal_attribute.mul(s))
}

/// The page's `createGeometry()`: a tetrahedron for each triangle.
fn create_geometry(geometry: &BufferGeometry) -> BufferGeometry {
    let position_attribute = geometry.get_attribute("position").unwrap();

    let mut plane = Plane::default();
    let mut random = DeterministicRandom::new();

    let mut vertices: Vec<f32> = Vec::new();
    let mut times: Vec<f32> = Vec::new();
    let mut seeds: Vec<f32> = Vec::new();
    let mut displace_normal: Vec<f32> = Vec::new();

    for i in (0..position_attribute.count()).step_by(3) {
        let v0 = position_attribute.get_vector3(i);
        let v1 = position_attribute.get_vector3(i + 1);
        let v2 = position_attribute.get_vector3(i + 2);

        plane.set_from_coplanar_points(&v0, &v1, &v2);

        let mut v3 = v0;
        v3.add(&v1).add(&v2).divide_scalar(3.0); // compute center
        let mut n = plane.normal;
        v3.add(n.multiply_scalar(-1.0)); // displace center inwards

        // generate tetrahedron for each triangle

        let t = random.next();
        let s = random.next();
        let n = plane.normal;

        for v in [v0, v1, v2, v3, v1, v0, v3, v2, v1, v3, v0, v2] {
            vertices.extend(v.to_array().map(|x| x as f32));
            times.push(t as f32);
            seeds.push(s as f32);
            displace_normal.extend(n.to_array().map(|x| x as f32));
        }
    }

    let mut new_geometry = BufferGeometry::new();
    new_geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    new_geometry.set_attribute("time", BufferAttribute::new(times, 1));
    new_geometry.set_attribute("seed", BufferAttribute::new(seeds, 1));
    new_geometry.set_attribute("displaceNormal", BufferAttribute::new(displace_normal, 3));

    new_geometry.compute_vertex_normals();

    new_geometry
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` when the
/// page creates none — the signature is the same for every example so the
/// viewer and the browser shell can drive any of them through one call.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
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
        .unwrap_or_else(|| "target/webgpu_lights_pointlights.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
