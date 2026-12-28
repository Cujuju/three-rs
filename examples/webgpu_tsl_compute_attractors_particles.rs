//! Port of `three.js/examples/webgpu_tsl_compute_attractors_particles.html`,
//! calling the three-rs API in the same order the page's `init()` /
//! `animate()` do.
//!
//! 262144 sprites in two `instancedArray`s. The init kernel hashes a position
//! in a flat slab and a small velocity for each; the update kernel pulls every
//! particle towards three attractors, spins it about each one's axis, limits
//! and damps its speed, and wraps it in a box. The sprites are an
//! `InstancedMesh` with a `SpriteNodeMaterial`, blended additively and
//! coloured by speed. Each attractor has a ring and an arrow, and a
//! `TransformControls` in rotate mode around them.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws six values from
//! `Math.random()`: five seeds for the init kernel, then the one of the
//! particle's mass.
//!
//! The `Inspector` GUI is not ported; its uniforms are fields of
//! [`Particles`] and its three functions are [`reset`], [`set_controls_mode`]
//! and [`set_helper_visible`]. A caller with a pointer hands it to an
//! attractor's `controls` and the events those return to
//! [`Attractor::on_events`], which is the page's `change` listener.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{Mode, OrbitControls, TransformControls, TransformControlsEvent};
use three_rs::geometries::{cone_geometry, ring_geometry_full};
use three_rs::materials::{Blending, Side};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    float, hash, if_then, instance_index, instanced_array, loop_n, mix, to_var,
    uniform_array_vec3_settable, uniform_settable, uniform_value, vec3, vec3_join, vec4_join,
    StorageArray, UniformArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, AmbientLight, Color, DirectionalLight, Group, InstancedMesh, Mesh,
    MeshBasicNodeMaterial, Object3D, ObjectRef, PerspectiveCamera, Quaternion, Renderer,
    RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;
/// `Math.pow( 2, 18 )`.
pub const COUNT: usize = 1 << 18;

/// `attractorsPositions`' three vectors.
const POSITIONS: [[f64; 3]; 3] = [[-1.0, 0.0, 0.0], [1.0, 0.0, -0.5], [0.0, 0.5, 1.0]];

/// `attractorsRotationAxes`' three vectors.
fn rotation_axes() -> [[f64; 3]; 3] {
    let mut axis = Vector3::new(1.0, 0.0, -0.5);
    axis.normalize();
    [[0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [axis.x, axis.y, axis.z]]
}

/// The page's buffers, its uniforms and its two kernels.
pub struct Particles {
    pub position_buffer: StorageArray,
    pub velocity_buffer: StorageArray,
    /// `attractorsPositions.array`, three components to an attractor.
    pub attractors_positions: SettableValue,
    /// `attractorsRotationAxes.array`, three components to an attractor.
    pub attractors_rotation_axes: SettableValue,
    pub attractor_mass: SettableValue,
    pub particle_global_mass: SettableValue,
    pub time_scale: SettableValue,
    pub spinning_strength: SettableValue,
    pub max_speed: SettableValue,
    pub velocity_damping: SettableValue,
    pub scale: SettableValue,
    pub bound_half_extent: SettableValue,
    pub color_a: SettableValue,
    pub color_b: SettableValue,
    /// `initCompute`: `Attractor Particles / Initialize`.
    pub init_compute: ComputeFlow,
    /// `updateCompute`: `Attractor Particles / Update`.
    pub update_compute: ComputeFlow,
    color_node: NodeRef,
    scale_node: NodeRef,
}

/// `attractors[ i ]`.
pub struct Attractor {
    pub reference: ObjectRef,
    pub helper: ObjectRef,
    pub ring: ObjectRef,
    pub arrow: ObjectRef,
    pub controls: TransformControls,
    /// `controls.enabled` of the page's `OrbitControls` is `false` while this
    /// is `true`: the `dragging-changed` listener.
    pub dragging: bool,
    index: usize,
    positions: SettableValue,
    rotation_axes: SettableValue,
}

impl Attractor {
    /// The page's `dragging-changed` and `change` listeners, for the events a
    /// pointer method of [`Attractor::controls`] returned.
    pub fn on_events(&mut self, events: &[TransformControlsEvent]) {
        for event in events {
            match event {
                TransformControlsEvent::PropertyChanged("dragging") => {
                    self.dragging = self.controls.dragging();
                }
                TransformControlsEvent::Change => {
                    let (position, quaternion) = {
                        let reference = self.reference.borrow();
                        (reference.position, reference.quaternion)
                    };
                    let mut orientation = Vector3::new(0.0, 1.0, 0.0);
                    orientation.apply_quaternion(&quaternion);
                    for (cell, v) in [
                        (&self.positions, position),
                        (&self.rotation_axes, orientation),
                    ] {
                        let mut values = cell.get();
                        values[self.index * 3..][..3].copy_from_slice(&[v.x, v.y, v.z]);
                        cell.set(values);
                    }
                }
                _ => {}
            }
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub attractors: Vec<Attractor>,
    pub particles: Particles,
    pub mesh: ObjectRef,
}

/// `sphericalToVec3( phi, theta )`: an `Fn` with no layout, so it is inlined.
fn spherical_to_vec3(phi: NodeRef, theta: NodeRef) -> NodeRef {
    let sin_phi_radius = phi.sin();
    vec3_join(vec![
        sin_phi_radius.mul(theta.sin()),
        phi.cos(),
        sin_phi_radius.mul(theta.cos()),
    ])
}

/// `Fn( … )().compute( count ).setName( name )`.
fn kernel(name: &str, statements: Vec<NodeRef>) -> ComputeFlow {
    let mut flow = ComputeFlow::new(statements, COUNT);
    flow.name = Some(name.into());
    flow
}

fn uniform_float(value: f64) -> (NodeRef, SettableValue) {
    uniform_settable(Type::F32, vec![value])
}

/// `uniform( color( hex ) )`: the working-space components.
fn uniform_color(hex: u32) -> (NodeRef, SettableValue) {
    let c = Color::from_hex(hex);
    uniform_settable(Type::Vec3, vec![c.r, c.g, c.b])
}

pub fn particles() -> Particles {
    let (attractors_positions_node, attractors_positions): (UniformArray, _) =
        uniform_array_vec3_settable(&POSITIONS);
    let (attractors_rotation_axes_node, attractors_rotation_axes): (UniformArray, _) =
        uniform_array_vec3_settable(&rotation_axes());
    let attractors_length = uniform_value(Type::U32, vec![POSITIONS.len() as f64]);

    let (attractor_mass_node, attractor_mass) = uniform_float(1e7);
    let (particle_global_mass_node, particle_global_mass) = uniform_float(1e4);
    let (time_scale_node, time_scale) = uniform_float(1.0);
    let (spinning_strength_node, spinning_strength) = uniform_float(2.75);
    let (max_speed_node, max_speed) = uniform_float(8.0);
    let gravity_constant = 6.67e-11;
    let (velocity_damping_node, velocity_damping) = uniform_float(0.1);
    let (scale_uniform, scale) = uniform_float(0.008);
    let (bound_half_extent_node, bound_half_extent) = uniform_float(8.0);
    let (color_a_node, color_a) = uniform_color(0x5900ff);
    let (color_b_node, color_b) = uniform_color(0xffa575);

    let position_buffer = instanced_array(COUNT, Type::Vec3);
    let velocity_buffer = instanced_array(COUNT, Type::Vec3);

    // `uint( Math.random() * 0xffffff )`: a uint constant is printed through
    // `Math.trunc()`. Nothing on the page draws before it.
    let mut random = DeterministicRandom::new();
    let mut hash_seeded = || {
        let seed = (random.next() * 0xff_ffff as f64) as u32;
        hash(instance_index().add(seed))
    };

    // init compute

    let position = position_buffer.element(instance_index());
    let velocity = velocity_buffer.element(instance_index());

    let base_position = vec3_join(vec![hash_seeded(), hash_seeded(), hash_seeded()])
        .sub(0.5)
        .mul(vec3(5.0, 0.2, 5.0));
    let phi = hash_seeded().mul(PI).mul(2.0);
    let theta = hash_seeded().mul(PI);
    let base_velocity = spherical_to_vec3(phi, theta).mul(0.05);

    let init_compute = kernel(
        "Attractor Particles / Initialize",
        vec![
            position.assign(base_position),
            velocity.assign(base_velocity),
        ],
    );

    // update compute

    let particle_mass_multiplier = to_var(None, hash_seeded().remap(0.25, 1.0, 0.0, 1.0));
    let particle_mass = to_var(
        None,
        particle_mass_multiplier.mul(particle_global_mass_node),
    );

    // uses fixed delta to consistent result
    let delta = to_var(None, float(1.0 / 60.0).mul(time_scale_node));

    // force

    let force = to_var(None, vec3(0.0, 0.0, 0.0));

    let attract = loop_n("i", attractors_length, |i| {
        let attractor_position = attractors_positions_node.element_xyz(i.clone());
        let attractor_rotation_axis = attractors_rotation_axes_node.element_xyz(i.clone());
        let to_attractor = attractor_position.sub(position.clone());
        let distance = to_attractor.length();
        let direction = to_attractor.normalize();

        // gravity
        let gravity_strength = to_var(
            None,
            attractor_mass_node
                .mul(particle_mass)
                .mul(gravity_constant)
                .div(distance.pow(2.0)),
        );
        let gravity_force = direction.mul(gravity_strength.clone());

        // spinning
        let spinning_force = attractor_rotation_axis
            .mul(gravity_strength.clone())
            .mul(spinning_strength_node);
        let spinning_velocity = spinning_force.cross(to_attractor);

        vec![
            gravity_strength,
            force.add_assign(gravity_force),
            force.add_assign(spinning_velocity),
        ]
    });

    // box loop

    let half_half_extent = to_var(None, bound_half_extent_node.div(2.0));

    let update_compute = kernel(
        "Attractor Particles / Update",
        vec![
            delta.clone(),
            force.clone(),
            attract,
            // velocity
            velocity.add_assign(force.mul(delta.clone())),
            if_then(
                velocity.length().greater_than(max_speed_node.clone()),
                vec![velocity.assign(velocity.normalize().mul(max_speed_node.clone()))],
            ),
            velocity.mul_assign(velocity_damping_node.one_minus()),
            // position
            position.add_assign(velocity.mul(delta)),
            half_half_extent.clone(),
            position.assign(
                position
                    .add(half_half_extent.clone())
                    .modulo(bound_half_extent_node)
                    .sub(half_half_extent),
            ),
        ],
    );

    // nodes

    let speed = velocity_buffer.to_attribute().length();
    let color_mix = speed.div(max_speed_node).smoothstep(0.0, 0.5);
    let final_color = mix(color_a_node, color_b_node, color_mix);
    let color_node = vec4_join(vec![final_color, float(1.0)]);

    let scale_node = particle_mass_multiplier.mul(scale_uniform);

    Particles {
        position_buffer,
        velocity_buffer,
        attractors_positions,
        attractors_rotation_axes,
        attractor_mass,
        particle_global_mass,
        time_scale,
        spinning_strength,
        max_speed,
        velocity_damping,
        scale,
        bound_half_extent,
        color_a,
        color_b,
        init_compute,
        update_compute,
        color_node,
        scale_node,
    }
}

/// The page's `SpriteNodeMaterial`.
pub fn material(particles: &Particles) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.blending = Blending::Additive;
    material.depth_write = false;
    material.position_node = Some(particles.position_buffer.to_attribute());
    material.color_node = Some(particles.color_node.clone());
    material.scale_node = Some(particles.scale_node.clone());
    material
}

/// The page's `attractors`, before they are added to the scene.
pub fn attractors(particles: &Particles) -> Vec<Attractor> {
    let helpers_ring_geometry = Rc::new(ring_geometry_full(1.0, 1.02, 32, 1, 0.0, PI * 1.5));
    let helpers_arrow_geometry = Rc::new(cone_geometry(0.1, 0.4, 12, 1));
    let mut helpers_material = MeshBasicNodeMaterial::new();
    helpers_material.side = Side::Double;

    let attractor = |(index, (position, axis)): (usize, ([f64; 3], [f64; 3]))| {
        let reference = Object3D::default().into_node();
        {
            let mut object = reference.borrow_mut();
            let [x, y, z] = position;
            object.position.set(x, y, z);
            let [x, y, z] = axis;
            let mut quaternion = Quaternion::default();
            quaternion.set_from_unit_vectors(&Vector3::new(0.0, 1.0, 0.0), &Vector3::new(x, y, z));
            object.set_rotation_from_quaternion(&quaternion);
        }
        let helper = Group::new();
        helper.borrow_mut().scale.set_scalar(0.325);
        reference.add(&helper);

        let ring = Mesh::new(helpers_ring_geometry.clone(), helpers_material.clone());
        ring.borrow_mut().set_rotation(-PI * 0.5, 0.0, 0.0);
        helper.add(&ring);

        let arrow = Mesh::new(helpers_arrow_geometry.clone(), helpers_material.clone());
        {
            let mut object = arrow.borrow_mut();
            object.position.x = 1.0;
            object.position.z = 0.2;
            object.set_rotation(PI * 0.5, 0.0, 0.0);
        }
        helper.add(&arrow);

        let mut controls = TransformControls::new();
        controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
        controls.set_mode(Mode::Rotate);
        controls.set_size(0.5);
        controls.attach(&reference);

        Attractor {
            reference,
            helper,
            ring,
            arrow,
            controls,
            dragging: false,
            index,
            positions: particles.attractors_positions.clone(),
            rotation_axes: particles.attractors_rotation_axes.clone(),
        }
    };
    POSITIONS
        .into_iter()
        .zip(rotation_axes())
        .enumerate()
        .map(attractor)
        .collect()
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(3.0, 5.0, 8.0);

    let scene = Scene::new();

    // ambient light

    let ambient_light = AmbientLight::new(Color::from_hex(0xffffff), 0.5);
    scene.add(&ambient_light);

    // directional light

    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 1.5);
    directional_light.borrow_mut().position.set(4.0, 2.0, 0.0);
    scene.add(&directional_light);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.set_clear_color(Color::from_hex(0x000000), 1.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 0.1;
    controls.max_distance = 50.0;

    // attractors

    let particles = particles();

    let attractors = attractors(&particles);
    for attractor in &attractors {
        scene.add(&attractor.reference);
        scene.add(attractor.controls.get_helper());
    }

    // particles

    renderer.compute(&particles.init_compute).unwrap();

    // mesh

    let geometry = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
    let mesh = InstancedMesh::new(geometry, material(&particles), COUNT);
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        attractors,
        particles,
        mesh,
    }
}

/// The GUI's `reset`.
pub fn reset(app: &mut App) {
    app.renderer.compute(&app.particles.init_compute).unwrap();
}

/// The GUI's `controlsMode`: `None` is its `'none'`, which stops the controls
/// taking the pointer. The page also sets their `visible`, which
/// `TransformControls` does not have, so three draws them all the same.
pub fn set_controls_mode(app: &mut App, mode: Option<Mode>) {
    for attractor in &mut app.attractors {
        attractor.controls.enabled = mode.is_some();
        if let Some(mode) = mode {
            attractor.controls.set_mode(mode);
        }
    }
}

/// The GUI's `helperVisible`.
pub fn set_helper_visible(app: &mut App, visible: bool) {
    for attractor in &app.attractors {
        attractor.helper.borrow_mut().visible = visible;
    }
}

/// The page's animation loop.
pub fn animate(app: &mut App) {
    app.controls.enabled = !app.attractors.iter().any(|attractor| attractor.dragging);
    app.controls.update(&mut app.camera, None);

    app.renderer.compute(&app.particles.update_compute).unwrap();

    // three's renderer calls the helpers' `updateMatrixWorld()` as it updates
    // the scene's matrices.
    app.scene.update_matrix_world();
    for attractor in &mut app.attractors {
        attractor.controls.update(&mut app.camera);
    }
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
    for attractor in &mut app.attractors {
        attractor.controls.set_element_size(width, height);
    }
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
        .unwrap_or_else(|| "target/webgpu_tsl_compute_attractors_particles.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
