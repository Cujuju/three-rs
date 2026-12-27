//! Port of `three.js/examples/webgpu_volume_fire.html`, calling the three-rs
//! API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A teapot burns inside a 100 x 100 x 200 grid of voxels. Seven compute
//! passes advance the fluid by a fixed step (advection, buoyancy, curl-noise
//! turbulence, a two-iteration pressure solve, emission from the teapot's
//! vertices), a volume material marches the result at half resolution, and a
//! second box, drawn only into the transmitted shadow map, gives the smoke its
//! shadow.
//!
//! The harness pins the clock, so the graded frame has run no step: the
//! fields are empty and the fire has not faded in. As on the page, two
//! vertices of the teapot can write one voxel in the same dispatch and the GPU
//! picks the winner, so the plume is not deterministic once it moves.
//!
//! `dyeTexNode.value = …` has no counterpart: a texture node's texture is
//! fixed when it is built. The two states of the ping-pong are therefore built
//! up front, as two sets of kernels and two pairs of materials, and
//! [`Simulation::step`] picks between them.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::improved_noise::ImprovedNoise;
use three_rs::core::Layers;
use three_rs::materials::phong::LightColorNode;
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::{BlendEquation, BlendFactor, Blending};
use three_rs::math::Plane;
use three_rs::nodes::display::{
    bloom, gaussian_blur, snoise, snoise_vec3, BloomNode, GaussianBlurNode,
};
use three_rs::nodes::materialx::mx_noise_float;
use three_rs::nodes::node::{SettableValue, UniformGroup, UniformSource};
use three_rs::nodes::tsl::*;
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::utils::now_ms;
use three_rs::{
    box_geometry, pass, plane_geometry, teapot_geometry, Background, Color, Data3DTexture, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PassNode, PerspectiveCamera,
    PointLight, Raycaster, RenderPipeline, Renderer, RendererParameters, Scene, SpotLight,
    ToneMapping, Vector2, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

const GRID_SIZE_X: u32 = 100;
const GRID_SIZE_Y: u32 = 100;
const GRID_SIZE_Z: u32 = 200;
const CELL_COUNT: usize = (GRID_SIZE_X * GRID_SIZE_Y * GRID_SIZE_Z) as usize;
/// Jacobi iterations; even, so that the solve ends in `pressTexA`.
const PRESSURE_ITERATIONS: usize = 2;
const VOLUME_WORLD_SIZE_X: f64 = 12.0;
const VOLUME_WORLD_SIZE_Y: f64 = 12.0;
const VOLUME_WORLD_SIZE_Z: f64 = 24.0;
const TEXEL_X: f64 = 1.0 / GRID_SIZE_X as f64;
const TEXEL_Y: f64 = 1.0 / GRID_SIZE_Y as f64;
const TEXEL_Z: f64 = 1.0 / GRID_SIZE_Z as f64;

const LAYER_VOLUMETRIC_LIGHTING: u32 = 10;

// ---------------------------------------------------------------
// Uniforms
// ---------------------------------------------------------------

/// `uniform( value )`: the node and the cell its `.value` is.
#[derive(Clone)]
pub struct Uniform {
    node: NodeRef,
    value: SettableValue,
}

impl Uniform {
    fn new(ty: Type, values: Vec<f64>, group: UniformGroup) -> Self {
        let value = SettableValue::new(values);
        let node = uniform(UniformSource::Settable(value.clone()), ty, group, None);
        Self { node, value }
    }

    pub fn set(&self, value: f64) {
        self.value.set(vec![value]);
    }

    pub fn get(&self) -> f64 {
        self.value.get()[0]
    }

    fn copy(&self, values: &[f64]) {
        self.value.set(values.to_vec());
    }

    fn set_color(&self, color: Color) {
        self.copy(&color.to_array());
    }
}

/// `uniform( x )`.
fn object(x: f64) -> Uniform {
    Uniform::new(Type::F32, vec![x], UniformGroup::Object)
}

/// `uniform( x ).setGroup( renderGroup )`.
fn render(x: f64) -> Uniform {
    Uniform::new(Type::F32, vec![x], UniformGroup::Render)
}

fn render_color(hex: u32) -> Uniform {
    let color = Color::from_hex(hex).to_array().to_vec();
    Uniform::new(Type::Vec3, color, UniformGroup::Render)
}

fn vector(group: UniformGroup) -> Uniform {
    Uniform::new(Type::Vec3, vec![0.0; 3], group)
}

/// The page's module-level uniforms. The Inspector's sliders write them.
#[derive(Clone)]
pub struct Uniforms {
    pub volume_world_size: Uniform,

    // sim uniforms
    pub dt: Uniform,
    pub time: Uniform,
    /// Hot air rises.
    pub buoyancy: Uniform,
    /// Smoke weight (pulls down).
    pub weight: Uniform,
    /// Noise force strength.
    pub turbulence: Uniform,
    pub turbulence_decay: Uniform,
    pub turb_frequency: Uniform,
    pub vel_damping: Uniform,
    pub cooling: Uniform,
    pub dissipation: Uniform,
    pub emit_density: Uniform,
    pub emit_temperature: Uniform,
    pub teapot_matrix: Uniform,
    pub teapot_speed: Uniform,
    /// Scales fire and smoke emission when moving.
    pub motion_boost: Uniform,
    pub teapot_velocity: Uniform,
    /// Strength of the wind effect when moving.
    pub wind_strength: Uniform,
    pub teapot_position: Uniform,

    // render uniforms
    pub fire_intensity: Uniform,
    pub teapot_emissive_intensity: Uniform,
    pub fire_glow_spread: Uniform,
    pub shadow_absorption: Uniform,
    pub shadow_ambient: Uniform,
    pub fire_start_color: Uniform,
    pub fire_mid_color: Uniform,
    pub fire_end_color: Uniform,
    pub fire_hue: Uniform,
    pub asymmetry: Uniform,
    pub powder_strength: Uniform,
    pub multi_scattering: Uniform,
    pub point_light_volume_intensity: Uniform,
    pub point_light_surface_intensity: Uniform,
    pub light_near_intensity: Uniform,
    pub light_far_intensity: Uniform,
    pub light_far_distance: Uniform,
    pub projection_radius: Uniform,
    pub projection_frequency: Uniform,
    pub projection_noise_fade: Uniform,
    pub projection_center_fade: Uniform,
    pub flame_height: Uniform,
    pub sway: Uniform,
    pub flicker: Uniform,
    pub color_noise: Uniform,
    pub saturation: Uniform,
    pub key_light_pos: Uniform,
}

impl Default for Uniforms {
    fn default() -> Self {
        Self {
            volume_world_size: Uniform::new(
                Type::Vec3,
                vec![
                    VOLUME_WORLD_SIZE_X,
                    VOLUME_WORLD_SIZE_Y,
                    VOLUME_WORLD_SIZE_Z,
                ],
                UniformGroup::Object,
            ),
            dt: object(0.016),
            time: render(0.0),
            buoyancy: object(3.0),
            weight: object(0.15),
            turbulence: object(3.2),
            turbulence_decay: object(0.1),
            turb_frequency: object(10.0),
            vel_damping: object(0.25),
            cooling: object(1.0),
            dissipation: object(0.4),
            emit_density: render(7.0),
            emit_temperature: render(5.5),
            teapot_matrix: Uniform::new(Type::Mat4, vec![0.0; 16], UniformGroup::Object),
            teapot_speed: object(0.0),
            motion_boost: object(0.25),
            teapot_velocity: vector(UniformGroup::Object),
            wind_strength: object(6.5),
            teapot_position: vector(UniformGroup::Render),
            fire_intensity: render(40.0),
            teapot_emissive_intensity: object(0.2),
            fire_glow_spread: object(5.0),
            shadow_absorption: object(2.0),
            shadow_ambient: object(0.5),
            fire_start_color: render_color(0xffe68c),
            fire_mid_color: render_color(0xff7305),
            fire_end_color: render_color(0xff0000),
            fire_hue: render(0.0),
            asymmetry: object(0.0),
            powder_strength: object(0.59),
            multi_scattering: object(1.0),
            point_light_volume_intensity: render(2.0),
            point_light_surface_intensity: render(10.0),
            light_near_intensity: render(10.0),
            light_far_intensity: render(15.0),
            light_far_distance: render(10.0),
            projection_radius: render(20.0),
            projection_frequency: render(0.2),
            projection_noise_fade: render(17.0),
            projection_center_fade: render(3.25),
            flame_height: render(3.5),
            sway: vector(UniformGroup::Render),
            flicker: render(1.0),
            color_noise: render(0.0),
            saturation: render(1.1),
            key_light_pos: vector(UniformGroup::Object),
        }
    }
}

// ---------------------------------------------------------------
// Storage 3D textures (the "voxels")
// ---------------------------------------------------------------

/// `createStorage3D( name )`: `rgba16float`, linear, clamped.
fn create_storage_3d() -> Data3DTexture {
    let texture = Data3DTexture::storage(GRID_SIZE_X, GRID_SIZE_Y, GRID_SIZE_Z);
    texture.set_format(wgpu::TextureFormat::Rgba16Float);
    texture
}

/// The simulation's textures. `dye` is `[ dyeTexA, dyeTexB ]`:
/// x = density (smoke), y = temperature (fire), z = age.
#[derive(Clone)]
pub struct Fields {
    pub velocity: [Data3DTexture; 2],
    pub dye: [Data3DTexture; 2],
    divergence: Data3DTexture,
    pressure: [Data3DTexture; 2],
    curl_noise: Data3DTexture,
}

impl Default for Fields {
    fn default() -> Self {
        let curl_noise = create_storage_3d();
        curl_noise.set_wrapping(Wrapping::Repeat, Wrapping::Repeat, Wrapping::Repeat);
        Self {
            velocity: [create_storage_3d(), create_storage_3d()],
            dye: [create_storage_3d(), create_storage_3d()],
            divergence: create_storage_3d(),
            pressure: [create_storage_3d(), create_storage_3d()],
            curl_noise,
        }
    }
}

// ---------------------------------------------------------------
// TSL helpers
// ---------------------------------------------------------------

/// `vec3( 0, y, 0 )`.
fn up(y: impl Into<NodeRef>) -> NodeRef {
    vec3_join(vec![float(0.0), y.into(), float(0.0)])
}

fn grid_dims() -> NodeRef {
    vec3(GRID_SIZE_X, GRID_SIZE_Y, GRID_SIZE_Z)
}

/// `instanceIndex` (1D) -> voxel coordinate (3D).
fn voxel_coord(id: &NodeRef) -> NodeRef {
    let x = id.modulo(uint(GRID_SIZE_X));
    let y = id.div(uint(GRID_SIZE_X)).modulo(uint(GRID_SIZE_Y));
    let z = id.div(uint(GRID_SIZE_X * GRID_SIZE_Y));
    join(Type::UVec3, vec![x, y, z])
}

/// Voxel coordinate -> normalized uvw at the cell centre.
fn coord_to_uvw(coord: &NodeRef) -> NodeRef {
    coord.to(Type::Vec3).add(0.5).div(grid_dims())
}

/// World position -> the volume's uvw. The box is shifted up by half its
/// height.
fn world_to_uvw(u: &Uniforms, position: &NodeRef) -> NodeRef {
    position
        .sub(vec3(0.0, VOLUME_WORLD_SIZE_Y / 2.0, 0.0))
        .div(&u.volume_world_size.node)
        .add(0.5)
}

/// How far `uvw` is inside the volume, 0 at a face and 1 from `width` in.
fn edge_fade(uvw: &NodeRef, width: f64) -> NodeRef {
    let edge = to_const(None, min_of(uvw.clone(), vec3(1.0, 1.0, 1.0).sub(uvw)));
    smoothstep(0.0, width, min_of(edge.x(), min_of(edge.y(), edge.z())))
}

/// A kernel over every voxel that writes `texel( uvw )` to `write`.
fn voxel_pass(
    name: &str,
    write: &Data3DTexture,
    texel: impl FnOnce(&NodeRef) -> NodeRef,
) -> ComputeFlow {
    let coord = to_const(None, voxel_coord(&instance_index()));
    let uvw = to_const(None, coord_to_uvw(&coord));
    let store = texture_store(&storage_texture_3d(write), coord, texel(&uvw));
    let mut flow = ComputeFlow::new(vec![store], CELL_COUNT);
    flow.name = Some(name.to_string());
    flow
}

/// `map` one texel either way along each axis: `[ [ R, L ], [ U, D ], [ F, B ] ]`.
fn neighbours(map: &Data3DTexture, uvw: &NodeRef) -> [[NodeRef; 2]; 3] {
    [
        vec3(TEXEL_X, 0.0, 0.0),
        vec3(0.0, TEXEL_Y, 0.0),
        vec3(0.0, 0.0, TEXEL_Z),
    ]
    .map(|texel| {
        [
            texture_3d_level(map, uvw.add(texel.clone()), 0.0),
            texture_3d_level(map, uvw.sub(texel), 0.0),
        ]
    })
}

/// Semi-Lagrangian advection: look back along the velocity.
fn back_trace(u: &Uniforms, velocity: &Data3DTexture, uvw: &NodeRef) -> NodeRef {
    let vel = texture_3d_level(velocity, uvw.clone(), 0.0).xyz();
    let vel_uvw = vel.div(&u.volume_world_size.node);
    uvw.sub(vel_uvw.mul(&u.dt.node))
}

/// `max( 1 - rate * dt, 0 )`.
fn decay(u: &Uniforms, rate: &Uniform) -> NodeRef {
    max(float(1.0).sub(rate.node.mul(&u.dt.node)), 0.0)
}

/// `mx_noise_float( p ).mul( 0.5 ).add( 0.5 )`.
fn noise01(p: NodeRef) -> NodeRef {
    mx_noise_float(p, 1.0, 0.0).mul(0.5).add(0.5)
}

// ---------------------------------------------------------------
// Fluid simulation - compute kernels
// ---------------------------------------------------------------

/// Step 0. Precompute curl noise into a 3D storage texture.
pub fn compute_curl_noise(u: &Uniforms, fields: &Fields) -> ComputeFlow {
    voxel_pass("Fire / Curl Noise", &fields.curl_noise, |uvw| {
        let freq = &u.turb_frequency.node;
        let e = to_const(None, float(0.1).div(freq));
        let zero = || float(0.0);
        let dx = to_const(None, vec3_join(vec![e.clone(), zero(), zero()]));
        let dy = to_const(None, vec3_join(vec![zero(), e.clone(), zero()]));
        let dz = to_const(None, vec3_join(vec![zero(), zero(), e]));

        let p = to_const(
            None,
            uvw.mul(vec3(
                VOLUME_WORLD_SIZE_X / VOLUME_WORLD_SIZE_Y,
                1.0,
                VOLUME_WORLD_SIZE_Z / VOLUME_WORLD_SIZE_Y,
            )),
        );
        let [(x0, x1), (y0, y1), (z0, z1)] = [dx, dy, dz].map(|d| {
            (
                to_const(None, snoise_vec3(p.sub(&d).mul(freq))),
                to_const(None, snoise_vec3(p.add(&d).mul(freq))),
            )
        });

        let x = y1.z().sub(y0.z()).sub(z1.y()).add(z0.y());
        let y = z1.x().sub(z0.x()).sub(x1.z()).add(x0.z());
        let z = x1.y().sub(x0.y()).sub(y1.x()).add(y0.x());

        // `curlNoise`'s own multiplier, 1 / ( 2 * 0.1 ).
        let noise = vec3_join(vec![x, y, z]).mul(5.0);
        vec4_join(vec![noise, float(0.0)])
    })
}

/// Step 1. Advect velocity + external forces (buoyancy, weight, turbulence):
/// velTexA, dye -> velTexB.
fn advect_velocity_pass(u: &Uniforms, fields: &Fields, dye: &Data3DTexture) -> ComputeFlow {
    voxel_pass("Fire / Advect Velocity", &fields.velocity[1], |uvw| {
        let dt = &u.dt.node;
        let time = &u.time.node;
        let prev_pos = back_trace(u, &fields.velocity[0], uvw);
        let new_vel = to_var(
            None,
            texture_3d_level(&fields.velocity[0], prev_pos, 0.0).xyz(),
        );

        let dye = to_const(None, texture_3d_level(dye, uvw.clone(), 0.0));
        let (density, temperature, age) = (dye.x(), dye.y(), dye.z());
        let curl_noise = |base: NodeRef, offset: NodeRef| {
            let position = base.add(offset.div(&u.turb_frequency.node));
            texture_3d_level(&fields.curl_noise, position, 0.0).xyz()
        };

        // buoyancy (hot rises) vs smoke weight (cold falls)
        let buoyancy_force = temperature
            .mul(&u.buoyancy.node)
            .sub(density.mul(&u.weight.node))
            .mul(VOLUME_WORLD_SIZE_Y);

        // Thermal turbulence: stronger where it is hot, decaying over age.
        let decay_over_age = exp(age.mul(u.turbulence_decay.node.negate()));
        let thermal = curl_noise(
            uvw.clone(),
            vec3_join(vec![float(0.0), age.negate().mul(0.6), age.mul(0.13)]),
        )
        .mul(&u.turbulence.node)
        .mul(&temperature)
        .mul(decay_over_age);

        // Ambient turbulence: lower frequency, weaker, and on the smoke even
        // when it has cooled.
        let ambient = curl_noise(
            uvw.mul(0.5),
            vec3_join(vec![float(0.0), time.mul(0.25), time.mul(0.06)]),
        )
        .mul(u.turbulence.node.mul(0.2))
        .mul(&density);
        let turbulence = thermal.add(ambient).mul(VOLUME_WORLD_SIZE_Y);

        // Wind effect: bounding sphere around the teapot.
        let world_pos = uvw.sub(0.5).mul(&u.volume_world_size.node).add(vec3(
            0.0,
            VOLUME_WORLD_SIZE_Y / 2.0,
            0.0,
        ));
        let dist = to_const(None, distance(world_pos, &u.teapot_position.node));
        let teapot_radius = float(1.0);
        let falloff = smoothstep(0.0, 1.0, float(1.0).sub(dist.div(&teapot_radius)));
        let wind_turbulence = curl_noise(uvw.clone(), up(time.mul(0.5)))
            .mul(&u.turbulence.node)
            .mul(&u.teapot_speed.node);
        let wind_vel = u
            .teapot_velocity
            .node
            .mul(&u.wind_strength.node)
            .add(wind_turbulence)
            .mul(dt)
            .mul(falloff);

        block(
            vec![
                new_vel.clone(),
                new_vel.add_assign(up(buoyancy_force).mul(dt)),
                new_vel.add_assign(turbulence.mul(dt)),
                // damping
                new_vel.mul_assign(decay(u, &u.vel_damping)),
                if_then(
                    dist.less_than(teapot_radius),
                    vec![new_vel.add_assign(wind_vel)],
                ),
                // Fade near the volume's borders (soft boundary condition).
                new_vel.mul_assign(edge_fade(uvw, 0.08)),
            ],
            vec4_join(vec![new_vel.clone(), float(0.0)]),
        )
    })
}

/// Step 2. Divergence of the advected velocity: velTexB -> divTex.
fn divergence_pass(fields: &Fields) -> ComputeFlow {
    voxel_pass("Fire / Divergence", &fields.divergence, |uvw| {
        let [[r, l], [u, d], [f, b]] = neighbours(&fields.velocity[1], uvw);
        let divergence = r
            .x()
            .sub(l.x())
            .add(u.y().sub(d.y()))
            .add(f.z().sub(b.z()))
            .mul(0.5);
        vec4_join(vec![divergence, float(0.0), float(0.0), float(0.0)])
    })
}

/// Step 3. Jacobi pressure solve (ping-pong A <-> B).
fn jacobi_pass(fields: &Fields, read: usize, name: &str) -> ComputeFlow {
    voxel_pass(name, &fields.pressure[1 - read], |uvw| {
        let [[r, l], [u, d], [f, b]] = neighbours(&fields.pressure[read], uvw);
        let divergence = texture_3d_level(&fields.divergence, uvw.clone(), 0.0).x();
        let pressure = r
            .x()
            .add(l.x())
            .add(u.x())
            .add(d.x())
            .add(f.x())
            .add(b.x())
            .sub(divergence)
            .div(6.0);
        vec4_join(vec![pressure, float(0.0), float(0.0), float(0.0)])
    })
}

/// Step 4. Project: subtract the pressure gradient -> divergence-free velocity:
/// velTexB, pressTexA -> velTexA, the final velocity of the step.
fn project_pass(fields: &Fields) -> ComputeFlow {
    voxel_pass("Fire / Project Velocity", &fields.velocity[0], |uvw| {
        let gradient = vec3_join(
            neighbours(&fields.pressure[0], uvw)
                .map(|[a, b]| a.x().sub(b.x()))
                .to_vec(),
        )
        .mul(0.5);
        let vel = texture_3d_level(&fields.velocity[1], uvw.clone(), 0.0)
            .xyz()
            .sub(gradient);
        vec4_join(vec![vel, float(0.0)])
    })
}

/// Step 5. Advect density / temperature: dye, velTexA -> the other dye.
fn advect_dye_pass(u: &Uniforms, fields: &Fields, read: usize) -> ComputeFlow {
    voxel_pass("Fire / Advect Dye", &fields.dye[1 - read], |uvw| {
        let prev_pos = to_const(None, back_trace(u, &fields.velocity[0], uvw));
        let dye = to_const(
            None,
            texture_3d_level(&fields.dye[read], prev_pos.clone(), 0.0),
        );

        let density = to_var(None, dye.x().mul(decay(u, &u.dissipation)));
        let temperature = to_var(None, dye.y().mul(decay(u, &u.cooling)));

        // Nearest neighbour lookup for age, to prevent numerical diffusion.
        let nearest_uvw = prev_pos.mul(grid_dims()).floor().add(0.5).div(grid_dims());
        let age = to_var(
            None,
            texture_3d_level(&fields.dye[read], nearest_uvw, 0.0)
                .z()
                .add(&u.dt.node),
        );

        block(
            vec![
                density.clone(),
                temperature.clone(),
                age.clone(),
                temperature.assign(temperature.clamp(0.0, 12.0)),
                if_then(density.less_than_equal(0.01), vec![age.assign(float(0.0))]),
            ],
            vec4_join(vec![
                density.clone(),
                temperature.clone(),
                age.clone(),
                float(1.0),
            ]),
        )
    })
}

/// Step 6. Emit density / temperature from the teapot's vertices into the dye that
/// was just advected.
fn emit_teapot_pass(
    u: &Uniforms,
    fields: &Fields,
    read: usize,
    vertices: &StorageArray,
) -> ComputeFlow {
    let vertex_pos = to_const(None, vertices.element(instance_index()));
    let world_pos = u
        .teapot_matrix
        .node
        .mul(vec4_join(vec![vertex_pos.clone(), float(1.0)]))
        .xyz();

    // Map world position to volume box UVW space [0..1].
    let uvw = to_const(None, world_to_uvw(u, &world_pos));
    let inside = |x: NodeRef| x.greater_than_equal(0.0).and(x.less_than_equal(1.0));

    // Flicker / animated noise based on the local vertex position.
    let time = &u.time.node;
    let flicker = to_const(
        None,
        noise01(vertex_pos.mul(9.0).add(vec3_join(vec![
            float(0.0),
            time.negate().mul(2.5),
            time.mul(0.7),
        ]))),
    );

    // Baseline emission depends on the temperature rate, the boost on the
    // teapot's speed.
    let base_emission = u
        .emit_temperature
        .node
        .greater_than(0.0)
        .select(float(1.0), float(0.0));
    let movement_emission = u.teapot_speed.node.mul(&u.motion_boost.node);
    let emission_factor = to_const(None, base_emission.add(movement_emission));
    let emission = |rate: &Uniform| {
        rate.node
            .mul(1.0 / 120.0)
            .mul(flicker.mul(0.85).add(0.15))
            .mul(&emission_factor)
    };

    let density_val = to_const(None, emission(&u.emit_density));
    let temp_val = emission(&u.emit_temperature);

    // Read the current dye and add the emission.
    let current_dye = to_const(None, texture_3d_level(&fields.dye[read], uvw.clone(), 0.0));
    let new_density = to_const(None, current_dye.x().add(&density_val));
    let new_temp = current_dye.y().add(temp_val).clamp(0.0, 12.0);
    let new_age = mix(
        current_dye.z(),
        float(0.0),
        density_val.div(max(new_density.clone(), 0.001)),
    );
    let store = texture_store(
        &storage_texture_3d(&fields.dye[1 - read]),
        uvw.mul(grid_dims()).to(Type::UVec3),
        vec4_join(vec![new_density, new_temp, new_age, float(1.0)]),
    );

    let mut flow = ComputeFlow::new(
        vec![if_then(
            inside(uvw.x()).and(inside(uvw.y())).and(inside(uvw.z())),
            vec![if_then(density_val.greater_than(0.0), vec![store])],
        )],
        vertices.count(),
    );
    flow.name = Some("Fire / Emit from Teapot".to_string());
    flow
}

/// The kernels of one step. A pair is indexed by the dye it reads.
struct ComputePasses {
    advect_velocity: [ComputeFlow; 2],
    divergence: ComputeFlow,
    /// `[ jacobiPassAB, jacobiPassBA ]`.
    jacobi: [ComputeFlow; 2],
    project: ComputeFlow,
    advect_dye: [ComputeFlow; 2],
    emit_teapot: [ComputeFlow; 2],
}

/// The page's simulation state.
pub struct Simulation {
    pub fields: Fields,
    passes: ComputePasses,
    /// The dye that `dyeTexNode` holds.
    current: usize,
}

impl Simulation {
    /// `createComputePasses()`.
    fn new(u: &Uniforms, fields: Fields, vertices: &[f32]) -> Self {
        let vertices = storage_f32(vertices, Type::Vec3).to_read_only();
        let passes = ComputePasses {
            advect_velocity: [0, 1].map(|read| advect_velocity_pass(u, &fields, &fields.dye[read])),
            divergence: divergence_pass(&fields),
            jacobi: [
                jacobi_pass(&fields, 0, "Fire / Pressure / Jacobi, A to B"),
                jacobi_pass(&fields, 1, "Fire / Pressure / Jacobi, B to A"),
            ],
            project: project_pass(&fields),
            advect_dye: [0, 1].map(|read| advect_dye_pass(u, &fields, read)),
            emit_teapot: [0, 1].map(|read| emit_teapot_pass(u, &fields, read, &vertices)),
        };
        Self {
            fields,
            passes,
            current: 0,
        }
    }

    /// One fluid simulation step, then the dye swap.
    fn step(&mut self, renderer: &mut Renderer) {
        let passes = &self.passes;
        let read = self.current;
        let mut compute = |flow| renderer.compute(flow).unwrap();

        compute(&passes.advect_velocity[read]);
        compute(&passes.divergence);
        for i in 0..PRESSURE_ITERATIONS {
            compute(&passes.jacobi[i % 2]);
        }
        compute(&passes.project);
        compute(&passes.advect_dye[read]);
        compute(&passes.emit_teapot[read]);

        self.current = 1 - read;
    }

    /// Which of the two dyes the renderer should read.
    pub fn current(&self) -> usize {
        self.current
    }
}

// ---------------------------------------------------------------
// Shading
// ---------------------------------------------------------------

/// `fireRamp( t )`, a blackbody-style ramp: end colour -> mid colour -> start
/// colour. It has no layout, so three inlines it, variable and all.
fn fire_ramp(u: &Uniforms, t: NodeRef) -> NodeRef {
    let t = to_const(None, t);
    let color = to_var(None, vec3(0.0, 0.0, 0.0));
    let towards = |from: NodeRef, to: &Uniform, low: f64, high: f64| {
        color.assign(mix(from, &to.node, smoothstep(low, high, &t)))
    };
    block(
        vec![
            color.clone(),
            towards(vec3(0.0, 0.0, 0.0), &u.fire_end_color, 0.05, 0.35),
            towards(color.clone(), &u.fire_mid_color, 0.35, 0.65),
            towards(color.clone(), &u.fire_start_color, 0.65, 1.0),
        ],
        color.clone(),
    )
}

/// `hue( saturation( fireRamp( t ), uSaturation ), uFireHue )`.
fn colored_fire(u: &Uniforms, t: NodeRef) -> NodeRef {
    hue(
        saturation(fire_ramp(u, t), u.saturation.node.clone()),
        u.fire_hue.node.clone(),
    )
}

/// The page's `henyeyGreenstein( cosTheta, g )`, over 4 pi, inlined.
fn henyey_greenstein(cos_theta: NodeRef, g: &NodeRef) -> NodeRef {
    let g2 = to_const(None, g.mul(g));
    let denom = float(1.0).add(&g2).sub(float(2.0).mul(g).mul(cos_theta));
    let one_minus_g2 = float(1.0).sub(&g2);
    one_minus_g2.div(denom.pow(1.5)).mul(0.079577)
}

/// What `getVolumeSample()` returns, and the statements that compute it.
struct VolumeSample {
    statements: Vec<NodeRef>,
    density: NodeRef,
    temperature: NodeRef,
}

/// `getVolumeSample( { positionRay } )`.
fn volume_sample(
    u: &Uniforms,
    velocity: &Data3DTexture,
    dye: &Data3DTexture,
    position_ray: &NodeRef,
) -> VolumeSample {
    let uvw = to_var(None, world_to_uvw(u, position_ray));

    // Domain warping: distort by the velocity field to make the smoke wispy.
    let distortion = texture_3d_level(velocity, uvw.clone(), 0.0)
        .xyz()
        .div(&u.volume_world_size.node)
        .mul(0.15);
    let distorted_uvw = to_var(None, uvw.add(distortion).clamp(0.0, 1.0));

    // `sample.r.mulAssign( … )` writes the variable the sample is held in.
    let sample = to_var(None, texture_3d_level(dye, distorted_uvw.clone(), 0.0));
    let (density, temperature, age) = (sample.x(), sample.y(), sample.z());

    // High-frequency detail.
    let detail = snoise(position_ray.mul(5.5).add(up(age.mul(0.8).negate())));

    VolumeSample {
        statements: vec![
            uvw,
            distorted_uvw.clone(),
            sample,
            density.mul_assign(detail.mul(0.35).add(0.85)),
            // Soften the box's edges.
            density.mul_assign(edge_fade(&distorted_uvw, 0.06)),
        ],
        density,
        temperature,
    }
}

/// `volumetricMaterial.scatteringNode`.
fn scattering(
    u: &Uniforms,
    velocity: &Data3DTexture,
    dye: &Data3DTexture,
    position_ray: &NodeRef,
) -> NodeRef {
    let VolumeSample {
        mut statements,
        density,
        ..
    } = volume_sample(u, velocity, dye, position_ray);

    // Key-light self-shadowing: march towards `uKeyLightPos`.
    let light_dir = to_const(None, u.key_light_pos.node.sub(position_ray).normalize());
    let shadow_density_sum = to_var(None, float(0.0));
    let shadow_step_size = 0.35;
    statements.push(shadow_density_sum.clone());
    for i in 0..2 {
        let step_dist = (f64::from(i) + 0.5) * shadow_step_size;
        let shadow_pos = position_ray.add(light_dir.mul(step_dist));
        let shadow_uvw = to_const(None, world_to_uvw(u, &shadow_pos));
        // The page samples `dyeTexA` by name here, but nodes on one texture
        // share a binding, and that binding follows `dyeTexNode`'s swaps.
        let shadow_sample = texture_3d_level(dye, shadow_uvw.clone(), 0.0)
            .x()
            .mul(edge_fade(&shadow_uvw, 0.06));
        statements.push(shadow_density_sum.add_assign(shadow_sample));
    }

    // Optical thickness.
    let tau = to_const(
        None,
        shadow_density_sum
            .mul(shadow_step_size)
            .mul(&u.shadow_absorption.node),
    );
    let beer = to_const(None, exp(tau.negate()));

    // Multiple scattering, one octave: less absorption, half the weight.
    let multi_scatter = exp(tau.mul(0.25).negate()).mul(0.5);
    let base_transmittance = to_const(
        None,
        mix(
            beer.clone(),
            beer.add(multi_scatter),
            &u.multi_scattering.node,
        ),
    );

    // The powder effect: edge self-shadowing.
    let powder = float(1.0).sub(exp(tau.mul(2.0).negate()));
    let final_transmittance = mix(
        base_transmittance.clone(),
        base_transmittance.mul(powder),
        &u.powder_strength.node,
    );
    let light_transmittance = final_transmittance
        .add(&u.shadow_ambient.node)
        .clamp(0.0, 1.0);

    let view_dir = camera_position().sub(position_ray).normalize();
    let cos_theta = view_dir.dot(light_dir).clamp(-1.0, 1.0);
    let phase = henyey_greenstein(cos_theta, &u.asymmetry.node);

    block(
        statements,
        density
            .to(Type::Vec3)
            .mul(light_transmittance)
            .mul(phase.mul(12.56637)),
    )
}

/// `volumetricMaterial.scatteringEmissiveNode`.
fn scattering_emissive(
    u: &Uniforms,
    velocity: &Data3DTexture,
    dye: &Data3DTexture,
    position_ray: &NodeRef,
) -> NodeRef {
    let VolumeSample {
        statements,
        density,
        temperature,
    } = volume_sample(u, velocity, dye, position_ray);

    // Higher spread = lower power.
    let fire_power = float(6.0).sub(&u.fire_glow_spread.node);
    let fire = fire_ramp(u, temperature.clamp(0.0, 1.0))
        .mul(temperature.pow(fire_power))
        .mul(&u.fire_intensity.node);
    let fire_color = hue(fire, u.fire_hue.node.clone());

    // The spotlight's distance attenuation, at a constant intensity of 400.
    let distance = position_ray.sub(&u.key_light_pos.node).length();
    let attenuation = float(400.0).div(distance.pow(2.0));

    block(
        statements,
        fire_color.mul(density.add(0.15)).mul(attenuation),
    )
}

/// `volumeCastShadow`: march from the box's surface along the light and draw
/// how much of it the smoke absorbs.
fn volume_cast_shadow(
    u: &Uniforms,
    velocity: &Data3DTexture,
    dye: &Data3DTexture,
    steps: &SettableValue,
) -> NodeRef {
    let start_pos = position_world();
    let light_dir = start_pos.sub(camera_position()).normalize();

    // `uniform( 'int' ).onRenderUpdate( … material.steps … )`
    let steps = uniform(
        UniformSource::Settable(steps.clone()),
        Type::I32,
        UniformGroup::Object,
        None,
    );
    let diagonal =
        (VOLUME_WORLD_SIZE_X.powi(2) + VOLUME_WORLD_SIZE_Y.powi(2) + VOLUME_WORLD_SIZE_Z.powi(2))
            .sqrt();
    let step_size = to_var(None, float(diagonal).div(steps.to(Type::F32)));
    let ray_dir = to_var(None, light_dir);
    let dist_travelled = to_var(None, float(0.0));
    let transmittance = to_var(None, float(1.0));

    let march = loop_n("i", steps, |_| {
        let position_ray = to_const(None, start_pos.add(ray_dir.mul(&dist_travelled)));
        let VolumeSample {
            mut statements,
            density,
            ..
        } = volume_sample(u, velocity, dye, &position_ray);
        let absorption = density.mul(&u.shadow_absorption.node).mul(0.01);
        let falloff = exp(absorption.negate().mul(&step_size));
        statements.push(transmittance.mul_assign(falloff));
        statements.push(dist_travelled.add_assign(&step_size));
        statements
    });

    block(
        vec![
            step_size.clone(),
            ray_dir.clone(),
            dist_travelled.clone(),
            transmittance.clone(),
            march,
            // Discard the fragment if the ray is completely transparent.
            if_then(transmittance.greater_than_equal(0.99), vec![discard()]),
        ],
        vec4_join(vec![
            vec3(0.0, 0.0, 0.0),
            transmittance.one_minus().mul(5.0),
        ]),
    )
}

/// The volume's two materials for one state of the ping-pong.
pub struct VolumeMaterials {
    pub volumetric: MeshBasicNodeMaterial,
    pub shadow: MeshBasicNodeMaterial,
}

impl VolumeMaterials {
    /// `volumetricMaterial` and `shadowMaterial` while `dyeTexNode` holds
    /// `dye[ current ]`.
    pub fn new(u: &Uniforms, fields: &Fields, current: usize, steps: &SettableValue) -> Self {
        let velocity = &fields.velocity[0];
        let dye = &fields.dye[current];

        // Dithering to reduce banding.
        let offset_node = interleaved_gradient_noise(screen_coordinate())
            .add(frame_id().to(Type::F32).mul(0.618033988749895))
            .fract();

        let volume_fn =
            |shade: fn(&Uniforms, &Data3DTexture, &Data3DTexture, &NodeRef) -> NodeRef| {
                let (u, velocity, dye) = (u.clone(), velocity.clone(), dye.clone());
                Rc::new(move |position_ray: &NodeRef| shade(&u, &velocity, &dye, position_ray))
            };
        let mut volumetric = VolumeNodeMaterial {
            steps: steps.clone(),
            offset_node: Some(offset_node.clone()),
            scattering_node: Some(volume_fn(scattering)),
            scattering_emissive_node: Some(volume_fn(scattering_emissive)),
            ..VolumeNodeMaterial::default()
        }
        .build();
        volumetric.transparent = true;
        volumetric.blending = Blending::Additive;
        volumetric.depth_write = false;

        let mut shadow = VolumeNodeMaterial {
            steps: steps.clone(),
            offset_node: Some(offset_node),
            ..VolumeNodeMaterial::default()
        }
        .build();
        shadow.cast_shadow_node = Some(volume_cast_shadow(u, velocity, dye, steps));
        // `shadowSide = FrontSide` is what a `BackSide` material casts with.
        shadow.color_write = false;
        shadow.depth_write = false;
        shadow.blending = Blending::Custom;
        shadow.blend_equation = BlendEquation::Add;
        shadow.blend_src = BlendFactor::Zero;
        shadow.blend_dst = BlendFactor::OneMinusSrcAlpha;
        shadow.blend_equation_alpha = Some(BlendEquation::Add);
        shadow.blend_src_alpha = Some(BlendFactor::One);
        shadow.blend_dst_alpha = Some(BlendFactor::OneMinusSrcAlpha);

        Self { volumetric, shadow }
    }
}

/// `tempFactor`: radiant energy goes with the fourth power of temperature.
fn temp_factor(u: &Uniforms) -> NodeRef {
    max(u.emit_temperature.node.div(8.34), 0.0).pow(4.0)
}

/// `densityScale`.
fn density_scale(u: &Uniforms) -> NodeRef {
    max(u.emit_density.node.div(11.02), 0.0)
}

/// `fadeIn`: over the first three seconds of the simulation.
fn fade_in(u: &Uniforms) -> NodeRef {
    smoothstep(0.0, 3.0, &u.time.node)
}

/// `pointLightColor`: the fire as a light, a swaying vertical capsule for the
/// smoke and flickering spokes on the solid surfaces.
pub fn point_light_color(u: &Uniforms) -> LightColorNode {
    let u = u.clone();
    LightColorNode::new(move |context| {
        // `isVolume.equal( 1.0 )`
        let is_volume = || float(f64::from(context.is_volume_node_material)).equal(1.0);

        // Shading point, and the light source's bottom.
        let p = position_world();
        let a = &u.teapot_position.node;

        // Closest point on the flame column, displaced by the sway.
        let h = to_const(None, up(u.flame_height.node.clone()));
        let v = p.sub(a);
        let t = v.dot(&h).div(h.dot(&h)).clamp(0.0, 1.0);
        let c = a.add(&u.sway.node).add(h.mul(t));
        let dist_to_segment = to_const(None, p.sub(c).length());

        // Soft cylindrical attenuation, with the flame's thickness.
        let r = float(1.2);
        let soft_attenuation = float(1.0).div(dist_to_segment.pow(2.0).add(r.pow(2.0)));

        // The point light's own attenuation, to cancel it in the smoke.
        let dist_to_light = p.sub(a).length();
        let default_attenuation = max(dist_to_light.pow(2.0), 0.01).reciprocal();
        let attenuation_correction =
            is_volume().select(soft_attenuation.div(default_attenuation), float(1.0));

        let current_intensity = is_volume().select(
            u.point_light_volume_intensity.node.clone(),
            u.point_light_surface_intensity.node.clone(),
        );

        // The smoke's colour drifts over time and is uniform in space.
        let color_t = u
            .emit_temperature
            .node
            .div(8.34)
            .mul(0.5)
            .add(0.2)
            .add(&u.color_noise.node)
            .clamp(0.0, 1.0);
        let fire = colored_fire(&u, color_t);

        // On surfaces the light is projected: radial spokes that turn over
        // time, faded near the centre to hide `atan( 0, 0 )`'s seam…
        let time = &u.time.node;
        let rel_p = to_const(None, p.xz().sub(a.xz()));
        let angle = to_const(None, rel_p.y().atan2(rel_p.x()));
        let scaled = |x: f64| float(x).mul(&u.projection_frequency.node);
        let angle_noise = noise01(vec3_join(vec![
            angle.cos().mul(scaled(1.5)),
            angle.sin().mul(scaled(1.5)),
            time.mul(0.6),
        ]));
        let clean_angle_noise = mix(
            float(1.0),
            angle_noise,
            smoothstep(0.0, &u.projection_center_fade.node, rel_p.length()),
        );

        // …and spatial noise moving outwards.
        let proj_n1 = noise01(vec3_join(vec![
            p.x().mul(scaled(0.6)),
            time.mul(1.2),
            p.z().mul(scaled(0.6)),
        ]));
        let proj_n2 = noise01(vec3_join(vec![
            p.x().mul(scaled(1.5)),
            time.mul(2.5),
            p.z().mul(scaled(1.5)),
        ]));
        let proj_noise = proj_n1.mul(0.65).add(proj_n2.mul(0.35));
        let projection_intensity = proj_noise.mul(clean_angle_noise.mul(0.5).add(0.5));
        let noise_fade = dist_to_segment
            .div(&u.projection_noise_fade.node)
            .clamp(0.0, 1.0);
        let final_intensity = mix(projection_intensity, float(1.0), noise_fade);

        // A radial temperature gradient from the fire's centre.
        let radial_temp = float(1.0)
            .sub(dist_to_segment.div(&u.projection_radius.node))
            .clamp(0.0, 1.0);
        let fire_proj = colored_fire(&u, radial_temp.mul(final_intensity).clamp(0.0, 1.0));

        let final_fire_color = is_volume().select(fire, fire_proj);

        let base_color = final_fire_color
            .mul(temp_factor(&u))
            .mul(density_scale(&u))
            .mul(&u.fire_intensity.node)
            .mul(current_intensity)
            .mul(&u.flicker.node)
            .mul(fade_in(&u));

        // Near and far intensity scales, for the smoke only.
        let dist_ratio = dist_to_segment
            .div(&u.light_far_distance.node)
            .clamp(0.0, 1.0);
        let distance_scale = mix(
            &u.light_near_intensity.node,
            &u.light_far_intensity.node,
            smoothstep(0.0, 1.0, dist_ratio),
        );
        let final_scale = is_volume().select(distance_scale, float(1.0));

        base_color.mul(attenuation_correction).mul(final_scale)
    })
}

/// `teapot.material.emissiveNode`: lava veins, in local space so that they
/// hold still while the teapot is dragged.
pub fn teapot_emissive(u: &Uniforms) -> NodeRef {
    let p = position_local().mul(0.5);
    let flow = up(u.time.node.negate());

    // Three octaves of MaterialX noise.
    let n1 = to_const(None, noise01(p.add(&flow)));
    let p2 = p.mul(2.0).sub(flow.mul(1.5));
    let n2 = noise01(p2.add(n1.mul(0.4).to(Type::Vec3)));
    let p3 = p.mul(4.0).add(flow.mul(2.5));
    let n3 = noise01(p3);
    let noise_val = n1.mul(0.5).add(n2.mul(0.35)).add(n3.mul(0.15));

    // The power makes sharp veins and wide dark crust.
    let lava_t = noise_val.pow(2.5).clamp(0.0, 1.0);

    colored_fire(u, lava_t.add(0.1))
        .mul(temp_factor(u))
        .mul(density_scale(u))
        .mul(&u.fire_intensity.node)
        .mul(&u.flicker.node)
        .mul(fade_in(u))
        .mul(&u.teapot_emissive_intensity.node)
}

// ---------------------------------------------------------------
// App
// ---------------------------------------------------------------

/// The page's `params`, less those the renderer or a pass holds itself.
pub struct Params {
    pub simulate: bool,
    pub denoise: bool,
    pub bloom: bool,
    pub fire_start_color: u32,
    pub fire_mid_color: u32,
    pub fire_end_color: u32,
    /// Degrees.
    pub fire_hue: f64,
    pub sim_speed: f64,
    pub smoke_lifespan: f64,
    pub fire_lifespan: f64,
    pub turbulence: f64,
    pub bloom_strength: f64,
    pub bloom_radius: f64,
    pub bloom_threshold: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            simulate: true,
            denoise: true,
            bloom: true,
            fire_start_color: 0xffe68c,
            fire_mid_color: 0xff7305,
            fire_end_color: 0xff0000,
            fire_hue: 0.0,
            sim_speed: 1.2,
            smoke_lifespan: 3.5,
            fire_lifespan: 1.3,
            turbulence: 3.2,
            bloom_strength: 0.1,
            bloom_radius: 1.0,
            bloom_threshold: 0.5,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub params: Params,
    pub uniforms: Uniforms,
    pub simulation: Simulation,
    pub volumetric_mesh: ObjectRef,
    pub volumetric_shadow_mesh: ObjectRef,
    pub teapot: ObjectRef,
    pub key_light: ObjectRef,
    pub point_light: ObjectRef,
    /// `volumetricMaterial.steps`.
    pub steps: SettableValue,
    pub scene_pass: PassNode,
    pub volumetric_pass: PassNode,
    pub blurred_volumetric_pass: Rc<GaussianBlurNode>,
    pub denoise_strength: Uniform,
    pub bloom_pass: Option<BloomNode>,
    pub render_pipeline: RenderPipeline,
    /// The two boxes' materials for the dye that is not being read.
    idle_materials: VolumeMaterials,
    /// The dye the boxes' own materials read.
    shown: usize,
    cpu_noise: ImprovedNoise,
    teapot_min_y: f64,
    prev_teapot_pos: Vector3,
    simulation_time: f64,
    last_time: f64,
    sim_accumulator: f64,
    drag: Option<(Plane, Vector3)>,
}

/// `new THREE.SpotLight( 0xffffff, 1000 )`: a white spot with a shadow, so the
/// smoke receives and shows shadows clearly.
fn key_light(scene: &Scene) -> ObjectRef {
    let key_light = SpotLight::new(Color::from_hex(0xffffff), 1000.0);
    {
        let mut object = key_light.borrow_mut();
        object.position.set(
            -3.0 * (VOLUME_WORLD_SIZE_X / 8.0),
            6.0 * (VOLUME_WORLD_SIZE_Y / 8.0) + VOLUME_WORLD_SIZE_Y / 2.0 + 0.4,
            3.0 * (VOLUME_WORLD_SIZE_Z / 8.0),
        );
        object.cast_shadow = true;
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
        let light = object.light_mut().unwrap();
        light.angle = std::f64::consts::PI / 5.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.intensity = 0.98;
        shadow.map_size.set(1024.0, 1024.0);
        shadow.camera.set_near(1.0);
        let max_volume_size = VOLUME_WORLD_SIZE_X
            .max(VOLUME_WORLD_SIZE_Y)
            .max(VOLUME_WORLD_SIZE_Z);
        shadow.camera.set_far(20.0 * (max_volume_size / 8.0));
        shadow.bias = -0.001;
        shadow.focus = 1.0;
    }
    scene.add(&key_light);
    let target = key_light
        .borrow()
        .light()
        .and_then(|light| light.target.clone())
        .unwrap();
    target.borrow_mut().position.set(1.0, 0.0, 0.0);
    scene.add(&target);
    key_light
}

pub fn init() -> App {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 2.0;
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_transmitted = true;

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(14.0, 5.5, 4.4);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(
        0.0,
        -VOLUME_WORLD_SIZE_Y / 2.0 + 3.6 + VOLUME_WORLD_SIZE_Y / 2.0,
        0.0,
    );
    controls.max_distance = 40.0;
    controls.min_distance = 2.0;
    controls.update(&mut camera, None);

    // Simulation resources

    let uniforms = Uniforms::default();
    let fields = Fields::default();
    let teapot_geometry = Rc::new(teapot_geometry(0.8, 28));
    let teapot_min_y = teapot_geometry.compute_bounding_box().unwrap().min.y;

    // Precompute curl noise on the GPU.
    renderer
        .compute(&compute_curl_noise(&uniforms, &fields))
        .unwrap();
    let vertices = teapot_geometry.position().unwrap().array().to_vec();
    let simulation = Simulation::new(&uniforms, fields, &vertices);

    // Volumetric material - ray marches the simulated 3D texture

    let steps = SettableValue::new(vec![16.0]);
    let [materials, idle_materials] =
        [0, 1].map(|dye| VolumeMaterials::new(&uniforms, &simulation.fields, dye, &steps));

    let volume_box = || {
        Rc::new(box_geometry(
            VOLUME_WORLD_SIZE_X,
            VOLUME_WORLD_SIZE_Y,
            VOLUME_WORLD_SIZE_Z,
            1,
            1,
            1,
        ))
    };
    let volumetric_mesh = Mesh::new(volume_box(), materials.volumetric);
    {
        let mut mesh = volumetric_mesh.borrow_mut();
        mesh.position.y = VOLUME_WORLD_SIZE_Y / 2.0 + 0.4;
        mesh.receive_shadow = true;
        mesh.layers.set(LAYER_VOLUMETRIC_LIGHTING);
    }
    scene.add(&volumetric_mesh);

    let volumetric_shadow_mesh = Mesh::new(volume_box(), materials.shadow);
    {
        let mut mesh = volumetric_shadow_mesh.borrow_mut();
        mesh.position.y = VOLUME_WORLD_SIZE_Y / 2.0 + 0.4;
        mesh.cast_shadow = true;
    }
    scene.add(&volumetric_shadow_mesh);

    // Floor

    let floor_y = -VOLUME_WORLD_SIZE_Y / 2.0 + 0.4 + VOLUME_WORLD_SIZE_Y / 2.0 + 0.4;
    let floor_plane = Mesh::new(
        Rc::new(plane_geometry(80.0, 80.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x111115), 0.8, 0.0),
    );
    {
        let mut floor = floor_plane.borrow_mut();
        floor.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        floor.position.y = floor_y;
        floor.receive_shadow = true;
    }
    scene.add(&floor_plane);

    // Teapot - opaque object inside the smoke

    let mut teapot_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0x000000), 1.0, 1.0);
    teapot_material.emissive_node = Some(teapot_emissive(&uniforms));
    let teapot = Mesh::new(teapot_geometry, teapot_material);
    {
        let mut teapot = teapot.borrow_mut();
        teapot.receive_shadow = true;
        teapot.position.set(0.0, floor_y - teapot_min_y, 0.0);
    }
    scene.add(&teapot);

    let prev_teapot_pos = teapot.borrow().position;
    teapot.update_matrix_world(false);
    uniforms
        .teapot_matrix
        .copy(&teapot.borrow().matrix_world.to_array());
    uniforms.teapot_position.copy(&prev_teapot_pos.to_array());

    let point_light = PointLight::new(Color::from_hex(0xffffff), 1.0, 100.0);
    {
        let mut object = point_light.borrow_mut();
        object.layers.enable(LAYER_VOLUMETRIC_LIGHTING);
        let light = object.light_mut().unwrap();
        light.decay = 2.0;
        light.color_node = Some(point_light_color(&uniforms));
    }
    teapot.add(&point_light);

    let key_light = key_light(&scene);
    uniforms
        .key_light_pos
        .copy(&key_light.borrow().position.to_array());

    // Render pipeline

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());

    let mut volumetric_layer = Layers::new();
    volumetric_layer.disable_all();
    volumetric_layer.enable(LAYER_VOLUMETRIC_LIGHTING);
    let volumetric_pass = pass(scene.clone(), camera.clone());
    volumetric_pass.set_layers(volumetric_layer);
    volumetric_pass.set_resolution_scale(0.5);

    let denoise_strength = object(0.5);
    let blurred_volumetric_pass = Rc::new(gaussian_blur(
        &volumetric_pass.texture(),
        Some(denoise_strength.node.clone()),
        1,
        Default::default(),
    ));

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        params: Params::default(),
        uniforms,
        simulation,
        volumetric_mesh,
        volumetric_shadow_mesh,
        teapot,
        key_light,
        point_light,
        steps,
        scene_pass,
        volumetric_pass,
        blurred_volumetric_pass,
        denoise_strength,
        bloom_pass: None,
        render_pipeline: RenderPipeline::new(),
        idle_materials,
        shown: 0,
        cpu_noise: ImprovedNoise::new(),
        teapot_min_y,
        prev_teapot_pos,
        simulation_time: 0.0,
        last_time: now_ms(),
        sim_accumulator: 0.0,
        drag: None,
    };
    update_post_processing(&mut app);
    app
}

/// `updatePostProcessing()`, which the "Denoise Enabled" and "Bloom Enabled"
/// checkboxes run after changing [`Params`].
pub fn update_post_processing(app: &mut App) {
    let volumetric = if app.params.denoise {
        app.blurred_volumetric_pass.node()
    } else {
        app.volumetric_pass.node()
    };
    let adjusted_rgb = saturation(volumetric.rgb(), app.uniforms.saturation.node.clone());
    let adjusted_volumetric = vec4_join(vec![adjusted_rgb, volumetric.a()]).mul(0.5);

    let scene_pass_color = app
        .scene_pass
        .node()
        .max(&adjusted_volumetric)
        .add(&adjusted_volumetric);

    app.bloom_pass = app.params.bloom.then(|| {
        let node = bloom(scene_pass_color.clone());
        node.threshold.set(vec![app.params.bloom_threshold]);
        node.strength.set(vec![app.params.bloom_strength]);
        node.radius.set(vec![app.params.bloom_radius]);
        node
    });
    app.render_pipeline.output_node = Some(match &app.bloom_pass {
        Some(bloom_pass) => scene_pass_color.add(bloom_pass.node()),
        None => scene_pass_color,
    });
}

// ---------------------------------------------------------------
// DragControls
// ---------------------------------------------------------------

/// The ray through a pointer at `( x, y )`, in pixels from the top left.
fn pointer_ray(app: &App, x: f64, y: f64) -> Raycaster {
    let (width, height) = app.renderer.size();
    let mut raycaster = Raycaster::default();
    raycaster.set_from_camera(
        &Vector2::new(x / width * 2.0 - 1.0, 1.0 - y / height * 2.0),
        &*app.camera.borrow(),
    );
    raycaster
}

/// `DragControls` on the teapot: a pointer that goes down on it holds it by
/// that point, in the plane through it that faces the camera, and
/// `OrbitControls` rest until [`pointer_up`]. Returns whether it was hit.
pub fn pointer_down(app: &mut App, x: f64, y: f64) -> bool {
    app.camera.borrow_mut().update_matrix_world();
    app.teapot.update_matrix_world(true);
    let raycaster = pointer_ray(app, x, y);
    if raycaster.intersect_object(&app.teapot, false).is_empty() {
        return false;
    }
    let position = app.teapot.borrow().position;
    let mut plane = Plane::default();
    plane.set_from_normal_and_coplanar_point(
        &app.camera.borrow().node.get_world_direction(),
        &position,
    );
    let Some(mut offset) = raycaster.ray.intersect_plane(&plane) else {
        return false;
    };
    offset.sub(&position);
    app.drag = Some((plane, offset));
    app.controls.enabled = false;
    true
}

/// The drag, and the page's `drag` listener.
pub fn pointer_move(app: &mut App, x: f64, y: f64) {
    let Some((plane, offset)) = app.drag else {
        return;
    };
    if let Some(mut position) = pointer_ray(app, x, y).ray.intersect_plane(&plane) {
        position.sub(&offset);
        drag_teapot(app, position);
    }
}

pub fn pointer_up(app: &mut App) {
    if app.drag.take().is_some() {
        app.controls.enabled = true;
    }
}

/// Move the teapot, constrained to the volume's box.
pub fn drag_teapot(app: &mut App, position: Vector3) {
    let limit_x = VOLUME_WORLD_SIZE_X / 2.0 - 1.5;
    let limit_z = VOLUME_WORLD_SIZE_Z / 2.0 - 1.5;
    let min_y = 0.8 - app.teapot_min_y;
    app.teapot.borrow_mut().position.set(
        position.x.clamp(-limit_x, limit_x),
        position.y.clamp(min_y, VOLUME_WORLD_SIZE_Y - 1.5),
        position.z.clamp(-limit_z, limit_z),
    );
}

// ---------------------------------------------------------------
// Animation loop
// ---------------------------------------------------------------

fn update_temporal_uniforms(app: &mut App, time: f64) {
    let u = &app.uniforms;
    let noise = |x, y, z| app.cpu_noise.noise(x, y, z);

    u.time.set(time % 1000.0);

    let height_noise = noise(0.0, time * 2.5, 0.0);
    u.flame_height.set(3.5 + height_noise * 0.8);

    let sway_x = noise(time * 3.5, 0.0, 0.0) * 0.4;
    let sway_z = noise(0.0, 0.0, time * 3.5) * 0.4;
    u.sway.copy(&[sway_x, 0.0, sway_z]);

    let slow_noise = noise(0.0, time * 0.8, 0.0);
    let fast_noise = noise(0.0, time * 15.0, 0.0);
    u.flicker.set(slow_noise * 0.12 + fast_noise * 0.06 + 0.82);

    let color_noise = noise(time * 5.0, time * 5.0, 0.0) * 0.08;
    u.color_noise.set(color_noise);

    app.teapot.borrow_mut().set_rotation(0.0, time * 0.25, 0.0);
    app.teapot.update_matrix_world(false);
    u.teapot_matrix
        .copy(&app.teapot.borrow().matrix_world.to_array());
}

/// Give the two boxes the materials that read the dye `dyeTexNode` holds.
fn show_current_dye(app: &mut App) {
    if app.shown == app.simulation.current() {
        return;
    }
    let swap = |mesh: &ObjectRef, idle: &mut MeshBasicNodeMaterial| {
        let mut object = mesh.borrow_mut();
        let material = object.mesh_mut().and_then(|mesh| mesh.material.as_mut());
        std::mem::swap(material.unwrap(), idle);
    };
    swap(&app.volumetric_mesh, &mut app.idle_materials.volumetric);
    swap(&app.volumetric_shadow_mesh, &mut app.idle_materials.shadow);
    app.shown = app.simulation.current();
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    let current_time = now_ms();
    let delta = ((current_time - app.last_time) * 0.001).min(1.0 / 30.0);
    app.last_time = current_time;

    // The teapot's speed and velocity, for the wind.
    let current_pos = app.teapot.borrow().position;
    let mut teapot_vel = Vector3::ZERO;
    let mut speed = 0.0;
    if delta > 0.0 {
        speed = current_pos.distance_to(&app.prev_teapot_pos) / delta;
        teapot_vel
            .sub_vectors(&current_pos, &app.prev_teapot_pos)
            .multiply_scalar(1.0 / delta);
    }
    app.prev_teapot_pos = current_pos;

    app.uniforms.teapot_speed.set(speed);
    app.uniforms.teapot_velocity.copy(&teapot_vel.to_array());
    app.uniforms.teapot_position.copy(&current_pos.to_array());

    if app.params.simulate && app.params.sim_speed > 0.0 {
        let sim_step = 1.0 / 120.0 * app.params.sim_speed;
        app.sim_accumulator =
            (app.sim_accumulator + delta * app.params.sim_speed).min(sim_step * 8.0);

        app.uniforms.dt.set(sim_step);
        app.uniforms
            .turbulence
            .set(app.params.turbulence / app.params.sim_speed.sqrt());
        app.uniforms
            .dissipation
            .set(if app.params.smoke_lifespan >= 100.0 {
                0.0
            } else {
                1.0 / app.params.smoke_lifespan
            });
        app.uniforms.cooling.set(1.0 / app.params.fire_lifespan);

        while app.sim_accumulator >= sim_step {
            app.simulation_time += sim_step;
            update_temporal_uniforms(app, app.simulation_time);
            app.simulation.step(&mut app.renderer);
            app.sim_accumulator -= sim_step;
        }
        show_current_dye(app);
    } else {
        update_temporal_uniforms(app, app.simulation_time);
    }

    // The point light's range follows the fire's size and intensity.
    let u = &app.uniforms;
    let size_factor = ((u.emit_temperature.get() / 8.34)
        * (u.emit_density.get() / 11.02)
        * (u.fire_intensity.get() / 5.63))
        .sqrt();
    let t = (app.simulation_time / 3.0).clamp(0.0, 1.0);
    let fade_in = t * t * (3.0 - 2.0 * t);
    app.point_light.borrow_mut().light_mut().unwrap().distance =
        (40.0 * size_factor.max(0.2) * fade_in).max(0.01);

    u.fire_start_color
        .set_color(Color::from_hex(app.params.fire_start_color));
    u.fire_mid_color
        .set_color(Color::from_hex(app.params.fire_mid_color));
    u.fire_end_color
        .set_color(Color::from_hex(app.params.fire_end_color));
    u.fire_hue.set(app.params.fire_hue.to_radians());

    // `GaussianBlurNode` is not one of the nodes the renderer finds by itself.
    // Drawing it renders the volumetric pass first, which three does after
    // the scene pass; neither reads the other.
    if app.params.denoise {
        app.blurred_volumetric_pass.render(&mut app.renderer);
    }
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_volume_fire.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
