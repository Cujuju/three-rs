//! Port of `three.js/examples/webgpu_compute_particles_fluid.html`, calling
//! the three-rs API in the same order the page's `init()` / `render()` do.
//!
//! An MLS-MPM fluid: 32768 particles in a box of 64³ cells, stepped by four
//! kernels a frame. Two scatter the particles' momentum onto the grid through
//! fixed-point atomics, one turns the cells into velocities and clears them,
//! and the last gathers the velocities back and moves the particles. The
//! particle and cell buffers are arrays of structs
//! ([`StructArray`]), and the mesh reads the particles in its vertex stage.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. `Math.random` is seeded, and the
//! clock is stopped, so the graded frame is one step of `1e-5` s: the cube of
//! particles as it was filled. `tests/renderer_compute_particles_fluid.rs`
//! runs the simulation for real.
//!
//! The page passes its kernels to `renderer.compute()` as one array; here they
//! are four calls. The `Inspector` GUI's particle count is
//! [`set_particle_count`].

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::utils::merge_vertices;
use three_rs::geometries::icosahedron_geometry;
use three_rs::loaders::UltraHdrLoader;
use three_rs::math::Plane;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    abs, array, atomic_add, atomic_exchange, atomic_load, attribute, cross, float, fract, if_then,
    instance_index, instanced_array, instanced_struct_array, instanced_struct_array_f32, int, join,
    length, loop_n, max, return_void, sign, step, struct_type, to_const, to_var, transpose,
    uniform_settable, vec3, vec4_join, StorageArray, StructArray, StructElement, StructMember,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::objects::Background;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, Mesh, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Raycaster, Renderer,
    RendererParameters, Scene, Timer, ToneMapping, Vector2, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `maxParticles`.
pub const MAX_PARTICLES: usize = 8192 * 16;
/// `params.particleCount`.
pub const PARTICLE_COUNT: usize = 8192 * 4;
/// `gridSize`, the same along each axis.
pub const GRID_SIZE: usize = 64;
pub const CELL_COUNT: usize = GRID_SIZE * GRID_SIZE * GRID_SIZE;
/// `fixedPointMultiplier`: the atomics are integers.
pub const FIXED_POINT_MULTIPLIER: f64 = 1e7;
const WORKGROUP_SIZE: u32 = 64;
/// `particleStructSize`: two padded `vec3`s and a `mat3`, in floats.
pub const PARTICLE_STRUCT_SIZE: usize = 20;

/// The page's buffers, uniforms and kernels.
pub struct Fluid {
    pub particle_buffer: StructArray,
    pub cell_buffer: StructArray,
    pub cell_buffer_float: StorageArray,
    pub stiffness: SettableValue,
    pub rest_density: SettableValue,
    pub dynamic_viscosity: SettableValue,
    pub dt: SettableValue,
    pub gravity: SettableValue,
    pub mouse_ray_origin: SettableValue,
    pub mouse_ray_direction: SettableValue,
    pub mouse_force: SettableValue,
    /// `p2g1Kernel`.
    pub p2g1: ComputeFlow,
    /// `p2g2Kernel`.
    pub p2g2: ComputeFlow,
    /// `updateGridKernel`.
    pub update_grid: ComputeFlow,
    /// `g2pKernel`.
    pub g2p: ComputeFlow,
}

/// `Math.random() * 0.8 + 0.1` for each particle's position, everything else
/// zero.
pub fn particle_array() -> Vec<f32> {
    let mut random = DeterministicRandom::new();
    let mut array = vec![0.0; MAX_PARTICLES * PARTICLE_STRUCT_SIZE];
    for particle in array.as_chunks_mut::<PARTICLE_STRUCT_SIZE>().0 {
        for component in &mut particle[..3] {
            *component = (random.next() * 0.8 + 0.1) as f32;
        }
    }
    array
}

/// `int( f32.mul( fixedPointMultiplier ) )`.
fn encode_fixed_point(value: impl Into<NodeRef>) -> NodeRef {
    value.into().mul(FIXED_POINT_MULTIPLIER).to(Type::I32)
}

/// `float( i32 ).div( fixedPointMultiplier )`.
fn decode_fixed_point(value: NodeRef) -> NodeRef {
    value.to(Type::F32).div(FIXED_POINT_MULTIPLIER)
}

/// `.compute( count, [ 64, 1, 1 ] ).setName( name )`.
fn kernel(name: &str, statements: Vec<NodeRef>, count: usize) -> ComputeFlow {
    let mut flow = ComputeFlow::new(statements, count);
    flow.workgroup_size = [WORKGROUP_SIZE, 1, 1];
    flow.name = Some(name.into());
    flow
}

/// What each particle kernel computes about the 3³ cells around a particle.
struct Neighbourhood {
    grid_position: NodeRef,
    cell_index: NodeRef,
    cell_diff: NodeRef,
    weights: NodeRef,
}

/// One cell of a [`Neighbourhood`].
struct Neighbour {
    weight: NodeRef,
    /// `cellX`, the cell's integer coordinates.
    cell_x: NodeRef,
    /// `cellPtr`, its index in the grid's buffers.
    cell_ptr: NodeRef,
}

impl Neighbourhood {
    fn new(particle_position: &NodeRef, grid_size: &NodeRef) -> Self {
        let grid_position = to_var(None, particle_position.mul(grid_size));
        let cell_index = to_const(Some("cellIndex"), grid_position.to(Type::IVec3).sub(1.0));
        let cell_diff = to_const(Some("cellDiff"), fract(&grid_position).sub(0.5));
        let half = || float(0.5);
        let w0 = half()
            .mul(half().sub(&cell_diff))
            .mul(half().sub(&cell_diff));
        let w1 = float(0.75).sub(cell_diff.mul(&cell_diff));
        let w2 = half()
            .mul(half().add(&cell_diff))
            .mul(half().add(&cell_diff));
        let weights = to_const(Some("weights"), array(vec![w0, w1, w2]));
        Self {
            grid_position,
            cell_index,
            cell_diff,
            weights,
        }
    }

    /// The statements that declare it.
    fn statements(&self) -> [NodeRef; 4] {
        [
            self.grid_position.clone(),
            self.cell_index.clone(),
            self.cell_diff.clone(),
            self.weights.clone(),
        ]
    }

    /// `Loop( 3, gx => Loop( 3, gy => Loop( 3, gz => … ) ) )`.
    fn each(&self, body: impl FnOnce(Neighbour) -> Vec<NodeRef>) -> NodeRef {
        loop_n("gx", int(3), |gx| {
            vec![loop_n("gy", int(3), |gy| {
                vec![loop_n("gz", int(3), |gz| {
                    let weights = &self.weights;
                    let weight = weights
                        .element_node(gx.clone())
                        .x()
                        .mul(weights.element_node(gy.clone()).y())
                        .mul(weights.element_node(gz.clone()).z());
                    let offset = join(Type::IVec3, vec![gx.clone(), gy.clone(), gz.clone()]);
                    let cell_x = to_const(None, self.cell_index.add(offset));
                    let cell_ptr = to_const(
                        None,
                        cell_x
                            .x()
                            .mul(int((GRID_SIZE * GRID_SIZE) as i64))
                            .add(cell_x.y().mul(int(GRID_SIZE as i64)))
                            .add(cell_x.z()),
                    );
                    body(Neighbour {
                        weight,
                        cell_x,
                        cell_ptr,
                    })
                })]
            })]
        })
    }

    /// `vec3( cellX ).add( 0.5 ).sub( gridPosition ).toConst( 'cellDist' )`.
    fn cell_dist(&self, cell: &Neighbour) -> NodeRef {
        to_const(
            Some("cellDist"),
            cell.cell_x.to(Type::Vec3).add(0.5).sub(&self.grid_position),
        )
    }
}

/// The page's `clampToRoundedBox( pos, box, radius )`: the statements, and
/// `result`.
fn clamp_to_rounded_box(
    pos: &NodeRef,
    inner_box: &NodeRef,
    radius: NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    let result = to_var(None, pos.sub(0.5));
    let pp = step(inner_box, abs(&result)).mul(result.add(inner_box.negate().mul(sign(&result))));
    let pp_len = to_var(None, length(&pp));
    let dist = pp_len.sub(radius);
    let statements = vec![
        result.clone(),
        pp_len,
        if_then(
            dist.greater_than(0.0),
            vec![result.sub_assign(pp.normalize().mul(&dist).mul(1.3))],
        ),
        result.add_assign(0.5),
    ];
    (statements, result)
}

/// `setupBuffers()`, `setupUniforms()` and `setupComputeShaders()`, over
/// `particle_array` ([`particle_array`] is the page's).
pub fn fluid(particle_array: &[f32]) -> Fluid {
    let particle_struct = struct_type(
        "",
        vec![
            StructMember::new("position", Type::Vec3),
            StructMember::new("velocity", Type::Vec3),
            StructMember::new("C", Type::Mat3),
        ],
    );
    let particle_buffer = instanced_struct_array_f32(particle_array, &particle_struct);

    let cell_struct = struct_type(
        "",
        ["x", "y", "z", "mass"]
            .map(|name| StructMember::atomic(name, Type::I32))
            .to_vec(),
    );
    let cell_buffer = instanced_struct_array(CELL_COUNT, &cell_struct);
    let cell_buffer_float = instanced_array(CELL_COUNT, Type::Vec4);

    let (grid_size, _) = uniform_settable(Type::Vec3, vec![GRID_SIZE as f64; 3]);
    let (stiffness_node, stiffness) = uniform_settable(Type::F32, vec![50.0]);
    let (rest_density_node, rest_density) = uniform_settable(Type::F32, vec![1.5]);
    let (viscosity_node, dynamic_viscosity) = uniform_settable(Type::F32, vec![0.1]);
    let (dt_node, dt) = uniform_settable(Type::F32, vec![1.0 / 60.0]);
    let (gravity_node, gravity) = uniform_settable(Type::Vec3, vec![0.0, -(9.81 * 9.81), 0.0]);
    let (ray_origin_node, mouse_ray_origin) = uniform_settable(Type::Vec3, vec![0.0; 3]);
    let (ray_direction_node, mouse_ray_direction) = uniform_settable(Type::Vec3, vec![0.0; 3]);
    let (force_node, mouse_force) = uniform_settable(Type::Vec3, vec![0.0; 3]);

    let particle = particle_buffer.element(instance_index());
    let add_momentum = |cell: &StructElement, momentum: &NodeRef| {
        [
            atomic_add(cell.get("x"), encode_fixed_point(momentum.x())),
            atomic_add(cell.get("y"), encode_fixed_point(momentum.y())),
            atomic_add(cell.get("z"), encode_fixed_point(momentum.z())),
        ]
    };

    // the MLS-MPM system uses four compute shaders:
    // 1. p2g1Kernel & 2. p2g2Kernel: These particle2grid kernels transfer the particles' energy to the grid
    // 3. updateGridKernel: updates the grid and clears the atomic cell buffer in place for the next pass
    // 4. g2pKernel: grid2particle kernel, transfers the grid energy back to the particles

    let p2g1 = {
        let particle_position = to_const(Some("particlePosition"), particle.get("position"));
        let particle_velocity = to_const(Some("particleVelocity"), particle.get("velocity"));
        let c = to_const(Some("C"), particle.get("C"));
        let cells = Neighbourhood::new(&particle_position, &grid_size);

        let scatter = cells.each(|neighbour| {
            let cell_dist = cells.cell_dist(&neighbour);
            let q = c.mul(&cell_dist);
            // assuming particle mass = 1.0
            let mass_contrib = neighbour.weight.clone();
            let vel_contrib = to_const(
                Some("velContrib"),
                mass_contrib.mul(particle_velocity.add(q)),
            );
            let cell = cell_buffer.element(&neighbour.cell_ptr);
            let mut statements = vec![
                neighbour.cell_x.clone(),
                cell_dist,
                vel_contrib.clone(),
                neighbour.cell_ptr.clone(),
            ];
            statements.extend(add_momentum(&cell, &vel_contrib));
            statements.push(atomic_add(
                cell.get("mass"),
                encode_fixed_point(mass_contrib),
            ));
            statements
        });

        let mut statements = vec![particle_position, particle_velocity, c];
        statements.extend(cells.statements());
        statements.push(scatter);
        kernel(
            "Fluid Simulation / Particle to Grid, Transfer",
            statements,
            PARTICLE_COUNT,
        )
    };

    let p2g2 = {
        let particle_position = to_const(Some("particlePosition"), particle.get("position"));
        let cells = Neighbourhood::new(&particle_position, &grid_size);

        let density = to_var(Some("density"), float(0.0));
        let gather = cells.each(|neighbour| {
            let cell = cell_buffer.element(&neighbour.cell_ptr);
            let mass = decode_fixed_point(atomic_load(cell.get("mass")));
            vec![
                neighbour.cell_x.clone(),
                neighbour.cell_ptr.clone(),
                density.add_assign(mass.mul(&neighbour.weight)),
            ]
        });

        let volume = float(1.0).div(&density);
        let pressure = to_const(
            Some("pressure"),
            max(
                0.0,
                density
                    .div(rest_density_node)
                    .pow(5.0)
                    .sub(1.0)
                    .mul(stiffness_node),
            ),
        );
        let (p, zero) = (|| pressure.negate(), || float(0.0));
        let stress = to_var(
            Some("stress"),
            join(
                Type::Mat3,
                vec![
                    p(),
                    zero(),
                    zero(),
                    zero(),
                    p(),
                    zero(),
                    zero(),
                    zero(),
                    p(),
                ],
            ),
        );
        let dudv = to_const(Some("C"), particle.get("C"));

        let strain = dudv.add(transpose(dudv.clone()));
        let add_strain = stress.add_assign(strain.mul(viscosity_node));
        let eq16_term0 = volume.mul(-4.0).mul(&stress).mul(&dt_node);

        let scatter = cells.each(|neighbour| {
            let cell_dist = cells.cell_dist(&neighbour);
            let momentum = to_const(
                Some("momentum"),
                eq16_term0.mul(&neighbour.weight).mul(&cell_dist),
            );
            let cell = cell_buffer.element(&neighbour.cell_ptr);
            let mut statements = vec![
                neighbour.cell_x.clone(),
                cell_dist,
                momentum.clone(),
                neighbour.cell_ptr.clone(),
            ];
            statements.extend(add_momentum(&cell, &momentum));
            statements
        });

        let mut statements = vec![particle_position];
        statements.extend(cells.statements());
        statements.extend([density.clone(), gather, pressure, stress, dudv, add_strain]);
        statements.push(scatter);
        kernel(
            "Fluid Simulation / Particle to Grid, Stress",
            statements,
            PARTICLE_COUNT,
        )
    };

    let update_grid = {
        let cell = cell_buffer.element(instance_index());
        let mass_exchange = atomic_exchange(cell.get("mass"), int(0));
        let mass = to_const(None, decode_fixed_point(mass_exchange));
        let cell_x = atomic_exchange(cell.get("x"), int(0));
        let cell_y = atomic_exchange(cell.get("y"), int(0));
        let cell_z = atomic_exchange(cell.get("z"), int(0));

        let velocity =
            |exchanged: &NodeRef| to_var(None, decode_fixed_point(exchanged.clone()).div(&mass));
        let (vx, vy, vz) = (velocity(&cell_x), velocity(&cell_y), velocity(&cell_z));

        let size = || int(GRID_SIZE as i64);
        let index = || instance_index().to(Type::I32);
        let x = index().div(int((GRID_SIZE * GRID_SIZE) as i64));
        let y = index().div(size()).modulo(size());
        let z = index().modulo(size());
        let wall = |coordinate: NodeRef, component: &NodeRef| {
            if_then(
                coordinate
                    .less_than(int(1))
                    .or(coordinate.greater_than(size().sub(int(2)))),
                vec![component.assign(float(0.0))],
            )
        };
        let walls = [wall(x, &vx), wall(y, &vy), wall(z, &vz)];

        let mut statements = vec![
            mass.clone(),
            cell_x,
            cell_y,
            cell_z,
            if_then(mass.less_than_equal(0.0), vec![return_void()]),
            vx.clone(),
            vy.clone(),
            vz.clone(),
        ];
        statements.extend(walls);
        statements.push(
            cell_buffer_float
                .element(instance_index())
                .assign(vec4_join(vec![vx, vy, vz, mass])),
        );
        kernel("Fluid Simulation / Update Grid", statements, CELL_COUNT)
    };

    let g2p = {
        let particle_position = to_var(Some("particlePosition"), particle.get("position"));
        let cells = Neighbourhood::new(&particle_position, &grid_size);
        let particle_velocity = to_var(None, vec3(0.0, 0.0, 0.0));

        let b = to_var(
            Some("B"),
            join(Type::Mat3, (0..9).map(|_| float(0.0)).collect()),
        );
        let gather = cells.each(|neighbour| {
            let cell_dist = cells.cell_dist(&neighbour);
            let weighted_velocity = to_const(
                Some("weightedVelocity"),
                cell_buffer_float
                    .element(&neighbour.cell_ptr)
                    .xyz()
                    .mul(&neighbour.weight),
            );
            let term = join(
                Type::Mat3,
                vec![
                    weighted_velocity.mul(cell_dist.x()),
                    weighted_velocity.mul(cell_dist.y()),
                    weighted_velocity.mul(cell_dist.z()),
                ],
            );
            vec![
                neighbour.cell_x.clone(),
                cell_dist,
                neighbour.cell_ptr.clone(),
                weighted_velocity.clone(),
                b.add_assign(term),
                particle_velocity.add_assign(weighted_velocity),
            ]
        });

        let [grid_position, cell_index, cell_diff, weights] = cells.statements();
        let mut statements = vec![
            particle_position.clone(),
            grid_position,
            particle_velocity.clone(),
            cell_index,
            cell_diff,
            weights,
            b.clone(),
            gather,
            particle.get("C").assign(b.mul(4.0)),
            // gravity
            particle_velocity.add_assign(gravity_node.mul(&dt_node)),
            // scale from (gridSize.x, gridSize.y, gridSize.z) to (1, 1, 1)
            particle_velocity.div_assign(&grid_size),
        ];

        // mouseInteraction
        let dist = length(cross(
            ray_direction_node,
            particle_position.sub(ray_origin_node),
        ));
        let force = dist.mul(3.0).one_minus().max(0.0).pow(2.0);
        statements.push(particle_velocity.add_assign(force_node.mul(force)));

        // add velocity to position
        statements.push(particle_position.add_assign(particle_velocity.mul(&dt_node)));

        // clamp position so outermost gridCells are not reached
        let size = GRID_SIZE as f64;
        statements.push(particle_position.assign(particle_position.clamp(
            vec3(1.0, 1.0, 1.0).div(&grid_size),
            vec3(size, size, size).sub(1.0).div(&grid_size),
        )));

        // add force for particles to stay within rounded box
        let inner_box = to_var(None, grid_size.mul(0.5).sub(9.0).div(&grid_size));
        let inner_radius = float(6.0).div(grid_size.x());
        let pos_next = to_const(
            Some("posNext"),
            particle_position.add(particle_velocity.mul(&dt_node).mul(2.0)),
        );
        let (clamp_statements, pos_next_clamped) =
            clamp_to_rounded_box(&pos_next, &inner_box, inner_radius);
        statements.extend([inner_box, pos_next.clone()]);
        statements.extend(clamp_statements);
        statements.push(particle_velocity.add_assign(pos_next_clamped.sub(pos_next)));

        // scale from (1, 1, 1) back to (gridSize.x, gridSize.y, gridSize.z) to
        statements.push(particle_velocity.mul_assign(&grid_size));

        statements.push(particle.get("position").assign(particle_position));
        statements.push(particle.get("velocity").assign(particle_velocity));
        kernel(
            "Fluid Simulation / Grid to Particle",
            statements,
            PARTICLE_COUNT,
        )
    };

    Fluid {
        particle_buffer,
        cell_buffer,
        cell_buffer_float,
        stiffness,
        rest_density,
        dynamic_viscosity,
        dt,
        gravity,
        mouse_ray_origin,
        mouse_ray_direction,
        mouse_force,
        p2g1,
        p2g2,
        update_grid,
        g2p,
    }
}

/// `setupMesh()`'s material.
pub fn material(fluid: &Fluid) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0x0066ff), 1.0, 0.0);
    let particle_position = fluid
        .particle_buffer
        .element(instance_index())
        .get("position");
    material.position_node = Some(attribute("position", Type::Vec3).add(particle_position));
    material
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    pub controls: OrbitControls,
    pub fluid: Fluid,
    pub particle_mesh: ObjectRef,
    timer: Timer,
    mouse_coord: Vector3,
    prev_mouse_coord: Vector3,
}

pub fn init() -> App {
    let timer = Timer::new();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.35;

    let mut scene = Scene::new();

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 10.0);
    camera.node.borrow_mut().position.set(-1.3, 1.3, -1.3);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 3.0;
    controls.max_polar_angle = std::f64::consts::PI * 0.35;

    let path = three_rs::testing::three_js_dir()
        .join("examples/textures/equirectangular/royal_esplanade_2k.hdr.jpg");
    let hdr_texture = UltraHdrLoader::new().load(path).unwrap();
    let mut environment = PmremEnvironment::from_equirectangular(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.background = Some(Background::Equirectangular(hdr_texture));
    scene.background_blurriness = 0.5;
    scene.environment = Some(environment.handle());

    // setupParticles()

    let fluid = fluid(&particle_array());

    // mergeVertices to reduce the number of vertexShaderCalls
    let mut geometry = icosahedron_geometry(0.008, 1);
    geometry.delete_attribute("uv");
    let geometry = merge_vertices(&geometry, 1e-4);

    let particle_mesh = Mesh::new(Rc::new(geometry), material(&fluid));
    {
        let mut object = particle_mesh.borrow_mut();
        object.mesh_mut().expect("a mesh").count = Some(PARTICLE_COUNT);
        object.position.set(-0.5, 0.0, -0.5);
        object.frustum_culled = false;
    }
    scene.add(&particle_mesh);

    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        fluid,
        particle_mesh,
        timer,
        mouse_coord: Vector3::ZERO,
        prev_mouse_coord: Vector3::ZERO,
    }
}

/// The GUI's `particleCount`: `4096..=MAX_PARTICLES` in steps of 4096.
pub fn set_particle_count(app: &mut App, value: usize) {
    if let Some(mesh) = app.particle_mesh.borrow_mut().mesh_mut() {
        mesh.count = Some(value);
    }
    app.fluid.p2g1.count = Some(value);
    app.fluid.p2g2.count = Some(value);
    app.fluid.g2p.count = Some(value);
}

/// The page's `onMove()`, in canvas pixels.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64, width: f64, height: f64) {
    let pointer = Vector2::new(
        (client_x / width) * 2.0 - 1.0,
        -(client_y / height) * 2.0 + 1.0,
    );
    let mut raycaster = Raycaster::default();
    raycaster.set_from_camera(&pointer, &app.camera);
    let ray = &mut raycaster.ray;
    ray.origin.x += 0.5;
    ray.origin.z += 0.5;
    app.fluid
        .mouse_ray_origin
        .set(ray.origin.to_array().to_vec());
    app.fluid
        .mouse_ray_direction
        .set(ray.direction.to_array().to_vec());

    let plane = Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0);
    if let Some(point) = ray.intersect_plane(&plane) {
        app.mouse_coord = point;
    }
}

/// `renderer.compute( [ p2g1Kernel, p2g2Kernel, updateGridKernel, g2pKernel ] )`.
pub fn step_simulation(renderer: &mut Renderer, fluid: &Fluid) {
    for kernel in [&fluid.p2g1, &fluid.p2g2, &fluid.update_grid, &fluid.g2p] {
        renderer.compute(kernel).unwrap();
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    // don't advance the time too far, for example when the window is out of focus
    let delta_time = app.timer.get_delta().clamp(0.00001, 1.0 / 60.0);
    app.fluid.dt.set(vec![delta_time]);

    let mut mouse_force = app.mouse_coord;
    mouse_force.sub(&app.prev_mouse_coord).multiply_scalar(2.0);
    let mouse_force_length = mouse_force.length();
    if mouse_force_length > 0.3 {
        mouse_force.multiply_scalar(0.3 / mouse_force_length);
    }
    app.fluid.mouse_force.set(mouse_force.to_array().to_vec());

    app.prev_mouse_coord = app.mouse_coord;

    step_simulation(&mut app.renderer, &app.fluid);

    app.environment.update(&mut app.renderer).unwrap();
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
        .unwrap_or_else(|| "target/webgpu_compute_particles_fluid.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
