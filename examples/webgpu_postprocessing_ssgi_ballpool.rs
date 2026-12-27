//! Port of `three.js/examples/webgpu_postprocessing_ssgi_ballpool.html`,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! A room of red, green and white walls, 412 coloured balls and one
//! shadow-casting point light that follows the pointer. The pipeline is
//! `webgpu_postprocessing_ssgi`'s with a denoiser between the GI and the
//! beauty pass: a pre-pass, [`ssgi`] over the previous frame's beauty,
//! [`temporal_denoise`] over the GI and the AO together, the beauty pass
//! shading the result (`builtinIndirectDiffuseContext()`), and [`traa`].
//!
//! Moving the pointer pushes the balls near its ray; holding a button drops
//! five of them from the ceiling again each frame.
//!
//! The page simulates the balls with Rapier, which three-rs has not got:
//! [`pool`] stands in for it and says how it differs. The e2e harness freezes
//! the clock, so every Rapier step it takes is zero seconds long, and the
//! graded frame has the balls where `createBalls()` put them.
//! `docs/webgpu_postprocessing_ssgi_ballpool-progress.md` has the numbers.

#[path = "webgpu_postprocessing_ssgi_ballpool/pool.rs"]
pub mod pool;

use std::cell::{RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{box_geometry, sphere_geometry};
use three_rs::lights::PointLight;
use three_rs::math::Ray;
use three_rs::nodes::display::{
    reprojected_beauty, rtt, ssgi, temporal_denoise, traa, DenoiseNode, DenoiseOptions, RttNode,
    SampleFn, SsgiNode, TraaNode,
};
use three_rs::nodes::tsl::{
    float, normal_view, pack_normal_to_rgb, screen_uv, texture_uv, unpack_rgb_to_normal, vec3_join,
    vec4_join,
};
use three_rs::nodes::velocity::{velocity, velocity_view_z};
use three_rs::nodes::{mrt, NodeRef};
use three_rs::testing::DeterministicRandom;
use three_rs::textures::TextureType;
use three_rs::{
    pass, Color, InstancedMesh, Matrix4, Mesh, MeshPhysicalNodeMaterial, ObjectRef, PassNode,
    PerspectiveCamera, Raycaster, RenderPipeline, Renderer, RendererParameters, Scene, Timer,
    ToneMapping, Vector2, Vector3,
};

use pool::{Ball, Pool, DEPTH, HEIGHT, RADIUS};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// The page never calls `setPixelRatio()`.
pub const DPR: f64 = 1.0;

const FILL_RATIO: f64 = 0.4;
const PACKING: f64 = 0.6;
const WALL_THICKNESS: f64 = 0.5;
const CAM_FOV: f64 = 45.0;
const EASE_SPEED: f64 = 8.0;

pub struct App {
    pub renderer: Renderer,
    /// Shared with the two passes, which render it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with the passes, the denoiser and `traa_node`, which jitters it.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub pre_pass: PassNode,
    pub beauty_pass: PassNode,
    /// `rtt( reprojectedBeauty( … ) )`, the light `gi_pass` gathers.
    pub history: RttNode,
    pub gi_pass: SsgiNode,
    /// `vec4( gi.rgb, ao.r )`, which `denoiseNode` makes a texture of.
    pub noisy: RttNode,
    pub denoise_node: DenoiseNode,
    pub traa_node: TraaNode,
    pub render_pipeline: RenderPipeline,
    /// The page's `physics`.
    pub pool: Pool,
    pub balls_mesh: ObjectRef,
    pub wall_meshes: Vec<ObjectRef>,
    pub mouse_light: ObjectRef,
    /// Set from the pointer's buttons.
    pub pointer_down: bool,
    mouse_ray: Ray,
    mouse_ray_target: Ray,
    mouse_light_target: Vector3,
    /// `now_ms()` of the last [`pointer_move`]: `mouseMoving` is the 50 ms
    /// after it.
    last_move: f64,
    random: DeterministicRandom,
    timer: Timer,
}

/// `new THREE.MeshPhysicalMaterial( { color, roughness, metalness } )`.
fn physical(color: u32, roughness: f64, metalness: f64) -> MeshPhysicalNodeMaterial {
    MeshPhysicalNodeMaterial::physical(Color::from_hex(color), roughness, metalness)
}

pub fn init() -> App {
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(
        CAM_FOV,
        INNER_WIDTH / INNER_HEIGHT,
        0.1,
        100.0,
    )));

    let scene = Rc::new(RefCell::new(Scene::new()));

    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).expect("three-rs: Renderer::new");
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.5;
    renderer.shadow_map_enabled = true;

    let mut render_pipeline = RenderPipeline::new();

    // The execution order for this pipeline is: Pre-Pass -> SSGI -> Denoise
    // -> Beauty -> TRAA.

    // Pre-pass: provides the data SSGI needs. The normals take the color
    // attachment, so the pre-pass does not compute lighting. `normalView` is
    // a per-material expression, so deferred (`docs/nodes.md` §23).
    let pre_pass = pass(scene.clone(), camera.clone());
    // `{ type: THREE.UnsignedByteType }`: 8-bit normals.
    pre_pass
        .texture_named("output")
        .set_texture_type(TextureType::UnsignedByte);
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_rgb(normal_view()));
    pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
    pre_pass.set_mrt(pre_pass_mrt);

    let _ = pre_pass.texture_node("depth");
    let _ = pre_pass.texture_node("output");
    let _ = pre_pass.texture_node("velocity");

    // The other attachments copy the output's 8-bit type, but velocity needs
    // half floats.
    let pass_velocity = pre_pass.texture_named("velocity");
    pass_velocity.set_texture_type(TextureType::HalfFloat);

    let pass_normal = pre_pass.texture_named("output");
    let scene_normal: SampleFn = {
        let pass_normal = pass_normal.clone();
        Rc::new(move |uv| unpack_rgb_to_normal(texture_uv(&pass_normal, uv)))
    };

    // Beauty, defined before SSGI since SSGI traces its previous frame.
    let beauty_pass = pass(scene.clone(), camera.clone());
    let _ = beauty_pass.texture_node("output");

    // gi. The reprojection is cached since SSGI samples it many times per
    // pixel. [`ssgi`] takes the packed normals and unpacks them itself.
    let history = rtt(reprojected_beauty(&beauty_pass, &pre_pass).node());
    let gi_pass = ssgi(
        &history.texture(),
        &pre_pass.depth_texture(),
        &pass_normal,
        camera.clone(),
    );
    gi_pass.step_count.set(vec![8.0]);
    gi_pass.gi_intensity.set(vec![8.0]);

    // Denoise: GI in rgb and AO in alpha, accumulated in time.
    let noisy = rtt(vec4_join(vec![gi_pass.gi_node(), gi_pass.ao_node()]));
    let denoise_node = temporal_denoise(
        &noisy.texture(),
        DenoiseOptions {
            depth: Some(pre_pass.depth_texture()),
            normal: Some(scene_normal.into()),
            camera: Some(camera.clone()),
            velocity: Some(Rc::new(move |uv| texture_uv(&pass_velocity, uv))),
            alpha: true,
            ..Default::default()
        },
    );

    // Convert GI to irradiance for the material BRDF. Coverage is the
    // complement of AO.
    let denoised_sample = texture_uv(&denoise_node.texture(), screen_uv());
    beauty_pass.set_context_indirect_diffuse(vec4_join(vec![
        denoised_sample.rgb().mul(float(PI)),
        denoised_sample.w().one_minus(),
    ]));

    // traa
    let traa_node = traa(
        &beauty_pass.texture(),
        &pre_pass.depth_texture(),
        &pre_pass.texture_named("velocity"),
        camera.clone(),
    );
    traa_node.attach(&mut render_pipeline);
    render_pipeline.output_node = Some(traa_node.node());

    // Light
    let mouse_light = PointLight::new(Color::from_hex(0xffffff), 80.0, 0.0);
    let mouse_light_target = Vector3::new(0.0, HEIGHT / 2.0, DEPTH / 2.0);
    {
        let mut object = mouse_light.borrow_mut();
        object.position = mouse_light_target;
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(1024.0, 1024.0);
        shadow.radius = 20.0;
    }
    scene.borrow().add(&mouse_light);

    let mut random = DeterministicRandom::new();
    let room = build_scene(
        &scene.borrow(),
        &mut camera.borrow_mut(),
        &mut random,
        INNER_WIDTH / INNER_HEIGHT,
    );

    App {
        renderer,
        scene,
        camera,
        pre_pass,
        beauty_pass,
        history,
        gi_pass,
        noisy,
        denoise_node,
        traa_node,
        render_pipeline,
        pool: room.pool,
        balls_mesh: room.balls_mesh,
        wall_meshes: room.wall_meshes,
        mouse_light,
        pointer_down: false,
        mouse_ray: Ray::new(Vector3::ZERO, Vector3::ZERO),
        mouse_ray_target: Ray::new(Vector3::ZERO, Vector3::ZERO),
        mouse_light_target,
        last_move: f64::NEG_INFINITY,
        random,
        timer: Timer::new(),
    }
}

struct Room {
    pool: Pool,
    balls_mesh: ObjectRef,
    wall_meshes: Vec<ObjectRef>,
}

/// `getBoxWidth()`: the room fills the view at its front.
fn box_width(aspect: f64) -> f64 {
    let v_fov = (CAM_FOV / 2.0).to_radians();
    let dist = (HEIGHT / 2.0) / v_fov.tan();
    v_fov.tan() * aspect * dist * 2.0
}

/// `getBallCount()`.
fn ball_count(width: f64) -> usize {
    let room_volume = width * HEIGHT * DEPTH;
    let ball_volume = (4.0 / 3.0) * PI * RADIUS.powi(3);
    (room_volume * FILL_RATIO * PACKING / ball_volume).floor() as usize
}

/// The page's `rebuildScene()` after it has cleared the last room:
/// `fitCameraToBox()`, `createBox()` and `createBalls()`.
fn build_scene(
    scene: &Scene,
    camera: &mut PerspectiveCamera,
    random: &mut DeterministicRandom,
    aspect: f64,
) -> Room {
    let width = box_width(aspect);
    let count = ball_count(width);

    fit_camera_to_box(camera, aspect);
    let wall_meshes = create_box(scene, width);
    let (balls_mesh, bodies) = create_balls(scene, random, width, count);

    Room {
        pool: Pool::new(width, bodies),
        balls_mesh,
        wall_meshes,
    }
}

fn fit_camera_to_box(camera: &mut PerspectiveCamera, aspect: f64) {
    let v_fov = (CAM_FOV / 2.0).to_radians();
    let dist = (HEIGHT / 2.0) / v_fov.tan();

    camera.aspect = aspect;
    camera
        .node
        .borrow_mut()
        .position
        .set(0.0, HEIGHT / 2.0, dist + DEPTH / 2.0);
    camera.look_at(&Vector3::new(0.0, HEIGHT / 2.0, 0.0));
    camera.update_projection_matrix();
}

fn create_box(scene: &Scene, width: f64) -> Vec<ObjectRef> {
    let hw = width / 2.0;
    let hh = HEIGHT / 2.0;
    let hd = DEPTH / 2.0;
    let t = WALL_THICKNESS;

    let white_material = physical(0xeeeeee, 0.7, 0.0);
    let red_material = physical(0xff2222, 0.7, 0.0);
    let green_material = physical(0x22ff22, 0.7, 0.0);

    // The page's front wall has a body and no mesh; [`Pool`] has all six.
    [
        (
            [width, t, DEPTH],
            [0.0, -t / 2.0, 0.0],
            white_material.clone(),
        ),
        (
            [width, t, DEPTH],
            [0.0, HEIGHT + t / 2.0, 0.0],
            white_material.clone(),
        ),
        ([width, HEIGHT, t], [0.0, hh, -hd - t / 2.0], white_material),
        ([t, HEIGHT, DEPTH], [-hw - t / 2.0, hh, 0.0], red_material),
        ([t, HEIGHT, DEPTH], [hw + t / 2.0, hh, 0.0], green_material),
    ]
    .into_iter()
    .map(|([w, h, d], [x, y, z], material)| {
        let mesh = Mesh::new(Rc::new(box_geometry(w, h, d, 1, 1, 1)), material);
        {
            let mut object = mesh.borrow_mut();
            object.position.set(x, y, z);
            object.receive_shadow = true;
        }
        scene.add(&mesh);
        mesh
    })
    .collect()
}

fn create_balls(
    scene: &Scene,
    random: &mut DeterministicRandom,
    width: f64,
    count: usize,
) -> (ObjectRef, Vec<Ball>) {
    let balls_mesh = InstancedMesh::new(
        Rc::new(sphere_geometry(RADIUS, 32, 16)),
        physical(0xffffff, 0.3, 0.1),
        count,
    );

    let colors = [
        0xff4444, 0x44ff44, 0x4488ff, 0xffaa00, 0xff44ff, 0x44ffff, 0xffff44, 0xff8844, 0x8844ff,
        0x44ff88,
    ];
    let hw = width / 2.0 - RADIUS - 0.1;
    let hd = DEPTH / 2.0 - RADIUS - 0.1;

    let mut bodies = Vec::with_capacity(count);
    {
        let mut object = balls_mesh.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
        let mesh = object.payload.instanced_mesh_mut().unwrap();
        for i in 0..count {
            mesh.set_color_at(i, &Color::from_hex(colors[i % colors.len()]));

            let x = (random.next() - 0.5) * 2.0 * hw;
            let y = RADIUS + random.next() * (HEIGHT - RADIUS * 2.0);
            let z = (random.next() - 0.5) * 2.0 * hd;
            bodies.push(Ball {
                position: Vector3::new(x, y, z),
                ..Default::default()
            });
        }
    }
    write_instances(&balls_mesh, &bodies);
    scene.add(&balls_mesh);

    (balls_mesh, bodies)
}

/// The bodies' transforms into `instanceMatrix`, as `RapierPhysics`'s
/// `step()` writes them.
fn write_instances(balls_mesh: &ObjectRef, bodies: &[Ball]) {
    let mut object = balls_mesh.borrow_mut();
    let mesh = object.payload.instanced_mesh_mut().unwrap();
    let scale = Vector3::new(1.0, 1.0, 1.0);
    let mut matrix = Matrix4::identity();
    for (i, body) in bodies.iter().enumerate() {
        matrix.compose(&body.position, &body.rotation, &scale);
        mesh.set_matrix_at(i, &matrix);
    }
    mesh.compute_bounding_sphere();
}

/// The page's `onPointerMove()`, in normalized device coordinates.
pub fn pointer_move(app: &mut App, x: f64, y: f64) {
    let mut raycaster = Raycaster::default();
    raycaster.set_from_camera(&Vector2::new(x, y), &*app.camera.borrow());
    let ray = raycaster.ray;

    app.mouse_ray_target = ray;
    app.last_move = three_rs::utils::now_ms();

    // `ray.intersectPlane()` with the room's front plane.
    let distance = (DEPTH / 2.0 - ray.origin.z) / ray.direction.z;
    if distance >= 0.0 {
        app.mouse_light_target = ray.at(distance);
    }
}

fn respawn_balls(app: &mut App) {
    let hw = app.pool.width / 2.0 - RADIUS - 0.1;
    let hd = DEPTH / 2.0 - RADIUS - 0.1;

    for _ in 0..5 {
        let x = (app.random.next() - 0.5) * 2.0 * hw;
        let y = HEIGHT - RADIUS - app.random.next();
        let z = (app.random.next() - 0.5) * 2.0 * hd;
        let index = (app.random.next() * app.pool.balls.len() as f64).floor() as usize;

        // `physics.setMeshPosition()` also stops the body.
        let ball = &mut app.pool.balls[index];
        ball.position.set(x, y, z);
        ball.velocity = Vector3::ZERO;
        ball.spin = Vector3::ZERO;
    }
}

/// The page's `animate()`. The step `RapierPhysics` takes from its own
/// `setInterval( step, 1000 / 60 )` comes first, once a frame.
pub fn animate(app: &mut App) {
    let dt = app.timer.update().get_delta().min(1.0 / 30.0);

    app.pool.step(dt);
    write_instances(&app.balls_mesh, &app.pool.balls);

    let ease_factor = 1.0 - (-EASE_SPEED * dt).exp();
    app.mouse_ray
        .origin
        .lerp(&app.mouse_ray_target.origin, ease_factor);
    app.mouse_ray
        .direction
        .lerp(&app.mouse_ray_target.direction, ease_factor);
    app.mouse_light
        .borrow_mut()
        .position
        .lerp(&app.mouse_light_target, ease_factor);

    // The page pushes from the instance matrices, which a respawn leaves
    // alone until the next step.
    let drawn: Vec<Vector3> = app.pool.balls.iter().map(|ball| ball.position).collect();

    if app.pointer_down {
        respawn_balls(app);
    }

    if three_rs::utils::now_ms() - app.last_move < 50.0 {
        let push_radius = 1.5;
        let push_strength = 15.0;

        for (ball, position) in app.pool.balls.iter_mut().zip(&drawn) {
            let closest = app.mouse_ray.closest_point_to_point(position);
            let dist = closest.distance_to(position);

            if dist < push_radius {
                let mut push_dir = *position;
                push_dir.sub(&closest);
                if push_dir.length_sq() < 0.001 {
                    push_dir.set(0.0, 1.0, 0.0);
                }
                push_dir.normalize();

                // `physics.applyImpulse()`, on a body of mass 1.
                let strength = push_strength * (1.0 - dist / push_radius);
                ball.velocity.add_scaled_vector(&push_dir, strength);
            }
        }
    }

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`: a new room, for the new aspect ratio.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    let scene = app.scene.borrow();
    for mesh in app.wall_meshes.drain(..) {
        scene.remove(&mesh);
    }
    scene.remove(&app.balls_mesh);

    let room = build_scene(
        &scene,
        &mut app.camera.borrow_mut(),
        &mut app.random,
        width / height,
    );
    app.pool = room.pool;
    app.balls_mesh = room.balls_mesh;
    app.wall_meshes = room.wall_meshes;
}

/// The page has no controls: the pointer pushes the balls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

pub fn controls_and_camera(
    _app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    None
}

/// Runs the page the way the e2e harness does — one frame, clock pinned — and
/// writes the drawing buffer to `argv[1]`.
fn main() {
    three_rs::testing::pin_time(Some(0.0));

    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().expect("no canvas target");

    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_postprocessing_ssgi_ballpool.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
