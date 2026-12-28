//! Port of `three.js/examples/webgpu_compute_particles.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! 200000 sprites over a grid, simulated in three `instancedArray`s. The
//! init kernel lays them out in a square and colours them, the update kernel
//! applies gravity, bounce and friction once a frame, and a third kernel
//! pushes the ones near the pointer away. The material is a
//! `SpriteNodeMaterial` whose `positionNode` is the position buffer read as
//! an instanced attribute (`positions.toAttribute()`).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. No pointer moves there, so the hit
//! kernel is never dispatched; [`pointer_move`] is the page's `onMove()` for a
//! caller that has a pointer. The `Inspector` GUI's four uniforms are fields
//! of [`App`].
//!
//! Ported by Kam (pull request 367) against r187, and brought to r188.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    distance, float, hash, if_then, instance_index, instanced_array, shape_circle,
    uniform_settable, uv, vec3_join, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    plane_geometry, Color, GridHelper, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    Raycaster, Renderer, RendererParameters, Scene, Sprite, Vector2,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;
pub const PARTICLE_COUNT: usize = 200_000;

/// The page's buffers, its GUI uniforms and its three kernels.
pub struct Particles {
    pub positions: StorageArray,
    pub velocities: StorageArray,
    pub colors: StorageArray,
    pub gravity: SettableValue,
    pub bounce: SettableValue,
    pub friction: SettableValue,
    pub size: SettableValue,
    size_node: NodeRef,
    pub click_position: SettableValue,
    /// `computeInit` — `Init Particles`.
    pub compute_init: ComputeFlow,
    /// `computeParticles` — `Update Particles`.
    pub compute_particles: ComputeFlow,
    /// `computeHit` — `Hit Particles`.
    pub compute_hit: ComputeFlow,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub particles: Particles,
    plane: ObjectRef,
}

/// `Fn( … )().compute( particleCount ).setName( name )`.
fn kernel(name: &str, statements: Vec<NodeRef>) -> ComputeFlow {
    let mut flow = ComputeFlow::new(statements, PARTICLE_COUNT);
    flow.name = Some(name.into());
    flow
}

pub fn particles() -> Particles {
    let (gravity_node, gravity) = uniform_settable(Type::F32, vec![-0.00098]);
    let (bounce_node, bounce) = uniform_settable(Type::F32, vec![0.8]);
    let (friction_node, friction) = uniform_settable(Type::F32, vec![0.99]);
    let (size_node, size) = uniform_settable(Type::F32, vec![0.12]);
    let (click, click_position) = uniform_settable(Type::Vec3, vec![0.0; 3]);

    let positions = instanced_array(PARTICLE_COUNT, Type::Vec3);
    let velocities = instanced_array(PARTICLE_COUNT, Type::Vec3);
    let colors = instanced_array(PARTICLE_COUNT, Type::Vec3);

    let position = positions.element(instance_index());
    let velocity = velocities.element(instance_index());
    let color = colors.element(instance_index());

    // compute

    let separation = 0.2;
    let amount = (PARTICLE_COUNT as f64).sqrt();
    let offset = float(amount / 2.0);

    // `instanceIndex.mod( amount )` with the fractional 447.2…: the constant
    // takes the uint operand's type, so three emits `447u`.
    let x = instance_index().modulo(amount as u32);
    let z = instance_index().div(amount as u32);

    let compute_init = kernel(
        "Init Particles",
        vec![
            position.x().assign(offset.sub(x).mul(separation)),
            position.z().assign(offset.sub(z).mul(separation)),
            color.x().assign(hash(instance_index())),
            color.y().assign(hash(instance_index().add(2u32))),
        ],
    );

    let compute_particles = kernel(
        "Update Particles",
        vec![
            velocity.add_assign(vec3_join(vec![float(0.0), gravity_node, float(0.0)])),
            position.add_assign(velocity.clone()),
            velocity.mul_assign(friction_node),
            // floor
            if_then(
                position.y().less_than(0.0),
                vec![
                    position.y().assign(float(0.0)),
                    velocity.y().assign(velocity.y().negate().mul(bounce_node)),
                    // floor friction
                    velocity.x().assign(velocity.x().mul(0.9)),
                    velocity.z().assign(velocity.z().mul(0.9)),
                ],
            ),
        ],
    );

    // Hit

    let dist = distance(position.clone(), click.clone());
    let direction = position.sub(click).normalize();
    let dist_area = float(3.0).sub(dist).max(0.0);
    let power = dist_area.mul(0.01);
    let relative_power = power.mul(hash(instance_index()).mul(1.5).add(0.5));
    let compute_hit = kernel(
        "Hit Particles",
        vec![velocity.assign(velocity.add(direction.mul(relative_power)))],
    );

    Particles {
        positions,
        velocities,
        colors,
        gravity,
        bounce,
        friction,
        size,
        size_node,
        click_position,
        compute_init,
        compute_particles,
        compute_hit,
    }
}

/// The page's `SpriteNodeMaterial`.
pub fn material(particles: &Particles) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.color_node = Some(uv().mul(particles.colors.element(instance_index())));
    material.position_node = Some(particles.positions.to_attribute());
    material.scale_node = Some(particles.size_node.clone());
    material.opacity_node = Some(shape_circle());
    material.alpha_to_coverage = true;
    material.transparent = true;
    material
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, 20.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let state = particles();

    // create particles

    let particles = Sprite::new(material(&state));
    {
        let mut object = particles.borrow_mut();
        object
            .payload
            .sprite_mut()
            .expect("three-rs: the particles are a sprite")
            .count = PARTICLE_COUNT;
        object.frustum_culled = false;
    }
    scene.add(&particles);

    //

    let grey = Color::from_hex(0x303030);
    let helper = GridHelper::new(90.0, 45, grey, grey);
    scene.add(&helper);

    let mut geometry = plane_geometry(200.0, 200.0, 1, 1);
    geometry.rotate_x(-std::f64::consts::FRAC_PI_2);

    let mut plane_material = MeshBasicNodeMaterial::new();
    plane_material.visible = false;
    let plane = Mesh::new(Rc::new(geometry), plane_material);
    scene.add(&plane);

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    renderer.compute(&state.compute_init).unwrap();

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 5.0;
    controls.max_distance = 200.0;
    controls.target.set(0.0, -8.0, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        particles: state,
        plane,
    }
}

/// The page's `onMove()`, in canvas pixels. The page returns early while
/// `isOrbitControlsActive`; here the caller, which routes the drag to the
/// controls, does not call this during one.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64, width: f64, height: f64) {
    let pointer = Vector2::new(
        (client_x / width) * 2.0 - 1.0,
        -(client_y / height) * 2.0 + 1.0,
    );
    let mut raycaster = Raycaster::default();
    raycaster.set_from_camera(&pointer, &app.camera);

    if let Some(hit) = raycaster.intersect_object(&app.plane, false).first() {
        // move to uniform
        app.particles
            .click_position
            .set(vec![hit.point.x, -1.0, hit.point.z]);

        // compute
        app.renderer.compute(&app.particles.compute_hit).unwrap();
    }
}

/// The page's animation loop.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.renderer
        .compute(&app.particles.compute_particles)
        .unwrap();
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
        .unwrap_or_else(|| "target/webgpu_compute_particles.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
