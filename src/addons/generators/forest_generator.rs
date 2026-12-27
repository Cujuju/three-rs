//! Port of `three.js/examples/jsm/generators/ForestGenerator.js`.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use super::{bump_normal, create_random, TerrainGenerator};
use crate::addons::improved_noise::ImprovedNoise;
use crate::core::{BufferAttribute, BufferGeometry, Object3D, ObjectRef};
use crate::geometries::icosahedron_geometry;
use crate::materials::MeshStandardNodeMaterial;
use crate::math::{Color, Vector3};
use crate::nodes::materialx::mx_noise_float;
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    attribute, block, color, distance, float, if_then, mix, position_local, position_world,
    smoothstep, step, to_var, uniform_settable,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::{Group, InstancedMesh};

/// The ground a [`ForestGenerator`] plants on: what three asks a "compatible
/// terrain object" for.
pub trait ForestTerrain {
    /// `terrain.parameters.size`: world units across the square patch.
    fn size(&self) -> f64;
    /// `terrain.minY`.
    fn min_y(&self) -> f64;
    /// `terrain.maxY`.
    fn max_y(&self) -> f64;
    /// `terrain.sampleHeight( x, z )`.
    fn sample_height(&self, x: f64, z: f64) -> f64;
    /// `terrain.sampleSlope( x, z )`: the surface normal's `y`.
    fn sample_slope(&self, x: f64, z: f64) -> f64;
}

impl ForestTerrain for TerrainGenerator {
    fn size(&self) -> f64 {
        self.parameters.size
    }
    fn min_y(&self) -> f64 {
        self.min_y
    }
    fn max_y(&self) -> f64 {
        self.max_y
    }
    fn sample_height(&self, x: f64, z: f64) -> f64 {
        TerrainGenerator::sample_height(self, x, z)
    }
    fn sample_slope(&self, x: f64, z: f64) -> f64 {
        TerrainGenerator::sample_slope(self, x, z)
    }
}

/// `ForestGenerator.defaults`.
#[derive(Clone, Debug, PartialEq)]
pub struct ForestGeneratorParameters {
    /// The placement's random stream; 0 reads as 1.
    pub seed: u32,
    /// Trees to plant, in the one instanced draw call.
    pub count: usize,
    /// Icosphere subdivision; 0 welds to 12 vertices.
    pub detail: usize,
    /// Base half-width of a tree, in world units.
    pub radius: f64,
    /// Base height of a tree.
    pub height: f64,
    /// Lumpiness of the hull.
    pub distortion: f64,
    /// How far the base point is pushed under the surface.
    pub sink: f64,
    /// The bottom of the normalised-altitude band the forest occupies.
    pub altitude_min: f64,
    /// The top of that band.
    pub altitude_max: f64,
    /// Minimum surface flatness; steeper ground stays bare.
    pub min_slope: f64,
    /// Patch and clearing scale.
    pub density_frequency: f64,
    /// The smallest tree.
    pub min_scale: f64,
    /// The largest tree; most are nearer `min_scale`.
    pub max_scale: f64,
    /// The distance within which every tree is drawn. The initial value of
    /// [`ForestGenerator::from`].
    pub from: f64,
    /// The distance past which none is; the band between thins out at random.
    /// The initial value of [`ForestGenerator::to`].
    pub to: f64,
    /// Whether the canopy casts and receives shadows.
    pub cast_shadow: bool,
}

impl Default for ForestGeneratorParameters {
    fn default() -> Self {
        Self {
            seed: 1,
            count: 500_000,
            detail: 0,
            radius: 1.3,
            height: 4.0,
            distortion: 0.5,
            sink: 0.4,
            altitude_min: 0.12,
            altitude_max: 0.46,
            min_slope: 0.55,
            density_frequency: 0.012,
            min_scale: 0.7,
            max_scale: 1.8,
            from: 300.0,
            to: 620.0,
            cast_shadow: false,
        }
    }
}

/// Carpets a terrain with trees in a single instanced draw call.
///
/// Each tree is a distorted icosphere with a baked crown gradient. Altitude,
/// slope and a density mask control placement; rotation and scale vary between
/// trees.
///
/// ```no_run
/// # use three_rs::addons::generators::*;
/// # let scene = three_rs::Scene::new();
/// # let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters::default());
/// # scene.add(&terrain.build());
/// let mut forest = ForestGenerator::new(ForestGeneratorParameters::default());
/// scene.add(&forest.build(&terrain));
/// ```
pub struct ForestGenerator {
    /// `this.parameters`: read by the next [`build`](Self::build).
    pub parameters: ForestGeneratorParameters,
    /// `this.from`: the near end of the distance cull, live.
    pub from: SettableValue,
    /// `this.to`: the far end of the distance cull, live.
    pub to: SettableValue,
    /// `this._cameraPosition`. Not the `cameraPosition` node, which is the
    /// light's in the shadow pass and would cull the wrong trees there.
    camera_position: SettableValue,
    /// `this.material`, shared by every forest this generator builds.
    pub material: MeshStandardNodeMaterial,
    /// `this.mesh`, `None` before the first build.
    pub mesh: Option<ObjectRef>,
    /// `this.group`, `None` before the first build.
    pub group: Option<ObjectRef>,
}

impl ForestGenerator {
    /// `new ForestGenerator( parameters )`.
    pub fn new(parameters: ForestGeneratorParameters) -> Self {
        let (from_node, from) = uniform_settable(Type::F32, vec![parameters.from]);
        let (to_node, to) = uniform_settable(Type::F32, vec![parameters.to]);
        let (camera_node, camera_position) = uniform_settable(Type::Vec3, vec![0.0; 3]);
        Self {
            parameters,
            from,
            to,
            camera_position,
            material: create_forest_material(from_node, to_node, camera_node),
            mesh: None,
            group: None,
        }
    }

    /// `forest.build( terrain )`: a new group named `Forest` holding the one
    /// `InstancedMesh`. The caller takes the previous group out of its scene.
    pub fn build(&mut self, terrain: &impl ForestTerrain) -> ObjectRef {
        let p = &self.parameters;
        let mut geometry = blob_geometry(p);
        let size = terrain.size();
        let min_y = terrain.min_y();
        let span = terrain.max_y() - terrain.min_y();

        let mut random = create_random(p.seed);
        // A low-frequency field that breaks the forest into patches.
        let perlin = ImprovedNoise::new();
        let density_offset = [
            random.draw() * 256.0,
            random.draw() * 256.0,
            random.draw() * 256.0,
        ];
        let density_at = |x: f64, z: f64| {
            smooth_blend(
                -0.12,
                0.22,
                perlin.noise(
                    x * p.density_frequency + density_offset[0],
                    z * p.density_frequency + density_offset[1],
                    density_offset[2],
                ),
            )
        };

        // The cull threshold and the regional tint draw from a stream of their
        // own, so they do not move the trees.
        let mut cull_random = create_random(p.seed ^ 0x9e37_79b9);
        let region_offset = [
            cull_random.draw() * 256.0,
            cull_random.draw() * 256.0,
            cull_random.draw() * 256.0,
        ];

        let mut matrices = Vec::with_capacity(p.count);
        let mut cull_data = vec![0.0_f32; p.count * 4];
        let mut region_data = vec![0.0_f32; p.count];
        let mut dummy = Object3D::default();
        let mut attempts = 0;
        // Give up rather than hang if the band is too small.
        let max_attempts = p.count * 14;
        while matrices.len() < p.count && attempts < max_attempts {
            attempts += 1;
            let x = (random.draw() - 0.5) * size;
            let z = (random.draw() - 0.5) * size;
            let y = terrain.sample_height(x, z);
            let altitude = (y - min_y) / span;
            if altitude < p.altitude_min || altitude > p.altitude_max {
                continue;
            }
            if terrain.sample_slope(x, z) < p.min_slope {
                continue;
            }
            // Feathered out at the top, so the treeline scatters.
            let mut density = density_at(x, z);
            density *= smooth_blend(p.altitude_max, p.altitude_max - 0.14, altitude);
            if random.draw() >= density {
                continue;
            }

            dummy.position.set(x, y - p.sink, z);
            let lean_x = (random.draw() - 0.5) * 0.12;
            let yaw = random.draw() * PI * 2.0;
            let lean_z = (random.draw() - 0.5) * 0.12;
            dummy.set_rotation(lean_x, yaw, lean_z);

            // The squared bias makes most trees small.
            let s = p.min_scale + random.draw() * random.draw() * (p.max_scale - p.min_scale);
            let sx = s * (0.85 + random.draw() * 0.3);
            let sz = s * (0.85 + random.draw() * 0.3);
            dummy.scale.set(sx, s, sz);
            dummy.update_matrix();

            let placed = matrices.len();
            cull_data[placed * 4..placed * 4 + 4].copy_from_slice(&[
                x as f32,
                dummy.position.y as f32,
                z as f32,
                cull_random.draw() as f32,
            ]);
            region_data[placed] = (perlin.noise(
                x * 0.02 + region_offset[0],
                z * 0.02 + region_offset[1],
                region_offset[2],
            ) * 0.6
                + 0.5)
                .clamp(0.0, 1.0) as f32;
            matrices.push(dummy.matrix);
        }

        geometry.set_attribute("cull", BufferAttribute::new_instanced(cull_data, 4));
        geometry.set_attribute("region", BufferAttribute::new_instanced(region_data, 1));
        let mesh = InstancedMesh::new(Rc::new(geometry), self.material.clone(), p.count);
        {
            let mut mesh = mesh.borrow_mut();
            mesh.cast_shadow = p.cast_shadow;
            mesh.receive_shadow = p.cast_shadow;
            let instances = mesh
                .payload
                .instanced_mesh_mut()
                .expect("three-rs: InstancedMesh::new makes an instanced mesh");
            for (i, matrix) in matrices.iter().enumerate() {
                instances.set_matrix_at(i, matrix);
            }
            instances.count = matrices.len();
            // Three computes it at the first frustum test; the port's test
            // takes the one tree's sphere when nobody has.
            instances.compute_bounding_sphere();
        }

        let group = Group::new();
        group.borrow_mut().name = "Forest".into();
        group.add(&mesh);
        self.mesh = Some(mesh);
        self.group = Some(group.clone());
        group
    }

    /// `forest.setCameraPosition( position )`: call it each frame, so the
    /// distance cull follows the camera.
    pub fn set_camera_position(&self, position: &Vector3) {
        self.camera_position.set(position.to_array().to_vec());
    }
}

/// `smoothBlend( edge0, edge1, x )`, whose edges may run either way.
fn smooth_blend(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `blobNoise( x, y, z )`: a smooth low-frequency lump over the unit sphere.
fn blob_noise(x: f64, y: f64, z: f64) -> f64 {
    (x * 3.1).sin() * (y * 2.7 + 1.3).sin() * (z * 3.5 + 2.1).sin()
}

/// `blobGeometry( p )`: an icosphere squashed into a lumpy, tapered teardrop
/// with its base at `y = 0`, normals that point up and out, and an `ao` that
/// runs from 0 at the base to 1 at the crown.
fn blob_geometry(p: &ForestGeneratorParameters) -> BufferGeometry {
    let sphere = icosahedron_geometry(1.0, p.detail);
    let corners = sphere
        .position()
        .expect("three-rs: an icosahedron has positions");

    // `mergeVertices( geometry )` with only `position` left on the geometry:
    // two corners weld when each component quantises to the same step of the
    // default `1e-4` tolerance, and the first of them is kept.
    let mut welded: HashMap<[i64; 3], u32> = HashMap::new();
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut indices = Vec::with_capacity(corners.count());
    for i in 0..corners.count() {
        let point = [corners.get_x(i), corners.get_y(i), corners.get_z(i)];
        let key = point.map(|v| (v * 1e4 + 0.5).trunc() as i64);
        let index = *welded.entry(key).or_insert_with(|| {
            points.push(point);
            points.len() as u32 - 1
        });
        indices.push(index);
    }

    let mut positions = Vec::with_capacity(points.len() * 3);
    let mut normals = Vec::with_capacity(points.len() * 3);
    let mut ao = Vec::with_capacity(points.len());
    for [ux, uy, uz] in points {
        let h = (uy + 1.0) / 2.0;
        let taper = 1.0 - 0.62 * h;
        let lump = 1.0 + p.distortion * blob_noise(ux, uy, uz);
        let r = taper * lump;
        positions.extend([
            (ux * r * p.radius) as f32,
            (h * p.height) as f32,
            (uz * r * p.radius) as f32,
        ]);
        let inv = 1.0 / (ux * ux + 0.55 * 0.55 + uz * uz).sqrt();
        normals.extend([(ux * inv) as f32, (0.55 * inv) as f32, (uz * inv) as f32]);
        ao.push(h as f32);
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry.set_attribute("ao", BufferAttribute::new(ao, 1));
    geometry.set_index(&indices);
    geometry
}

/// `createForestMaterial( from, to, camPos )`: the one material every tree
/// shares. A deep green in the recesses rises to a sunlit crown, mottled by a
/// 3D noise that also bumps the normal; the noise is skipped on the far canopy.
///
/// `from` and `to` are the two ends of the distance cull and `camera_position`
/// the main camera's position.
pub fn create_forest_material(
    from: NodeRef,
    to: NodeRef,
    camera_position: NodeRef,
) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 0.88, 0.0);

    // The tree's position and a random threshold.
    let cull = attribute("cull", Type::Vec4);
    let d = distance(cull.xyz(), &camera_position);
    // Past its threshold a tree collapses to a point. `positionLocal` already
    // has the instance transform in it, so that point is the origin.
    let t = d.sub(&from).div(to.sub(&from));
    material.position_node = Some(position_local().mul(step(t, cull.w())));

    let ao = attribute("ao", Type::F32);
    let region = attribute("region", Type::F32);
    let deep = mix(color(0x1d3318), color(0x2e4420), &region);
    let bright = mix(color(0x4c6a2e), color(0x6e8a40), &region);

    let detail_fade = smoothstep(280.0, 25.0, distance(position_world(), &camera_position));
    let c = to_var(None, float(0.0));
    let clump = block(
        vec![
            c.clone(),
            if_then(
                detail_fade.greater_than(0.01),
                vec![c.assign(
                    mx_noise_float(position_world().mul(0.9), 1.0, 0.0)
                        .add(mx_noise_float(position_world().mul(3.1), 1.0, 0.0).mul(0.5))
                        .mul(&detail_fade),
                )],
            ),
        ],
        c,
    );

    let lit = ao.mul(0.5).add(0.32).add(clump.mul(0.18)).clamp(0.0, 1.0);
    material.color_node = Some(mix(deep, bright, lit));
    material.normal_node = Some(bump_normal(clump.mul(0.22), None));
    material
}
