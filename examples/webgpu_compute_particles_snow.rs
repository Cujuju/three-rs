//! Port of `three.js/examples/webgpu_compute_particles_snow.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! 100000 flakes fall on a tree. Each frame an orthographic camera above the
//! scene draws it with `collisionPosMaterial` as `scene.overrideMaterial`,
//! which writes the height of the highest surface into a one-channel
//! half-float target. The update kernel reads the texel under each flake and,
//! once the flake is there, writes its position into a second buffer, which a
//! second mesh of 100000 instances is drawn from. That mesh is on the layer the
//! collision camera sees, so snow lands on snow.
//!
//! The scene is drawn into a pass and composed with a blurred copy of itself, a
//! vignette, and a pass that holds only the teapot at the top of the tree.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The clock is pinned, so `time` is 0.
//!
//! What the page writes one way and the port another:
//!
//! * **`pass( teapotTree, camera )`.** three renders any `Object3D` as if it
//!   were a scene, and the teapot is a child of `scene` at the same time.
//!   [`pass`] takes a [`Scene`], so the pass has its own, holding a second mesh
//!   over the same geometry.
//! * **The blurs.** [`GaussianBlurNode`] is not one of the nodes the
//!   `RenderPipeline` runs itself, so [`animate`] renders both first.
//! * **The tree's shared material.** A mesh owns its material here, so each cone
//!   has a clone of `coneMaterial`.
//!
//! Ported by Kam (pull request 367) against r187, and brought to r188.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{cone_geometry, cylinder_geometry};
use three_rs::materials::Blending;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{
    color, distance, hash, if_else, instance_index, instanced_array, position_local,
    position_world, screen_uv, texture_uv, time, vec2, vec3, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    pass, plane_geometry, sphere_geometry, teapot_geometry, Background, Color, DirectionalLight,
    Fog, Group, HemisphereLight, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PassNode, PerspectiveCamera, RenderPipeline, RenderTarget, Renderer, RendererParameters, Scene,
    Texture, TextureFilter, TextureType, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;
pub const MAX_PARTICLE_COUNT: usize = 100_000;
const SURFACE_OFFSET: f64 = 0.2;
const SPEED: f64 = 0.4;

/// The page's four buffers and two kernels.
pub struct Snow {
    pub position_buffer: StorageArray,
    pub scale_buffer: StorageArray,
    pub static_position_buffer: StorageArray,
    pub data_buffer: StorageArray,
    /// `computeInit` — `Init Particles`.
    pub compute_init: ComputeFlow,
    /// `computeParticles` — `Update Particles`.
    pub compute_particles: ComputeFlow,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub snow: Snow,
    pub collision_camera: OrthographicCamera,
    pub collision_pos_rt: RenderTarget,
    /// `collisionPosMaterial`, `None` while it is `scene.overrideMaterial`.
    /// Moved rather than cloned: a clone is another material to the renderer.
    collision_pos_material: Option<MeshBasicNodeMaterial>,
    pub scene_pass: PassNode,
    pub teapot_tree_pass: PassNode,
    pub teapot_tree_pass_blurred: GaussianBlurNode,
    pub scene_pass_color_blurred: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// `new RenderTarget( 1024, 1024 )` with the page's red half-float texture and
/// nearest filters.
pub fn collision_target() -> RenderTarget {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.mag_filter = TextureFilter::Nearest;
    options.min_filter = TextureFilter::Nearest;
    let target = RenderTarget::new_with_options(1024, 1024, options)
        .expect("three-rs: half float is a colour type");
    target.set_red_format();
    target.texture().set_generate_mipmaps(false);
    target
}

/// `collisionPosMaterial`. The port has no `material.toneMapped`; the page's
/// `false` changes nothing, as nothing is tone mapped into a render target.
pub fn collision_pos_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.blending = Blending::No;
    material.fog = false;
    material.color_node = Some(position_world().y());
    material
}

/// `Fn( … )().compute( maxParticleCount )` with a name.
fn kernel(name: &str, statements: Vec<NodeRef>) -> ComputeFlow {
    let mut flow = ComputeFlow::new(statements, MAX_PARTICLE_COUNT);
    flow.name = Some(name.into());
    flow
}

pub fn snow(collision_pos_texture: &Texture) -> Snow {
    let position_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let scale_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let static_position_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let data_buffer = instanced_array(MAX_PARTICLE_COUNT, Type::Vec4);

    let position = position_buffer.element(instance_index());
    let scale = scale_buffer.element(instance_index());
    let static_position = static_position_buffer.element(instance_index());
    let particle_data = data_buffer.element(instance_index());

    // compute

    // `randUint = () => uint( Math.random() * 0xFFFFFF )`: a uint constant is
    // printed through `Math.round()`. Nothing on the page draws before it.
    let mut random = DeterministicRandom::new();
    let mut rand_uint = || (random.next() * 0xff_ffff as f64).round() as u32;

    let rand_x = hash(instance_index());
    let rand_y = hash(instance_index().add(rand_uint()));
    let rand_z = hash(instance_index().add(rand_uint()));
    // `instanceIndex.add( Math.random() )`, with no `randUint()`: the number
    // becomes a constant of the index's own type, so it is 0 or 1.
    let scale_seed = random.next().round() as u32;

    let compute_init = kernel(
        "Init Particles",
        vec![
            position.x().assign(rand_x.mul(100.0).add(-50.0)),
            position.y().assign(rand_y.mul(500.0).add(3.0)),
            position.z().assign(rand_z.mul(100.0).add(-50.0)),
            scale.assign(
                hash(instance_index().add(scale_seed))
                    .mul(0.8)
                    .add(0.2)
                    .to(Type::Vec3),
            ),
            static_position.assign(vec3(1000.0, 10000.0, 1000.0)),
            particle_data.y().assign(rand_y.mul(-0.1).add(-0.02)),
            particle_data.x().assign(position.x()),
            particle_data.z().assign(position.z()),
            particle_data.w().assign(rand_x),
        ],
    );

    //

    let get_coord = |pos: NodeRef| pos.add(50.0).div(100.0);

    let velocity = particle_data.y();
    let random = particle_data.w();

    let ripple_on_surface = texture_uv(collision_pos_texture, get_coord(position.xz())).x();

    let ripple_floor_area = ripple_on_surface.add(scale.x().mul(SURFACE_OFFSET));

    let compute_particles = kernel(
        "Update Particles",
        vec![if_else(
            position.y().greater_than(ripple_floor_area),
            vec![
                position.x().assign(
                    particle_data.x().add(
                        time()
                            .mul(random.mul(random.clone()))
                            .mul(SPEED)
                            .sin()
                            .mul(3.0),
                    ),
                ),
                position.z().assign(
                    particle_data.z().add(
                        time()
                            .mul(random.clone())
                            .mul(SPEED)
                            .cos()
                            .mul(random.mul(10.0)),
                    ),
                ),
                position.y().assign(position.y().add(velocity)),
            ],
            vec![static_position.assign(position)],
        )],
    );

    Snow {
        position_buffer,
        scale_buffer,
        static_position_buffer,
        data_buffer,
        compute_init,
        compute_particles,
    }
}

/// The material of the page's `particle( staticParticles )`.
pub fn particle_material(snow: &Snow, static_particles: bool) -> MeshBasicNodeMaterial {
    let pos_buffer = if static_particles {
        &snow.static_position_buffer
    } else {
        &snow.position_buffer
    };
    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0xeeeeee), 0.9, 0.0);
    material.position_node = Some(
        position_local()
            .mul(snow.scale_buffer.to_attribute())
            .add(pos_buffer.to_attribute()),
    );
    material
}

/// `plane.material`: the floor fades out 20 units from the tree.
pub fn floor_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0x0c1e1e), 0.5, 0.0);
    material.transparent = true;
    material.opacity_node = Some(
        distance(position_local().xz().mul(0.05), 0.0)
            .saturate()
            .one_minus(),
    );
    material
}

/// The page's `tree( count = 8 )`.
fn tree() -> ObjectRef {
    let count = 8;
    let cone_material = MeshBasicNodeMaterial::standard(Color::from_hex(0x0d492c), 0.6, 0.0);

    let object = Group::new();
    for i in 0..count {
        let radius = (1 + i) as f64;
        let cone = Mesh::new(
            Rc::new(cone_geometry(radius * 0.95, radius * 1.25, 32, 1)),
            cone_material.clone(),
        );
        cone.borrow_mut().position.y = (count - i) as f64 * 1.5 + count as f64 * 0.6;
        object.add(&cone);
    }

    let cone = Mesh::new(
        Rc::new(cylinder_geometry(1.0, 1.0, count as f64, 32)),
        cone_material,
    );
    cone.borrow_mut().position.y = count as f64 / 2.0;
    object.add(&cone);

    object
}

/// `scene.backgroundNode`.
pub fn background_node() -> NodeRef {
    distance(screen_uv(), 0.5)
        .mul(2.0)
        .mix(color(0x0f4140), color(0x060a0d))
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    {
        let mut object = camera.node.borrow_mut();
        object.position.set(20.0, 2.0, 20.0);
        object.layers.enable(2);
    }
    camera.look_at(&Vector3::new(0.0, 40.0, 0.0));

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0x0f3c37), 5.0, 40.0).into());

    let dir_light = DirectionalLight::new(Color::from_hex(0xf9ff9b), 9.0);
    dir_light.borrow_mut().position.set(10.0, 10.0, 0.0);
    scene.add(&dir_light);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0x0f3c37),
        Color::from_hex(0x080d10),
        100.0,
    ));

    //

    let mut collision_camera = OrthographicCamera::new(-50.0, 50.0, 50.0, -50.0, 0.1, 50.0);
    collision_camera.object.position.y = 50.0;
    collision_camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
    collision_camera.object.layers.enable(1);

    let collision_pos_rt = collision_target();
    let collision_pos_material = collision_pos_material();

    //

    let state = snow(&collision_pos_rt.texture());

    // rain

    let geometry = Rc::new(sphere_geometry(SURFACE_OFFSET, 5, 5));

    let particle = |static_particles: bool| {
        let particles = Mesh::new(
            geometry.clone(),
            particle_material(&state, static_particles),
        );
        {
            let mut object = particles.borrow_mut();
            object
                .mesh_mut()
                .expect("three-rs: the particles are a mesh")
                .count = Some(MAX_PARTICLE_COUNT);
            object.layers.disable_all();
            object.layers.enable(if static_particles { 1 } else { 2 });
        }
        particles
    };

    let dynamic_particles = particle(false);
    let static_particles = particle(true);

    scene.add(&dynamic_particles);
    scene.add(&static_particles);

    // floor geometry

    let mut floor_geometry = plane_geometry(100.0, 100.0, 1, 1);
    floor_geometry.rotate_x(-PI / 2.0);

    let plane = Mesh::new(Rc::new(floor_geometry), floor_material());
    scene.add(&plane);

    // tree

    let teapot_geometry = Rc::new(teapot_geometry(0.5, 18));
    let teapot_tree = || {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::from_hex(0xfcfb9e);
        let mesh = Mesh::new(teapot_geometry.clone(), material);
        mesh.borrow_mut().position.y = 18.0;
        mesh
    };

    scene.add(&tree());
    scene.add(&teapot_tree());

    //

    scene.background = Some(Background::Node(background_node()));

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.set_clear_color(Color::from_hex(0x000000), 1.0);

    //

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 10.0, 0.0);
    controls.min_distance = 25.0;
    controls.max_distance = 35.0;
    controls.max_polar_angle = PI / 1.7;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = -0.7;
    controls.update(&mut camera, None);

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let scene_pass = pass(scene.clone(), camera.clone());
    let vignette = distance(screen_uv(), 0.5).mul(1.35).saturate().one_minus();

    let teapot_scene = Scene::new();
    teapot_scene.add(&teapot_tree());
    let teapot_tree_pass = pass(Rc::new(RefCell::new(teapot_scene)), camera.clone());

    let mut options = GaussianBlurOptions::default();
    options.resolution_scale = 0.2;
    let teapot_tree_pass_blurred = gaussian_blur(
        &teapot_tree_pass.texture(),
        Some(vec2(1.0, 1.0)),
        6,
        options,
    );

    let mut options = GaussianBlurOptions::default();
    options.resolution_scale = 0.5;
    let scene_pass_color_blurred =
        gaussian_blur(&scene_pass.texture(), Some(vec2(1.0, 1.0)), 4, options);

    // compose

    let mut total_pass = scene_pass.node();
    total_pass = total_pass.add(scene_pass_color_blurred.node().mul(0.1));
    total_pass = total_pass.mul(vignette);
    total_pass = total_pass.add(
        teapot_tree_pass
            .node()
            .mul(10.0)
            .add(teapot_tree_pass_blurred.node()),
    );

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(total_pass);

    //

    renderer.compute(&state.compute_init).unwrap();

    App {
        renderer,
        scene,
        camera,
        controls,
        snow: state,
        collision_camera,
        collision_pos_rt,
        collision_pos_material: Some(collision_pos_material),
        scene_pass,
        teapot_tree_pass,
        teapot_tree_pass_blurred,
        scene_pass_color_blurred,
        render_pipeline,
    }
}

/// The page's animation loop.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);

    fall(app);

    // result

    app.scene_pass_color_blurred.render(&mut app.renderer);
    app.teapot_tree_pass_blurred.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The simulation half of [`animate`]: the collision pass and the kernel that
/// reads it. The scene and the renderer are left as they were found.
pub fn fall(app: &mut App) {
    // position

    {
        let mut scene = app.scene.borrow_mut();
        scene.override_material = app.collision_pos_material.take();
        app.renderer
            .set_render_target(Some(app.collision_pos_rt.clone()));
        app.renderer.render(&scene, &mut app.collision_camera);
    }

    // compute

    app.renderer.compute(&app.snow.compute_particles).unwrap();

    app.collision_pos_material = app.scene.borrow_mut().override_material.take();
    app.renderer.set_render_target(None);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The example's controls.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_particles_snow.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
