//! Port of `three.js/examples/webgpu_tsl_vfx_linkedparticles.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! 8192 particles in a ring: five are spawned every frame where the pointer is,
//! a turbulence field carries them and they fade. `Update` also finds each
//! living particle's two nearest and lays a quad to each of them, in the
//! vertex buffer the links are drawn from. Bloom over all of it.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor` and the clock stands at 0. `Update` runs before `Spawn`,
//! so in the graded frame no particle has a link yet, and a particle that has
//! just been spawned is black (`pcurve( 1 - life, … )` is 0): the frame is the
//! background alone. `tests/renderer_linked_particles.rs` checks what follows.
//!
//! The `Inspector` panel is hidden by `clean-page.js` and is not ported; what
//! it changes is on [`App`] and [`Uniforms`].

use std::cell::{RefCell, RefMut};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ArrayKind, BufferGeometry, StorageBufferAttribute};
use three_rs::geometries::icosahedron_geometry;
use three_rs::materials::{Blending, Side};
use three_rs::math::Plane;
use three_rs::nodes::display::{bloom, BloomNode};
use three_rs::nodes::materialx::{mx_fractal_noise_float, mx_fractal_noise_vec3};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    color, delta_time, float, hash, hue, if_else_if, if_then, instance_index, instanced_array,
    loop_n, max, mix, mod_float, pcurve, step, storage, time, to_const, to_var, uniform_settable,
    uv, vec3, vec3_join, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    pass, plane_geometry, Color, InstancedMesh, Mesh, MeshBasicNodeMaterial,
    MeshStandardNodeMaterial, ObjectRef, PassNode, PerspectiveCamera, PointLight, Raycaster,
    RenderPipeline, Renderer, RendererParameters, Scene, Timer, ToneMapping, Vector2, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `nbParticles`
pub const NB_PARTICLES: usize = 1 << 13;

/// The page's uniforms, most of which its panel edits.
pub struct Uniforms {
    pub time_scale: SettableValue,
    pub particle_lifetime: SettableValue,
    pub particle_size: SettableValue,
    pub links_width: SettableValue,
    pub color_offset: SettableValue,
    pub color_variance: SettableValue,
    pub spawn_index: SettableValue,
    /// How far the spawn index moves in a frame. `Spawn` itself is dispatched
    /// for the five it starts at, on the page too.
    pub nb_to_spawn: SettableValue,
    pub spawn_position: SettableValue,
    pub previous_spawn_position: SettableValue,
    pub turb_frequency: SettableValue,
    pub turb_amplitude: SettableValue,
    pub turb_octaves: SettableValue,
    pub turb_lacunarity: SettableValue,
    pub turb_gain: SettableValue,
    pub turb_friction: SettableValue,
}

/// The page's storage buffers, its three kernels and the two meshes that draw
/// the buffers.
pub struct LinkedParticles {
    pub uniforms: Uniforms,
    /// `particlePositions`, the life in `w`
    pub positions: StorageArray,
    /// `particleVelocities`
    pub velocities: StorageArray,
    /// `linksVerticesSBA`
    pub links_vertices: StorageArray,
    /// `linksColorsSBA`, the opacity in `w`
    pub links_colors: StorageArray,
    pub initialize: ComputeFlow,
    pub update: ComputeFlow,
    pub spawn: ComputeFlow,
    pub particle_mesh: ObjectRef,
    pub links_mesh: ObjectRef,
}

impl LinkedParticles {
    pub fn new() -> Self {
        let scalar = |value: f64| uniform_settable(Type::F32, vec![value]);
        let (time_scale, time_scale_value) = scalar(1.0);
        let (particle_lifetime, particle_lifetime_value) = scalar(0.5);
        let (particle_size, particle_size_value) = scalar(1.0);
        let (links_width, links_width_value) = scalar(0.005);

        let (color_offset, color_offset_value) = scalar(0.0);
        let (color_variance, color_variance_value) = scalar(2.0);

        let (spawn_index, spawn_index_value) = scalar(0.0);
        let (nb_to_spawn, nb_to_spawn_value) = scalar(5.0);
        let (spawn_position, spawn_position_value) = uniform_settable(Type::Vec3, vec![0.0; 3]);
        let (previous_spawn_position, previous_spawn_position_value) =
            uniform_settable(Type::Vec3, vec![0.0; 3]);

        let (turb_frequency, turb_frequency_value) = scalar(0.5);
        let (turb_amplitude, turb_amplitude_value) = scalar(0.5);
        let (turb_octaves, turb_octaves_value) = scalar(2.0);
        let (turb_lacunarity, turb_lacunarity_value) = scalar(2.0);
        let (turb_gain, turb_gain_value) = scalar(0.5);
        let (turb_friction, turb_friction_value) = scalar(0.01);

        // current color from index
        let get_instance_color = |i: NodeRef| {
            hue(
                color(0x0000ff),
                color_offset.add(mx_fractal_noise_float(
                    i.to_float().mul(0.1).to_vec3(),
                    2,
                    2.0,
                    0.5,
                    &color_variance,
                )),
            )
        };

        // Particles
        // storage buffers
        let particle_positions = instanced_array(NB_PARTICLES, Type::Vec4);
        let particle_velocities = instanced_array(NB_PARTICLES, Type::Vec4);

        // init particles buffers
        let initialize = {
            let particle = particle_positions.element(instance_index());
            let mut flow = ComputeFlow::new(
                vec![
                    particle.xyz().assign(vec3(10000.0, 10000.0, 10000.0)),
                    // life is stored in w component; x<0 means dead
                    particle.w().assign(vec3(-1.0, -1.0, -1.0)),
                ],
                NB_PARTICLES,
            );
            flow.name = Some("Linked Particles / Initialize".to_string());
            flow
        };

        // particles output
        let particle_quad_size = 0.05;
        let particle_geom = plane_geometry(particle_quad_size, particle_quad_size, 1, 1);

        let mut particle_material = MeshBasicNodeMaterial::sprite();
        particle_material.blending = Blending::Additive;
        particle_material.depth_write = false;
        // the page calls `toAttribute()` for each read and three gives the
        // buffer one attribute: one node here
        let position = particle_positions.to_attribute();
        particle_material.position_node = Some(position.clone());
        particle_material.scale_node = Some(particle_size.to_vec2());
        let velocity = particle_velocities.to_attribute();
        particle_material.rotation_node = Some(velocity.y().atan2(velocity.x()));

        let life = position.w();
        let mod_life = pcurve(life.one_minus(), 8.0, 1.0);
        let pulse = pcurve(
            hash(instance_index())
                .mul(TAU)
                .add(time().mul(0.5).mul(TAU))
                .sin()
                .mul(0.5)
                .add(0.5),
            0.25,
            0.25,
        )
        .mul(10.0)
        .add(1.0);
        particle_material.color_node =
            Some(get_instance_color(instance_index()).mul(pulse.mul(mod_life)));

        let circle = step(uv().xy().sub(0.5).length(), 0.5);
        particle_material.opacity_node = Some(circle.mul(life));

        let particle_mesh =
            InstancedMesh::new(Rc::new(particle_geom), particle_material, NB_PARTICLES);
        particle_mesh.borrow_mut().frustum_culled = false;

        // Links between particles
        // first, we define the indices for the links, 2 quads per particle,
        // the indexation is fixed
        let mut links_indices = Vec::with_capacity(NB_PARTICLES * 12);
        for offset in (0..NB_PARTICLES as u32 * 8).step_by(4) {
            links_indices.extend([
                offset,
                offset + 1,
                offset + 2,
                offset,
                offset + 2,
                offset + 3,
            ]);
        }

        // storage buffers attributes for the links
        let nb_vertices = NB_PARTICLES * 8;
        let links_vertices_sba = StorageBufferAttribute::new(nb_vertices, 4, ArrayKind::F32);
        let links_colors_sba = StorageBufferAttribute::new(nb_vertices, 4, ArrayKind::F32);
        let links_positions = storage(&links_vertices_sba, Type::Vec4, nb_vertices);
        let links_colors = storage(&links_colors_sba, Type::Vec4, nb_vertices);

        // links output
        let mut links_geom = BufferGeometry::new();
        links_geom.set_attribute("position", links_vertices_sba.into());
        links_geom.set_attribute("color", links_colors_sba.into());
        links_geom.set_index(&links_indices);

        let mut links_material = MeshBasicNodeMaterial::new();
        links_material.vertex_colors = true;
        links_material.side = Side::Double;
        links_material.transparent = true;
        links_material.depth_write = false;
        links_material.depth_test = false;
        links_material.blending = Blending::Additive;
        links_material.opacity_node = Some(links_colors.to_attribute().w());

        let links_mesh = Mesh::new(Rc::new(links_geom), links_material);
        links_mesh.borrow_mut().frustum_culled = false;

        // compute nodes
        let update = {
            let position = particle_positions.element(instance_index()).xyz();
            let life = particle_positions.element(instance_index()).w();
            let velocity = particle_velocities.element(instance_index()).xyz();
            let dt = delta_time().mul(0.1).mul(time_scale);

            // first we update the particles positions and velocities
            // velocity comes from a turbulence field, and is multiplied by the
            // particle lifetime so that it slows down over time
            let local_vel = mx_fractal_noise_vec3(
                position.mul(turb_frequency),
                turb_octaves,
                turb_lacunarity,
                turb_gain,
                turb_amplitude,
            )
            .mul(life.add(0.01));

            // then we find the two closest particles and set a quad to each of
            // them
            let closest_dist1 = to_var(None, float(10000.0));
            let closest_pos1 = to_var(None, vec3(0.0, 0.0, 0.0));
            let closest_life1 = to_var(None, float(0.0));
            let closest_dist2 = to_var(None, float(10000.0));
            let closest_pos2 = to_var(None, vec3(0.0, 0.0, 0.0));
            let closest_life2 = to_var(None, float(0.0));

            let closest = loop_n("i", (NB_PARTICLES as i32).into(), |i| {
                let other_part = particle_positions.element(i);
                let other_position = other_part.xyz();
                let to_other = position.sub(&other_position);
                let dist = to_other.dot(&to_other);
                let more_than_zero = dist.greater_than(0.0);

                // if not self and other particle is alive
                vec![if_then(
                    i.not_equal(instance_index().to_int())
                        .and(other_part.w().greater_than(0.0)),
                    vec![if_else_if(
                        dist.less_than(&closest_dist1).and(&more_than_zero),
                        vec![
                            closest_dist1.assign(&dist),
                            closest_pos1.assign(&other_position),
                            closest_life1.assign(other_part.w()),
                        ],
                        dist.less_than(&closest_dist2).and(&more_than_zero),
                        vec![
                            closest_dist2.assign(&dist),
                            closest_pos2.assign(&other_position),
                            closest_life2.assign(other_part.w()),
                        ],
                    )],
                )]
            });

            let mut statements = vec![
                velocity.add_assign(local_vel),
                velocity.mul_assign(turb_friction.one_minus()),
                position.add_assign(velocity.mul(&dt)),
                // then we decrease the lifetime
                life.sub_assign(dt.mul(particle_lifetime.reciprocal())),
                closest_dist1,
                closest_pos1.clone(),
                closest_life1.clone(),
                closest_dist2,
                closest_pos2.clone(),
                closest_life2.clone(),
                closest,
            ];

            // then we update the links correspondingly
            let first_link_index = instance_index().mul(8u32);
            let second_link_index = first_link_index.add(4u32);

            for (link_index, closest_pos) in [
                (&first_link_index, closest_pos1),
                (&second_link_index, closest_pos2),
            ] {
                let corners = [
                    (link_index.clone(), &position, links_width.clone()),
                    (link_index.add(1u32), &position, links_width.negate()),
                    (link_index.add(2u32), &closest_pos, links_width.negate()),
                    (link_index.add(3u32), &closest_pos, links_width.clone()),
                ];
                for (index, end, width) in corners {
                    let vertex = links_positions.element(index);
                    statements.push(vertex.xyz().assign(end));
                    statements.push(vertex.y().add_assign(width));
                }
            }

            // colors are the same for all vertices of both quads
            let link_color = to_var(None, get_instance_color(instance_index()));

            // store the minimum lifetime of the closest particles in the w
            // component of colors; pow is here to apply a slight curve to the
            // opacity
            let l1 = max(0.0, closest_life1.min(&life)).pow(0.8);
            let l2 = max(0.0, closest_life2.min(&life)).pow(0.8);

            statements.push(link_color.clone());
            statements.push(loop_n("i", 4i32.into(), |i| {
                let first = links_colors.element(first_link_index.to_int().add(i));
                let second = links_colors.element(second_link_index.to_int().add(i));
                vec![
                    first.xyz().assign(&link_color),
                    first.w().assign(&l1),
                    second.xyz().assign(&link_color),
                    second.w().assign(&l2),
                ]
            }));

            let mut flow = ComputeFlow::new(
                vec![if_then(life.greater_than(0.0), statements)],
                NB_PARTICLES,
            );
            flow.name = Some("Linked Particles / Update".to_string());
            flow
        };

        let spawn = {
            // three names a conversion that is read twice, the port on
            // request (docs/nodes.md §8)
            let particle_index = to_const(
                None,
                mod_float(
                    spawn_index.add(instance_index().to_float()),
                    NB_PARTICLES as f64,
                )
                .to_int(),
            );
            let position = particle_positions.element(&particle_index).xyz();
            let life = particle_positions.element(&particle_index).w();
            let velocity = particle_velocities.element(&particle_index).xyz();

            // random spherical direction
            let r_range = float(0.01);
            let r_theta = hash(&particle_index).mul(TAU);
            let r_phi = hash(particle_index.add(1)).mul(PI);
            let rx = r_theta.sin().mul(r_phi.cos());
            let ry = r_theta.sin().mul(r_phi.sin());
            let rz = r_theta.cos();
            let r_dir = vec3_join(vec![rx, ry, rz]);

            // position is interpolated between the previous cursor position and
            // the current one over the number of particles spawned
            let pos = mix(
                previous_spawn_position,
                spawn_position,
                instance_index()
                    .to_float()
                    .div(nb_to_spawn.sub(1.0))
                    .clamp(0.0, 1.0),
            );

            let mut flow = ComputeFlow::new(
                vec![
                    life.assign(1.0), // sets it alive
                    position.assign(pos.add(r_dir.mul(r_range))),
                    // start in that direction
                    velocity.assign(r_dir.mul(5.0)),
                ],
                nb_to_spawn_value.get()[0] as usize,
            );
            flow.name = Some("Linked Particles / Spawn".to_string());
            flow
        };

        Self {
            uniforms: Uniforms {
                time_scale: time_scale_value,
                particle_lifetime: particle_lifetime_value,
                particle_size: particle_size_value,
                links_width: links_width_value,
                color_offset: color_offset_value,
                color_variance: color_variance_value,
                spawn_index: spawn_index_value,
                nb_to_spawn: nb_to_spawn_value,
                spawn_position: spawn_position_value,
                previous_spawn_position: previous_spawn_position_value,
                turb_frequency: turb_frequency_value,
                turb_amplitude: turb_amplitude_value,
                turb_octaves: turb_octaves_value,
                turb_lacunarity: turb_lacunarity_value,
                turb_gain: turb_gain_value,
                turb_friction: turb_friction_value,
            },
            positions: particle_positions,
            velocities: particle_velocities,
            links_vertices: links_positions,
            links_colors,
            initialize,
            update,
            spawn,
            particle_mesh,
            links_mesh,
        }
    }
}

impl Default for LinkedParticles {
    fn default() -> Self {
        Self::new()
    }
}

/// The page's `backgroundMesh`: an inverted icosahedron.
pub fn background_mesh() -> ObjectRef {
    let mut background_geom = icosahedron_geometry(100.0, 5);
    background_geom.scale(-1.0, 1.0, 1.0);
    let mut background_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.4, 0.9);
    background_material.flat_shading = true;
    background_material.color_node = Some(color(0x0));
    Mesh::new(Rc::new(background_geom), background_material)
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub particles: LinkedParticles,
    pub render_pipeline: RenderPipeline,
    pub scene_pass: PassNode,
    pub bloom_pass: BloomNode,
    /// `colorRotationSpeed`, which no shader reads.
    pub color_rotation_speed: f64,
    /// Where the pointer is, in normalised device coordinates.
    pub screen_pointer: Vector2,
    scene_pointer: Vector3,
    raycast_plane: Plane,
    raycaster: Raycaster,
    light: ObjectRef,
    timer: Timer,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 200.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    let scene = Scene::new();

    let timer = Timer::new();

    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_clear_color(Color::from_hex(0x14171a), 1.0);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    let particles = LinkedParticles::new();
    renderer.compute(&particles.initialize).unwrap();
    scene.add(&particles.particle_mesh);
    scene.add(&particles.links_mesh);

    // background
    scene.add(&background_mesh());

    // light for the background
    let light = PointLight::new(Color::from_hex(0xffffff), 3000.0, 0.0);
    scene.add(&light);

    // controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.auto_rotate = true;
    controls.max_distance = 75.0;

    // post processing
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");

    //   bloom( scenePassColor, 0.75, 0.1, 0.5 )
    let bloom_pass = bloom(scene_pass_color.clone());
    bloom_pass.strength.set(vec![0.75]);
    bloom_pass.radius.set(vec![0.1]);
    bloom_pass.threshold.set(vec![0.5]);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color.add(bloom_pass.node()));

    App {
        renderer,
        scene,
        camera,
        controls,
        particles,
        render_pipeline,
        scene_pass,
        bloom_pass,
        color_rotation_speed: 1.0,
        screen_pointer: Vector2::default(),
        scene_pointer: Vector3::ZERO,
        raycast_plane: Plane::new(Vector3::new(0.0, 0.0, 1.0), 0.0),
        raycaster: Raycaster::default(),
        light,
        timer,
    }
}

/// `onPointerMove()`: `x` and `y` in pixels of a `width` x `height` window.
pub fn pointer_move(app: &mut App, x: f64, y: f64, width: f64, height: f64) {
    app.screen_pointer
        .set(x / width * 2.0 - 1.0, -(y / height) * 2.0 + 1.0);
}

/// `updatePointer()`
fn update_pointer(app: &mut App) {
    app.raycaster
        .set_from_camera(&app.screen_pointer, &*app.camera.borrow());
    if let Some(point) = app.raycaster.ray.intersect_plane(&app.raycast_plane) {
        app.scene_pointer = point;
    }
}

/// `animate()`. Three's animation loop updates the frame before it calls this,
/// and the kernels, which run before the render, read this frame's `deltaTime`.
pub fn animate(app: &mut App) {
    app.renderer.update_frame(None);

    app.timer.update();

    // compute particles
    app.renderer.compute(&app.particles.update).unwrap();
    app.renderer.compute(&app.particles.spawn).unwrap();

    // update particle index for next spawn
    let next = (app.particles.uniforms.spawn_index.get()[0]
        + app.particles.uniforms.nb_to_spawn.get()[0])
        % NB_PARTICLES as f64;
    app.particles.uniforms.spawn_index.set(vec![next]);

    // update raycast plane to face camera
    let rotation = app.camera.borrow().node.borrow().rotation;
    app.raycast_plane.normal.apply_euler(&rotation);
    update_pointer(app);

    // lerping spawn position
    let uniforms = &app.particles.uniforms;
    let previous = uniforms.spawn_position.get();
    let mut spawn_position = Vector3::new(previous[0], previous[1], previous[2]);
    spawn_position.lerp(&app.scene_pointer, 0.1);
    uniforms.previous_spawn_position.set(previous);
    uniforms
        .spawn_position
        .set(spawn_position.to_array().to_vec());

    // rotating colors
    uniforms.color_offset.set(vec![
        uniforms.color_offset.get()[0]
            + app.timer.get_delta() * app.color_rotation_speed * uniforms.time_scale.get()[0],
    ]);

    let elapsed_time = app.timer.get_elapsed();
    app.light.borrow_mut().position.set(
        (elapsed_time * 0.5).sin() * 30.0,
        (elapsed_time * 0.3).cos() * 30.0,
        (elapsed_time * 0.2).sin() * 30.0,
    );

    app.controls.update(&mut app.camera.borrow_mut(), None);

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
/// The scene pass shares the camera, so it is handed out behind the pass' own
/// `RefCell`.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_vfx_linkedparticles.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
