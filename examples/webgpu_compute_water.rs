//! Port of `three.js/examples/webgpu_compute_water.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! A pool of 128² heights and a hundred rubber ducks. Two copies of one
//! `computeKernel( [ 16, 16 ] )` take turns: each reads the heights the other
//! wrote, and is dispatched as `[ 8, 8, 1 ]` workgroups. A third kernel floats
//! the ducks, whose positions and velocities are an array of structs. The
//! water's vertex stage reads whichever height buffer was written last, and
//! takes its normal from the neighbours.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. `Math.random` is seeded. The page
//! computes on every `7 - speed`th frame, which is the second one, so the
//! graded frame shows the heights and ducks as they were filled.
//! `tests/renderer_compute_water.rs` runs the kernels for real.
//!
//! The `Inspector` GUI's controls are [`Water`]'s uniforms, [`App::speed`],
//! [`set_ducks_enabled`] and [`set_wireframe`].

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::simplex_noise::SimplexNoise;
use three_rs::geometries::{plane_geometry, torus_geometry};
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::Side;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    float, floor, global_id, if_else_if, instance_index, instanced_struct_array_f32, int, length,
    max, min_of, position_local, storage_f32, struct_type, to_assignable, to_const, to_var,
    transform_normal_to_view, uint, uniform_settable, vec2, vec2_join, vec3_join, vertex_index,
    StorageArray, StructArray, StructMember,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::objects::Background;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, DirectionalLight, InstancedMesh, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial,
    ObjectRef, PerspectiveCamera, Raycaster, Renderer, RendererParameters, Scene, ToneMapping,
    Vector2, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// Dimensions of simulation grid.
pub const WIDTH: usize = 128;
/// Water size in system units.
pub const BOUNDS: f64 = 6.0;
const BOUNDS_HALF: f64 = BOUNDS * 0.5;
const LIMIT: f64 = BOUNDS_HALF - 0.2;
const WATER_MAX_HEIGHT: f64 = 0.1;
pub const NUM_DUCKS: usize = 100;
/// `duckStride`: `position` padded to a `vec4`, `velocity` and two unused.
pub const DUCK_STRIDE: usize = 8;
/// The height kernels' `dispatchSize`: `WIDTH / 16` workgroups each way.
pub const WORKGROUPS: [u32; 3] = [8, 8, 1];

fn width() -> NodeRef {
    float(WIDTH as f64)
}

/// The page's `noise( x, y )`.
fn noise(simplex: &SimplexNoise, x: f64, y: f64) -> f64 {
    let mut mult_r = WATER_MAX_HEIGHT;
    let mut mult = 0.025;
    let mut r = 0.0;
    for i in 0..15 {
        r += mult_r * simplex.noise(x * mult, y * mult);
        mult_r *= 0.53 + 0.025 * f64::from(i);
        mult *= 1.25;
    }
    r
}

/// The heights the pool starts from, `heightArray`.
pub fn height_array(simplex: &SimplexNoise) -> Vec<f32> {
    let mut heights = Vec::with_capacity(WIDTH * WIDTH);
    for j in 0..WIDTH {
        for i in 0..WIDTH {
            heights.push(noise(simplex, i as f64, j as f64) as f32);
        }
    }
    heights
}

/// Where the ducks start, `duckInstanceDataArray`.
pub fn duck_array(random: &mut DeterministicRandom) -> Vec<f32> {
    let mut ducks = vec![0.0; NUM_DUCKS * DUCK_STRIDE];
    for duck in ducks.as_chunks_mut::<DUCK_STRIDE>().0 {
        duck[0] = ((random.next() - 0.5) * BOUNDS * 0.7) as f32;
        duck[2] = ((random.next() - 0.5) * BOUNDS * 0.7) as f32;
    }
    ducks
}

struct Neighbors {
    north: NodeRef,
    south: NodeRef,
    east: NodeRef,
    west: NodeRef,
}

impl Neighbors {
    /// The page's `getNeighborIndicesTSL( index )`: clamped to the edges, as a
    /// texture lookup would be.
    fn indices(index: &NodeRef) -> Self {
        let width = || uint(WIDTH as u32);
        // Both are read more than once, which three's builder makes a `let` of.
        let x = to_const(None, index.modulo(uint(WIDTH as u32)).to_int());
        let y = to_const(None, index.div(uint(WIDTH as u32)).to_int());

        let left_x = max(int(0), x.sub(int(1)));
        let right_x = min_of(x.add(int(1)), width().sub(uint(1)));
        let bottom_y = max(int(0), y.sub(int(1)));
        let top_y = min_of(y.add(int(1)), width().sub(uint(1)));

        Self {
            west: y.mul(width()).add(left_x),
            east: y.mul(width()).add(right_x),
            south: bottom_y.mul(width()).add(&x),
            north: top_y.mul(width()).add(&x),
        }
    }

    fn map(self, value: impl Fn(NodeRef) -> NodeRef) -> Self {
        Self {
            north: value(self.north),
            south: value(self.south),
            east: value(self.east),
            west: value(self.west),
        }
    }
}

/// The pool's buffers, kernels and the page's `effectController` uniforms.
pub struct Water {
    pub height_a: StorageArray,
    pub height_b: StorageArray,
    pub prev_height: StorageArray,
    pub duck_instance_data: StructArray,

    pub mouse_pos: SettableValue,
    pub mouse_speed: SettableValue,
    pub mouse_deep: SettableValue,
    pub mouse_size: SettableValue,
    pub viscosity: SettableValue,
    /// 1 while buffer A is the one to read.
    pub read_from_a: SettableValue,
    read_from_a_node: NodeRef,

    pub compute_height_a_to_b: ComputeFlow,
    pub compute_height_b_to_a: ComputeFlow,
    pub compute_ducks: ComputeFlow,
}

/// The simulation half of the page's `init()`.
pub fn water(heights: &[f32], ducks: &[f32]) -> Water {
    let named = |name, ty, values| {
        let (node, value) = uniform_settable(ty, values);
        (node.set_name(name), value)
    };
    let (mouse_pos_node, mouse_pos) = named("mousePos", Type::Vec2, vec![0.0; 2]);
    let (mouse_speed_node, mouse_speed) = named("mouseSpeed", Type::Vec2, vec![0.0; 2]);
    let (mouse_deep_node, mouse_deep) = named("mouseDeep", Type::F32, vec![0.5]);
    let (mouse_size_node, mouse_size) = named("mouseSize", Type::F32, vec![0.12]);
    let (viscosity_node, viscosity) = named("viscosity", Type::F32, vec![0.96]);
    let (read_from_a_node, read_from_a) = uniform_settable(Type::F32, vec![1.0]);

    // Ping-pong height storage buffers
    let height_a = storage_f32(heights, Type::F32).set_name("HeightA");
    let height_b = storage_f32(heights, Type::F32).set_name("HeightB");
    let prev_height = storage_f32(heights, Type::F32).set_name("PrevHeight");

    // Create compute shader for height simulation with explicit read/write buffers
    let compute_height = |name: &str, read: &StorageArray, write: &StorageArray| {
        let height = to_var(None, read.element(instance_index()));
        let previous = to_var(None, prev_height.element(instance_index()));

        let Neighbors {
            north,
            south,
            east,
            west,
        } = Neighbors::indices(&instance_index()).map(|index| read.element(index));

        let neighbor_height = to_assignable(north.add(south).add(east).add(west));
        let new_height = to_assignable(neighbor_height.mul(&viscosity_node));

        // Get x and y position of the coordinate in the water plane
        let x = global_id().x().to_float().mul(1.0 / WIDTH as f64);
        let y = global_id().y().to_float().mul(1.0 / WIDTH as f64);

        // Get length of position in range [ -BOUNDS / 2, BOUNDS / 2 ], offset by mousePos, then scale.
        let mouse_phase = length(
            vec2_join(vec![x, y])
                .sub(vec2(0.5, 0.5))
                .mul(float(BOUNDS))
                .sub(&mouse_pos_node),
        )
        .mul(PI)
        .div(&mouse_size_node)
        .clamp(0.0, PI);

        let mut flow = ComputeFlow::kernel(vec![
            height.clone(),
            previous.clone(),
            neighbor_height.clone(),
            neighbor_height.mul_assign(0.5),
            neighbor_height.sub_assign(&previous),
            new_height.clone(),
            // "Indent" water down by scaled distance from center of mouse impact
            new_height.add_assign(
                mouse_phase
                    .cos()
                    .add(1.0)
                    .mul(&mouse_deep_node)
                    .mul(length(&mouse_speed_node)),
            ),
            prev_height.element(instance_index()).assign(height),
            write.element(instance_index()).assign(new_height),
        ]);
        flow.workgroup_size = [16, 16, 1];
        flow.name = Some(name.into());
        flow
    };
    let compute_height_a_to_b = compute_height("Water / Height, A to B", &height_a, &height_b);
    let compute_height_b_to_a = compute_height("Water / Height, B to A", &height_b, &height_a);

    let duck_struct = struct_type(
        "",
        vec![
            StructMember::new("position", Type::Vec3),
            StructMember::new("velocity", Type::Vec2),
        ],
    );
    let duck_instance_data =
        instanced_struct_array_f32(ducks, &duck_struct).set_name("DuckInstanceData");

    let mut water = Water {
        height_a,
        height_b,
        prev_height,
        duck_instance_data,
        mouse_pos,
        mouse_speed,
        mouse_deep,
        mouse_size,
        viscosity,
        read_from_a,
        read_from_a_node,
        compute_height_a_to_b,
        compute_height_b_to_a,
        compute_ducks: ComputeFlow::new(Vec::new(), NUM_DUCKS),
    };
    water.compute_ducks = water.ducks_kernel();
    water
}

impl Water {
    /// The page's `getCurrentHeight( index )`: from the current read buffer.
    fn current_height(&self, index: &NodeRef) -> NodeRef {
        self.read_from_a_node
            .select(self.height_a.element(index), self.height_b.element(index))
    }

    /// The page's `getCurrentNormals( index )`: `normalX` and `normalY`.
    fn current_normals(&self, index: &NodeRef) -> (NodeRef, NodeRef) {
        let Neighbors {
            north,
            south,
            east,
            west,
        } = Neighbors::indices(index).map(|index| self.current_height(&index));
        let scale = WIDTH as f64 / BOUNDS;
        (west.sub(east).mul(scale), south.sub(north).mul(scale))
    }

    fn ducks_kernel(&self) -> ComputeFlow {
        let y_offset = -0.04;
        let vertical_response_factor = 0.98;
        let water_push_factor = 0.015;
        let linear_damping = 0.92;
        let bounce_damping = -0.4;

        // Get 2-D compute coordinate from one-dimensional instanceIndex.
        let duck = self.duck_instance_data.element(instance_index());
        let position = to_var(None, duck.get("position"));
        let velocity = to_var(None, duck.get("velocity"));

        let grid_coord = |axis: NodeRef| {
            floor(axis.div(BOUNDS).add(0.5).mul(width()))
                .clamp(0.0, WIDTH as f64 - 1.0)
                .to_uint()
        };
        let x_coord = grid_coord(position.x());
        let z_coord = grid_coord(position.z());
        let height_index = z_coord.mul(uint(WIDTH as u32)).add(x_coord);

        // Get height of water at the duck's position (use current read buffer)
        let water_height = self.current_height(&height_index);
        // Get the normal of the water surface at the duck's position
        let (normal_x, normal_y) = self.current_normals(&height_index);

        // Calculate the target Y position based on the water height and the duck's vertical offset
        let target_y = water_height.add(y_offset);
        let delta_y = target_y.sub(position.y());

        // Clamp position to the pool bounds, bouncing off the edge
        let bounce = |position: NodeRef, velocity: NodeRef| {
            let at = |limit: f64| vec![position.assign(limit), velocity.mul_assign(bounce_damping)];
            if_else_if(
                position.less_than(-LIMIT),
                at(-LIMIT),
                position.greater_than(LIMIT),
                at(LIMIT),
            )
        };

        let mut flow = ComputeFlow::new(
            vec![
                position.clone(),
                velocity.clone(),
                position
                    .y()
                    .add_assign(delta_y.mul(vertical_response_factor)),
                velocity.x().mul_assign(linear_damping),
                velocity.y().mul_assign(linear_damping),
                velocity.x().add_assign(normal_x.mul(water_push_factor)),
                velocity.y().add_assign(normal_y.mul(water_push_factor)),
                position.x().add_assign(velocity.x()),
                position.z().add_assign(velocity.y()),
                bounce(position.x(), velocity.x()),
                bounce(position.z(), velocity.y()),
                duck.get("position").assign(&position),
                duck.get("velocity").assign(&velocity),
            ],
            NUM_DUCKS,
        );
        flow.name = Some("Water / Ducks".into());
        flow
    }

    /// `waterMaterial`.
    pub fn water_material(&self) -> MeshStandardNodeMaterial {
        let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0x9bd2ec), 0.0, 0.9);
        material.transparent = true;
        material.opacity = 0.8;
        material.side = Side::Double;

        // To correct the lighting as our mesh undulates, we have to reassign the normals in the normal shader.
        let (normal_x, normal_y) = self.current_normals(&vertex_index());
        material.normal_node = Some(
            transform_normal_to_view(vec3_join(vec![normal_x, normal_y.negate(), float(1.0)]))
                .to_vertex_stage(),
        );
        material.position_node = Some(vec3_join(vec![
            position_local().x(),
            position_local().y(),
            self.current_height(&vertex_index()),
        ]));
        material
    }

    /// `duckModel.material.positionNode`.
    pub fn duck_position(&self) -> NodeRef {
        position_local().add(
            self.duck_instance_data
                .element(instance_index())
                .get("position"),
        )
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    pub controls: OrbitControls,
    pub water: Water,
    pub water_mesh: ObjectRef,
    pub pool_border: ObjectRef,
    pub duck_mesh: ObjectRef,
    /// `effectController.speed`, 1 to 6: compute every `7 - speed` frames.
    pub speed: u32,
    ducks_enabled: bool,
    mesh_ray: ObjectRef,
    mouse_down: bool,
    first_click: bool,
    update_origin_mouse_down: bool,
    mouse_coords: Vector2,
    raycaster: Raycaster,
    frame: u32,
    ping_pong: bool,
}

/// The two planes of the page lie flat and never move.
fn lay_flat(mesh: &ObjectRef) {
    let mut mesh = mesh.borrow_mut();
    mesh.set_rotation(-PI * 0.5, 0.0, 0.0);
    mesh.matrix_auto_update = false;
    mesh.update_matrix();
}

pub fn init() -> App {
    let mut random = DeterministicRandom::new();
    let simplex = SimplexNoise::new(|| random.next());

    let mut camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 3000.0);
    camera.node.borrow_mut().position.set(0.0, 2.0, 4.0);
    camera.look_at(&Vector3::ZERO);

    let mut scene = Scene::new();

    let sun = DirectionalLight::new(Color::from_hex(0xFFFFFF), 4.0);
    sun.borrow_mut().position.set(-1.0, 2.6, 1.4);
    scene.add(&sun);

    // Initialize height storage buffers, then the ducks' position and velocity
    let heights = height_array(&simplex);
    let ducks = duck_array(&mut random);
    let water = water(&heights, &ducks);

    // Water Geometry corresponds with buffered compute grid.
    let segments = WIDTH - 1;
    let water_mesh = Mesh::new(
        Rc::new(plane_geometry(BOUNDS, BOUNDS, segments, segments)),
        water.water_material(),
    );
    lay_flat(&water_mesh);
    scene.add(&water_mesh);

    // Pool border
    let mut border_geometry = torus_geometry(4.2, 0.1, 12, 4);
    border_geometry.rotate_x(PI * 0.5);
    border_geometry.rotate_y(PI * 0.25);
    let pool_border = Mesh::new(
        Rc::new(border_geometry),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x908877), 0.2, 0.0),
    );
    scene.add(&pool_border);

    // Mesh just for mouse raycasting
    let mut ray_material = MeshBasicNodeMaterial::new();
    ray_material.color = Color::from_hex(0xFFFFFF);
    ray_material.visible = false;
    let mesh_ray = Mesh::new(Rc::new(plane_geometry(BOUNDS, BOUNDS, 1, 1)), ray_material);
    lay_flat(&mesh_ray);
    scene.add(&mesh_ray);

    // Models / Textures
    let examples = three_rs::testing::three_js_dir().join("examples");
    let env = HdrLoader::new()
        .load(examples.join("textures/equirectangular/blouberg_sunrise_2_1k.hdr"))
        .unwrap();
    let model = GltfLoader::load(examples.join("models/gltf/duck.glb")).unwrap();

    let environment = PmremEnvironment::from_equirectangular(&env);
    scene.environment = Some(environment.handle());
    scene.background = Some(Background::Equirectangular(env));
    scene.background_blurriness = 0.3;
    scene.environment_intensity = 1.25;

    let duck_mesh = {
        let duck_model = model.scene.children()[0].clone();
        let duck_model = duck_model.borrow();
        let duck_model = duck_model.mesh().expect("duck.glb's first child is a mesh");
        let mut material = duck_model.material.clone().expect("the duck's material");
        material.position_node = Some(water.duck_position());
        InstancedMesh::new(duck_model.geometry.clone(), material, NUM_DUCKS)
    };
    scene.add(&duck_mesh);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.5;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        water,
        water_mesh,
        pool_border,
        duck_mesh,
        speed: 5,
        ducks_enabled: true,
        mesh_ray,
        mouse_down: false,
        first_click: false,
        update_origin_mouse_down: false,
        mouse_coords: Vector2::new(0.0, 0.0),
        raycaster: Raycaster::default(),
        frame: 0,
        ping_pong: false,
    }
}

/// The GUI's `ducksEnabled`.
pub fn set_ducks_enabled(app: &mut App, enabled: bool) {
    app.ducks_enabled = enabled;
    app.duck_mesh.borrow_mut().visible = enabled;
}

/// The GUI's `wireframe`.
pub fn set_wireframe(app: &mut App, wireframe: bool) {
    for mesh in [&app.water_mesh, &app.pool_border, &app.duck_mesh] {
        if let Some(material) = mesh
            .borrow_mut()
            .mesh_mut()
            .and_then(|mesh| mesh.material.as_mut())
        {
            material.wireframe = wireframe;
        }
    }
}

/// The page's `onPointerDown()`.
pub fn pointer_down(app: &mut App) {
    app.mouse_down = true;
    app.first_click = true;
    app.update_origin_mouse_down = true;
}

/// The page's `onPointerUp()`.
pub fn pointer_up(app: &mut App) {
    app.mouse_down = false;
    app.first_click = false;
    app.update_origin_mouse_down = false;

    app.controls.enabled = true;
}

/// The page's `onPointerMove()`, in canvas pixels.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64, width: f64, height: f64) {
    app.mouse_coords.set(
        (client_x / width) * 2.0 - 1.0,
        -(client_y / height) * 2.0 + 1.0,
    );
}

/// The page's `raycast()`: a drag that starts on the water pushes it, and one
/// that starts beside it turns the camera.
fn raycast(app: &mut App) {
    let water = &app.water;
    if app.mouse_down && (app.first_click || !app.controls.enabled) {
        app.raycaster
            .set_from_camera(&app.mouse_coords, &app.camera);

        let intersects = app.raycaster.intersect_object(&app.mesh_ray, false);
        if let Some(hit) = intersects.first() {
            let point = [hit.point.x, hit.point.z];

            if app.update_origin_mouse_down {
                water.mouse_pos.set(point.to_vec());
                app.update_origin_mouse_down = false;
            }

            let origin = water.mouse_pos.get();
            water
                .mouse_speed
                .set(vec![point[0] - origin[0], point[1] - origin[1]]);
            water.mouse_pos.set(point.to_vec());

            if app.first_click {
                app.controls.enabled = false;
            }
        } else {
            app.update_origin_mouse_down = true;
            water.mouse_speed.set(vec![0.0; 2]);
        }

        app.first_click = false;
    } else {
        app.update_origin_mouse_down = true;
        water.mouse_speed.set(vec![0.0; 2]);
    }
}

/// One height step. Ping-pong: alternate which buffer we read from and write
/// to, and have the material read the one just written.
pub fn step_heights(renderer: &mut Renderer, water: &Water, ping_pong: &mut bool) {
    let (kernel, read_from_a) = if *ping_pong {
        (&water.compute_height_b_to_a, 1.0)
    } else {
        (&water.compute_height_a_to_b, 0.0)
    };
    renderer.compute_workgroups(kernel, WORKGROUPS).unwrap();
    water.read_from_a.set(vec![read_from_a]);
    *ping_pong = !*ping_pong;
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    raycast(app);

    app.frame += 1;

    if app.frame >= 7 - app.speed {
        step_heights(&mut app.renderer, &app.water, &mut app.ping_pong);

        if app.ducks_enabled {
            app.renderer.compute(&app.water.compute_ducks).unwrap();
        }

        app.frame = 0;
    }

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
        .unwrap_or_else(|| "target/webgpu_compute_water.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
