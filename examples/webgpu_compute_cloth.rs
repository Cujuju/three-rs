//! Port of `three.js/examples/webgpu_compute_cloth.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! A sheet of 31x31 vertices joined by springs, hung from seven of them, with
//! a ball swinging through it. `Spring Forces` finds each spring's pull;
//! `Vertex Forces` adds up the springs of each vertex, gravity, wind and the
//! ball, and moves the vertex. Both run 360 times a second, whatever the frame
//! rate. The cloth is drawn from the same buffer: one vertex at the middle of
//! each cell, its normal from the cell's four corners.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor` and the clock stands at 0, so the graded frame has run
//! neither kernel: the cloth is the flat sheet it starts as, the ball in the
//! middle. The simulation is checked in `tests/renderer_compute_cloth.rs`,
//! after 240 steps, against three's.
//!
//! The `Inspector` panel is hidden by `clean-page.js` and is not ported; what
//! it changes is on [`App`], [`Params`] and [`Cloth`].

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{BufferAttribute, BufferGeometry, TypedArray};
use three_rs::geometries::icosahedron_geometry;
use three_rs::loaders::UltraHdrLoader;
use three_rs::materials::Side;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    attribute, float, if_then, instance_index, instanced_array, loop_options, return_void,
    storage_data, storage_f32, time, to_var, to_varying, transform_normal_to_view, tri_noise_3d,
    uint, uniform_settable, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    plane_geometry, Background, Color, Line, LineBasicNodeMaterial, Mesh, MeshBasicNodeMaterial,
    MeshPhysicalNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Timer, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

const CLOTH_WIDTH: f64 = 1.0;
const CLOTH_HEIGHT: f64 = 1.0;
const CLOTH_NUM_SEGMENTS_X: usize = 30;
const CLOTH_NUM_SEGMENTS_Y: usize = 30;
const SPHERE_RADIUS: f64 = 0.15;

/// The page's `EPSILON`, as TSL exports it.
const EPSILON: f64 = 1e-6;

/// `timePerStep`: 360 simulation steps a second, whatever the refresh rate.
pub const TIME_PER_STEP: f64 = 1.0 / 360.0;

/// One of the page's `verletVertices`.
pub struct VerletVertex {
    pub position: Vector3,
    pub is_fixed: bool,
    /// The springs that end here.
    pub spring_ids: Vec<u32>,
}

/// The page's `setupVerletGeometry()`: a grid of vertices connected by springs.
pub struct VerletGeometry {
    pub vertices: Vec<VerletVertex>,
    /// `verletSprings`: the two vertices each spring joins.
    pub springs: Vec<[u32; 2]>,
}

/// `verletVertexColumns[ x ][ y ].id`
fn vertex_id(x: usize, y: usize) -> u32 {
    (x * (CLOTH_NUM_SEGMENTS_Y + 1) + y) as u32
}

impl VerletGeometry {
    pub fn new() -> Self {
        // create the cloth's verlet vertices
        let mut vertices = Vec::new();
        for x in 0..=CLOTH_NUM_SEGMENTS_X {
            for y in 0..=CLOTH_NUM_SEGMENTS_Y {
                let pos_x =
                    x as f64 * (CLOTH_WIDTH / CLOTH_NUM_SEGMENTS_X as f64) - CLOTH_WIDTH * 0.5;
                let pos_z = y as f64 * (CLOTH_HEIGHT / CLOTH_NUM_SEGMENTS_Y as f64);
                vertices.push(VerletVertex {
                    position: Vector3::new(pos_x, CLOTH_HEIGHT * 0.5, pos_z),
                    // make some of the top vertices' positions fixed
                    is_fixed: y == 0 && x % 5 == 0,
                    spring_ids: Vec::new(),
                });
            }
        }

        // create the cloth's verlet springs
        let mut springs = Vec::new();
        let mut add_verlet_spring = |vertex0: u32, vertex1: u32| {
            let id = springs.len() as u32;
            vertices[vertex0 as usize].spring_ids.push(id);
            vertices[vertex1 as usize].spring_ids.push(id);
            springs.push([vertex0, vertex1]);
        };
        for x in 0..=CLOTH_NUM_SEGMENTS_X {
            for y in 0..=CLOTH_NUM_SEGMENTS_Y {
                let vertex0 = vertex_id(x, y);
                if x > 0 {
                    add_verlet_spring(vertex0, vertex_id(x - 1, y));
                }
                if y > 0 {
                    add_verlet_spring(vertex0, vertex_id(x, y - 1));
                }
                if x > 0 && y > 0 {
                    add_verlet_spring(vertex0, vertex_id(x - 1, y - 1));
                }
                if x > 0 && y < CLOTH_NUM_SEGMENTS_Y {
                    add_verlet_spring(vertex0, vertex_id(x - 1, y + 1));
                }
            }
        }

        Self { vertices, springs }
    }
}

impl Default for VerletGeometry {
    fn default() -> Self {
        Self::new()
    }
}

/// The page's buffers, uniforms and the two kernels over them:
/// `setupVerletVertexBuffers()` to `setupComputeShaders()`.
pub struct Cloth {
    /// `vertexPositionBuffer`
    pub positions: StorageArray,
    /// `vertexForceBuffer`
    pub vertex_forces: StorageArray,
    /// `springVertexIdBuffer`
    pub spring_vertex_ids: StorageArray,
    pub spring_count: usize,

    pub dampening: SettableValue,
    pub sphere_position: SettableValue,
    pub stiffness: SettableValue,
    /// 1 while the ball pushes the cloth, 0 while it is hidden.
    pub sphere: SettableValue,
    pub wind: SettableValue,

    pub compute_spring_forces: ComputeFlow,
    pub compute_vertex_forces: ComputeFlow,
}

impl Cloth {
    pub fn new(geometry: &VerletGeometry) -> Self {
        let vertex_count = geometry.vertices.len();
        let spring_count = geometry.springs.len();

        // setupVerletVertexBuffers

        // A list of spring ids, ordered by the id of the vertex affected by
        // that spring, so the kernel that accumulates the forces of a vertex
        // can go over its springs in one run.
        let mut spring_list = Vec::new();
        let mut positions = Vec::with_capacity(vertex_count * 3);
        // x: isFixed, y: springCount, z: springPointer
        let mut params = Vec::with_capacity(vertex_count * 3);
        for vertex in &geometry.vertices {
            positions.extend(vertex.position.to_array().map(|v| v as f32));
            if vertex.is_fixed {
                params.extend([1, 0, 0]);
            } else {
                params.extend([0, vertex.spring_ids.len() as u32, spring_list.len() as u32]);
                spring_list.extend(&vertex.spring_ids);
            }
        }

        let vertex_position_buffer = storage_f32(&positions, Type::Vec3);
        let vertex_force_buffer = instanced_array(vertex_count, Type::Vec3);
        let vertex_params_buffer = storage_data(&params, Type::UVec3);
        let spring_list_buffer = storage_data(&spring_list, Type::U32);

        // setupVerletSpringBuffers
        let spring_vertex_ids: Vec<u32> = geometry.springs.iter().flatten().copied().collect();
        let spring_rest_lengths: Vec<f32> = geometry
            .springs
            .iter()
            .map(|&[vertex0, vertex1]| {
                let position = |id: u32| geometry.vertices[id as usize].position;
                position(vertex0).distance_to(&position(vertex1)) as f32
            })
            .collect();
        let spring_vertex_id_buffer = storage_data(&spring_vertex_ids, Type::UVec2);
        let spring_rest_length_buffer = storage_f32(&spring_rest_lengths, Type::F32);
        let spring_force_buffer = instanced_array(spring_count * 3, Type::Vec3);

        // setupUniforms
        let (dampening_uniform, dampening) = uniform_settable(Type::F32, vec![0.99]);
        let (sphere_position_uniform, sphere_position) =
            uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
        let (sphere_uniform, sphere) = uniform_settable(Type::F32, vec![1.0]);
        let (wind_uniform, wind) = uniform_settable(Type::F32, vec![1.0]);
        let (stiffness_uniform, stiffness) = uniform_settable(Type::F32, vec![0.2]);

        // setupComputeShaders

        // 1. computeSpringForces: a force for each spring, from the distance
        // between its two vertices and its rest length.
        let compute_spring_forces = {
            let vertex_ids = spring_vertex_id_buffer.element(instance_index());
            let rest_length = spring_rest_length_buffer.element(instance_index());

            let vertex0_position = vertex_position_buffer.element(vertex_ids.x());
            let vertex1_position = vertex_position_buffer.element(vertex_ids.y());

            let delta = to_var(None, vertex1_position.sub(vertex0_position));
            let dist = to_var(None, delta.length().max(EPSILON));
            let force = dist
                .sub(rest_length)
                .mul(stiffness_uniform)
                .mul(&delta)
                .mul(0.5)
                .div(&dist);

            let mut flow = ComputeFlow::new(
                vec![
                    delta,
                    dist,
                    spring_force_buffer.element(instance_index()).assign(force),
                ],
                spring_count,
            );
            flow.name = Some("Spring Forces".to_string());
            flow
        };

        // 2. computeVertexForces: the forces of each vertex's springs, then
        // gravity, wind and the collision with the sphere, added to its
        // position in the end.
        let compute_vertex_forces = {
            let params = to_var(None, vertex_params_buffer.element(instance_index()));
            let is_fixed = params.x();
            let spring_count = params.y();
            let spring_pointer = params.z();

            // don't need to calculate vertex forces if the vertex is set as
            // immovable
            let skip_fixed = if_then(is_fixed, vec![return_void()]);

            let position = to_var(
                Some("vertexPosition"),
                vertex_position_buffer.element(instance_index()),
            );
            let force = to_var(
                Some("vertexForce"),
                vertex_force_buffer.element(instance_index()),
            );

            let ptr_start = to_var(Some("ptrStart"), spring_pointer);
            let ptr_end = to_var(Some("ptrEnd"), ptr_start.add(spring_count));

            let springs = loop_options("i", Type::U32, ptr_start.clone(), ptr_end.clone(), "<", {
                let force = force.clone();
                let spring_vertex_id_buffer = spring_vertex_id_buffer.clone();
                move |i| {
                    let spring_id = to_var(Some("springId"), spring_list_buffer.element(i));
                    let spring_force = spring_force_buffer.element(spring_id.clone());
                    let spring_vertex_ids = spring_vertex_id_buffer.element(spring_id.clone());
                    let factor = spring_vertex_ids
                        .x()
                        .equal(instance_index())
                        .select(float(1.0), float(-1.0));
                    vec![spring_id, force.add_assign(spring_force.mul(factor))]
                }
            });

            // wind
            let noise = tri_noise_3d(position.clone(), float(1.0), time())
                .sub(0.2)
                .mul(0.0001);
            let wind_force = noise.mul(wind_uniform);

            // collision with sphere
            let delta_sphere = position.add(&force).sub(sphere_position_uniform);
            let dist = delta_sphere.length();
            let sphere_force = float(SPHERE_RADIUS)
                .sub(&dist)
                .max(0.0)
                .mul(&delta_sphere)
                .div(&dist)
                .mul(sphere_uniform);

            let mut flow = ComputeFlow::new(
                vec![
                    params,
                    skip_fixed,
                    position,
                    force.clone(),
                    force.mul_assign(dampening_uniform),
                    ptr_start,
                    ptr_end,
                    springs,
                    // gravity
                    force.y().sub_assign(0.00005),
                    force.z().sub_assign(wind_force),
                    force.add_assign(sphere_force),
                    vertex_force_buffer.element(instance_index()).assign(&force),
                    vertex_position_buffer
                        .element(instance_index())
                        .add_assign(&force),
                ],
                vertex_count,
            );
            flow.name = Some("Vertex Forces".to_string());
            flow
        };

        Self {
            positions: vertex_position_buffer,
            vertex_forces: vertex_force_buffer,
            spring_vertex_ids: spring_vertex_id_buffer,
            spring_count,
            dampening,
            sphere_position,
            stiffness,
            sphere,
            wind,
            compute_spring_forces,
            compute_vertex_forces,
        }
    }

    /// The material of the page's `vertexWireframeObject`.
    pub fn vertex_wireframe_material(&self) -> MeshBasicNodeMaterial {
        let mut material = MeshBasicNodeMaterial::sprite();
        material.position_node = Some(self.positions.element(instance_index()));
        material
    }

    /// The material of the page's `springWireframeObject`.
    pub fn spring_wireframe_material(&self) -> MeshBasicNodeMaterial {
        let mut material = LineBasicNodeMaterial::line(Color::from_hex(0xffffff));
        let vertex_ids = self.spring_vertex_ids.element(instance_index());
        let vertex_id = attribute("vertexIndex", Type::U32)
            .equal(uint(0))
            .select(vertex_ids.x(), vertex_ids.y());
        material.position_node = Some(self.positions.element(vertex_id));
        material
    }

    /// The page's `setupWireframe()`: helpers to visualize the verlet system,
    /// a sprite for each vertex and a line for each spring.
    pub fn wireframe(&self) -> (ObjectRef, ObjectRef) {
        // verlet vertex visualizer
        let vertices = Mesh::new(
            Rc::new(plane_geometry(0.01, 0.01, 1, 1)),
            self.vertex_wireframe_material(),
        );
        {
            let mut vertices = vertices.borrow_mut();
            vertices.frustum_culled = false;
            vertices.mesh_mut().expect("a mesh").count = Some(self.positions.count());
        }

        // verlet spring visualizer
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(vec![0.0; 6], 3));
        geometry.set_attribute(
            "vertexIndex",
            BufferAttribute::from_typed(TypedArray::U32(vec![0, 1]), 1, false),
        );
        geometry.instance_count = Some(self.spring_count);
        let springs = Line::new(Rc::new(geometry), self.spring_wireframe_material());
        springs.borrow_mut().frustum_culled = false;

        (vertices, springs)
    }

    /// The page's `setupClothMesh()`: a plane whose vertices each sit in the
    /// middle of 4 verlet vertices.
    pub fn mesh(&self) -> ObjectRef {
        let vertex_count = CLOTH_NUM_SEGMENTS_X * CLOTH_NUM_SEGMENTS_Y;

        // the 4 verlet vertex ids that contribute to each vertex's position
        let mut verlet_vertex_ids = vec![0u32; vertex_count * 4];
        let mut indices = Vec::new();
        let get_index = |x: usize, y: usize| y * CLOTH_NUM_SEGMENTS_X + x;

        for x in 0..CLOTH_NUM_SEGMENTS_X {
            for y in 0..CLOTH_NUM_SEGMENTS_X {
                let index = get_index(x, y);
                verlet_vertex_ids[index * 4..index * 4 + 4].copy_from_slice(&[
                    vertex_id(x, y),
                    vertex_id(x + 1, y),
                    vertex_id(x, y + 1),
                    vertex_id(x + 1, y + 1),
                ]);

                if x > 0 && y > 0 {
                    indices.extend(
                        [
                            get_index(x, y),
                            get_index(x - 1, y),
                            get_index(x - 1, y - 1),
                            get_index(x, y),
                            get_index(x - 1, y - 1),
                            get_index(x, y - 1),
                        ]
                        .map(|index| index as u32),
                    );
                }
            }
        }

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute(
            "position",
            BufferAttribute::new(vec![0.0; vertex_count * 3], 3),
        );
        geometry.set_attribute(
            "vertexIds",
            BufferAttribute::from_typed(TypedArray::U32(verlet_vertex_ids), 4, false),
        );
        geometry.set_index(&indices);

        let mesh = Mesh::new(Rc::new(geometry), self.material());
        mesh.borrow_mut().frustum_culled = false;
        mesh
    }

    /// The page's `clothMaterial`.
    pub fn material(&self) -> MeshPhysicalNodeMaterial {
        let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0x204080), 1.0, 0.0);
        material.side = Side::Double;
        material.transparent = true;
        material.opacity = 0.85;
        material.sheen = 1.0;
        material.sheen_roughness = 0.5;
        material.sheen_color = Color::from_hex(0xffffff);

        // gather the position of the 4 verlet vertices and calculate the
        // center position and normal from that
        let vertex_ids = attribute("vertexIds", Type::UVec4);
        let corner = |id: NodeRef| to_var(None, self.positions.element(id));
        let v0 = corner(vertex_ids.x());
        let v1 = corner(vertex_ids.y());
        let v2 = corner(vertex_ids.z());
        let v3 = corner(vertex_ids.w());

        let top = v0.add(&v1);
        let right = v1.add(&v3);
        let bottom = v2.add(&v3);
        let left = v0.add(&v2);

        let tangent = right.sub(left).normalize();
        let bitangent = bottom.sub(top).normalize();

        let normal = tangent.cross(bitangent);

        // send the normalView from the vertex shader to the fragment shader
        material.normal_node = Some(to_varying(None, transform_normal_to_view(normal)));

        material.position_node = Some(v0.add(v1).add(v2).add(v3).mul(0.25));
        material
    }
}

/// The page's `setupSphere()`.
pub fn sphere_mesh() -> ObjectRef {
    Mesh::new(
        Rc::new(icosahedron_geometry(SPHERE_RADIUS * 0.95, 4)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
    )
}

/// The page's `params`, which its panel sets.
pub struct Params {
    pub wireframe: bool,
    pub sphere: bool,
    pub wind: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    pub params: Params,
    pub cloth: Cloth,
    pub vertex_wireframe_object: ObjectRef,
    pub spring_wireframe_object: ObjectRef,
    pub sphere: ObjectRef,
    pub cloth_mesh: ObjectRef,
    /// `timeSinceLastStep`: seconds the simulation is behind by.
    pub time_since_last_step: f64,
    /// `timestamp`: seconds simulated.
    pub timestamp: f64,
    timer: Timer,
}

/// The page's `init()`.
pub fn init() -> App {
    let timer = Timer::new();
    let params = Params {
        wireframe: false,
        sphere: true,
        wind: 1.0,
    };

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.0;

    let mut scene = Scene::new();

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 10.0);
    camera.node.borrow_mut().position.set(-1.6, -0.1, -1.6);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 3.0;
    controls.target.set(0.0, -0.1, 0.0);
    controls.update(&mut camera, None);

    let path = three_rs::testing::three_js_dir()
        .join("examples/textures/equirectangular/royal_esplanade_2k.hdr.jpg");
    let hdr_texture = UltraHdrLoader::new().load(path).unwrap();
    // `scene.environment = hdrTexture` PMREM-filters it once.
    let mut environment = PmremEnvironment::from_equirectangular(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.background = Some(Background::Equirectangular(hdr_texture));
    scene.background_blurriness = 0.5;
    scene.environment = Some(environment.handle());

    // setupCloth
    let cloth = Cloth::new(&VerletGeometry::new());
    let (vertex_wireframe_object, spring_wireframe_object) = cloth.wireframe();
    scene.add(&vertex_wireframe_object);
    scene.add(&spring_wireframe_object);
    let sphere = sphere_mesh();
    scene.add(&sphere);
    let cloth_mesh = cloth.mesh();
    scene.add(&cloth_mesh);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        params,
        cloth,
        vertex_wireframe_object,
        spring_wireframe_object,
        sphere,
        cloth_mesh,
        time_since_last_step: 0.0,
        timestamp: 0.0,
        timer,
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The page's `updateSphere()`.
fn update_sphere(app: &mut App) {
    let position = Vector3::new(
        (app.timestamp * 2.1).sin() * 0.1,
        0.0,
        (app.timestamp * 0.8).sin(),
    );
    app.sphere.borrow_mut().position = position;
    app.cloth.sphere_position.set(position.to_array().to_vec());
}

/// The part of the page's `render()` before its `renderer.render()`.
pub fn simulate(app: &mut App) {
    app.timer.update();

    app.sphere.borrow_mut().visible = app.params.sphere;
    app.cloth
        .sphere
        .set(vec![if app.params.sphere { 1.0 } else { 0.0 }]);
    app.cloth.wind.set(vec![app.params.wind]);
    app.cloth_mesh.borrow_mut().visible = !app.params.wireframe;
    app.vertex_wireframe_object.borrow_mut().visible = app.params.wireframe;
    app.spring_wireframe_object.borrow_mut().visible = app.params.wireframe;

    // don't advance the time too far, for example when the window is out of
    // focus
    let delta_time = app.timer.get_delta().min(1.0 / 60.0);

    app.time_since_last_step += delta_time;

    while app.time_since_last_step >= TIME_PER_STEP {
        // run a verlet system simulation step
        app.timestamp += TIME_PER_STEP;
        app.time_since_last_step -= TIME_PER_STEP;
        update_sphere(app);
        app.renderer
            .compute(&app.cloth.compute_spring_forces)
            .unwrap();
        app.renderer
            .compute(&app.cloth.compute_vertex_forces)
            .unwrap();
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    simulate(app);
    app.renderer.render(&app.scene, &mut app.camera);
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
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_cloth.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
