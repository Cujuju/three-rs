//! Port of `three.js/examples/webgpu_compute_particles_rain.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! 50000 drops fall on a box and Suzanne. Each frame an orthographic camera
//! above the scene draws what is on layer 1 with `collisionPosMaterial` as
//! `scene.overrideMaterial`, which writes the world position of the highest
//! surface into a half-float target; the update kernel reads the texel under
//! each drop, and where the drop has reached it leaves a ripple and starts the
//! drop again at the top. Half of both are drawn, the drops as billboards and
//! the ripples as three crossed planes.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The clock is pinned, so `delta` and
//! `time` are 0.
//!
//! `BufferGeometryLoader.load()` is asynchronous on the page; the harness
//! fires its RAF only once the network is idle, so the load is synchronous
//! here, after everything the page adds before the callback runs. The
//! `Inspector` GUI's three controls are `collision_box_pos_ui`, the box's own
//! `scale.x` and [`set_drop_count`].
//!
//! Ported by Kam (pull request 367) against r187, and brought to r188.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::materials::Side;
use three_rs::nodes::tsl::{
    billboarding, delta_time, distance, exp, float, hash, if_then, instance_index, instanced_array,
    length, position_geometry, position_world, texture_uv, time, uv, vec2, Billboarding,
    StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    box_geometry, plane_geometry, AmbientLight, BufferGeometryLoader, Color, DirectionalLight,
    Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, PerspectiveCamera, RenderTarget,
    Renderer, RendererParameters, Scene, Texture, TextureFilter, TextureType, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;
pub const MAX_PARTICLE_COUNT: usize = 50_000;
pub const INSTANCE_COUNT: usize = MAX_PARTICLE_COUNT / 2;

/// The page's four buffers and two kernels.
pub struct Rain {
    pub position_buffer: StorageArray,
    pub velocity_buffer: StorageArray,
    pub ripple_position_buffer: StorageArray,
    pub ripple_time_buffer: StorageArray,
    /// `computeInit` — `Rain / Initialize Particles`.
    pub compute_init: ComputeFlow,
    /// `computeParticles` — `Rain / Update Particles`.
    pub compute_particles: ComputeFlow,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub rain: Rain,
    pub collision_box: ObjectRef,
    pub collision_camera: OrthographicCamera,
    pub collision_pos_rt: RenderTarget,
    /// `collisionPosMaterial`, `None` while it is `scene.overrideMaterial`.
    /// Moved rather than cloned: a clone is another material to the renderer.
    collision_pos_material: Option<MeshBasicNodeMaterial>,
    /// The GUI's target for the box, which it moves to by `lerp()`.
    pub collision_box_pos_ui: Vector3,
    pub monkey: ObjectRef,
    rain_particles: ObjectRef,
    ripple_particles: ObjectRef,
    pub timer: Timer,
}

/// `Fn( … )().compute( maxParticleCount ).setName( name )`.
fn kernel(name: &str, statements: Vec<NodeRef>) -> ComputeFlow {
    let mut flow = ComputeFlow::new(statements, MAX_PARTICLE_COUNT);
    flow.name = Some(name.into());
    flow
}

/// `new RenderTarget( 1024, 1024 )` with the page's half-float type and
/// nearest filters.
pub fn collision_target() -> RenderTarget {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.mag_filter = TextureFilter::Nearest;
    options.min_filter = TextureFilter::Nearest;
    let target = RenderTarget::new_with_options(1024, 1024, options)
        .expect("three-rs: half float is a colour type");
    target.texture().set_generate_mipmaps(false);
    target
}

/// `collisionPosMaterial`.
pub fn collision_pos_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(position_world());
    material
}

pub fn rain(collision_pos_texture: &Texture) -> Rain {
    let position_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let velocity_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let ripple_position_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let ripple_time_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);

    let position = position_buffer.element(instance_index());
    let velocity = velocity_buffer.element(instance_index());
    let ripple_position = ripple_position_buffer.element(instance_index());
    let ripple_time = ripple_time_buffer.element(instance_index());

    // compute

    // `randUint = () => uint( Math.random() * 0xFFFFFF )`: a uint constant is
    // printed through `Math.round()`. Nothing on the page draws before it.
    let mut random = DeterministicRandom::new();
    let mut rand_uint = || (random.next() * 0xff_ffff as f64).round() as u32;

    let rand_x = hash(instance_index());
    let rand_y = hash(instance_index().add(rand_uint()));
    let rand_z = hash(instance_index().add(rand_uint()));

    let compute_init = kernel(
        "Rain / Initialize Particles",
        vec![
            position.x().assign(rand_x.mul(100.0).add(-50.0)),
            position.y().assign(rand_y.mul(25.0)),
            position.z().assign(rand_z.mul(100.0).add(-50.0)),
            velocity.y().assign(rand_x.mul(-0.04).add(-0.2)),
            ripple_position.x().assign(rand_z.mul(100.0).add(-50.0)),
            ripple_position.y().assign(float(-1.0)),
            ripple_position.z().assign(rand_y.mul(100.0).add(-50.0)),
            ripple_time.x().assign(float(1000.0)),
        ],
    );

    //

    let get_coord = |pos: NodeRef| pos.add(50.0).div(100.0);

    let collision_area = texture_uv(collision_pos_texture, get_coord(position.xz()));

    let surface_offset = 0.05;

    let floor_position = collision_area.y().add(surface_offset);

    // floor

    let ripple_pivot_offset_y = -0.9;

    // `instanceIndex.add( time )`: a uint plus a float is a float, which
    // `hash()` takes back to its uint seed.
    let respawn = |offset: NodeRef| {
        hash(instance_index().to(Type::F32).add(offset).to(Type::U32))
            .mul(100.0)
            .add(-50.0)
    };

    let hit = if_then(
        position
            .y()
            .add(ripple_pivot_offset_y)
            .less_than(floor_position.clone()),
        vec![
            position.y().assign(float(25.0)),
            ripple_position.xz().assign(position.xz()),
            ripple_position.y().assign(floor_position),
            // reset hit time: x = time
            ripple_time.x().assign(float(1.0)),
            // next drops will not fall in the same place
            position.x().assign(respawn(time())),
            position
                .z()
                .assign(respawn(time().add(float(rand_uint() as f64)))),
        ],
    );

    let ripple_on_surface = texture_uv(collision_pos_texture, get_coord(ripple_position.xz()));

    let ripple_floor_area = ripple_on_surface.y().add(surface_offset);

    let compute_particles = kernel(
        "Rain / Update Particles",
        vec![
            position.add_assign(velocity),
            ripple_time
                .x()
                .assign(ripple_time.x().add(delta_time().mul(4.0))),
            hit,
            if_then(
                ripple_position.y().greater_than(ripple_floor_area),
                vec![ripple_time.x().assign(float(1000.0))],
            ),
        ],
    );

    Rain {
        position_buffer,
        velocity_buffer,
        ripple_position_buffer,
        ripple_time_buffer,
        compute_init,
        compute_particles,
    }
}

pub fn rain_material(rain: &Rain) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(exp(distance(uv(), vec2(0.5, 0.0)).one_minus().mul(3.0)).mul(0.1));
    material.position_node = Some(position_geometry().add(rain.position_buffer.to_attribute()));
    let mut options = Billboarding::default();
    options.horizontal_rotation = true;
    material.vertex_node = Some(billboarding(options));
    material.opacity = 0.2;
    material.depth_write = false;
    material.depth_test = true;
    material.transparent = true;
    material
}

pub fn ripple_material(rain: &Rain) -> MeshBasicNodeMaterial {
    let ripple_time = rain.ripple_time_buffer.element(instance_index()).x();

    let center = length(uv().add(vec2(-0.5, -0.5))).mul(7.0);
    let distance = ripple_time.sub(center);
    let ripple_effect = distance.min(1.0).sub(distance.max(1.0).sub(1.0));

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(ripple_effect);
    material.position_node =
        Some(position_geometry().add(rain.ripple_position_buffer.to_attribute()));
    material.opacity_node = Some(ripple_time.mul(0.3).one_minus().max(0.0).mul(0.5));
    material.side = Side::Double;
    material.force_single_pass = true;
    material.depth_write = false;
    material.depth_test = true;
    material.transparent = true;
    material
}

/// `BufferGeometryUtils.mergeGeometries( geometries )` for the page's indexed
/// planes: the attributes end to end, and each index moved past the vertices
/// before it.
fn merge_geometries(geometries: &[BufferGeometry]) -> BufferGeometry {
    let mut merged = BufferGeometry::new();
    for (name, item_size) in [("position", 3), ("normal", 3), ("uv", 2)] {
        let mut data = Vec::new();
        for geometry in geometries {
            let attribute = geometry
                .get_attribute(name)
                .expect("three-rs: a plane has the attribute");
            data.extend_from_slice(&attribute.array());
        }
        merged.set_attribute(name, BufferAttribute::new(data, item_size));
    }

    let mut indices = Vec::new();
    let mut offset = 0;
    for geometry in geometries {
        let index = geometry
            .index
            .as_ref()
            .expect("three-rs: a plane is indexed");
        indices.extend((0..index.count()).map(|i| (offset + index.get_x(i)) as u32));
        offset += geometry
            .get_attribute("position")
            .expect("three-rs: a plane has positions")
            .count();
    }
    merged.set_index(&indices);
    merged
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 110.0);
    camera.node.borrow_mut().position.set(40.0, 8.0, 0.0);
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), 0.5);
    dir_light.borrow_mut().position.set(3.0, 17.0, 17.0);
    scene.add(&dir_light);

    scene.add(&AmbientLight::new(Color::from_hex(0x111111), 1.0));

    //

    let mut collision_camera = OrthographicCamera::new(-50.0, 50.0, 50.0, -50.0, 0.1, 50.0);
    collision_camera.object.position.y = 50.0;
    collision_camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
    collision_camera.object.layers.disable_all();
    collision_camera.object.layers.enable(1);

    let collision_pos_rt = collision_target();
    let collision_pos_material = collision_pos_material();

    //

    let state = rain(&collision_pos_rt.texture());

    // rain

    let rain_particles = Mesh::new(
        Rc::new(plane_geometry(0.1, 2.0, 1, 1)),
        rain_material(&state),
    );
    scene.add(&rain_particles);

    // ripple geometry

    let mut surface_ripple_geometry = plane_geometry(2.5, 2.5, 1, 1);
    surface_ripple_geometry.rotate_x(-PI / 2.0);

    let mut x_ripple_geometry = plane_geometry(1.0, 2.0, 1, 1);
    x_ripple_geometry.rotate_y(-PI / 2.0);

    let z_ripple_geometry = plane_geometry(1.0, 2.0, 1, 1);

    let ripple_geometry = merge_geometries(&[
        surface_ripple_geometry,
        x_ripple_geometry,
        z_ripple_geometry,
    ]);

    let ripple_particles = Mesh::new(Rc::new(ripple_geometry), ripple_material(&state));
    scene.add(&ripple_particles);

    // floor geometry

    let mut floor_geometry = plane_geometry(1000.0, 1000.0, 1, 1);
    floor_geometry.rotate_x(-PI / 2.0);

    let mut floor_material = MeshBasicNodeMaterial::new();
    floor_material.color = Color::from_hex(0x050505);
    let plane = Mesh::new(Rc::new(floor_geometry), floor_material);
    scene.add(&plane);

    //

    let collision_box = Mesh::new(
        Rc::new(box_geometry(30.0, 1.0, 15.0, 1, 1, 1)),
        MeshBasicNodeMaterial::standard(Color::from_hex(0x333333), 1.0, 0.0),
    );
    {
        let mut object = collision_box.borrow_mut();
        object.position.y = 12.0;
        object.scale.x = 3.5;
        object.layers.enable(1);
    }
    scene.add(&collision_box);

    //

    let timer = Timer::new();

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    renderer.compute(&state.compute_init).unwrap();

    //

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 5.0;
    controls.max_distance = 50.0;
    controls.update(&mut camera, None);

    // use lerp to smooth the movement
    let collision_box_pos_ui = collision_box.borrow().position;

    // The loader's callback.
    let mut geometry = BufferGeometryLoader::new()
        .load(
            three_rs::testing::three_js_dir()
                .join("examples/models/json/suzanne_buffergeometry.json"),
        )
        .expect("three-rs: suzanne_buffergeometry.json loads");
    geometry.compute_vertex_normals();

    let monkey = Mesh::new(
        Rc::new(geometry),
        MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    );
    {
        let mut object = monkey.borrow_mut();
        object.scale.set_scalar(5.0);
        object.set_rotation(0.0, PI / 2.0, 0.0);
        object.position.y = 4.5;
        object.layers.enable(1); // add to collision layer
    }
    scene.add(&monkey);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        rain: state,
        collision_box,
        collision_camera,
        collision_pos_rt,
        collision_pos_material: Some(collision_pos_material),
        collision_box_pos_ui,
        monkey,
        rain_particles,
        ripple_particles,
        timer,
    };
    set_drop_count(&mut app, INSTANCE_COUNT);
    app
}

/// `rainParticles.count = rippleParticles.count = count`, the GUI's "drop
/// count". The kernel always moves all 50000.
pub fn set_drop_count(app: &mut App, count: usize) {
    for mesh in [&app.rain_particles, &app.ripple_particles] {
        mesh.borrow_mut()
            .mesh_mut()
            .expect("three-rs: the particles are meshes")
            .count = Some(count);
    }
}

/// The page's animation loop.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    {
        let mut monkey = app.monkey.borrow_mut();
        let rotation = monkey.rotation;
        monkey.set_rotation(rotation.x, rotation.y + delta, rotation.z);
    }

    let ui = app.collision_box_pos_ui;
    let collision_box_pos = Vector3::new(ui.x, ui.y, -ui.z);
    app.collision_box
        .borrow_mut()
        .position
        .lerp(&collision_box_pos, 10.0 * delta);

    // position

    app.scene.override_material = app.collision_pos_material.take();
    app.renderer
        .set_render_target(Some(app.collision_pos_rt.clone()));
    app.renderer.render(&app.scene, &mut app.collision_camera);

    // compute

    app.renderer.compute(&app.rain.compute_particles).unwrap();

    // result

    app.collision_pos_material = app.scene.override_material.take();
    app.renderer.set_render_target(None);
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
        .unwrap_or_else(|| "target/webgpu_compute_particles_rain.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
