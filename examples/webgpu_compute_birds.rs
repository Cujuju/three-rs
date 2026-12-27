//! Port of `three.js/examples/webgpu_compute_birds.html`, calling the three-rs
//! API in the same order the page's `init()` / `render()` do.
//!
//! 8192 instanced birds of three triangles, flocking in two compute passes:
//! `Birds Velocity` steers each bird by every other (an O(n²) loop), away from
//! the pointer's ray and towards the centre; `Birds Position` moves it and
//! turns its wing phase. The bird's `vertexNode` reads the three storage
//! buffers and flaps, points and places the triangles.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, and `performance.now()` is pinned, so `deltaTime` is 0:
//! the graded frame shows the birds where `Math.random()` put them. What the
//! passes do with a real step is checked in `tests/renderer_compute_birds.rs`.
//!
//! The `Inspector` panel and its three sliders are hidden by `clean-page.js`
//! and are not ported; their uniforms are on [`Flock`]. The `freedom` and
//! `now` uniforms are left out: the page declares them and no shader reads
//! either.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::BufferAttribute;
use three_rs::geometries::icosahedron_geometry;
use three_rs::materials::Side;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, camera_projection_matrix, camera_view_matrix, continue_loop, float, if_else, if_then,
    instance_index, length, loop_options, mat3_join, model_world_matrix, position_local,
    storage_f32, to_assignable, to_const, to_var, to_varying, uint, uniform_settable, vec4_join,
    vertex_index, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::utils::now_ms;
use three_rs::{
    BufferGeometry, Color, Fog, InstancedMesh, Mesh, MeshBasicNodeMaterial, PerspectiveCamera,
    Raycaster, Renderer, RendererParameters, Scene, ToneMapping, Vector2,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const BIRDS = 8192;`
pub const BIRDS: usize = 8192;
/// `const SPEED_LIMIT = 9.0;`
const SPEED_LIMIT: f64 = 9.0;
/// `const BOUNDS = 800, BOUNDS_HALF = BOUNDS / 2;`
const BOUNDS: f64 = 800.0;
const BOUNDS_HALF: f64 = BOUNDS / 2.0;

/// `class BirdGeometry extends THREE.BufferGeometry` — three triangles each
/// and no normals.
pub fn bird_geometry() -> BufferGeometry {
    let wings_span = 20.0;
    #[rustfmt::skip]
    let vertices = vec![
        // Body
        0.0, 0.0, -20.0,
        0.0, -8.0, 10.0,
        0.0, 0.0, 30.0,
        // Left Wing
        0.0, 0.0, -15.0,
        -wings_span, 0.0, 5.0,
        0.0, 0.0, 15.0,
        // Right Wing
        0.0, 0.0, 15.0,
        wings_span, 0.0, 5.0,
        0.0, 0.0, -15.0,
    ];
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.scale(0.2, 0.2, 0.2);
    geometry
}

/// The sky's `MeshBasicNodeMaterial`: vertex positions make the atmosphere
/// colours.
pub fn sky_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(to_varying(
        None,
        vec4_join(vec![
            float(0.25).sub(position_local().y()),
            float(-0.25).sub(position_local().y()),
            float(1.5).add(position_local().y()),
            float(1.0),
        ]),
    ));
    material.side = Side::Back;
    material
}

/// The three storage buffers, `effectController` and the two kernels. Split
/// out so the WGSL gate and the GPU test build exactly what the example runs.
pub struct Flock {
    /// `instancedArray( positionArray, 'vec3' ).setName( 'positionStorage' )`
    pub positions: StorageArray,
    /// `instancedArray( velocityArray, 'vec3' ).setName( 'velocityStorage' )`
    pub velocities: StorageArray,
    /// `instancedArray( phaseArray, 'float' ).setName( 'phaseStorage' )`
    pub phases: StorageArray,
    /// `effectController.separation`
    pub separation: SettableValue,
    /// `effectController.alignment`
    pub alignment: SettableValue,
    /// `effectController.cohesion`
    pub cohesion: SettableValue,
    /// `effectController.deltaTime`
    pub delta_time: SettableValue,
    /// `effectController.rayOrigin`
    pub ray_origin: SettableValue,
    /// `effectController.rayDirection`
    pub ray_direction: SettableValue,
    /// `computeVelocity`
    pub compute_velocity: ComputeFlow,
    /// `computePosition`
    pub compute_position: ComputeFlow,
}

impl Flock {
    /// The flock over `x, y, z` triples, every wing at phase 1.
    pub fn new(position_array: &[f32], velocity_array: &[f32]) -> Self {
        let birds = position_array.len() / 3;

        let positions = storage_f32(position_array, Type::Vec3).set_name("positionStorage");
        let velocities = storage_f32(velocity_array, Type::Vec3).set_name("velocityStorage");
        let phases = storage_f32(&vec![1.0; birds], Type::F32).set_name("phaseStorage");
        // `setPBO( true )` on each is for the WebGL2 fallback.

        let named = |name: &'static str, ty: Type, value: Vec<f64>| {
            let (node, cell) = uniform_settable(ty, value);
            (node.set_name(name), cell)
        };
        let (separation, separation_value) = named("separation", Type::F32, vec![15.0]);
        let (alignment, alignment_value) = named("alignment", Type::F32, vec![20.0]);
        let (cohesion, cohesion_value) = named("cohesion", Type::F32, vec![20.0]);
        let (delta_time, delta_time_value) = named("deltaTime", Type::F32, vec![0.0]);
        let (ray_origin, ray_origin_value) = named("rayOrigin", Type::Vec3, vec![0.0; 3]);
        let (ray_direction, ray_direction_value) = named("rayDirection", Type::Vec3, vec![0.0; 3]);

        let compute_velocity = {
            let pi_2 = float(std::f64::consts::PI).mul(2.0);
            let limit = to_var(Some("limit"), float(SPEED_LIMIT));

            let zone_radius = to_const(None, separation.add(&alignment).add(&cohesion));
            let separation_thresh = to_const(None, separation.div(&zone_radius));
            let alignment_thresh = to_const(None, separation.add(&alignment).div(&zone_radius));
            let zone_radius_sq = to_const(None, zone_radius.mul(&zone_radius));

            // Cache current bird's position and velocity outside the loop
            let bird_index = to_const(Some("birdIndex"), instance_index());
            let position = to_var(None, positions.element(&bird_index));
            let velocity = to_var(None, velocities.element(&bird_index));

            // Add influence of pointer position to velocity using cached position
            let direction_to_ray = to_const(None, ray_origin.sub(&position));
            let projection_length = to_const(None, direction_to_ray.dot(&ray_direction));
            let closest_point =
                to_const(None, ray_origin.sub(ray_direction.mul(&projection_length)));
            let direction_to_closest_point = to_const(None, closest_point.sub(&position));
            let distance_to_closest_point = to_const(None, length(&direction_to_closest_point));
            let distance_to_closest_point_sq = to_const(
                None,
                distance_to_closest_point.mul(&distance_to_closest_point),
            );

            let ray_radius = to_const(None, float(150.0));
            let ray_radius_sq = to_const(None, ray_radius.mul(&ray_radius));

            let near_ray = if_then(distance_to_closest_point_sq.less_than(&ray_radius_sq), {
                let velocity_adjust = distance_to_closest_point_sq
                    .div(&ray_radius_sq)
                    .sub(1.0)
                    .mul(&delta_time)
                    .mul(100.0);
                vec![
                    velocity
                        .add_assign(direction_to_closest_point.normalize().mul(velocity_adjust)),
                    limit.add_assign(5.0),
                ]
            });

            // Attract flocks to center
            let dir_to_center = to_var(None, position.clone());

            let neighbours = loop_options("i", Type::U32, uint(0), uint(birds as u32), "<", |i| {
                // Cache bird's position and velocity
                let bird_position = positions.element(i);
                let dir_to_bird = bird_position.sub(&position);
                let dist_to_bird = length(&dir_to_bird);
                let dist_to_bird_sq = dist_to_bird.mul(&dist_to_bird);
                let percent = dist_to_bird_sq.div(&zone_radius_sq);

                // Separation - Move apart for comfort
                let separate = {
                    let velocity_adjust = separation_thresh.div(&percent).sub(1.0).mul(&delta_time);
                    vec![velocity.sub_assign(dir_to_bird.normalize().mul(velocity_adjust))]
                };

                // Alignment - fly the same direction
                let align = {
                    let thresh_delta = alignment_thresh.sub(&separation_thresh);
                    let adjusted_percent = percent.sub(&separation_thresh).div(thresh_delta);
                    let bird_velocity = velocities.element(i);

                    let cos_range = adjusted_percent.mul(&pi_2).cos();
                    let cos_range_adjust = float(0.5).sub(cos_range.mul(0.5)).add(0.5);
                    let velocity_adjust = cos_range_adjust.mul(&delta_time);
                    vec![velocity.add_assign(bird_velocity.normalize().mul(velocity_adjust))]
                };

                // Attraction / Cohesion - move closer
                let attract = {
                    let thresh_delta = alignment_thresh.one_minus();
                    let adjusted_percent = thresh_delta.equal(0.0).select(
                        float(1.0),
                        percent.sub(&alignment_thresh).div(&thresh_delta),
                    );

                    let cos_range = adjusted_percent.mul(&pi_2).cos();
                    let adj1 = cos_range.mul(-0.5);
                    let adj2 = adj1.add(0.5);
                    let adj3 = float(0.5).sub(adj2);

                    let velocity_adjust = adj3.mul(&delta_time);
                    vec![velocity.add_assign(dir_to_bird.normalize().mul(velocity_adjust))]
                };

                vec![
                    if_then(i.equal(&bird_index), vec![continue_loop()]),
                    if_then(dist_to_bird.less_than(0.0001), vec![continue_loop()]),
                    // Don't apply any changes to velocity if the bird is
                    // outside the zone's radius.
                    if_then(
                        dist_to_bird_sq.greater_than(&zone_radius_sq),
                        vec![continue_loop()],
                    ),
                    // Determine which threshold the bird is flying within
                    // and adjust its velocity accordingly. `ElseIf` is an
                    // `If` inside the `Else`, as in three's `StackNode`.
                    if_else(
                        percent.less_than(&separation_thresh),
                        separate,
                        vec![if_else(
                            percent.less_than(&alignment_thresh),
                            align,
                            attract,
                        )],
                    ),
                ]
            });

            let mut flow = ComputeFlow::new(
                vec![
                    limit.clone(),
                    zone_radius,
                    separation_thresh,
                    alignment_thresh,
                    zone_radius_sq,
                    bird_index.clone(),
                    position,
                    velocity.clone(),
                    direction_to_ray,
                    projection_length,
                    closest_point,
                    direction_to_closest_point,
                    distance_to_closest_point,
                    distance_to_closest_point_sq,
                    ray_radius,
                    ray_radius_sq,
                    near_ray,
                    dir_to_center.clone(),
                    dir_to_center.y().mul_assign(2.5),
                    velocity.sub_assign(dir_to_center.normalize().mul(&delta_time).mul(5.0)),
                    neighbours,
                    if_then(
                        length(&velocity).greater_than(&limit),
                        vec![velocity.assign(velocity.normalize().mul(&limit))],
                    ),
                    // Write back the final velocity to storage
                    velocities.element(&bird_index).assign(&velocity),
                ],
                birds,
            );
            flow.name = Some("Birds Velocity".to_string());
            flow
        };

        let compute_position = {
            let velocity = velocities.element(instance_index());
            let phase = phases.element(instance_index());

            let mod_value = phase
                .add(&delta_time)
                .add(length(velocity.xz()).mul(&delta_time).mul(3.0))
                .add(velocity.y().max(0.0).mul(&delta_time).mul(6.0));

            let mut flow = ComputeFlow::new(
                vec![
                    positions
                        .element(instance_index())
                        .add_assign(velocity.mul(&delta_time).mul(15.0)),
                    phases
                        .element(instance_index())
                        .assign(mod_value.modulo(62.83)),
                ],
                birds,
            );
            flow.name = Some("Birds Position".to_string());
            flow
        };

        Self {
            positions,
            velocities,
            phases,
            separation: separation_value,
            alignment: alignment_value,
            cohesion: cohesion_value,
            delta_time: delta_time_value,
            ray_origin: ray_origin_value,
            ray_direction: ray_direction_value,
            compute_velocity,
            compute_position,
        }
    }

    /// `birdVertexTSL()` — animate the bird mesh within the vertex shader, then
    /// apply the position offset to the vertices.
    fn bird_vertex(&self) -> NodeRef {
        let position = to_var(None, position_local());
        let new_phase = to_var(None, self.phases.element(instance_index()));
        let new_velocity = to_var(None, self.velocities.element(instance_index()).normalize());

        let new_position = model_world_matrix()
            .mul(vec4_join(vec![position.clone(), float(1.0)]))
            .xyz();

        let xz = length(new_velocity.xz());
        let xyz = float(1.0);
        let x = new_velocity.y().mul(new_velocity.y()).one_minus().sqrt();

        let cosry = to_var(None, new_velocity.x().div(&xz));
        let sinry = to_var(None, new_velocity.z().div(&xz));

        let cosrz = x.div(&xyz);
        let sinrz = to_var(None, new_velocity.y().div(&xyz));

        #[rustfmt::skip]
        let maty = mat3_join(vec![
            cosry.clone(), float(0.0), sinry.negate(),
            float(0.0), float(1.0), float(0.0),
            sinry.clone(), float(0.0), cosry.clone(),
        ]);

        #[rustfmt::skip]
        let matz = mat3_join(vec![
            cosrz.clone(), sinrz.clone(), float(0.0),
            sinrz.negate(), cosrz, float(0.0),
            float(0.0), float(0.0), float(1.0),
        ]);

        let final_vert = to_assignable(maty.mul(matz).mul(new_position));

        block(
            vec![
                position.clone(),
                new_phase.clone(),
                new_velocity.clone(),
                // flap wings
                if_then(
                    vertex_index()
                        .equal(uint(4))
                        .or(vertex_index().equal(uint(7))),
                    vec![position.y().assign(new_phase.sin().mul(5.0))],
                ),
                new_velocity.z().mul_assign(-1.0),
                cosry,
                sinry,
                sinrz,
                final_vert.add_assign(self.positions.element(instance_index())),
            ],
            camera_projection_matrix()
                .mul(camera_view_matrix())
                .mul(vec4_join(vec![final_vert, float(1.0)])),
        )
    }

    /// `birdMaterial`.
    pub fn bird_material(&self) -> MeshBasicNodeMaterial {
        // `new THREE.NodeMaterial()`: unlit, and with no `color` property its
        // diffuse colour is `vec3()`, black.
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(three_rs::nodes::tsl::vec3(0.0, 0.0, 0.0));
        material.vertex_node = Some(self.bird_vertex());
        material.side = Side::Double;
        material
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub flock: Flock,
    /// `pointer`
    pub pointer: Vector2,
    raycaster: Raycaster,
    last: f64,
}

pub fn init() -> App {
    let last = now_ms();

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 5000.0);
    camera.node.borrow_mut().position.z = 1000.0;

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0xffffff), 700.0, 3000.0).into());

    // Pointer
    let pointer = Vector2::ZERO;
    let raycaster = Raycaster::default();

    // Sky
    let mesh = Mesh::new(Rc::new(icosahedron_geometry(1.0, 6)), sky_material());
    mesh.borrow_mut().set_rotation(0.0, 0.0, 0.75);
    mesh.borrow_mut().scale.set_scalar(1200.0);
    scene.add(&mesh);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    // Initialize position, velocity, and phase values
    let mut random = DeterministicRandom::new();
    let mut position_array = Vec::with_capacity(BIRDS * 3);
    let mut velocity_array = Vec::with_capacity(BIRDS * 3);
    for _ in 0..BIRDS {
        for _ in 0..3 {
            position_array.push((random.next() * BOUNDS - BOUNDS_HALF) as f32);
        }
        for _ in 0..3 {
            velocity_array.push(((random.next() - 0.5) * 10.0) as f32);
        }
    }
    let flock = Flock::new(&position_array, &velocity_array);

    let bird_mesh = InstancedMesh::new(Rc::new(bird_geometry()), flock.bird_material(), BIRDS);
    {
        let mut mesh = bird_mesh.borrow_mut();
        mesh.set_rotation(0.0, FRAC_PI_2, 0.0);
        mesh.matrix_auto_update = false;
        mesh.frustum_culled = false;
        mesh.update_matrix();
    }
    scene.add(&bird_mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        flock,
        pointer,
        raycaster,
        last,
    }
}

/// The page's `onPointerMove( event )`, `x` and `y` being its `clientX` and
/// `clientY`.
pub fn on_pointer_move(app: &mut App, x: f64, y: f64) {
    let (width, height) = app.renderer.size();
    app.pointer.x = (x / width) * 2.0 - 1.0;
    app.pointer.y = 1.0 - (y / height) * 2.0;
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    let now = now_ms();
    // safety cap on large deltas
    let delta_time = ((now - app.last) / 1000.0).min(1.0);
    app.last = now;

    app.raycaster.set_from_camera(&app.pointer, &app.camera);

    let ray = &app.raycaster.ray;
    app.flock.delta_time.set(vec![delta_time]);
    app.flock.ray_origin.set(ray.origin.to_array().to_vec());
    app.flock
        .ray_direction
        .set(ray.direction.to_array().to_vec());

    app.renderer.compute(&app.flock.compute_velocity).unwrap();
    app.renderer.compute(&app.flock.compute_position).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);

    // Move pointer away so we only affect birds when moving the mouse
    app.pointer.y = 10.0;
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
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
        .unwrap_or_else(|| "target/webgpu_compute_birds.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
