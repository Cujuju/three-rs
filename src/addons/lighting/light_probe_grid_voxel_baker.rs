//! Port of `three.js/examples/jsm/lighting/LightProbeGridVoxelBaker.js` —
//! bakes a [`LightProbeGrid`] by tracing rays through a voxelized scene.
//!
//! The scene's triangles are rasterized on the CPU into a volume of albedo
//! (stored as its square root, with solidity in alpha) and, when something
//! glows, a second one of emitted light. Each [`step`] then runs, for a few
//! horizontal layers of probes, a quad that marches `rays` rays per probe
//! through the volume and a quad that projects what they saw onto L2 spherical
//! harmonics. When the last layer is done the probes inside walls are filled in
//! from their neighbors and the result is packed into the grid's atlas, which
//! the next bounce reads its indirect light from.
//!
//! The four materials are three's four `outputNode` graphs, statement for
//! statement; `tests/nodes_light_probe_grid_voxel_baker_wgsl.rs` holds them to
//! three's WGSL.
//!
//! Divergences that do not reach the image a bake produces:
//!
//! * Three changes the texture two of its nodes sample: the emissive volume,
//!   once it is allocated, and the source of each dilation pass. A texture node
//!   is fixed to its texture here, so the trace material is rebuilt when the
//!   emissive volume appears, and there is one dilation material per direction
//!   of the ping-pong.
//! * An image texture is averaged down to 64 texels a side by a box filter
//!   where three draws it into a 64x64 canvas.
//! * [`SkyMesh`] is not an object of its own in this port's scene graph, so a
//!   bake that should capture one is started with
//!   [`start_bake_with_sky`](LightProbeGridVoxelBaker::start_bake_with_sky).
//!
//! [`step`]: LightProbeGridVoxelBaker::step

use std::collections::HashMap;
use std::rc::Rc;

use crate::addons::objects::SkyMesh;
use crate::cameras::CubeCamera;
use crate::core::{BufferAttribute, BufferGeometry, Group, ObjectRef};
use crate::error::Error;
use crate::extras::data_utils;
use crate::lights::{evaluate_grid_irradiance, LightKind, ATLAS_PADDING};
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::math::{Color, ColorSpace, Matrix4, Vector2, Vector3};
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::{
    abs, block, break_loop, cube_texture_level, dot, float, floor, fract, hash, if_else, if_then,
    int, ivec2, loop_n, max, screen_coordinate, sign, sqrt, step, texture_3d, texture_load,
    to_const, to_temp, to_var, uint, uniform_settable, vec3, vec3_join, vec3s, vec4, vec4_join,
};
use crate::nodes::NodeRef;
use crate::objects::{QuadMesh, Scene};
use crate::renderer::{CubeRenderTarget, RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Data3DTexture, Texture, TextureFilter, TextureType, Wrapping};

use super::LightProbeGrid;

/// Image textures are sampled at this many texels a side.
const IMAGE_SAMPLE_SIZE: usize = 64;
/// How many times lit probes are spread into their unlit neighbors.
const DILATION_PASSES: usize = 12;
const MAX_HALF_FLOAT: f64 = 65504.0;
/// The width of the target the rays are traced into, one texel per ray.
const TRACE_WIDTH: u32 = 512;
/// How many `vec4`s the nine coefficients of a probe are packed into.
const SLOTS: u32 = 7;

/// The options of [`LightProbeGridVoxelBaker::new`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct LightProbeGridVoxelBakerOptions {
    /// `options.voxelSize`: the side of a voxel in world units. `None` is a
    /// 128th of the grid's longest side.
    pub voxel_size: Option<f64>,
    /// `options.rays`: how many rays each probe traces per bounce.
    pub rays: u32,
    /// `options.bounces`: how many indirect bounces follow the direct light.
    pub bounces: u32,
    /// `options.layersPerFrame`: how many layers of probes along Y each
    /// [`step`](LightProbeGridVoxelBaker::step) traces.
    pub layers_per_frame: u32,
    /// `options.seeds`: points in open air. When there are any, only probes
    /// that air connects to one of them are lit.
    pub seeds: Vec<Vector3>,
}

impl Default for LightProbeGridVoxelBakerOptions {
    fn default() -> Self {
        Self {
            voxel_size: None,
            rays: 128,
            bounces: 2,
            layers_per_frame: 8,
            seeds: Vec::new(),
        }
    }
}

/// The options of [`LightProbeGridVoxelBaker::voxelize_scene_with`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct VoxelizeOptions {
    /// `options.minOpacity`: a surface less opaque than this is left out.
    pub min_opacity: f64,
    /// `options.exclude`: meshes to leave out.
    pub exclude: Vec<ObjectRef>,
}

impl Default for VoxelizeOptions {
    fn default() -> Self {
        Self {
            min_opacity: 0.2,
            exclude: Vec::new(),
        }
    }
}

/// One entry of [`LightProbeGridVoxelBaker::voxelize_boxes`].
#[derive(Clone, Copy, Debug)]
pub struct VoxelBox {
    /// `( x, y, z )`: the center of the box.
    pub center: Vector3,
    /// `( w, h, d )`: its size.
    pub size: Vector3,
    /// The albedo.
    pub color: Color,
    /// The emitted light, if any.
    pub emissive: Option<Color>,
}

/// `baker.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BakeState {
    /// No bake was started.
    Idle,
    /// [`LightProbeGridVoxelBaker::step`] has work to do.
    Baking,
    /// The grid holds a finished bake.
    Done,
}

/// `baker.stats`.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct BakeStats {
    /// How many voxels the volume has.
    pub voxels: usize,
    /// How many probes the grid has.
    pub probes: usize,
    /// How many of them are in open air.
    pub valid_probes: usize,
    /// How many triangles were voxelized.
    pub triangles: usize,
}

/// The nodes of `baker._uniforms`.
struct UniformNodes {
    v_min: NodeRef,
    v_dims: NodeRef,
    p_min: NodeRef,
    p_max: NodeRef,
    p_dims: NodeRef,
    p_spacing: NodeRef,
    layer: NodeRef,
    seed: NodeRef,
    bounce: NodeRef,
    has_emissive: NodeRef,
    cast_shadows: NodeRef,
    to_sun: NodeRef,
    sun: NodeRef,
    sky_intensity: NodeRef,
    pack_slot: NodeRef,
    pack_slice_z: NodeRef,
}

/// The values of `baker._uniforms` that change.
struct UniformValues {
    v_min: SettableValue,
    p_min: SettableValue,
    p_max: SettableValue,
    layer: SettableValue,
    seed: SettableValue,
    bounce: SettableValue,
    has_emissive: SettableValue,
    cast_shadows: SettableValue,
    to_sun: SettableValue,
    sun: SettableValue,
    sky_intensity: SettableValue,
    pack_slot: SettableValue,
    pack_slice_z: SettableValue,
}

/// The numbers the graphs are built with, which three's closures read as
/// JavaScript constants.
#[derive(Clone, Copy)]
struct Constants {
    /// The probes along each axis.
    resolution: (u32, u32, u32),
    rays: u32,
    voxel_size: f64,
    /// A ray advances one cell per step, so it leaves the volume within this
    /// many.
    max_steps: u32,
}

/// `class LightProbeGridVoxelBaker`: see the module docs.
///
/// ```js
/// const baker = new LightProbeGridVoxelBaker( probes );
/// baker.voxelizeScene( scene );
/// baker.startBake( renderer, scene );
/// // each frame, until baker.state is 'done'
/// baker.step( renderer );
/// ```
pub struct LightProbeGridVoxelBaker {
    /// `baker.grid`.
    pub grid: LightProbeGrid,
    /// `baker.bounces`: how many indirect bounces follow the direct light.
    pub bounces: u32,
    /// `baker.layersPerFrame`.
    pub layers_per_frame: u32,
    /// `baker.seeds`; see [`LightProbeGridVoxelBakerOptions::seeds`].
    pub seeds: Vec<Vector3>,
    /// `baker.stats`.
    pub stats: BakeStats,
    state: BakeState,
    constants: Constants,
    /// `uniforms.vDims.value`.
    v_dims: [usize; 3],
    /// `uniforms.vMin.value`.
    v_min: Vector3,
    nodes: UniformNodes,
    values: UniformValues,
    voxels: Vec<u8>,
    voxel_texture: Data3DTexture,
    emissive_texture: Option<Data3DTexture>,
    valid_texture: Texture,
    sky_camera: CubeCamera,
    trace_target: RenderTarget,
    sh_a: RenderTarget,
    sh_b: RenderTarget,
    trace: QuadMesh,
    project: QuadMesh,
    /// Reads `sh_a`, for drawing into `sh_b`.
    dilate_a: QuadMesh,
    /// Reads `sh_b`, for drawing into `sh_a`.
    dilate_b: QuadMesh,
    pack: QuadMesh,
    pass: u32,
    layer: u32,
}

/// `createVoxelTexture( data, width, height, depth, type )`, which
/// `Data3DTexture`'s own nearest filters and clamped wrapping already are.
fn create_voxel_texture(
    data: Vec<u8>,
    dims: [usize; 3],
    texture_type: TextureType,
) -> Data3DTexture {
    let format = match texture_type {
        TextureType::HalfFloat => wgpu::TextureFormat::Rgba16Float,
        _ => wgpu::TextureFormat::Rgba8Unorm,
    };
    let [width, height, depth] = dims.map(|side| side as u32);
    Data3DTexture::new(data, width, height, depth, format)
}

/// A `NodeMaterial` with this `outputNode`, drawn with a full-screen quad.
fn quad(name: &'static str, output: NodeRef) -> QuadMesh {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = name;
    material.depth_test = false;
    material.depth_write = false;
    material.fragment_node = Some(output);
    QuadMesh::new(material)
}

impl UniformNodes {
    fn new(
        v_dims: [usize; 3],
        resolution: (u32, u32, u32),
        spacing: Vector3,
    ) -> (Self, UniformValues) {
        let fixed = |x: f64, y: f64, z: f64| uniform_settable(Type::Vec3, vec![x, y, z]).0;
        let vector = |x: f64, y: f64, z: f64| uniform_settable(Type::Vec3, vec![x, y, z]);
        let number = |x: f64| uniform_settable(Type::F32, vec![x]);
        let integer = || uniform_settable(Type::I32, vec![0.0]);

        let (v_min, v_min_value) = vector(0.0, 0.0, 0.0);
        let (p_min, p_min_value) = vector(0.0, 0.0, 0.0);
        let (p_max, p_max_value) = vector(0.0, 0.0, 0.0);
        let (layer, layer_value) = integer();
        let (seed, seed_value) = integer();
        let (bounce, bounce_value) = number(0.0);
        let (has_emissive, has_emissive_value) = number(0.0);
        let (cast_shadows, cast_shadows_value) = number(1.0);
        let (to_sun, to_sun_value) = vector(0.0, 1.0, 0.0);
        let (sun, sun_value) = vector(1.0, 1.0, 1.0);
        let (sky_intensity, sky_intensity_value) = number(1.0);
        let (pack_slot, pack_slot_value) = integer();
        let (pack_slice_z, pack_slice_z_value) = integer();
        let (nx, ny, nz) = resolution;
        (
            Self {
                v_min,
                v_dims: fixed(v_dims[0] as f64, v_dims[1] as f64, v_dims[2] as f64),
                p_min,
                p_max,
                p_dims: fixed(nx.into(), ny.into(), nz.into()),
                p_spacing: fixed(spacing.x, spacing.y, spacing.z),
                layer,
                seed,
                bounce,
                has_emissive,
                cast_shadows,
                to_sun,
                sun,
                sky_intensity,
                pack_slot,
                pack_slice_z,
            },
            UniformValues {
                v_min: v_min_value,
                p_min: p_min_value,
                p_max: p_max_value,
                layer: layer_value,
                seed: seed_value,
                bounce: bounce_value,
                has_emissive: has_emissive_value,
                cast_shadows: cast_shadows_value,
                to_sun: to_sun_value,
                sun: sun_value,
                sky_intensity: sky_intensity_value,
                pack_slot: pack_slot_value,
                pack_slice_z: pack_slice_z_value,
            },
        )
    }

    /// `evaluateBounceIrradiance( pos, normal )`: L2 SH irradiance straight
    /// from the grid's atlas.
    fn evaluate_bounce_irradiance(
        &self,
        atlas: &Data3DTexture,
        pos: &NodeRef,
        normal: &NodeRef,
    ) -> NodeRef {
        let range = self.p_max.sub(self.p_min.clone());
        let sample_pos = pos.add(
            normal
                .mul(self.p_spacing.clone())
                .mul(0.5)
                .mul(step(1.5, self.p_dims.clone())),
        );
        let half_texel = vec3s(0.5).div(self.p_dims.clone());
        let uvw = to_const(
            None,
            sample_pos
                .sub(self.p_min.clone())
                .div(range)
                .clamp(half_texel.clone(), half_texel.one_minus()),
        );
        evaluate_grid_irradiance(
            &texture_3d(atlas, float(0.0)),
            uvw,
            self.p_dims.clone(),
            normal.clone(),
        )
    }

    /// `rayDir( probeId, rayIdx )`: a Fibonacci-sphere direction, rotated per
    /// probe and pass.
    fn ray_dir(&self, constants: &Constants, probe_id: &NodeRef, ray_idx: &NodeRef) -> NodeRef {
        let seed = self.seed.to_uint();
        let h1 = hash(probe_id.to_uint().mul(uint(7)).add(seed.mul(uint(7919))));
        let h2 = hash(
            probe_id
                .to_uint()
                .mul(uint(13))
                .add(seed.mul(uint(104_729)))
                .add(uint(3)),
        );
        let z = float(1.0).sub(ray_idx.mul(2.0).add(1.0).div(f64::from(constants.rays)));
        let r = sqrt(z.mul(z.clone()).one_minus().max(0.0));
        let turn = std::f64::consts::PI * 2.0;
        let phi = fract(ray_idx.mul(0.618_033_988_7).add(h1)).mul(turn);
        let p = vec3_join(vec![r.mul(phi.cos()), r.mul(phi.sin()), z]);
        let rot = h2.mul(turn);
        let c = rot.cos();
        let s = rot.sin();
        vec3_join(vec![
            p.x(),
            p.y().mul(c.clone()).sub(p.z().mul(s.clone())),
            p.y().mul(s).add(p.z().mul(c)),
        ])
    }

    /// `sampleVoxel( cell )` / `sampleEmissive( cell )`.
    fn sample_cell(&self, volume: &Data3DTexture, cell: &NodeRef) -> NodeRef {
        texture_3d(volume, float(0.0)).sample(cell.add(0.5).div(self.v_dims.clone()))
    }

    /// `marchVoxels( origin, dir, onHit, onStep )`: steps a ray through the
    /// volume, one cell at a time, until it reaches a solid voxel or leaves.
    /// `on_hit( vox )` runs at the solid voxel and `on_step( mask, tMax,
    /// stepSign )` before each step, with `mask` selecting the axis being
    /// crossed. Returns the statements and the last cell.
    fn march_voxels(
        &self,
        constants: &Constants,
        voxels: &Data3DTexture,
        origin: &NodeRef,
        dir: &NodeRef,
        on_hit: impl FnOnce(&NodeRef) -> Vec<NodeRef>,
        on_step: impl FnOnce(&NodeRef, &NodeRef, &NodeRef) -> Vec<NodeRef>,
    ) -> (Vec<NodeRef>, NodeRef) {
        let p = to_var(
            None,
            origin.sub(self.v_min.clone()).div(constants.voxel_size),
        );
        let cell = to_var(None, floor(p.clone()));
        let nonzero = |component: NodeRef| {
            abs(&component)
                .less_than(1e-6)
                .select(float(1e-6), component)
        };
        let sd = to_const(
            None,
            vec3_join(vec![nonzero(dir.x()), nonzero(dir.y()), nonzero(dir.z())]),
        );
        let step_sign = to_const(None, sign(sd.clone()));
        let t_delta = to_const(None, abs(float(1.0).div(sd.clone())));
        let t_max = to_var(
            None,
            cell.add(max(step_sign.clone(), 0.0))
                .sub(p.clone())
                .div(sd.clone()),
        );

        let march = loop_n("i", int(i64::from(constants.max_steps)), |_| {
            let dims = &self.v_dims;
            let outside = cell
                .x()
                .less_than(0.0)
                .or(cell.y().less_than(0.0))
                .or(cell.z().less_than(0.0))
                .or(cell.x().greater_than_equal(dims.x()))
                .or(cell.y().greater_than_equal(dims.y()))
                .or(cell.z().greater_than_equal(dims.z()));
            let vox = to_const(None, self.sample_cell(voxels, &cell));
            let mut hit = on_hit(&vox);
            hit.push(break_loop());

            let mx = t_max
                .x()
                .less_than(t_max.y())
                .and(t_max.x().less_than(t_max.z()));
            let my = mx.not().and(t_max.y().less_than(t_max.z()));
            let mask = to_const(
                None,
                vec3_join(vec![
                    mx.select(float(1.0), float(0.0)),
                    my.select(float(1.0), float(0.0)),
                    mx.or(my).select(float(0.0), float(1.0)),
                ]),
            );
            let mut body = vec![
                if_then(outside, vec![break_loop()]),
                vox.clone(),
                if_then(vox.a().greater_than(0.5), hit),
                mask.clone(),
            ];
            body.extend(on_step(&mask, &t_max, &step_sign));
            body.push(cell.add_assign(step_sign.mul(mask.clone())));
            body.push(t_max.add_assign(t_delta.mul(mask)));
            body
        });
        (
            vec![p, cell.clone(), sd, step_sign, t_delta, t_max, march],
            cell,
        )
    }

    /// `traceSun( origin, dir )`: the shadow ray toward the sun.
    fn trace_sun(
        &self,
        constants: &Constants,
        voxels: &Data3DTexture,
        origin: &NodeRef,
        dir: &NodeRef,
    ) -> NodeRef {
        let vis = to_var(None, float(1.0));
        let (march, _) = self.march_voxels(
            constants,
            voxels,
            origin,
            dir,
            |_| vec![vis.assign(0.0)],
            |_, _, _| Vec::new(),
        );
        block(
            vec![
                vis.clone(),
                if_then(self.cast_shadows.greater_than(0.5), march),
            ],
            vis,
        )
    }

    /// `traceRay( origin, dir )`: the primary ray from a probe.
    fn trace_ray(
        &self,
        constants: &Constants,
        textures: &TraceTextures,
        origin: &NodeRef,
        dir: &NodeRef,
    ) -> NodeRef {
        let voxels = &textures.voxels;
        let t_hit = to_var(None, float(0.0));
        let step_normal = to_var(None, vec3(0.0, 1.0, 0.0));
        let hit = to_var(None, int(0));
        let hit_albedo = to_var(None, vec3s(0.0));
        let (march, cell) = self.march_voxels(
            constants,
            voxels,
            origin,
            dir,
            |vox| vec![hit.assign(int(1)), hit_albedo.assign(vox.rgb())],
            |mask, t_max, step_sign| {
                vec![
                    t_hit.assign(dot(t_max.clone(), mask.clone()).mul(constants.voxel_size)),
                    step_normal.assign(step_sign.mul(mask.clone()).negate()),
                ]
            },
        );

        let radiance = to_var(None, vec3s(0.0));

        // Estimate the smooth surface normal from the occupancy gradient of
        // the six neighbors, falling back to the face the ray crossed.
        let occupancy = |cell: NodeRef| self.sample_cell(voxels, &cell).a();
        let gradient =
            |axis: NodeRef| occupancy(cell.sub(axis.clone())).sub(occupancy(cell.add(axis)));
        let grad = to_const(
            None,
            vec3_join(vec![
                gradient(vec3(1.0, 0.0, 0.0)),
                gradient(vec3(0.0, 1.0, 0.0)),
                gradient(vec3(0.0, 0.0, 1.0)),
            ]),
        );
        let use_grad = grad
            .length()
            .greater_than(0.5)
            .and(dot(grad.clone(), step_normal.clone()).greater_than(0.0));
        let hit_normal = to_const(None, use_grad.select(grad.normalize(), step_normal.clone()));
        let hit_pos = to_const(None, origin.add(dir.mul(t_hit.clone())));
        let shadow_start = to_const(
            None,
            hit_pos.add(hit_normal.mul(constants.voxel_size * 0.75)),
        );
        let ndl = to_const(None, dot(hit_normal.clone(), self.to_sun.clone()).max(0.0));
        let sun_vis = ndl.greater_than(0.0).select(
            self.trace_sun(constants, voxels, &shadow_start, &self.to_sun),
            float(0.0),
        );
        let direct = self.sun.mul(ndl.clone()).mul(sun_vis);
        let indirect = self.bounce.greater_than(0.5).select(
            self.evaluate_bounce_irradiance(&textures.atlas, &hit_pos, &hit_normal),
            vec3s(0.0),
        );
        let emitted = to_var(None, vec3s(0.0));
        let lit = vec![
            grad,
            hit_normal,
            hit_pos,
            shadow_start,
            ndl,
            emitted.clone(),
            if_then(
                self.has_emissive.greater_than(0.5),
                vec![emitted.assign(self.sample_cell(&textures.emissive, &cell).rgb())],
            ),
            radiance.assign(
                emitted.add(
                    hit_albedo
                        .mul(hit_albedo.clone())
                        .mul(1.0 / std::f64::consts::PI)
                        .mul(direct.add(indirect)),
                ),
            ),
        ];
        let escaped = vec![radiance.assign(
            cube_texture_level(&textures.sky, dir.clone(), float(0.0))
                .rgb()
                .mul(self.sky_intensity.clone()),
        )];

        let mut statements = vec![dir.clone(), t_hit, step_normal, hit.clone(), hit_albedo];
        statements.extend(march);
        statements.push(radiance.clone());
        statements.push(if_else(hit.equal(int(1)), lit, escaped));
        block(statements, radiance)
    }
}

/// What the trace material samples.
struct TraceTextures {
    voxels: Data3DTexture,
    emissive: Data3DTexture,
    atlas: Data3DTexture,
    valid: Texture,
    sky: crate::textures::CubeTexture,
}

/// Pass 1: the radiance along each ray of one Y layer of probes.
fn trace_output(u: &UniformNodes, constants: &Constants, textures: &TraceTextures) -> NodeRef {
    let (px, _, pz) = constants.resolution;
    let (px, pz) = (i64::from(px), i64::from(pz));
    let rays = i64::from(constants.rays);
    let probes_per_layer = px * pz;

    let coordinate = screen_coordinate();
    let idx = to_const(
        None,
        coordinate
            .y()
            .to(Type::I32)
            .mul(int(i64::from(TRACE_WIDTH)))
            .add(coordinate.x().to(Type::I32)),
    );
    let local_probe = to_const(None, idx.div(int(rays)));
    let ray_idx = to_const(None, idx.sub(local_probe.mul(int(rays))));
    let iz = to_const(None, local_probe.div(int(px)));
    let ix = to_const(None, local_probe.sub(iz.mul(int(px))));
    let global_probe = u.layer.mul(int(probes_per_layer)).add(local_probe.clone());
    let origin = u.p_min.add(
        vec3_join(vec![ix.to_float(), u.layer.to_float(), iz.to_float()])
            .add(0.5)
            .mul(u.p_spacing.clone()),
    );

    let rad = to_var(None, vec3s(0.0));
    let valid = texture_load(
        &textures.valid,
        ivec2(ix.clone(), u.layer.mul(int(pz)).add(iz.clone())),
    )
    .x();
    let dir = to_var(
        None,
        u.ray_dir(
            constants,
            &to_temp(global_probe.to_float()),
            &to_temp(ray_idx.to_float()),
        ),
    );
    let traced = rad.assign(u.trace_ray(constants, textures, &origin, &dir));
    block(
        vec![
            idx,
            local_probe.clone(),
            ray_idx,
            iz,
            ix,
            rad.clone(),
            if_then(
                local_probe.less_than(int(probes_per_layer)),
                vec![if_then(valid.greater_than(0.5), vec![traced])],
            ),
        ],
        vec4_join(vec![rad, float(1.0)]),
    )
}

/// Pass 2: projects one Y layer of traced rays onto packed L2 SH.
fn project_output(
    u: &UniformNodes,
    constants: &Constants,
    valid_texture: &Texture,
    trace_texture: &Texture,
) -> NodeRef {
    let (px, _, pz) = constants.resolution;
    let (px, pz) = (i64::from(px), i64::from(pz));
    let rays = f64::from(constants.rays);
    let width = f64::from(TRACE_WIDTH);

    let coordinate = screen_coordinate();
    let sx = to_const(None, coordinate.x().to(Type::I32));
    let sy = to_const(None, coordinate.y().to(Type::I32));
    let slot = to_const(None, sx.div(int(px)));
    let ix = to_const(None, sx.sub(slot.mul(int(px))));
    let iz = to_const(None, sy.sub(u.layer.mul(int(pz))));
    let valid = to_const(
        None,
        texture_load(valid_texture, ivec2(ix.clone(), sy.clone())).x(),
    );
    let result = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));

    let local_probe = to_const(None, iz.mul(int(px)).add(ix.clone()).to_float());
    let global_probe = to_const(
        None,
        u.layer
            .mul(int(px * pz))
            .to_float()
            .add(local_probe.clone()),
    );
    let accum = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let rays_loop = loop_n("i", int(i64::from(constants.rays)), |i| {
        let r = to_temp(i.to_float());
        let flat = local_probe.mul(rays).add(r.clone());
        let ty = floor(flat.div(width));
        let tx = flat.sub(ty.mul(width));
        let rad = to_const(
            None,
            texture_load(trace_texture, ivec2(tx.to(Type::I32), ty.to(Type::I32))).rgb(),
        );
        let d = to_const(None, u.ray_dir(constants, &global_probe, &r));
        let (dx, dy, dz) = (d.x(), d.y(), d.z());

        let add = |parts: Vec<NodeRef>| vec![accum.add_assign(vec4_join(parts))];
        let l1 = |component: &NodeRef| component.mul(0.488603);
        let l2 = |a: &NodeRef, b: &NodeRef| a.mul(b.clone()).mul(1.092548);
        let b6 = || dz.mul(dz.clone()).mul(3.0).sub(1.0).mul(0.315392);
        let slots = [
            add(vec![rad.mul(0.282095), rad.x().mul(l1(&dy))]),
            add(vec![rad.swizzle("yz").mul(l1(&dy)), rad.xy().mul(l1(&dz))]),
            add(vec![rad.z().mul(l1(&dz)), rad.mul(l1(&dx))]),
            add(vec![rad.mul(l2(&dx, &dy)), rad.x().mul(l2(&dy, &dz))]),
            add(vec![
                rad.swizzle("yz").mul(l2(&dy, &dz)),
                rad.xy().mul(b6()),
            ]),
            add(vec![rad.z().mul(b6()), rad.mul(l2(&dx, &dz))]),
        ];
        let b8 = dx.mul(dx.clone()).sub(dy.mul(dy.clone())).mul(0.546274);
        // If( slot == 0 ).ElseIf( slot == 1 ) … .Else( slot 6 )
        let last = add(vec![rad.mul(b8), float(0.0)]);
        let chain = slots
            .into_iter()
            .enumerate()
            .rev()
            .fold(last, |other, (index, body)| {
                vec![if_else(slot.equal(int(index as i64)), body, other)]
            });
        let mut body = vec![rad.clone(), d.clone()];
        body.extend(chain);
        body
    });

    let lit = vec![
        local_probe,
        global_probe,
        accum.clone(),
        rays_loop,
        result.assign(accum.mul(4.0 * std::f64::consts::PI / rays)),
        if_then(slot.equal(int(6)), vec![result.w().assign(1.0)]),
    ];
    block(
        vec![
            sx,
            sy,
            slot.clone(),
            ix,
            iz,
            valid.clone(),
            result.clone(),
            if_then(valid.greater_than(0.5), lit),
        ],
        result,
    )
}

/// Pass 3: fills the probes that are not lit from the neighbors that are.
fn dilate_output(resolution: (u32, u32, u32), source: &Texture) -> NodeRef {
    let (px, py, pz) = resolution;
    let (px, py, pz) = (i64::from(px), i64::from(py), i64::from(pz));
    let load = |x: NodeRef, y: NodeRef| texture_load(source, ivec2(x, y));

    let coordinate = screen_coordinate();
    let sx = to_const(None, coordinate.x().to(Type::I32));
    let sy = to_const(None, coordinate.y().to(Type::I32));
    let slot = to_const(None, sx.div(int(px)));
    let ix = to_const(None, sx.sub(slot.mul(int(px))));
    let iy = to_const(None, sy.div(int(pz)));
    let iz = to_const(None, sy.sub(iy.mul(int(pz))));
    let self_val = to_const(None, load(sx.clone(), sy.clone()));
    let self_valid = to_const(None, load(ix.add(int(6 * px)), sy.clone()).w());
    let out = to_var(None, self_val.clone());

    let acc = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let w_sum = to_var(None, float(0.0));
    let neighbor = |i: &NodeRef, j: &NodeRef, k: &NodeRef| {
        let dx = to_const(None, i.sub(int(1)));
        let dy = to_const(None, j.sub(int(1)));
        let dz = to_const(None, k.sub(int(1)));
        let nx = to_const(None, ix.add(dx.clone()));
        let ny = to_const(None, iy.add(dy.clone()));
        let nz = to_const(None, iz.add(dz.clone()));
        let in_bounds = nx
            .greater_than_equal(int(0))
            .and(nx.less_than(int(px)))
            .and(ny.greater_than_equal(int(0)))
            .and(ny.less_than(int(py)))
            .and(nz.greater_than_equal(int(0)))
            .and(nz.less_than(int(pz)));

        let nsy = to_const(None, ny.mul(int(pz)).add(nz.clone()));
        let n_valid = load(nx.add(int(6 * px)), nsy.clone()).w();
        let dist = abs(dx.to_float())
            .add(abs(dy.to_float()))
            .add(abs(dz.to_float()));
        let w = float(1.0).div(max(dist, 1.0));
        let n_val = load(slot.mul(int(px)).add(nx.clone()), nsy.clone());
        vec![
            dx,
            dy,
            dz,
            nx,
            ny,
            nz,
            if_then(
                in_bounds,
                vec![
                    nsy,
                    if_then(
                        n_valid.greater_than(0.5),
                        vec![acc.add_assign(n_val.mul(w.clone())), w_sum.add_assign(w)],
                    ),
                ],
            ),
        ]
    };
    let neighbors = loop_n("i", int(3), |i| {
        vec![loop_n("j", int(3), |j| {
            vec![loop_n("k", int(3), |k| neighbor(i, j, k))]
        })]
    });
    let fill = vec![
        acc.clone(),
        w_sum.clone(),
        neighbors,
        if_else(
            w_sum.greater_than(0.0),
            vec![
                out.assign(acc.div(w_sum.clone())),
                if_then(slot.equal(int(6)), vec![out.w().assign(1.0)]),
            ],
            vec![out.assign(vec4(0.0, 0.0, 0.0, 0.0))],
        ),
    ];
    block(
        vec![
            sx,
            sy,
            slot.clone(),
            ix.clone(),
            iy.clone(),
            iz.clone(),
            self_val,
            self_valid.clone(),
            out.clone(),
            if_then(self_valid.less_than(0.5), fill),
        ],
        out,
    )
}

/// Pass 4: packs the dilated SH into one slice of the grid's atlas.
fn pack_output(u: &UniformNodes, resolution: (u32, u32, u32), source: &Texture) -> NodeRef {
    let (px, _, pz) = resolution;
    let coordinate = screen_coordinate();
    let ix = to_const(None, coordinate.x().to(Type::I32));
    let iy = to_const(None, coordinate.y().to(Type::I32));
    let sx = u.pack_slot.mul(int(px.into())).add(ix.clone());
    let sy = iy.mul(int(pz.into())).add(u.pack_slice_z.clone());
    let val = texture_load(source, ivec2(sx, sy));
    block(
        vec![ix, iy],
        u.pack_slot
            .equal(int(6))
            .select(vec4_join(vec![val.xyz(), float(0.0)]), val),
    )
}

impl LightProbeGridVoxelBaker {
    /// `new LightProbeGridVoxelBaker( grid, options )`.
    ///
    /// # Errors
    ///
    /// If a render target the bake needs is larger than a render target can
    /// be.
    pub fn new(
        grid: &LightProbeGrid,
        options: LightProbeGridVoxelBakerOptions,
    ) -> Result<Self, Error> {
        grid.update_bounding_box();
        let size = grid.size();
        let resolution = grid.resolution();
        let (px, py, pz) = resolution;
        let voxel_size = options
            .voxel_size
            .unwrap_or_else(|| size.x.max(size.y).max(size.z) / 128.0);
        let spacing = Vector3::new(
            size.x / f64::from(px),
            size.y / f64::from(py),
            size.z / f64::from(pz),
        );

        // The volume covers the probes plus one voxel of margin on all sides.
        let v_dims = [size.x, size.y, size.z].map(|side| (side / voxel_size).ceil() as usize + 2);
        let voxel_count: usize = v_dims.iter().product();
        let total_probes = (px * py * pz) as usize;
        let constants = Constants {
            resolution,
            rays: options.rays,
            voxel_size,
            max_steps: v_dims.iter().sum::<usize>() as u32,
        };

        let voxels = vec![0; voxel_count * 4];
        let voxel_texture = create_voxel_texture(voxels.clone(), v_dims, TextureType::UnsignedByte);
        // Open-air probe mask, read by the trace and project passes.
        let valid_texture = Texture::data_rgba8(px, py * pz, vec![0; total_probes * 4]);

        let (nodes, values) = UniformNodes::new(v_dims, resolution, spacing);

        // The 64x64 cubemap the sky or the background is captured into.
        let sky_target = CubeRenderTarget::new(64, TextureType::HalfFloat)?;
        let sky_camera = CubeCamera::new(1.0, 1_000_000.0, sky_target);

        let target = |width: u32, height: u32| {
            RenderTarget::new_with_options(
                width,
                height,
                RenderTargetOptions {
                    texture_type: TextureType::HalfFloat,
                    samples: 0,
                    depth_buffer: false,
                    min_filter: TextureFilter::Nearest,
                    mag_filter: TextureFilter::Nearest,
                },
            )
        };
        let trace_height = (px * pz * options.rays).div_ceil(TRACE_WIDTH).max(1);
        let trace_target = target(TRACE_WIDTH, trace_height)?;
        // Ping-pong atlases holding every probe as seven RGBA slots; the w of
        // slot 6 says whether the probe is lit.
        let sh_a = target(SLOTS * px, py * pz)?;
        let sh_b = target(SLOTS * px, py * pz)?;

        let project = quad(
            "LightProbeGridVoxelBaker / ProjectL2SH",
            project_output(&nodes, &constants, &valid_texture, &trace_target.texture()),
        );
        let dilate = |source: &RenderTarget| {
            quad(
                "LightProbeGridVoxelBaker / Dilate",
                dilate_output(resolution, &source.texture()),
            )
        };
        let dilate_a = dilate(&sh_a);
        let dilate_b = dilate(&sh_b);
        let pack = quad(
            "LightProbeGridVoxelBaker / PackGrid",
            pack_output(&nodes, resolution, &sh_a.texture()),
        );
        // A placeholder emissive volume; the full-size one is only allocated
        // when something emits.
        let placeholder = create_voxel_texture(vec![0; 8], [1, 1, 1], TextureType::HalfFloat);
        let trace = trace_quad(
            &nodes,
            &constants,
            TraceTextures {
                voxels: voxel_texture.clone(),
                emissive: placeholder,
                atlas: grid.texture(),
                valid: valid_texture.clone(),
                sky: sky_camera.render_target.texture.clone(),
            },
        );

        let mut baker = Self {
            grid: grid.clone(),
            bounces: options.bounces,
            layers_per_frame: options.layers_per_frame,
            seeds: options.seeds,
            stats: BakeStats {
                voxels: voxel_count,
                probes: total_probes,
                valid_probes: 0,
                triangles: 0,
            },
            state: BakeState::Idle,
            constants,
            v_dims,
            v_min: Vector3::default(),
            nodes,
            values,
            voxels,
            voxel_texture,
            emissive_texture: None,
            valid_texture,
            sky_camera,
            trace_target,
            sh_a,
            sh_b,
            trace,
            project,
            dilate_a,
            dilate_b,
            pack,
            pass: 0,
            layer: 0,
        };
        baker.update_bounds();
        Ok(baker)
    }

    /// The trace, project, dilate and pack materials, for the WGSL tests.
    #[doc(hidden)]
    pub fn materials(&self) -> [&MeshBasicNodeMaterial; 4] {
        [&self.trace, &self.project, &self.dilate_a, &self.pack].map(|quad| &quad.material)
    }

    /// `baker.state`.
    pub fn state(&self) -> BakeState {
        self.state
    }

    /// `baker.voxelSize`.
    pub fn voxel_size(&self) -> f64 {
        self.constants.voxel_size
    }

    /// `baker.rays`.
    pub fn rays(&self) -> u32 {
        self.constants.rays
    }

    /// `baker.progress`: how much of the bake is done, in `[ 0, 1 ]`.
    pub fn progress(&self) -> f64 {
        match self.state {
            BakeState::Idle => 0.0,
            BakeState::Done => 1.0,
            BakeState::Baking => {
                let layers = f64::from(self.grid.resolution().1);
                let passes = f64::from(self.bounces) + 1.0;
                let done = f64::from(self.pass) * layers + f64::from(self.layer);
                (done / (passes * layers)).min(1.0)
            }
        }
    }

    /// `updateBounds()`: call it after moving the grid.
    pub fn update_bounds(&mut self) {
        self.grid.update_bounding_box();
        let bounding_box = self.grid.bounding_box();
        let (min, max) = (bounding_box.min, bounding_box.max);
        let margin = self.constants.voxel_size;
        self.v_min = Vector3::new(min.x - margin, min.y - margin, min.z - margin);
        let set = |value: &SettableValue, v: &Vector3| value.set(vec![v.x, v.y, v.z]);
        set(&self.values.p_min, &min);
        set(&self.values.p_max, &max);
        set(&self.values.v_min, &self.v_min);
    }

    /// `voxelizeScene( root )`: fills the volume with the meshes under `root`.
    pub fn voxelize_scene(&mut self, root: &ObjectRef) {
        self.voxelize_scene_with(root, &VoxelizeOptions::default());
    }

    /// `voxelizeScene( root, options )`.
    pub fn voxelize_scene_with(&mut self, root: &ObjectRef, options: &VoxelizeOptions) {
        self.update_bounds();
        root.update_matrix_world(true);

        let mut rasterizer = Rasterizer::new(
            self.v_dims,
            self.v_min,
            self.constants.voxel_size,
            options.min_opacity,
        );
        root.traverse_visible(&mut |object| {
            if options
                .exclude
                .iter()
                .any(|other| ObjectRef::ptr_eq(other, object))
            {
                return;
            }
            let object = object.borrow();
            // `object.isSkyMesh`
            if !object.is_mesh() || object.object_type == SkyMesh::OBJECT_TYPE {
                return;
            }
            let Some(geometry) = object.geometry() else {
                return;
            };
            let materials: &[MeshBasicNodeMaterial] = match object.mesh() {
                Some(mesh) if !mesh.materials.is_empty() => &mesh.materials,
                _ => &[],
            };
            let source = MeshSource {
                geometry,
                material: object.material(),
                materials,
            };
            match object.instance_matrix() {
                Some(instances) if object.is_instanced_mesh() => {
                    let array = instances.array();
                    for i in 0..object.instance_count() as usize {
                        let mut matrix = Matrix4::identity();
                        for (element, value) in
                            matrix.elements.iter_mut().zip(&array[i * 16..i * 16 + 16])
                        {
                            *element = f64::from(*value);
                        }
                        matrix.premultiply(&object.matrix_world);
                        rasterizer.process_mesh(&source, &matrix);
                    }
                }
                _ => rasterizer.process_mesh(&source, &object.matrix_world),
            }
        });

        // Albedo is stored as its square root, for precision in the darks.
        let root = |sum: u32, count: u32| {
            js_round((f64::from(sum) / (f64::from(count) * 255.0)).sqrt() * 255.0).min(255.0) as u8
        };
        for (i, voxel) in self.voxels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let count = rasterizer.counts[i];
            let [r, g, b] = rasterizer.albedo[i];
            voxel.copy_from_slice(&match count {
                0 => [0; 4],
                _ => [root(r, count), root(g, count), root(b, count), 255],
            });
        }

        let mut has_emissive = false;
        if let Some(sums) = &rasterizer.emissive {
            let mut emissive = vec![[0u16; 4]; self.stats.voxels];
            for ((texel, sum), &count) in emissive.iter_mut().zip(sums).zip(&rasterizer.counts) {
                if count > 0 && sum.iter().any(|&s| s > 0.0) {
                    let inverse = 1.0 / f64::from(count);
                    for (half, &s) in texel.iter_mut().zip(sum) {
                        *half = to_half_float(f64::from(s) * inverse);
                    }
                    has_emissive = true;
                }
            }
            self.upload_emissive(&emissive);
        }
        self.stats.triangles = rasterizer.triangles;
        self.voxels_changed(has_emissive);
    }

    /// `voxelizeBoxes( boxes )`: fills the volume with axis-aligned boxes
    /// instead of a scene's triangles.
    pub fn voxelize_boxes(&mut self, boxes: &[VoxelBox]) {
        self.update_bounds();
        self.voxels.fill(0);
        let has_emissive = boxes
            .iter()
            .any(|b| b.emissive.as_ref().is_some_and(has_color));
        let mut emissive = has_emissive.then(|| vec![[0u16; 4]; self.stats.voxels]);

        let [vx, vy, _] = self.v_dims;
        for b in boxes {
            let albedo = [b.color.r, b.color.g, b.color.b]
                .map(|c| js_round(c.max(0.0).sqrt() * 255.0).clamp(0.0, 255.0) as u8);
            let glow = b
                .emissive
                .map_or([0; 3], |e| [e.r, e.g, e.b].map(to_half_float));
            let range = |center: f64, size: f64, lo: f64, count: usize| {
                let cell = |x: f64| ((x - lo) / self.constants.voxel_size).floor();
                let first = cell(center - size / 2.0).max(0.0) as i64;
                let last = cell(center + size / 2.0).min(count as f64 - 1.0) as i64;
                (first..=last).map(|i| i as usize)
            };
            for iz in range(b.center.z, b.size.z, self.v_min.z, self.v_dims[2]) {
                for iy in range(b.center.y, b.size.y, self.v_min.y, vy) {
                    for ix in range(b.center.x, b.size.x, self.v_min.x, vx) {
                        let index = (iz * vy + iy) * vx + ix;
                        self.voxels[index * 4..index * 4 + 4]
                            .copy_from_slice(&[albedo[0], albedo[1], albedo[2], 255]);
                        if let Some(emissive) = &mut emissive {
                            emissive[index] = [glow[0], glow[1], glow[2], 0];
                        }
                    }
                }
            }
        }
        if let Some(emissive) = &emissive {
            self.upload_emissive(emissive);
        }
        self.stats.triangles = 0;
        self.voxels_changed(has_emissive);
    }

    /// `_ensureEmissiveTexture()`, and the upload.
    fn upload_emissive(&mut self, texels: &[[u16; 4]]) {
        let data: Vec<u8> = texels
            .iter()
            .flatten()
            .flat_map(|half| half.to_le_bytes())
            .collect();
        match &self.emissive_texture {
            Some(texture) => texture.set_data(data),
            None => {
                let texture = create_voxel_texture(data, self.v_dims, TextureType::HalfFloat);
                self.emissive_texture = Some(texture.clone());
                self.trace = trace_quad(
                    &self.nodes,
                    &self.constants,
                    TraceTextures {
                        voxels: self.voxel_texture.clone(),
                        emissive: texture,
                        atlas: self.grid.texture(),
                        valid: self.valid_texture.clone(),
                        sky: self.sky_camera.render_target.texture.clone(),
                    },
                );
            }
        }
    }

    /// The tail both voxelizers share.
    fn voxels_changed(&mut self, has_emissive: bool) {
        self.values
            .has_emissive
            .set(vec![f64::from(u8::from(has_emissive))]);
        self.update_probe_validity();
        self.voxel_texture.set_data(self.voxels.clone());
    }

    /// `updateProbeValidity()`: finds the probes in open air, which are the
    /// ones that are traced. Call it after changing [`seeds`](Self::seeds).
    pub fn update_probe_validity(&mut self) {
        let [vx, vy, vz] = self.v_dims;
        let voxel_size = self.constants.voxel_size;
        let air_mask = (!self.seeds.is_empty()).then(|| {
            flood_fill_air(
                &self.voxels,
                self.v_dims,
                &self.v_min,
                voxel_size,
                &self.seeds,
            )
        });

        let (px, py, pz) = self.grid.resolution();
        let min = self.grid.bounding_box().min;
        let size = self.grid.size();
        let cells = |min: f64, size: f64, probes: u32, lo: f64, count: usize| -> Vec<usize> {
            let spacing = size / f64::from(probes);
            (0..probes)
                .map(|i| {
                    let world = min + (f64::from(i) + 0.5) * spacing;
                    voxel_index(world, lo, voxel_size, count)
                })
                .collect()
        };
        let xs = cells(min.x, size.x, px, self.v_min.x, vx);
        let ys = cells(min.y, size.y, py, self.v_min.y, vy);
        let zs = cells(min.z, size.z, pz, self.v_min.z, vz);

        let mut valid = Vec::with_capacity(self.stats.probes * 4);
        self.stats.valid_probes = 0;
        for iy in &ys {
            for iz in &zs {
                for ix in &xs {
                    let index = (iz * vy + iy) * vx + ix;
                    let is_valid = match &air_mask {
                        Some(mask) => mask[index],
                        None => self.voxels[index * 4 + 3] == 0,
                    };
                    self.stats.valid_probes += usize::from(is_valid);
                    let v = if is_valid { 255 } else { 0 };
                    valid.extend_from_slice(&[v, v, v, 255]);
                }
            }
        }
        self.valid_texture.set_data(valid);
    }

    /// `startBake( renderer, scene )`: reads the scene's sun and captures its
    /// background, then lets [`step`](Self::step) begin.
    ///
    /// The sun is the first visible directional light.
    pub fn start_bake(&mut self, renderer: &mut Renderer, scene: &Scene) {
        self.start(renderer, scene, None);
    }

    /// `startBake( renderer, scene )` for a scene with a `SkyMesh` in it: the
    /// sky is what is captured, without its sun disc, rather than the
    /// background.
    pub fn start_bake_with_sky(&mut self, renderer: &mut Renderer, scene: &Scene, sky: &SkyMesh) {
        self.start(renderer, scene, Some(sky));
    }

    fn start(&mut self, renderer: &mut Renderer, scene: &Scene, sky: Option<&SkyMesh>) {
        self.update_bounds();

        let mut sun: Option<ObjectRef> = None;
        scene.node.traverse_visible(&mut |object| {
            if sun.is_none()
                && object
                    .borrow()
                    .light()
                    .is_some_and(|light| light.kind == LightKind::Directional)
            {
                sun = Some(object.clone());
            }
        });
        let values = &self.values;
        match sun {
            Some(sun) => {
                sun.update_matrix_world(true);
                let mut to_sun = sun.borrow_mut().get_world_position();
                let object = sun.borrow();
                let light = object.light().expect("found by its light");
                if let Some(target) = &light.target {
                    target.update_matrix_world(true);
                    to_sun.sub(&target.borrow_mut().get_world_position());
                }
                if to_sun.length_sq() > 0.0 {
                    to_sun.normalize();
                } else {
                    to_sun = Vector3::new(0.0, 1.0, 0.0);
                }
                values.to_sun.set(vec![to_sun.x, to_sun.y, to_sun.z]);
                let mut color = light.light.color;
                color.multiply_scalar(light.light.intensity);
                values.sun.set(vec![color.r, color.g, color.b]);
                let shadows = light.cast_shadow && renderer.shadow_map_enabled;
                values.cast_shadows.set(vec![f64::from(u8::from(shadows))]);
            }
            None => {
                values.to_sun.set(vec![0.0, 1.0, 0.0]);
                values.sun.set(vec![0.0, 0.0, 0.0]);
                values.cast_shadows.set(vec![0.0]);
            }
        }

        // Capture the sky, or the background, into the cubemap that escaping
        // rays sample.
        let has_sky = sky.is_some() || scene.background.is_some();
        if has_sky {
            let mut sky_scene = Scene::new();
            if let Some(sky) = sky {
                // On its own and in place, leaving the scene graph untouched.
                sky.mesh.update_world_matrix(true, false);
                let mut mesh = sky.mesh.borrow().clone();
                mesh.matrix = mesh.matrix_world;
                mesh.matrix_auto_update = false;
                sky_scene.node.add(&mesh.into_node());
                let sun_disc = sky.show_sun_disc.get();
                sky.show_sun_disc.set(vec![0.0]);
                self.sky_camera.update(renderer, &mut sky_scene);
                sky.show_sun_disc.set(sun_disc);
            } else {
                sky_scene.background = scene.background.clone();
                sky_scene.background_intensity = scene.background_intensity;
                self.sky_camera.update(renderer, &mut sky_scene);
            }
        }
        self.values
            .sky_intensity
            .set(vec![f64::from(u8::from(has_sky))]);

        self.pass = 0;
        self.layer = 0;
        self.state = BakeState::Baking;
    }

    /// `_dilateAndPack( renderer )`.
    fn dilate_and_pack(&self, renderer: &mut Renderer) {
        let (nx, ny, nz) = self.grid.resolution();
        let (width, height) = self.sh_a.size();
        for target in [&self.sh_a, &self.sh_b] {
            target.set_viewport(0.0, 0.0, width.into(), height.into());
        }
        // The count is even, which leaves the result in `sh_a`.
        for iter in 0..DILATION_PASSES {
            let (quad, target) = match iter % 2 {
                0 => (&self.dilate_a, &self.sh_b),
                _ => (&self.dilate_b, &self.sh_a),
            };
            renderer.set_render_target(Some(target.clone()));
            renderer.render_quad(quad);
        }

        // Pack the result into the grid's slices, repeating the outermost ones
        // into the padding.
        let grid_target = self.grid.render_target();
        grid_target.set_viewport(0.0, 0.0, nx.into(), ny.into());
        for slot in 0..SLOTS {
            self.values.pack_slot.set(vec![slot.into()]);
            let base = slot * (nz + 2 * ATLAS_PADDING);
            for iz in 0..nz {
                self.values.pack_slice_z.set(vec![iz.into()]);
                let mut slices = vec![base + ATLAS_PADDING + iz];
                if iz == 0 {
                    slices.push(base);
                }
                if iz == nz - 1 {
                    slices.push(base + ATLAS_PADDING + nz);
                }
                for slice in slices {
                    renderer.set_render_target_3d(grid_target, slice);
                    renderer.render_quad(&self.pack);
                }
            }
        }
    }

    /// `step( renderer )`: traces the next few layers of probes. Does nothing
    /// unless a bake is under way.
    pub fn step(&mut self, renderer: &mut Renderer) {
        if self.state != BakeState::Baking {
            return;
        }
        let (_, py, pz) = self.grid.resolution();
        let mut renderer = renderer.save_state();
        let auto_clear = std::mem::replace(&mut renderer.auto_clear, false);

        for _ in 0..self.layers_per_frame {
            if self.layer >= py {
                break;
            }
            let layer = self.layer;
            self.layer += 1;
            self.values.layer.set(vec![layer.into()]);
            self.values.seed.set(vec![f64::from(self.pass * 131 + 1)]);
            self.values
                .bounce
                .set(vec![f64::from(u8::from(self.pass > 0))]);

            renderer.set_render_target(Some(self.trace_target.clone()));
            renderer.render_quad(&self.trace);

            let width = self.sh_a.size().0;
            self.sh_a
                .set_viewport(0.0, f64::from(layer * pz), width.into(), pz.into());
            renderer.set_render_target(Some(self.sh_a.clone()));
            renderer.render_quad(&self.project);
        }

        if self.layer >= py {
            self.dilate_and_pack(&mut renderer);
            self.layer = 0;
            self.pass += 1;
            if self.pass > self.bounces {
                self.state = BakeState::Done;
            }
        }
        renderer.auto_clear = auto_clear;
    }

    /// `dispose()`. Dropping the baker does the same.
    pub fn dispose(self) {}
}

fn trace_quad(nodes: &UniformNodes, constants: &Constants, textures: TraceTextures) -> QuadMesh {
    quad(
        "LightProbeGridVoxelBaker / Trace",
        trace_output(nodes, constants, &textures),
    )
}

fn has_color(color: &Color) -> bool {
    color.r > 0.0 || color.g > 0.0 || color.b > 0.0
}

/// `Math.round( x )`: halves go up.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `toHalfFloat( value )`: no negative light, nothing past the largest half.
fn to_half_float(value: f64) -> u16 {
    data_utils::to_half_float(value.clamp(0.0, MAX_HALF_FLOAT))
}

/// The voxel along one axis that holds `world`, clamped to the volume.
fn voxel_index(world: f64, lo: f64, voxel_size: f64, count: usize) -> usize {
    ((world - lo) / voxel_size)
        .floor()
        .min(count as f64 - 1.0)
        .max(0.0) as usize
}

/// `floodFillAir( voxels, dims, lo, voxelSize, seeds )`: which voxels are air
/// that a seed reaches through air.
fn flood_fill_air(
    voxels: &[u8],
    dims: [usize; 3],
    lo: &Vector3,
    voxel_size: f64,
    seeds: &[Vector3],
) -> Vec<bool> {
    let [vx, vy, vz] = dims;
    let stride_z = vx * vy;
    let mut mask = vec![false; stride_z * vz];
    let mut queue = Vec::new();
    // Marks an air voxel as reachable and queues it, once.
    let mut visit = |index: usize, queue: &mut Vec<usize>| {
        if !mask[index] && voxels[index * 4 + 3] == 0 {
            mask[index] = true;
            queue.push(index);
        }
    };
    for seed in seeds {
        let ix = voxel_index(seed.x, lo.x, voxel_size, vx);
        let iy = voxel_index(seed.y, lo.y, voxel_size, vy);
        let iz = voxel_index(seed.z, lo.z, voxel_size, vz);
        visit(ix + vx * (iy + vy * iz), &mut queue);
    }
    if queue.is_empty() {
        eprintln!(
            "THREE.LightProbeGridVoxelBaker: No seed is in open air, so no probe will be lit."
        );
    }
    while let Some(index) = queue.pop() {
        let ix = index % vx;
        let iy = index / vx % vy;
        let iz = index / stride_z;
        if ix > 0 {
            visit(index - 1, &mut queue);
        }
        if ix < vx - 1 {
            visit(index + 1, &mut queue);
        }
        if iy > 0 {
            visit(index - vx, &mut queue);
        }
        if iy < vy - 1 {
            visit(index + vx, &mut queue);
        }
        if iz > 0 {
            visit(index - stride_z, &mut queue);
        }
        if iz < vz - 1 {
            visit(index + stride_z, &mut queue);
        }
    }
    mask
}

/// What `getImageSampler( tex )` returns, with the texture it is of.
#[derive(Clone)]
struct ImageSampler {
    texture: Texture,
    /// RGBA, each channel in `[ 0, 255 ]`.
    data: Rc<Vec<f64>>,
    width: usize,
    height: usize,
    srgb: bool,
}

impl ImageSampler {
    fn new(texture: &Texture) -> Option<Self> {
        let inner = texture.borrow();
        let (width, height) = (inner.width as usize, inner.height as usize);
        let data = inner.data.as_ref()?;
        if data.len() != width * height * 4 || width == 0 || height == 0 {
            return None;
        }
        let out_width = width.min(IMAGE_SAMPLE_SIZE);
        let out_height = height.min(IMAGE_SAMPLE_SIZE);
        let mut out = Vec::with_capacity(out_width * out_height * 4);
        for y in 0..out_height {
            let rows = y * height / out_height..((y + 1) * height).div_ceil(out_height);
            for x in 0..out_width {
                let columns = x * width / out_width..((x + 1) * width).div_ceil(out_width);
                let count = (rows.len() * columns.len()) as f64;
                for channel in 0..4 {
                    let sum: f64 = rows
                        .clone()
                        .flat_map(|row| columns.clone().map(move |column| row * width + column))
                        .map(|texel| f64::from(data[texel * 4 + channel]))
                        .sum();
                    out.push(sum / count);
                }
            }
        }
        Some(Self {
            srgb: inner.color_space == ColorSpace::Srgb,
            texture: texture.clone(),
            data: Rc::new(out),
            width: out_width,
            height: out_height,
        })
    }

    /// `sampleTexture( tex, sampler, uv, target )`: the color and the alpha.
    fn sample(&self, uv: &Vector2) -> (Color, f64) {
        // `tex.transformUv( uv )`
        let mut uv = *uv;
        uv.apply_matrix3(&self.texture.matrix());
        let inner = self.texture.borrow();
        let wrap = |x: f64, wrapping: Wrapping| {
            if (0.0..=1.0).contains(&x) {
                return x;
            }
            match wrapping {
                Wrapping::Repeat => x - x.floor(),
                Wrapping::MirroredRepeat if (x.floor() % 2.0).abs() == 1.0 => x.ceil() - x,
                Wrapping::MirroredRepeat => x - x.floor(),
                Wrapping::ClampToEdge => x.clamp(0.0, 1.0),
            }
        };
        let u = wrap(uv.x, inner.wrap_s);
        let v = wrap(uv.y, inner.wrap_t);
        let v = if inner.flip_y { 1.0 - v } else { v };

        let texel =
            |x: f64, count: usize| (x * count as f64).floor().clamp(0.0, count as f64 - 1.0);
        let i = (texel(v, self.height) as usize * self.width + texel(u, self.width) as usize) * 4;
        let mut color = Color {
            r: self.data[i] / 255.0,
            g: self.data[i + 1] / 255.0,
            b: self.data[i + 2] / 255.0,
        };
        if self.srgb {
            color.convert_srgb_to_linear();
        }
        (color, self.data[i + 3] / 255.0)
    }
}

/// `getMaterialInfo( material )`.
#[derive(Clone)]
struct MaterialInfo {
    unlit: bool,
    opacity: f64,
    alpha_test: f64,
    /// The renderer ignores the map's alpha on opaque materials.
    map_alpha: bool,
    color: Color,
    /// `emissive * emissiveIntensity`.
    emissive: Option<Color>,
    metalness: f64,
    map: Option<ImageSampler>,
    emissive_map: Option<ImageSampler>,
}

/// A mesh's geometry with its material or materials.
struct MeshSource<'a> {
    geometry: &'a BufferGeometry,
    material: Option<&'a MeshBasicNodeMaterial>,
    materials: &'a [MeshBasicNodeMaterial],
}

/// The accumulators of `voxelizeScene()` and the functions that fill them.
struct Rasterizer {
    dims: [usize; 3],
    lo: Vector3,
    voxel_size: f64,
    min_opacity: f64,
    /// `sumR`, `sumG`, `sumB`.
    albedo: Vec<[u32; 3]>,
    counts: Vec<u32>,
    /// `sumER`, `sumEG`, `sumEB`, once something emits.
    emissive: Option<Vec<[f32; 3]>>,
    triangles: usize,
    /// `imageCache`, by `Texture::id()`.
    images: HashMap<usize, Option<ImageSampler>>,
}

impl Rasterizer {
    fn new(dims: [usize; 3], lo: Vector3, voxel_size: f64, min_opacity: f64) -> Self {
        let voxel_count = dims.iter().product();
        Self {
            dims,
            lo,
            voxel_size,
            min_opacity,
            albedo: vec![[0; 3]; voxel_count],
            counts: vec![0; voxel_count],
            emissive: None,
            triangles: 0,
            images: HashMap::new(),
        }
    }

    fn image(&mut self, texture: &Texture) -> Option<ImageSampler> {
        self.images
            .entry(texture.id())
            .or_insert_with(|| ImageSampler::new(texture))
            .clone()
    }

    fn material_info(&mut self, material: &MeshBasicNodeMaterial) -> MaterialInfo {
        let unlit = material.kind == MaterialKind::Basic;
        let emissive =
            (!unlit && material.emissive_intensity > 0.0 && has_color(&material.emissive))
                .then_some(material.emissive);
        // Only the standard materials have a `metalness`. glTF sets it to 1 as
        // a multiplier whenever a metalnessMap is attached, so only attenuate
        // the diffuse reflectance by it when there is no map.
        let metallic = matches!(
            material.kind,
            MaterialKind::Standard | MaterialKind::Physical
        ) && material.metalness_map.is_none();
        MaterialInfo {
            unlit,
            opacity: if material.transparent {
                material.opacity
            } else {
                1.0
            },
            alpha_test: material.alpha_test,
            map_alpha: material.transparent || material.alpha_test > 0.0,
            color: material.color,
            emissive_map: emissive
                .and(material.emissive_map.as_ref())
                .and_then(|map| self.image(map)),
            emissive: emissive.map(|mut emissive| {
                emissive.multiply_scalar(material.emissive_intensity);
                emissive
            }),
            metalness: if metallic { material.metalness } else { 0.0 },
            map: material.map.as_ref().and_then(|map| self.image(map)),
        }
    }

    /// `processMesh( mesh, matrixWorld )`.
    fn process_mesh(&mut self, mesh: &MeshSource, matrix_world: &Matrix4) {
        let geometry = mesh.geometry;
        let Some(position) = geometry.position() else {
            return;
        };
        let index = geometry.index.as_ref();
        let vertex_count = index.map_or_else(|| position.count(), |index| index.count());
        let whole = [Group {
            start: 0,
            count: vertex_count,
            material_index: 0,
        }];
        let groups: &[Group] = if !mesh.materials.is_empty() && !geometry.groups.is_empty() {
            &geometry.groups
        } else {
            &whole
        };
        // A mesh without a material is drawn with `Mesh`'s default one.
        let default = MeshBasicNodeMaterial::new();

        for group in groups {
            let material = if mesh.materials.is_empty() {
                Some(mesh.material.unwrap_or(&default))
            } else {
                mesh.materials.get(group.material_index)
            };
            let Some(material) = material.filter(|material| material.visible) else {
                continue;
            };
            let info = self.material_info(material);
            if info.opacity < self.min_opacity {
                continue;
            }
            let uv_of = |sampler: &Option<ImageSampler>| -> Option<&BufferAttribute> {
                geometry.get_attribute(match sampler.as_ref()?.texture.channel() {
                    0 => "uv",
                    _ => "uv1",
                })
            };
            let uv = uv_of(&info.map);
            let emissive_uv = uv_of(&info.emissive_map);

            let end = vertex_count.min(group.start.saturating_add(group.count));
            let mut i = group.start;
            while i + 2 < end {
                let corners = [i, i + 1, i + 2].map(|i| index.map_or(i, |index| index.get_x(i)));
                self.process_triangle(position, corners, matrix_world, &info, uv, emissive_uv);
                i += 3;
            }
        }
    }

    fn process_triangle(
        &mut self,
        position: &BufferAttribute,
        corners: [usize; 3],
        matrix_world: &Matrix4,
        info: &MaterialInfo,
        uv: Option<&BufferAttribute>,
        emissive_uv: Option<&BufferAttribute>,
    ) {
        let [a, b, c] = corners.map(|i| {
            let mut v = Vector3::new(position.get_x(i), position.get_y(i), position.get_z(i));
            v.apply_matrix4(matrix_world);
            [v.x, v.y, v.z]
        });
        let lo = [self.lo.x, self.lo.y, self.lo.z];
        for axis in 0..3 {
            let hi = lo[axis] + self.dims[axis] as f64 * self.voxel_size;
            if a[axis].max(b[axis]).max(c[axis]) < lo[axis]
                || a[axis].min(b[axis]).min(c[axis]) > hi
            {
                return;
            }
        }

        // The triangle takes one color, at the middle of its uvs.
        let middle = |uv: &BufferAttribute| {
            let sum = |component: usize| -> f64 {
                corners
                    .iter()
                    .map(|&i| uv.get_component(i, component))
                    .sum()
            };
            Vector2::new(sum(0) * (1.0 / 3.0), sum(1) * (1.0 / 3.0))
        };
        let mut alpha = info.opacity;
        let mut albedo = info.color;
        if let (Some(uv), Some(map)) = (uv, &info.map) {
            let (color, map_alpha) = map.sample(&middle(uv));
            if info.map_alpha {
                alpha *= map_alpha;
            }
            albedo.multiply(&color);
        }
        if (info.alpha_test > 0.0 && alpha < info.alpha_test) || alpha < self.min_opacity {
            return;
        }

        let black = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        };
        let mut emissive = info.emissive.unwrap_or(black);
        if info.unlit {
            emissive = albedo;
            albedo = black;
        } else if let (Some(uv), Some(map)) = (emissive_uv, &info.emissive_map) {
            emissive.multiply(&map.sample(&middle(uv)).0);
        }
        let emissive = [emissive.r, emissive.g, emissive.b].map(|c| c.max(0.0));

        // Metals have no diffuse albedo, but only diffuse bounces are traced:
        // keep part of it to stand in for the light they reflect specularly.
        let diffuse_scale = 1.0 - info.metalness * 0.7;
        let albedo = [albedo.r, albedo.g, albedo.b]
            .map(|c| js_round(c * diffuse_scale * 255.0).clamp(0.0, 255.0) as u32);
        self.rasterize_triangle(a, b, c, albedo, emissive);
        self.triangles += 1;
    }

    /// `rasterizeTriangle( … )`: walks the triangle in rows parallel to its
    /// longest edge, a third of a voxel apart, and adds it to every voxel it
    /// lands in.
    fn rasterize_triangle(
        &mut self,
        mut a: [f64; 3],
        mut b: [f64; 3],
        mut c: [f64; 3],
        albedo: [u32; 3],
        emissive: [f64; 3],
    ) {
        let emits = emissive.iter().any(|&c| c > 0.0);
        if emits && self.emissive.is_none() {
            self.emissive = Some(vec![[0.0; 3]; self.counts.len()]);
        }
        let distance_sq = |p: &[f64; 3], q: &[f64; 3]| {
            (q[0] - p[0]) * (q[0] - p[0])
                + (q[1] - p[1]) * (q[1] - p[1])
                + (q[2] - p[2]) * (q[2] - p[2])
        };
        let mut d_ab = distance_sq(&a, &b);
        let d_bc = distance_sq(&b, &c);
        let d_ca = distance_sq(&c, &a);
        if d_bc >= d_ab && d_bc >= d_ca {
            (a, b, c) = (b, c, a);
            d_ab = d_bc;
        } else if d_ca >= d_ab && d_ca >= d_bc {
            (a, b, c) = (c, a, b);
            d_ab = d_ca;
        }

        let step_size = self.voxel_size / 3.0;
        let inverse_voxel = 1.0 / self.voxel_size;
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let base = match d_ab.sqrt() {
            0.0 => 1e-9,
            base => base,
        };
        let cross = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        let altitude =
            (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() / base;
        let lo = [self.lo.x, self.lo.y, self.lo.z];
        let [vx, vy, _] = self.dims;

        let rows = (altitude / step_size).ceil().max(1.0) as usize;
        for row in 0..=rows {
            let v = row as f64 / rows as f64;
            let one_minus_v = 1.0 - v;
            let columns = (base * one_minus_v / step_size).ceil().max(1.0) as usize;
            'columns: for column in 0..=columns {
                let u = column as f64 / columns as f64;
                let mut cell = [0; 3];
                for axis in 0..3 {
                    let start = a[axis] + ac[axis] * v;
                    let along = ab[axis] * one_minus_v;
                    let voxel = ((start + along * u - lo[axis]) * inverse_voxel).floor();
                    if voxel < 0.0 || voxel >= self.dims[axis] as f64 {
                        continue 'columns;
                    }
                    cell[axis] = voxel as usize;
                }
                let index = cell[0] + vx * (cell[1] + vy * cell[2]);
                for (sum, value) in self.albedo[index].iter_mut().zip(albedo) {
                    *sum += value;
                }
                self.counts[index] += 1;
                if let Some(sums) = self.emissive.as_mut().filter(|_| emits) {
                    for (sum, value) in sums[index].iter_mut().zip(emissive) {
                        // `Float32Array`: added in f64, stored in f32.
                        *sum = (f64::from(*sum) + value) as f32;
                    }
                }
            }
        }
    }
}
