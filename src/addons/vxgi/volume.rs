//! `VXGIVolume.js`: the voxel grid of a scene, built and lit by compute
//! kernels.
//!
//! Each voxel holds the opacity of its surfaces along the three axes and the
//! light they give off, in 3D textures with prefiltered mips. A change of the
//! scene revoxelizes it, a change of its lights only relights it.
//!
//! Differences from three:
//! - three repoints `opacityNode.value` at a new grid's texture. A texture
//!   node here keeps the texture it was made with, so
//!   [`VxgiVolume::generation`] counts the grids and
//!   [`VxgiNode`](super::VxgiNode) rebuilds its material when it moves;
//! - `maxLights` cannot go above the eight slots the light array has. Three
//!   sizes the array once in the constructor, so raising it later would index
//!   past the end there.

use std::cell::RefCell;
use std::rc::Rc;

use super::cone_tracer::{ConeCount, ConeTracer, Gather, VolumeNodes};
use super::scene_collector::{
    collect_scene_triangles, compute_scene_bounds, compute_solid_voxels, CollectOptions,
    SolidOptions, TRIANGLE_STRIDE,
};
use crate::core::Layers;
use crate::lights::{LightKind, LightObject};
use crate::materials::phong::distance_attenuation;
use crate::math::{Box3, Vector3};
use crate::nodes::node::{BufferId, SettableValue};
use crate::nodes::tsl::{
    abs, atomic_max, atomic_or, by_depth_direction, cross, cube_shadow_map_depth, dot, float,
    floor, hash, if_then, instance_index, instanced_array, int, ivec3, length, loop_options, max,
    min_of, pi, shadow_map_depth, sign, smoothstep, storage_data, storage_f32, storage_texture_3d,
    texture_3d_level, texture_3d_load, texture_3d_load_level, texture_store, to_const, to_var,
    uint, uniform_array_live, uniform_settable, uvec3, vec2_join, vec3, vec4, vec4_join,
    view_z_to_perspective_depth, view_z_to_reversed_perspective_depth, StorageArray, UniformArray,
};
use crate::nodes::{ComputeFlow, NodeRef, StorageAccess, Type};
use crate::renderer::Renderer;
use crate::textures::{
    CubeDepthTexture, Data3DTexture, DepthTexture, MinFilter, TextureFilter, Wrapping,
};
use crate::Scene;

/// `MAX_EDGE_SUBVOXELS`: longer triangle edges are split on the CPU.
const MAX_EDGE_SUBVOXELS: f64 = 16.0;
/// `TRIANGLE_INDEX_BITS`: a voxel's 32-bit id is the triangle's closeness to
/// its centre in the high bits and the triangle's index in the low ones.
const TRIANGLE_INDEX_BITS: u32 = 26;
const TRIANGLE_INDEX_MASK: u32 = (1 << TRIANGLE_INDEX_BITS) - 1;
const CLOSENESS_LEVELS: f64 = 63.0;
const BOUNCE_CONE_COUNT: u32 = 8;
/// The light slots of the uniform array, `maxLights` in the constructor.
const LIGHT_SLOTS: usize = 8;
/// `DIRECTIONS`: the six ways a ray can travel, as an axis and a sign.
const DIRECTIONS: [(usize, i64); 6] = [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)];

/// `shadow.map.depthTexture`.
#[derive(Clone)]
enum ShadowTexture {
    Planar(DepthTexture),
    Cube(CubeDepthTexture),
}

/// `_lightTypes[ i ]` and `_lightShadows[ i ]`.
#[derive(Clone)]
struct InjectedLight {
    /// 0 directional, 1 point, 2 spot.
    kind: u8,
    shadow: Option<ShadowTexture>,
}

impl InjectedLight {
    /// `type + ':' + uuid`: what an inject kernel is specialized for.
    fn key(&self) -> String {
        format!("{}:{}", self.kind, self.shadow_key())
    }

    fn shadow_key(&self) -> String {
        match &self.shadow {
            Some(ShadowTexture::Planar(map)) => format!("planar{}", map.id()),
            Some(ShadowTexture::Cube(map)) => format!("cube{}", map.id()),
            None => "-".to_owned(),
        }
    }
}

/// What `_allocateGrid()` creates.
struct Grid {
    /// `_gridSize`.
    size: [usize; 3],
    /// `_levels`.
    levels: usize,
    /// `_voxelCount`.
    voxel_count: usize,
    opacity: Data3DTexture,
    radiance: Data3DTexture,
    ping_pong: Data3DTexture,
    direct: Data3DTexture,
    directional: Option<DirectionalGrid>,
    occupancy: StorageArray,
    triangle_ids: StorageArray,
}

/// The extra textures of `directionalRadiance`.
struct DirectionalGrid {
    texture: Data3DTexture,
    ping_pong: Data3DTexture,
    normal: Data3DTexture,
}

impl Grid {
    /// `_getLevelSize( level )`.
    fn level_size(&self, level: usize) -> [usize; 3] {
        self.size.map(|n| n >> level)
    }

    /// `_getRadianceTexture( index )`.
    fn radiance(&self, index: usize) -> &Data3DTexture {
        if index == 0 {
            &self.radiance
        } else {
            &self.ping_pong
        }
    }

    /// `_getDirectionalTexture( index )`.
    fn directional(&self, index: usize) -> Option<&Data3DTexture> {
        self.directional.as_ref().map(|directional| {
            if index == 0 {
                &directional.texture
            } else {
                &directional.ping_pong
            }
        })
    }
}

/// `_kernels`. They live as long as the grid and its triangles do: the
/// renderer finds a kernel's pipeline by its nodes.
struct Kernels {
    clear: ComputeFlow,
    voxelize: ComputeFlow,
    resolve: ComputeFlow,
    opacity_mips: Vec<ComputeFlow>,
    radiance_mips: [Vec<ComputeFlow>; 2],
    /// `inject[ index ]` with its `injectKey[ index ]`.
    inject: [Option<(String, ComputeFlow)>; 2],
    bounce: [ComputeFlow; 2],
}

/// `VXGIVolume`.
pub struct VxgiVolume {
    /// `resolution`: how many voxels the longest axis of the scene gets, 8 at
    /// least. Takes effect at the next voxelization.
    pub resolution: usize,
    /// `bounds`: the part of the scene to voxelize, or the whole scene while
    /// it is empty.
    pub bounds: Box3,
    /// `layers`: only objects in these layers are voxelized.
    pub layers: Layers,
    /// `bounces`: how often light is bounced through the volume, on top of
    /// the bounce that is gathered on screen. Set
    /// [`lighting_needs_update`](Self::lighting_needs_update) or go through
    /// [`VxgiNode::set_bounces`](super::VxgiNode::set_bounces) to change it.
    pub bounces: u32,
    /// `minOpacity`: triangles with a lower opacity are not voxelized.
    pub min_opacity: f64,
    /// `directionalRadiance`: whether the coarser radiance levels are kept
    /// per direction, which keeps light from leaking through thin walls and
    /// takes more memory.
    pub directional_radiance: bool,
    /// `maxLights`: how many lights are injected, 8 at most.
    pub max_lights: usize,
    /// `needsUpdate`: voxelize again before the next frame.
    pub needs_update: bool,
    /// `lightingNeedsUpdate`: inject the lights again before the next frame.
    /// A changed light does that by itself.
    pub lighting_needs_update: bool,
    /// `maxDistance`: how far a cone goes, in world units, or through the
    /// whole volume at 0.
    pub max_distance: SettableValue,
    /// `stepScale`: a cone's step as a fraction of the voxel it samples.
    pub step_scale: SettableValue,
    /// `shadowConeAngle`: the aperture, in degrees, of the visibility cone of
    /// a light without a shadow map.
    pub shadow_cone_angle: SettableValue,
    /// `bounceConeAngle`: the aperture, in degrees, of the bounce cones.
    pub bounce_cone_angle: SettableValue,
    world_bounds: Box3,
    generation: u64,

    nodes: VolumeNodes,
    max_distance_node: NodeRef,
    shadow_cone_angle_node: NodeRef,
    bounce_cone_angle_node: NodeRef,
    bounds_min: SettableValue,
    volume_size: SettableValue,
    voxel_size: SettableValue,
    max_level: SettableValue,
    directional_width: SettableValue,
    /// `_gridSizeNode[ 0..2 ]`; the third axis is never read.
    grid_size: [(NodeRef, SettableValue); 2],
    voxel_count: (NodeRef, SettableValue),
    triangle_count: (NodeRef, SettableValue),

    grid: Option<Grid>,
    kernels: Option<Kernels>,
    /// The buffers a voxelization fills on the CPU, `_trianglesNode` and
    /// `_solidAttribute`.
    triangles: Option<StorageArray>,
    solid: Option<StorageArray>,
    triangle_len: usize,
    /// Storage buffers of a former voxelization, for the renderer to free.
    disposed: Vec<BufferId>,

    /// `_lightsArray`, four `vec4` per light, and `_lightsNode` over it.
    lights_array: Rc<RefCell<Vec<f64>>>,
    lights_node: UniformArray,
    lights: Vec<InjectedLight>,
    /// `_lightKey`.
    light_key: String,
    shadow_matrices: Vec<(NodeRef, SettableValue)>,
    shadow_params: Vec<(NodeRef, SettableValue)>,
}

fn vector(v: &Vector3) -> Vec<f64> {
    vec![v.x, v.y, v.z]
}

/// `_createTexture( name, type, mipmaps, x, y, z )`.
fn create_texture(
    format: wgpu::TextureFormat,
    mipmaps: bool,
    [x, y, z]: [usize; 3],
) -> Data3DTexture {
    let texture = Data3DTexture::storage(x as u32, y as u32, z as u32);
    texture.set_format(format);
    texture.set_generate_mipmaps(mipmaps);
    texture.set_min_filter(if mipmaps {
        MinFilter::LinearMipmapLinear
    } else {
        MinFilter::Linear
    });
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_wrapping(
        Wrapping::ClampToEdge,
        Wrapping::ClampToEdge,
        Wrapping::ClampToEdge,
    );
    texture
}

impl Default for VxgiVolume {
    fn default() -> Self {
        Self::new(128)
    }
}

impl VxgiVolume {
    /// `new VXGIVolume( resolution )`; three's default is 128.
    pub fn new(resolution: usize) -> Self {
        let f = |v: f64| uniform_settable(Type::F32, vec![v]);
        let u = |v: f64| uniform_settable(Type::U32, vec![v]);
        let (max_distance_node, max_distance) = f(0.0);
        let (step_scale_node, step_scale) = f(0.5);
        let (shadow_cone_angle_node, shadow_cone_angle) = f(10.0);
        let (bounce_cone_angle_node, bounce_cone_angle) = f(60.0);
        let (bounds_min_node, bounds_min) = uniform_settable(Type::Vec3, vec![0.0; 3]);
        let (volume_size_node, volume_size) = uniform_settable(Type::Vec3, vec![1.0; 3]);
        let (voxel_size_node, voxel_size) = f(1.0);
        let (max_level_node, max_level) = f(0.0);
        let (directional_width_node, directional_width) = f(1.0);

        let lights_array = Rc::new(RefCell::new(vec![0.0; LIGHT_SLOTS * 16]));
        let read = Rc::clone(&lights_array);
        let lights_node = uniform_array_live(LIGHT_SLOTS * 4, move || read.borrow().clone());

        Self {
            resolution,
            bounds: Box3::default(),
            layers: Layers::default(),
            bounces: 1,
            min_opacity: 0.1,
            directional_radiance: false,
            max_lights: LIGHT_SLOTS,
            needs_update: true,
            lighting_needs_update: true,
            max_distance,
            step_scale,
            shadow_cone_angle,
            bounce_cone_angle,
            world_bounds: Box3::default(),
            generation: 0,
            nodes: VolumeNodes {
                bounds_min: bounds_min_node,
                volume_size: volume_size_node,
                voxel_size: voxel_size_node,
                max_level: max_level_node,
                step_scale: step_scale_node,
                directional_width: directional_width_node,
            },
            max_distance_node,
            shadow_cone_angle_node,
            bounce_cone_angle_node,
            bounds_min,
            volume_size,
            voxel_size,
            max_level,
            directional_width,
            grid_size: [u(1.0), u(1.0)],
            voxel_count: u(0.0),
            triangle_count: u(0.0),
            grid: None,
            kernels: None,
            triangles: None,
            solid: None,
            triangle_len: 0,
            disposed: Vec::new(),
            lights_array,
            lights_node,
            lights: Vec::new(),
            light_key: String::new(),
            shadow_matrices: (0..LIGHT_SLOTS)
                .map(|_| {
                    let identity = crate::math::Matrix4::identity();
                    uniform_settable(Type::Mat4, identity.elements.to_vec())
                })
                .collect(),
            shadow_params: (0..LIGHT_SLOTS)
                .map(|_| uniform_settable(Type::Vec4, vec![0.0; 4]))
                .collect(),
        }
    }

    /// `worldBounds`: the box the grid covers, a voxel or more larger than the
    /// scene. Empty until the first voxelization.
    pub fn world_bounds(&self) -> Box3 {
        self.world_bounds
    }

    /// Counts the grids allocated so far. The textures below are new ones
    /// whenever it changes.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// `opacityTexture`: opacity along x, y and z, and the occupied part of
    /// the voxel in `w`. `None` until the first voxelization.
    pub fn opacity_texture(&self) -> Option<Data3DTexture> {
        self.grid.as_ref().map(|grid| grid.opacity.clone())
    }

    /// `radianceTexture`: the light a voxel gives off, premultiplied by the
    /// occupied part in `a`.
    pub fn radiance_texture(&self) -> Option<Data3DTexture> {
        self.grid.as_ref().map(|grid| grid.radiance.clone())
    }

    /// `directionalTexture`: the coarser radiance levels, six direction
    /// blocks side by side along x. `None` without
    /// [`directional_radiance`](Self::directional_radiance).
    pub fn directional_texture(&self) -> Option<Data3DTexture> {
        self.grid
            .as_ref()
            .and_then(|grid| grid.directional(0).cloned())
    }

    /// The uniforms a tracer of this volume reads.
    pub(super) fn nodes(&self) -> &VolumeNodes {
        &self.nodes
    }

    /// `traceDistanceNode`: `maxDistance`, or a distance no scene reaches.
    pub(super) fn trace_distance_node(&self) -> NodeRef {
        self.max_distance_node
            .greater_than(0.0)
            .select(self.max_distance_node.clone(), float(1e10))
    }

    /// `update( renderer, scene )`: voxelizes the scene if it has to, and
    /// injects and bounces its lights if they or the voxels have changed.
    /// Runs before every frame; most of them dispatch nothing.
    pub fn update(&mut self, renderer: &mut Renderer, scene: &Scene) {
        let mut renderer = renderer.reset_state();
        // The volume might be updated before the scene was rendered for the
        // first time.
        if scene.node.borrow().matrix_world_auto_update {
            scene.update_matrix_world();
        }

        if self.voxelization_is_stale() {
            self.voxelize(scene);
            for id in self.disposed.drain(..) {
                renderer.dispose_storage_buffer(id);
            }
            for kernel in self.voxelize_kernels() {
                dispatch(&mut renderer, kernel);
            }
            self.needs_update = false;
            self.lighting_needs_update = true;
        }

        let light_key = self.collect_lights(scene, renderer.shadow_map_enabled, true);
        if self.lighting_needs_update || light_key != self.light_key {
            self.light_key = light_key;
            self.prepare_lighting();
            for kernel in self.lighting_kernels() {
                dispatch(&mut renderer, kernel);
            }
            self.lighting_needs_update = false;
        }
    }

    /// Every kernel an [`update`](Self::update) of `scene` dispatches, in
    /// order, without a renderer: a test compares their WGSL with three's.
    #[doc(hidden)]
    pub fn kernels(&mut self, scene: &Scene, shadow_map_enabled: bool) -> Vec<&ComputeFlow> {
        scene.update_matrix_world();
        self.voxelize(scene);
        self.collect_lights(scene, shadow_map_enabled, false);
        self.prepare_lighting();
        let mut kernels = self.voxelize_kernels();
        kernels.extend(self.lighting_kernels());
        kernels
    }

    fn voxelization_is_stale(&self) -> bool {
        self.needs_update
            || self
                .grid
                .as_ref()
                .is_none_or(|grid| grid.directional.is_some() != self.directional_radiance)
    }

    // geometry

    /// `_voxelize( renderer, scene )` up to its dispatches.
    fn voxelize(&mut self, scene: &Scene) {
        let mut bounds = if self.bounds.is_empty() {
            compute_scene_bounds(&scene.node, &self.layers)
        } else {
            self.bounds
        };
        if bounds.is_empty() {
            bounds = Box3 {
                min: Vector3::new(-1.0, -1.0, -1.0),
                max: Vector3::new(1.0, 1.0, 1.0),
            };
        }

        // The longest axis gets `resolution` voxels, all dimensions are
        // padded by one voxel and rounded up so every mip level has integer
        // dimensions.
        let size = bounds.get_size();
        let GridLayout {
            voxel_size,
            size: grid_size,
            levels,
        } = grid_layout(&size, self.resolution);

        let mut min = bounds.min;
        min.x -= voxel_size;
        min.y -= voxel_size;
        min.z -= voxel_size;
        let volume = grid_size.map(|n| n as f64 * voxel_size);
        let world_bounds = Box3 {
            min,
            max: Vector3::new(min.x + volume[0], min.y + volume[1], min.z + volume[2]),
        };
        self.bounds_min.set(vector(&min));
        self.volume_size.set(volume.to_vec());
        self.world_bounds = world_bounds;
        self.voxel_size.set(vec![voxel_size]);
        self.max_level.set(vec![levels as f64 - 1.0]);

        let keep = self.grid.as_ref().is_some_and(|grid| {
            grid.size == grid_size
                && grid.levels == levels
                && grid.directional.is_some() == self.directional_radiance
        });
        if !keep {
            self.allocate_grid(grid_size, levels);
        }

        let data = collect_scene_triangles(
            &scene.node,
            &CollectOptions {
                bounds: world_bounds,
                layers: &self.layers,
                sub_voxel_size: voxel_size * 0.5,
                max_edge: MAX_EDGE_SUBVOXELS,
                min_opacity: self.min_opacity,
            },
        );
        self.triangle_len = data.len() / TRIANGLE_STRIDE;
        self.triangle_count.1.set(vec![self.triangle_len as f64]);
        let triangles = if data.is_empty() {
            storage_f32(&[0.0; TRIANGLE_STRIDE], Type::Vec4)
        } else {
            storage_f32(&data, Type::Vec4)
        };

        // `new Uint8Array( solid.buffer )`: one byte per voxel, four to a
        // `u32`.
        let mut solid = vec![0u8; grid_size.iter().product::<usize>().div_ceil(4) * 4];
        compute_solid_voxels(
            &scene.node,
            &SolidOptions {
                bounds_min: min,
                voxel_size,
                grid_size,
                layers: &self.layers,
            },
            &mut solid,
        );
        let words: Vec<u32> = solid
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| u32::from_le_bytes(*bytes))
            .collect();
        let solid = storage_data(&words, Type::U32);

        for old in [
            self.triangles.replace(triangles.to_read_only()),
            self.solid.replace(solid.to_read_only()),
        ]
        .into_iter()
        .flatten()
        {
            self.disposed.push(old.id());
        }

        // The kernels depend on the triangle buffer and the grid.
        self.kernels = Some(self.create_kernels());
    }

    /// `_allocateGrid( gridSize, levels )`. Dropping the old grid frees its
    /// textures; its buffers go through `disposed`.
    fn allocate_grid(&mut self, size: [usize; 3], levels: usize) {
        self.kernels = None;
        if let Some(old) = self.grid.take() {
            self.disposed
                .extend([old.occupancy.id(), old.triangle_ids.id()]);
        }

        let voxel_count = size.iter().product();
        self.grid_size[0].1.set(vec![size[0] as f64]);
        self.grid_size[1].1.set(vec![size[1] as f64]);
        self.voxel_count.1.set(vec![voxel_count as f64]);

        let rgba8 = wgpu::TextureFormat::Rgba8Unorm;
        let half = wgpu::TextureFormat::Rgba16Float;
        let isotropic = !self.directional_radiance;
        // The directional levels start at level 1, i.e. at half resolution,
        // six direction blocks along x.
        let directional = self.directional_radiance.then(|| {
            let [hx, hy, hz] = size.map(|n| n.div_ceil(2));
            self.directional_width.set(vec![hx as f64]);
            DirectionalGrid {
                texture: create_texture(half, true, [6 * hx, hy, hz]),
                ping_pong: create_texture(half, true, [6 * hx, hy, hz]),
                normal: create_texture(rgba8, false, size),
            }
        });

        self.grid = Some(Grid {
            size,
            levels,
            voxel_count,
            opacity: create_texture(rgba8, true, size),
            radiance: create_texture(half, isotropic, size),
            ping_pong: create_texture(half, isotropic, size),
            direct: create_texture(half, false, size),
            directional,
            occupancy: instanced_array(voxel_count, Type::U32),
            triangle_ids: instanced_array(voxel_count, Type::U32),
        });
        self.generation += 1;
    }

    fn voxelize_kernels(&self) -> Vec<&ComputeFlow> {
        let kernels = self.kernels.as_ref().expect("voxelize() makes the kernels");
        let mut list = vec![&kernels.clear];
        if self.triangle_len > 0 {
            list.push(&kernels.voxelize);
        }
        list.push(&kernels.resolve);
        list.extend(&kernels.opacity_mips);
        list
    }

    // lighting

    /// `_collectLights( renderer, scene )`: fills the light array and returns
    /// the key a relighting is decided by. `drawn` asks a point light's shadow
    /// map to have been rendered; a `GodraysNode` can make it earlier.
    fn collect_lights(&mut self, scene: &Scene, shadow_map_enabled: bool, drawn: bool) -> String {
        let mut key = String::from(if shadow_map_enabled { "S" } else { "N" });
        let max_lights = self.max_lights.min(LIGHT_SLOTS);
        let mut lights = Vec::new();
        let mut array = self.lights_array.borrow_mut();
        scene.node.traverse_visible(&mut |object| {
            let object = object.borrow();
            let Some(light) = object.light() else { return };
            if lights.len() >= max_lights {
                return;
            }
            let kind = match light.kind {
                LightKind::Directional => 0,
                // `ProjectorLight extends SpotLight`, so `isSpotLight` holds.
                LightKind::Spot | LightKind::Projector => 2,
                LightKind::Point => 1,
                _ => return,
            };
            let index = lights.len();
            let position = LightObject::world_position(&object.matrix_world);
            let mut target = Vector3::default();
            if kind != 1 {
                let world = light.target_world_position();
                if kind == 0 {
                    // The direction towards the light.
                    target.sub_vectors(&position, &world).normalize();
                } else {
                    // The spot's axis.
                    target.sub_vectors(&world, &position).normalize();
                }
            }
            let distance = if kind == 0 { 0.0 } else { light.distance };
            let decay = if kind == 0 { 2.0 } else { light.decay };
            let color = light.color_intensity();
            let (cone_cos, penumbra_cos) = if kind == 2 {
                (
                    light.cone_cos(),
                    (light.angle * (1.0 - light.penumbra)).cos(),
                )
            } else {
                (0.0, 0.0)
            };
            #[rustfmt::skip]
            array[index * 16..(index + 1) * 16].copy_from_slice(&[
                position.x, position.y, position.z, f64::from(kind),
                target.x, target.y, target.z, distance,
                color.r, color.g, color.b, decay,
                cone_cos, penumbra_cos, 0.0, 0.0,
            ]);

            // The light's shadow map is used for the injected visibility when
            // available.
            let mut map = None;
            if let Some(shadow) = light
                .shadow
                .as_ref()
                .filter(|_| object.cast_shadow && shadow_map_enabled)
            {
                map = if kind == 1 {
                    shadow
                        .point_depth_texture
                        .clone()
                        .filter(|map| !drawn || map.inner().borrow().gpu.is_some())
                        .map(ShadowTexture::Cube)
                } else {
                    shadow.map.clone().map(ShadowTexture::Planar)
                };
                if map.is_some() {
                    self.shadow_matrices[index]
                        .1
                        .set(shadow.matrix.elements.to_vec());
                    self.shadow_params[index].1.set(vec![
                        shadow.bias,
                        shadow.camera.near(),
                        shadow.camera.far(),
                        0.0,
                    ]);
                }
            }
            let light = InjectedLight { kind, shadow: map };
            key += &format!(
                "|{kind},{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{distance},{:.3},{:.3},{:.3},{decay},{cone_cos:.4},{penumbra_cos:.4},{}",
                position.x, position.y, position.z,
                target.x, target.y, target.z,
                color.r, color.g, color.b,
                light.shadow_key(),
            );
            lights.push(light);
        });
        drop(array);
        self.lights = lights;
        // Injection parameters that are baked into the cached radiance.
        key += &format!(
            "|{},{:?},{:?},{:?},{:?}",
            self.bounces,
            self.bounce_cone_angle.get(),
            self.shadow_cone_angle.get(),
            self.step_scale.get(),
            self.max_distance.get(),
        );
        key
    }

    /// `_updateLighting()`'s cached inject kernel: a new one when the set of
    /// lights or their shadow maps changed.
    fn prepare_lighting(&mut self) {
        let index = self.inject_index();
        let key = self
            .lights
            .iter()
            .map(InjectedLight::key)
            .collect::<Vec<_>>()
            .join("|");
        let cached = self.kernels.as_ref().expect("voxelize() ran").inject[index]
            .as_ref()
            .is_some_and(|(cached, _)| *cached == key);
        if !cached {
            let kernel = self.create_inject_kernel(index);
            self.kernels.as_mut().expect("voxelize() ran").inject[index] = Some((key, kernel));
        }
    }

    /// The ping-pong order is chosen so the final result always ends up in
    /// `radianceTexture`.
    fn inject_index(&self) -> usize {
        (self.bounces % 2) as usize
    }

    /// `_updateLighting()`'s dispatches.
    fn lighting_kernels(&self) -> Vec<&ComputeFlow> {
        let kernels = self.kernels.as_ref().expect("voxelize() ran");
        let mut index = self.inject_index();
        let (_, inject) = kernels.inject[index]
            .as_ref()
            .expect("prepare_lighting() ran");
        let mut list = vec![inject];
        list.extend(&kernels.radiance_mips[index]);
        for _ in 0..self.bounces {
            let target = 1 - index;
            list.push(&kernels.bounce[target]);
            list.extend(&kernels.radiance_mips[target]);
            index = target;
        }
        list
    }

    // kernels

    fn grid(&self) -> &Grid {
        self.grid.as_ref().expect("allocate_grid() ran")
    }

    fn triangles(&self) -> &StorageArray {
        self.triangles.as_ref().expect("voxelize() ran")
    }

    /// `_getKernels()`.
    fn create_kernels(&self) -> Kernels {
        let grid = self.grid();
        let levels = 1..grid.levels;
        // The coarser radiance levels are either isotropic mips or
        // directionally filtered.
        let radiance_mips = [0, 1].map(|index| {
            levels
                .clone()
                .map(|level| match &grid.directional {
                    Some(directional) => self.create_directional_kernel(directional, index, level),
                    None => self.create_radiance_mip_kernel(grid.radiance(index), level),
                })
                .collect()
        });
        Kernels {
            clear: self.create_clear_kernel(),
            voxelize: self.create_voxelize_kernel(),
            resolve: self.create_resolve_kernel(),
            opacity_mips: levels
                .clone()
                .map(|level| self.create_opacity_mip_kernel(level))
                .collect(),
            radiance_mips,
            inject: [None, None],
            bounce: [self.create_bounce_kernel(0), self.create_bounce_kernel(1)],
        }
    }

    /// `_createClearKernel()`.
    fn create_clear_kernel(&self) -> ComputeFlow {
        let grid = self.grid();
        let index = instance_index();
        kernel(
            "VXGI / Clear".to_owned(),
            grid.voxel_count,
            self.voxel_count.0.clone(),
            vec![
                grid.occupancy.element(index.clone()).assign(uint(0)),
                grid.triangle_ids.element(index).assign(uint(0)),
            ],
        )
    }

    /// `_createVoxelizeKernel()`: a conservative rasterization of one
    /// triangle per invocation into the 2x2x2 sub-voxels.
    #[inline(never)]
    fn create_voxelize_kernel(&self) -> ComputeFlow {
        let grid = self.grid();
        let occupancy = grid.occupancy.to_atomic();
        let triangle_ids = grid.triangle_ids.to_atomic();
        let triangles = self.triangles();
        let bounds_min = &self.nodes.bounds_min;
        let (gx, gy) = (self.grid_size[0].0.clone(), self.grid_size[1].0.clone());
        let [sx, sy, sz] = grid.size.map(|n| n as f64 * 2.0);
        let sub_size = vec3(sx, sy, sz);

        let triangle_index = instance_index();
        let base = to_const(None, triangle_index.mul(uint(5)));
        let inv_sub_voxel = to_const(None, float(2.0).div(self.nodes.voxel_size.clone()));
        // The triangle in sub-voxel space.
        let point = |i: u32| {
            let index = if i == 0 {
                base.clone()
            } else {
                base.add(uint(i))
            };
            to_const(
                None,
                triangles
                    .element(index)
                    .xyz()
                    .sub(bounds_min.clone())
                    .mul(inv_sub_voxel.clone()),
            )
        };
        let (p0, p1, p2) = (point(0), point(1), point(2));
        let n = to_const(None, cross(p1.sub(p0.clone()), p2.sub(p0.clone())));
        let an = to_const(None, abs(n.clone()));
        let plane_normal = to_const(None, n.normalize());

        // Project along the dominant axis: swizzle so the dominant axis
        // becomes z.
        let is_z = to_const(
            None,
            an.z()
                .greater_than_equal(an.x())
                .and(an.z().greater_than_equal(an.y())),
        );
        let is_y = to_const(None, is_z.not().and(an.y().greater_than_equal(an.x())));
        let swizzle = |v: &NodeRef| {
            to_const(
                None,
                is_z.select(v.clone(), is_y.select(v.swizzle("zxy"), v.swizzle("yzx"))),
            )
        };
        let (q0, q1, q2) = (swizzle(&p0), swizzle(&p1), swizzle(&p2));
        let nq = swizzle(&n);
        let sd = swizzle(&sub_size);

        let qmin = to_const(None, min_of(q0.clone(), min_of(q1.clone(), q2.clone())));
        let qmax = to_const(None, max(q0.clone(), max(q1.clone(), q2.clone())));
        let low = |v: NodeRef| to_const(None, floor(v).to_int().max(int(0)));
        let high = |v: NodeRef, size: NodeRef| {
            to_const(None, floor(v).to_int().min(size.to_int().sub(int(1))))
        };
        let i0 = low(qmin.x());
        let i1 = high(qmax.x(), sd.x());
        let j0 = low(qmin.y());
        let j1 = high(qmax.y(), sd.y());

        // Conservative edge functions.
        let area_sign = to_const(None, sign(nq.z()));
        let edge = |a: &NodeRef, b: &NodeRef| {
            let (a, b) = (a.xy(), b.xy());
            let normal = to_const(
                None,
                vec2_join(vec![a.y().sub(b.y()), b.x().sub(a.x())]).mul(area_sign.clone()),
            );
            let bias = to_const(None, float(0.5).mul(abs(normal.x()).add(abs(normal.y()))));
            (a, normal, bias)
        };
        let edges = [edge(&q0, &q1), edge(&q1, &q2), edge(&q2, &q0)];
        let half_extent = to_const(
            None,
            float(0.5)
                .mul(abs(nq.x()).add(abs(nq.y())))
                .div(abs(nq.z())),
        );

        let mut body = vec![
            base.clone(),
            p0.clone(),
            p1.clone(),
            p2.clone(),
            n.clone(),
            an.clone(),
            plane_normal.clone(),
            is_z.clone(),
            is_y.clone(),
            q0.clone(),
            q1.clone(),
            q2.clone(),
            nq.clone(),
            sd.clone(),
            qmin.clone(),
            qmax.clone(),
            i0.clone(),
            i1.clone(),
            j0.clone(),
            j1.clone(),
            area_sign.clone(),
        ];
        for (_, normal, bias) in &edges {
            body.extend([normal.clone(), bias.clone()]);
        }
        body.push(half_extent.clone());

        // One sub-voxel of the column that the triangle's plane goes through.
        let mark = |i: &NodeRef, j: &NodeRef, k: &NodeRef| {
            let (i, j, k) = (i.clone(), j.clone(), k.clone());
            let s = to_const(
                None,
                is_z.select(
                    ivec3(i.clone(), j.clone(), k.clone()),
                    is_y.select(ivec3(j.clone(), k.clone(), i.clone()), ivec3(k, i, j)),
                ),
            );
            let voxel = to_const(None, s.div(float(2.0).to_int()).to_uvec3());
            let odd = |v: NodeRef| v.bit_and(int(1)).to_uint();
            let bit = to_const(
                None,
                odd(s.x())
                    .bit_or(odd(s.y()).shift_left(uint(1)))
                    .bit_or(odd(s.z()).shift_left(uint(2))),
            );
            let voxel_index = to_const(
                None,
                voxel.x().add(gx.mul(voxel.y().add(gy.mul(voxel.z())))),
            );
            let distance = to_const(
                None,
                abs(dot(
                    plane_normal.clone(),
                    voxel.to(Type::Vec3).mul(2.0).add(1.0).sub(p0.clone()),
                )),
            );
            let closeness = to_const(
                None,
                distance
                    .div(3f64.sqrt())
                    .one_minus()
                    .saturate()
                    .mul(CLOSENESS_LEVELS)
                    .to_uint(),
            );
            vec![
                s,
                voxel,
                bit.clone(),
                voxel_index.clone(),
                distance,
                closeness.clone(),
                atomic_or(
                    occupancy.element(voxel_index.clone()),
                    uint(1).shift_left(bit),
                ),
                // The triangle closest to the voxel centre wins, regardless
                // of the processing order.
                atomic_max(
                    triangle_ids.element(voxel_index),
                    closeness
                        .shift_left(uint(TRIANGLE_INDEX_BITS))
                        .bit_or(triangle_index.add(uint(1))),
                ),
            ]
        };

        body.push(loop_options("i", Type::I32, i0, i1, "<=", |i| {
            vec![loop_options("j", Type::I32, j0, j1, "<=", |j| {
                let c = to_const(
                    None,
                    vec2_join(vec![i.to_float().add(0.5), j.to_float().add(0.5)]),
                );
                let inside = edges
                    .iter()
                    .map(|(a, normal, bias)| {
                        dot(normal.clone(), c.sub(a.clone()))
                            .add(bias.clone())
                            .greater_than_equal(0.0)
                    })
                    .reduce(|all, one| all.and(one))
                    .expect("three edges");
                // The depth range of the triangle plane within this column.
                let wc = to_const(
                    None,
                    q0.z().sub(
                        nq.x()
                            .mul(c.x().sub(q0.x()))
                            .add(nq.y().mul(c.y().sub(q0.y())))
                            .div(nq.z()),
                    ),
                );
                let k0 = low(max(wc.sub(half_extent.clone()), qmin.z()));
                let k1 = high(min_of(wc.add(half_extent.clone()), qmax.z()), sd.z());
                vec![
                    c.clone(),
                    if_then(
                        inside,
                        vec![
                            wc,
                            k0.clone(),
                            k1.clone(),
                            loop_options("k", Type::I32, k0, k1, "<=", |k| mark(i, j, k)),
                        ],
                    ),
                ]
            })]
        }));

        kernel(
            "VXGI / Voxelize".to_owned(),
            self.triangle_len,
            self.triangle_count.0.clone(),
            body,
        )
    }

    /// `_createResolveKernel()`: opacity along each axis from the 2x2x2
    /// sub-voxel occupancy.
    fn create_resolve_kernel(&self) -> ComputeFlow {
        let grid = self.grid();
        let occupancy = grid.occupancy.to_read_only();
        let solid = self.solid.as_ref().expect("voxelize() ran");
        let index = instance_index();
        let coords = to_const(None, coords(grid.size));
        let solid_bits = solid
            .element(index.shift_right(uint(2)))
            .shift_right(index.bit_and(uint(3)).mul(uint(8)))
            .bit_and(uint(0xFF));
        let bits = to_const(None, occupancy.element(index).bit_or(solid_bits));
        let coverage = |masks: [u32; 4]| {
            masks
                .into_iter()
                .map(|mask| {
                    bits.bit_and(uint(mask))
                        .not_equal(uint(0))
                        .select(float(0.25), float(0.0))
                })
                .reduce(|sum, one| sum.add(one))
                .expect("four masks")
        };
        let opacity = vec4_join(vec![
            coverage([0x03, 0x0C, 0x30, 0xC0]),
            coverage([0x05, 0x0A, 0x50, 0xA0]),
            coverage([0x11, 0x22, 0x44, 0x88]),
            bits.count_one_bits().to_float().div(8.0),
        ]);
        let target = storage_texture_3d(&grid.opacity).set_access(StorageAccess::WriteOnly);
        kernel(
            "VXGI / Resolve".to_owned(),
            grid.voxel_count,
            self.voxel_count.0.clone(),
            vec![
                coords.clone(),
                bits.clone(),
                texture_store(&target, coords, opacity),
            ],
        )
    }

    /// `_createOpacityMipKernel( level )`: along each axis the two children
    /// are combined, across the axis they are averaged.
    fn create_opacity_mip_kernel(&self, level: usize) -> ComputeFlow {
        let grid = self.grid();
        let (source, target) = mip_pair(&grid.opacity, level - 1, level);
        let size = grid.level_size(level);
        let count = size.iter().product();
        let coords = to_const(None, coords(size));
        let base = to_const(None, coords.mul(uint(2)).to_ivec3());
        let children: Vec<NodeRef> = (0..8)
            .map(|i| to_const(None, source.load(base.add(child_offset(i)))))
            .collect();

        let child = |x: usize, y: usize, z: usize| &children[x + y * 2 + z * 4];
        let combine = |a: NodeRef, b: NodeRef| a.one_minus().mul(b.one_minus()).one_minus();
        let (mut x, mut y, mut z) = (float(0.0), float(0.0), float(0.0));
        for a in 0..2 {
            for b in 0..2 {
                x = x.add(combine(child(0, a, b).x(), child(1, a, b).x()));
                y = y.add(combine(child(a, 0, b).y(), child(a, 1, b).y()));
                z = z.add(combine(child(a, b, 0).z(), child(a, b, 1).z()));
            }
        }
        let occupied = children
            .iter()
            .fold(float(0.0), |sum, child| sum.add(child.w()));

        let mut body = vec![coords.clone(), base];
        body.extend(children.iter().cloned());
        body.push(texture_store(
            &target,
            coords,
            vec4_join(vec![
                x.mul(0.25),
                y.mul(0.25),
                z.mul(0.25),
                occupied.mul(0.125),
            ]),
        ));
        kernel(
            format!("VXGI / Opacity / Mip {level}"),
            count,
            uint(count as u32),
            body,
        )
    }

    /// `_createRadianceMipKernel( radianceTexture, level )`.
    fn create_radiance_mip_kernel(&self, radiance: &Data3DTexture, level: usize) -> ComputeFlow {
        let (source, target) = mip_pair(radiance, level - 1, level);
        let size = self.grid().level_size(level);
        let count = size.iter().product();
        let coords = to_const(None, coords(size));
        let base = to_const(None, coords.mul(uint(2)).to_ivec3());
        let sum = (0..8).fold(vec4(0.0, 0.0, 0.0, 0.0), |sum, i| {
            sum.add(source.load(base.add(child_offset(i))))
        });
        kernel(
            format!("VXGI / Radiance / Mip {level}"),
            count,
            uint(count as u32),
            vec![
                coords.clone(),
                base,
                texture_store(&target, coords, sum.mul(0.125)),
            ],
        )
    }

    /// `_createDirectionalKernel( index, level )`: the light that travels
    /// each of the six ways out of a coarser voxel.
    ///
    /// A child holds the radiance of its surfaces facing the direction
    /// premultiplied by their weight (rgb) and the weight (a). At the finest
    /// level a voxel only counts for a direction if its surface faces against
    /// it, so a surface parallel to the axis does not mix in. The front child
    /// hides the back child by its opacity along the axis.
    fn create_directional_kernel(
        &self,
        directional: &DirectionalGrid,
        index: usize,
        level: usize,
    ) -> ComputeFlow {
        let grid = self.grid();
        let size = grid.level_size(level);
        let count = size.iter().product();
        let texture = grid.directional(index).expect("directional radiance");
        let radiance = grid.radiance(index);
        // Level n of the volume is level n - 1 of the half resolution
        // directional texture.
        let source = (level > 1).then(|| {
            storage_texture_3d(texture)
                .set_access(StorageAccess::ReadOnly)
                .set_mip_level(level as u32 - 2)
        });
        let target = storage_texture_3d(texture)
            .set_access(StorageAccess::WriteOnly)
            .set_mip_level(level as u32 - 1);
        let block_width = size[0] as i64;

        let coords = to_const(None, coords(size));
        let base = to_const(None, coords.mul(uint(2)).to_ivec3());
        let mut body = vec![coords.clone(), base.clone()];
        let mut opacity = Vec::new();
        let mut surface = Vec::new();
        for i in 0..8 {
            let texel = base.add(child_offset(i));
            let value = to_const(
                None,
                texture_3d_load_level(&grid.opacity, texel.clone(), float(level as f64 - 1.0)),
            );
            body.push(value.clone());
            opacity.push(value);
            if level == 1 {
                let normal = to_const(
                    None,
                    texture_3d_load(&directional.normal, texel.clone())
                        .xyz()
                        .mul(2.0)
                        .sub(1.0),
                );
                let light = to_const(None, texture_3d_load(radiance, texel));
                body.extend([normal.clone(), light.clone()]);
                surface.push((normal, light));
            }
        }

        for (direction, (axis, sign)) in DIRECTIONS.into_iter().enumerate() {
            let direction = direction as i64;
            let travel = |a: usize| if a == axis { sign as f64 } else { 0.0 };
            let travel = vec3(travel(0), travel(1), travel(2));
            // The block's offset in the finer level.
            let block = ivec3(int(direction * block_width * 2), int(0), int(0));
            let child = |i: usize| match &source {
                Some(source) => source.load(base.add(block.clone()).add(child_offset(i))),
                None => {
                    let (normal, light) = &surface[i];
                    light.mul(smoothstep(
                        float(0.0),
                        float(0.3),
                        dot(normal.clone(), travel.negate()),
                    ))
                }
            };
            let axis_opacity = |i: usize| opacity[i].swizzle(["x", "y", "z"][axis]);

            let mut sum = vec4(0.0, 0.0, 0.0, 0.0);
            for front in 0..8usize {
                // Each column along the axis is composited once, starting at
                // its front voxel.
                if (front >> axis) & 1 != usize::from(sign < 0) {
                    continue;
                }
                let back = front ^ (1 << axis);
                sum = sum
                    .add(child(front))
                    .add(child(back).mul(axis_opacity(front).one_minus()));
            }
            body.push(texture_store(
                &target,
                coords
                    .to_ivec3()
                    .add(ivec3(int(direction * block_width), int(0), int(0))),
                sum.mul(0.25),
            ));
        }
        kernel(
            format!("VXGI / Directional / Mip {level}"),
            count,
            uint(count as u32),
            body,
        )
    }

    /// `_surface( coords, triangleId )`: the voxel's triangle, and the
    /// statements that read it. `emissive` is not among them, since only the
    /// injection uses it.
    fn surface(&self, coords: &NodeRef, triangle_id: NodeRef) -> Surface {
        let triangles = self.triangles();
        let base = to_const(
            None,
            triangle_id
                .bit_and(uint(TRIANGLE_INDEX_MASK))
                .sub(uint(1))
                .mul(uint(5)),
        );
        let element = |i: u32| triangles.element(base.add(uint(i)));
        let a = to_const(None, triangles.element(base.clone()).xyz());
        let b = to_const(None, element(1).xyz());
        let c = to_const(None, element(2).xyz());
        let albedo = to_const(None, element(3));
        let emissive = to_const(None, element(4).xyz());
        let normal = to_var(None, cross(b.sub(a.clone()), c.sub(a.clone())).normalize());
        // The back side.
        let flip = normal.assign(
            albedo
                .w()
                .equal(1.0)
                .select(normal.negate(), normal.clone()),
        );
        let position = to_const(
            None,
            self.nodes.bounds_min.add(
                coords
                    .to(Type::Vec3)
                    .add(0.5)
                    .mul(self.nodes.voxel_size.clone()),
            ),
        );
        Surface {
            corners: vec![base, a, b, c, albedo.clone()],
            orientation: vec![normal.clone(), flip, position.clone()],
            position,
            normal,
            albedo,
            emissive,
        }
    }

    /// `_createInjectKernel( renderer, index )`: the light every surface
    /// voxel gives off, one specialized block per light.
    fn create_inject_kernel(&self, index: usize) -> ComputeFlow {
        let grid = self.grid();
        let voxel = instance_index();
        let occupancy = grid.occupancy.to_read_only();
        let triangle_ids = grid.triangle_ids.to_read_only();
        let write = |texture: &Data3DTexture| {
            storage_texture_3d(texture).set_access(StorageAccess::WriteOnly)
        };

        let coords = to_const(None, coords(grid.size));
        let bits = to_const(None, occupancy.element(voxel.clone()));
        let result = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
        let encoded_normal = grid
            .directional
            .as_ref()
            .map(|_| to_var(None, vec4(0.0, 0.0, 0.0, 0.0)));

        let surface = self.surface(&coords, triangle_ids.element(voxel));
        let mut lit = surface.corners.clone();
        lit.push(surface.emissive.clone());
        lit.extend(surface.orientation.iter().cloned());
        if let Some(encoded) = &encoded_normal {
            lit.push(encoded.assign(vec4_join(vec![
                surface.normal.mul(0.5).add(0.5),
                float(1.0),
            ])));
        }
        let irradiance = to_var(None, vec3(0.0, 0.0, 0.0));
        lit.push(irradiance.clone());
        for (i, light) in self.lights.iter().enumerate() {
            lit.extend(self.inject_light(i, light, &surface, &irradiance));
        }
        let occupied = to_const(None, bits.count_one_bits().to_float().div(8.0));
        let radiance = surface
            .albedo
            .xyz()
            .mul(irradiance)
            .div(pi())
            .add(surface.emissive.clone());
        lit.push(occupied.clone());
        lit.push(result.assign(vec4_join(vec![radiance.mul(occupied.clone()), occupied])));

        let mut body = vec![coords.clone(), bits.clone(), result.clone()];
        body.extend(encoded_normal.clone());
        body.push(if_then(bits.not_equal(uint(0)), lit));
        body.push(texture_store(
            &write(&grid.direct),
            coords.clone(),
            result.clone(),
        ));
        body.push(texture_store(
            &write(grid.radiance(index)),
            coords.clone(),
            result,
        ));
        if let (Some(directional), Some(encoded)) = (&grid.directional, encoded_normal) {
            body.push(texture_store(&write(&directional.normal), coords, encoded));
        }
        kernel(
            "VXGI / Inject".to_owned(),
            grid.voxel_count,
            self.voxel_count.0.clone(),
            body,
        )
    }

    /// One light's block of the inject kernel.
    #[inline(never)]
    fn inject_light(
        &self,
        i: usize,
        light: &InjectedLight,
        surface: &Surface,
        irradiance: &NodeRef,
    ) -> Vec<NodeRef> {
        let Surface {
            position,
            normal,
            albedo,
            ..
        } = surface;
        let slot = |n: usize| to_const(None, self.lights_node.element_vec4(i * 4 + n));
        let (l0, l1, l2, l3) = (slot(0), slot(1), slot(2), slot(3));
        let light_direction = to_var(None, vec3(0.0, 0.0, 0.0));
        let light_distance = to_var(None, float(1e10));
        let attenuation = to_var(None, float(1.0));

        // `toConst()` declares a const where it is first read, and the
        // builder leaves out one that nothing reads.
        let mut body = Vec::new();
        if light.kind != 0 || matches!(light.shadow, Some(ShadowTexture::Cube(_))) {
            body.push(l0.clone());
        }
        body.extend([l1.clone(), l2.clone()]);
        if light.kind == 2 {
            body.push(l3.clone());
        }
        body.extend([
            light_direction.clone(),
            light_distance.clone(),
            attenuation.clone(),
        ]);

        if light.kind == 0 {
            body.push(light_direction.assign(l1.xyz()));
        } else {
            let light_vector = to_const(None, l0.xyz().sub(position.clone()));
            body.extend([
                light_vector.clone(),
                light_distance.assign(length(light_vector.clone())),
                light_direction.assign(light_vector.div(light_distance.clone())),
                attenuation.assign(distance_attenuation(light_distance.clone(), l1.w(), l2.w())),
            ]);
            if light.kind == 2 {
                body.push(attenuation.mul_assign(smoothstep(
                    l3.x(),
                    l3.y(),
                    dot(l1.xyz(), light_direction.negate()),
                )));
            }
        }

        let ndl = to_var(None, dot(normal.clone(), light_direction.clone()));
        body.extend([
            ndl.clone(),
            ndl.assign(
                albedo
                    .w()
                    .equal(2.0)
                    .select(abs(ndl.clone()), max(ndl.clone(), float(0.0))),
            ),
        ]);

        let visibility = to_var(None, float(1.0));
        let mut facing = vec![visibility.clone()];
        let voxel_size = &self.nodes.voxel_size;
        let shadow_position = to_const(None, position.add(normal.mul(voxel_size.clone())));
        let params = &self.shadow_params[i].0;
        let passes =
            |depth_test: NodeRef| visibility.assign(depth_test.select(float(1.0), float(0.0)));
        match &light.shadow {
            None => {
                // No shadow map: trace a visibility cone through the volume.
                let tracer = ConeTracer {
                    volume: self.nodes.clone(),
                    opacity: self.grid().opacity.clone(),
                    radiance: None,
                    directional: None,
                    max_steps: 256,
                };
                let origin = to_const(None, position.add(normal.mul(voxel_size.mul(1.5))));
                let cone = tracer.trace(
                    &origin,
                    &light_direction,
                    &self.shadow_cone_angle_node.mul(0.5).radians().tan(),
                    light_distance.sub(voxel_size.clone()),
                    None,
                );
                facing.push(origin);
                facing.extend(cone.statements);
                facing.push(visibility.assign(cone.alpha.one_minus()));
            }
            Some(ShadowTexture::Cube(map)) => {
                // Point light: a cube shadow map addressed by the
                // light-to-voxel vector.
                let (bias, near, far) = (params.x(), params.y(), params.z());
                let light_to_voxel = to_const(None, shadow_position.sub(l0.xyz()));
                let abs_vector = to_const(None, abs(light_to_voxel.clone()));
                let view_z = to_const(
                    None,
                    max(max(abs_vector.x(), abs_vector.y()), abs_vector.z()),
                );
                let negative = to_const(None, view_z.negate());
                let direction = to_const(None, light_to_voxel.normalize());
                let depth = cube_shadow_map_depth(map, direction.clone());
                let depth_test = {
                    let (negative, near, far) = (negative.clone(), near.clone(), far.clone());
                    by_depth_direction(Type::Bool, move |reversed| {
                        let (view_z, near, far) = (negative.clone(), near.clone(), far.clone());
                        if reversed {
                            view_z_to_reversed_perspective_depth(view_z, near, far)
                                .sub(bias.clone())
                                .greater_than_equal(depth.clone())
                        } else {
                            view_z_to_perspective_depth(view_z, near, far)
                                .add(bias.clone())
                                .less_than_equal(depth.clone())
                        }
                    })
                };
                facing.extend([
                    shadow_position,
                    light_to_voxel,
                    abs_vector,
                    view_z.clone(),
                    if_then(
                        view_z
                            .greater_than_equal(near)
                            .and(view_z.less_than_equal(far)),
                        vec![negative, direction, passes(depth_test)],
                    ),
                ]);
            }
            Some(ShadowTexture::Planar(map)) => {
                // Directional and spot lights: a 2D shadow map addressed by
                // the shadow matrix.
                let clip = to_const(
                    None,
                    self.shadow_matrices[i]
                        .0
                        .mul(vec4_join(vec![shadow_position.clone(), float(1.0)])),
                );
                let coord = to_const(None, clip.xyz().div(clip.w()));
                let uv = to_const(None, vec2_join(vec![coord.x(), coord.y().one_minus()]));
                let within = |v: NodeRef| v.greater_than_equal(0.0).and(v.less_than_equal(1.0));
                let inside = to_const(
                    None,
                    within(uv.x())
                        .and(uv.y().greater_than_equal(0.0))
                        .and(uv.y().less_than_equal(1.0))
                        .and(coord.z().greater_than_equal(0.0))
                        .and(coord.z().less_than_equal(1.0)),
                );
                let depth = shadow_map_depth(map, uv.clone());
                let depth_test = {
                    let (z, bias) = (coord.z(), params.x());
                    by_depth_direction(Type::Bool, move |reversed| {
                        if reversed {
                            z.sub(bias.clone()).greater_than_equal(depth.clone())
                        } else {
                            z.add(bias.clone()).less_than_equal(depth.clone())
                        }
                    })
                };
                facing.extend([
                    shadow_position,
                    clip,
                    coord.clone(),
                    uv,
                    inside.clone(),
                    if_then(inside, vec![passes(depth_test)]),
                ]);
            }
        }
        facing.push(
            irradiance.add_assign(
                l2.xyz()
                    .mul(attenuation.mul(ndl.clone()).mul(visibility.clone())),
            ),
        );
        body.push(if_then(
            ndl.greater_than(0.0).and(attenuation.greater_than(0.0)),
            facing,
        ));
        body
    }

    /// `_createBounceKernel( index )`: the direct light, and what eight cones
    /// per surface voxel gather from the other radiance texture.
    fn create_bounce_kernel(&self, index: usize) -> ComputeFlow {
        let grid = self.grid();
        let voxel = instance_index();
        let occupancy = grid.occupancy.to_read_only();
        let triangle_ids = grid.triangle_ids.to_read_only();
        let tracer = ConeTracer {
            volume: self.nodes.clone(),
            opacity: grid.opacity.clone(),
            radiance: Some(grid.radiance(1 - index).clone()),
            directional: grid.directional(1 - index).cloned(),
            max_steps: 128,
        };
        let coords = to_const(None, coords(grid.size));
        let bits = to_const(None, occupancy.element(voxel.clone()));
        let result = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));

        let surface = self.surface(&coords, triangle_ids.element(voxel.clone()));
        let [x, y, z] = grid.size.map(|n| n as f64);
        let direct = to_const(
            None,
            texture_3d_level(
                &grid.direct,
                coords.to(Type::Vec3).add(0.5).div(vec3(x, y, z)),
                float(0.0),
            ),
        );
        let rotation = to_const(None, hash(voxel));
        let origin = to_const(
            None,
            surface
                .position
                .add(surface.normal.mul(self.nodes.voxel_size.mul(1.5))),
        );
        let gathered = tracer.gather(&Gather {
            origin: &origin,
            normal: &surface.normal,
            cone_count: ConeCount::Fixed(BOUNCE_CONE_COUNT),
            tan_half_angle: &self.bounce_cone_angle_node.mul(0.5).radians().tan(),
            max_distance: &self.trace_distance_node(),
            rotation: &rotation,
            elevation: &float(0.5),
            ao_distance: None,
        });
        let mut lit = surface.corners.clone();
        lit.extend(surface.orientation.iter().cloned());
        lit.extend([direct.clone(), rotation, origin.clone()]);
        lit.extend(gathered.statements);
        let bounce = surface.albedo.xyz().mul(gathered.color);
        lit.push(result.assign(vec4_join(vec![
            direct.xyz().add(bounce.mul(direct.w())),
            direct.w(),
        ])));

        let target = storage_texture_3d(grid.radiance(index)).set_access(StorageAccess::WriteOnly);
        kernel(
            "VXGI / Bounce".to_owned(),
            grid.voxel_count,
            self.voxel_count.0.clone(),
            vec![
                coords.clone(),
                bits.clone(),
                result.clone(),
                if_then(bits.not_equal(uint(0)), lit),
                texture_store(&target, coords, result),
            ],
        )
    }
}

/// `_surface()`'s result.
struct Surface {
    /// The record's index, its corners and `albedo`.
    corners: Vec<NodeRef>,
    /// `normal`, its flip to the visible side, and `position`.
    orientation: Vec<NodeRef>,
    position: NodeRef,
    normal: NodeRef,
    /// The albedo, with the side in `w`.
    albedo: NodeRef,
    emissive: NodeRef,
}

/// `_voxelize()`'s grid setup.
#[derive(Debug, PartialEq)]
struct GridLayout {
    voxel_size: f64,
    size: [usize; 3],
    levels: usize,
}

fn grid_layout(size: &Vector3, resolution: usize) -> GridLayout {
    let resolution = resolution.max(8);
    let voxel_size = size.x.max(size.y).max(size.z) / resolution as f64;
    let levels = (resolution.ilog2() as i64 - 2).clamp(1, 8) as u32;
    let multiple = 1usize << (levels - 1);
    let axis = |length: f64| {
        let voxels = (length / voxel_size).ceil() as usize + 2;
        voxels.div_ceil(multiple) * multiple
    };
    let size = [axis(size.x), axis(size.y), axis(size.z)];
    GridLayout {
        voxel_size,
        size,
        levels: levels.min(size[0].max(size[1]).ilog2() + 1) as usize,
    }
}

/// `Fn( () => { If( instanceIndex.lessThan( count ), … ) } )().compute( n
/// ).setName( name )`.
fn kernel(name: String, count: usize, bound: NodeRef, body: Vec<NodeRef>) -> ComputeFlow {
    let mut flow = ComputeFlow::new(
        vec![if_then(instance_index().less_than(bound), body)],
        count,
    );
    flow.name = Some(name);
    flow
}

fn dispatch(renderer: &mut Renderer, kernel: &ComputeFlow) {
    renderer
        .compute(kernel)
        .expect("three-rs: a VXGI kernel has an invocation count");
}

/// `_coords( instanceIndex, size )`.
fn coords([x, y, _]: [usize; 3]) -> NodeRef {
    let index = instance_index();
    let (x, y) = (x as u32, y as u32);
    uvec3(
        index.modulo(uint(x)),
        index.div(uint(x)).modulo(uint(y)),
        index.div(uint(x * y)),
    )
}

/// The `i`-th of a voxel's eight children in the finer level, x fastest.
fn child_offset(i: usize) -> NodeRef {
    let bit = |axis: usize| int((i >> axis & 1) as i64);
    ivec3(bit(0), bit(1), bit(2))
}

/// `MipStorageTexture3DNode` twice: one level to read, one to write.
fn mip_pair(
    texture: &Data3DTexture,
    source: usize,
    target: usize,
) -> (
    crate::nodes::tsl::StorageTextureNode,
    crate::nodes::tsl::StorageTextureNode,
) {
    (
        storage_texture_3d(texture)
            .set_access(StorageAccess::ReadOnly)
            .set_mip_level(source as u32),
        storage_texture_3d(texture)
            .set_access(StorageAccess::WriteOnly)
            .set_mip_level(target as u32),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `webgpu_vxgi`'s Cornell box at 64: three's kernels name a 72 x 56 x 72
    /// grid and stop at mip 3.
    #[test]
    fn the_grid_pads_the_scene_and_halves_evenly() {
        let layout = grid_layout(&Vector3::new(20.0, 15.5, 20.0), 64);
        assert_eq!(
            layout,
            GridLayout {
                voxel_size: 0.3125,
                size: [72, 56, 72],
                levels: 4,
            }
        );
    }

    /// The resolution is at least 8, which leaves no mips.
    #[test]
    fn a_tiny_resolution_is_raised_to_eight() {
        let layout = grid_layout(&Vector3::new(8.0, 4.0, 1.0), 1);
        assert_eq!(
            layout,
            GridLayout {
                voxel_size: 1.0,
                size: [10, 6, 3],
                levels: 1,
            }
        );
    }
}
