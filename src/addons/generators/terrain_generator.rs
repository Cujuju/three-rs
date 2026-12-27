//! Port of `three.js/examples/jsm/generators/TerrainGenerator.js`.
//!
//! The arithmetic is `f64`, like JavaScript's, and the height grid and the
//! erosion's delta buffer are `f32`, like its `Float32Array`s: each store rounds
//! where three's does, so the vertices are three's to the bit.

use std::rc::Rc;

use super::{bump_normal, create_random};
use crate::addons::improved_noise::ImprovedNoise;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::MeshStandardNodeMaterial;
use crate::math::Color;
use crate::nodes::materialx::mx_noise_float;
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    block, call, camera_position, color, float, if_then, inline_fn, mix, normal_world,
    position_world, saturation, smoothstep, to_var, uniform_settable,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::{Group, Mesh};

/// `TerrainGenerator.defaults`.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainGeneratorParameters {
    /// The noise window's random stream; 0 reads as 1.
    pub seed: u32,
    /// World units across the square patch.
    pub size: f64,
    /// Grid quads per side; there are `( segments + 1 )²` vertices.
    pub segments: usize,
    /// Peak-to-valley exaggeration, in world units.
    pub height_scale: f64,
    /// Base noise frequency: the footprint of a mountain.
    pub frequency: f64,
    /// Noise octaves in the ridge sum.
    pub octaves: usize,
    /// Per-octave frequency step.
    pub lacunarity: f64,
    /// Per-octave amplitude step.
    pub gain: f64,
    /// Derivative damping: higher flattens valleys and sharpens ridges.
    pub erosion: f64,
    /// Domain-warp strength, in noise units.
    pub warp: f64,
    /// Power curve over the height, to flatten the valley floor.
    pub valley_bias: f64,
    /// Subtracted before scaling, in `0..1`, so the valley floor sinks below
    /// `y = 0`.
    pub sea_level: f64,
    /// Thermal-erosion angle of repose, as rise over run.
    pub talus: f64,
    /// Thermal-erosion iterations; 0 turns it off.
    pub talus_passes: usize,
}

impl Default for TerrainGeneratorParameters {
    fn default() -> Self {
        Self {
            seed: 1,
            size: 200.0,
            segments: 192,
            height_scale: 65.0,
            frequency: 0.01,
            octaves: 5,
            lacunarity: 1.97,
            gain: 0.5,
            erosion: 0.7,
            warp: 0.35,
            valley_bias: 1.2,
            sea_level: 0.15,
            talus: 1.0,
            talus_passes: 12,
        }
    }
}

/// Bakes a procedural mountain range into a single mesh, returned in a `Group`.
///
/// Domain-warped, derivative-damped noise shapes the ridges and thermal erosion
/// relaxes the steep slopes; the material shades grass, rock and snow from
/// altitude and slope. The baked grid stays available through
/// [`sample_height`](Self::sample_height), to place a forest or other objects on
/// the terrain.
///
/// ```no_run
/// # use three_rs::addons::generators::{TerrainGenerator, TerrainGeneratorParameters};
/// # let scene = three_rs::Scene::new();
/// let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters::default());
/// scene.add(&terrain.build());
/// ```
pub struct TerrainGenerator {
    /// `this.parameters`: read by the next [`build`](Self::build).
    pub parameters: TerrainGeneratorParameters,
    /// `this.minHeight`: the baked altitude range, fed to the shader so the
    /// colour bands follow the real valley floor and peaks.
    pub min_height: SettableValue,
    /// `this.maxHeight`.
    pub max_height: SettableValue,
    /// `this.material`, shared by every mesh this generator builds.
    pub material: MeshStandardNodeMaterial,
    /// `this.geometry`, `None` before the first build.
    pub geometry: Option<Rc<BufferGeometry>>,
    /// `this.group`, `None` before the first build.
    pub group: Option<ObjectRef>,
    /// `this.heights`: the baked grid, row by row.
    pub heights: Vec<f32>,
    /// `this.gridSize`: vertices per side of `heights`.
    pub grid_size: usize,
    /// `this.minY`.
    pub min_y: f64,
    /// `this.maxY`.
    pub max_y: f64,
}

impl TerrainGenerator {
    /// `new TerrainGenerator( parameters )`.
    pub fn new(parameters: TerrainGeneratorParameters) -> Self {
        let (min_node, min_height) = uniform_settable(Type::F32, vec![0.0]);
        let (max_node, max_height) = uniform_settable(Type::F32, vec![1.0]);
        Self {
            parameters,
            min_height,
            max_height,
            material: terrain_material(min_node, max_node),
            geometry: None,
            group: None,
            heights: Vec::new(),
            grid_size: 0,
            min_y: 0.0,
            max_y: 0.0,
        }
    }

    /// `terrain.build()`: a new group named `Terrain` holding the one mesh. The
    /// caller takes the previous group out of its scene.
    ///
    /// # Panics
    ///
    /// If `parameters.segments` is 0.
    pub fn build(&mut self) -> ObjectRef {
        let p = &self.parameters;
        assert!(p.segments > 0, "three-rs: a terrain has at least one quad");
        let n = p.segments + 1;
        let half = p.size / 2.0;
        let cell_size = p.size / p.segments as f64;
        let coord: Vec<f64> = (0..n)
            .map(|i| i as f64 / p.segments as f64 * p.size - half)
            .collect();

        let height = HeightField::new(p);
        let mut heights = Vec::with_capacity(n * n);
        for &z in &coord {
            for &x in &coord {
                heights.push(height.at(x, z) as f32);
            }
        }
        if p.talus_passes > 0 {
            thermal_erode(&mut heights, n, cell_size, p.talus, p.talus_passes);
        }

        let mut positions = Vec::with_capacity(n * n * 3);
        let mut normals = Vec::with_capacity(n * n * 3);
        let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
        let h = |ix: usize, iz: usize| f64::from(heights[iz * n + ix]);
        for iz in 0..n {
            for ix in 0..n {
                let y = h(ix, iz);
                positions.extend([coord[ix] as f32, y as f32, coord[iz] as f32]);

                // The grid's own gradient, so the alternating triangle fans
                // weigh the same.
                let (left, right) = (ix.saturating_sub(1), (ix + 1).min(n - 1));
                let (back, front) = (iz.saturating_sub(1), (iz + 1).min(n - 1));
                let nx = (h(left, iz) - h(right, iz)) / ((right - left) as f64 * cell_size);
                let nz = (h(ix, back) - h(ix, front)) / ((front - back) as f64 * cell_size);
                let length = (nx * nx + 1.0 + nz * nz).sqrt();
                normals.extend([
                    (nx / length) as f32,
                    (1.0 / length) as f32,
                    (nz / length) as f32,
                ]);
                min = min.min(y);
                max = max.max(y);
            }
        }

        // The quad diagonal flips on every other quad.
        let mut indices = Vec::with_capacity(p.segments * p.segments * 6);
        for iz in 0..p.segments {
            for ix in 0..p.segments {
                let a = (iz * n + ix) as u32;
                let (b, c) = (a + 1, a + n as u32);
                let d = c + 1;
                indices.extend(if (ix + iz) % 2 == 0 {
                    [a, c, b, b, c, d]
                } else {
                    [a, c, d, a, d, b]
                });
            }
        }

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(positions, 3));
        geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
        geometry.set_index(&indices);
        let geometry = Rc::new(geometry);

        self.heights = heights;
        self.grid_size = n;
        self.min_y = min;
        self.max_y = max;
        self.min_height.set(vec![min]);
        self.max_height.set(vec![max]);

        let mesh = Mesh::new(geometry.clone(), self.material.clone());
        {
            let mut mesh = mesh.borrow_mut();
            mesh.cast_shadow = true;
            mesh.receive_shadow = true;
        }
        let group = Group::new();
        group.borrow_mut().name = "Terrain".into();
        group.add(&mesh);

        self.geometry = Some(geometry);
        self.group = Some(group.clone());
        group
    }

    /// `terrain.sampleHeight( x, z )`: the world-space height, bilinearly
    /// interpolated from the baked grid.
    ///
    /// # Panics
    ///
    /// Before the first [`build`](Self::build), which bakes the grid.
    pub fn sample_height(&self, x: f64, z: f64) -> f64 {
        let n = self.grid_size;
        assert!(
            n > 1,
            "three-rs: TerrainGenerator::build() bakes the heights"
        );
        let p = &self.parameters;
        let segments = (n - 1) as f64;
        let half = p.size / 2.0;
        let fx = ((x + half) / p.size * segments).min(segments).max(0.0);
        let fz = ((z + half) / p.size * segments).min(segments).max(0.0);
        let ix = (fx.floor() as usize).min(n - 2);
        let iz = (fz.floor() as usize).min(n - 2);
        let (tx, tz) = (fx - ix as f64, fz - iz as f64);

        let h = |ix: usize, iz: usize| f64::from(self.heights[iz * n + ix]);
        (h(ix, iz) * (1.0 - tx) + h(ix + 1, iz) * tx) * (1.0 - tz)
            + (h(ix, iz + 1) * (1.0 - tx) + h(ix + 1, iz + 1) * tx) * tz
    }

    /// `terrain.sampleSlope( x, z )`: the normal's `y`, 1 on the flat and
    /// towards 0 on a cliff.
    ///
    /// # Panics
    ///
    /// Before the first [`build`](Self::build).
    pub fn sample_slope(&self, x: f64, z: f64) -> f64 {
        let e = self.parameters.size / (self.grid_size.max(2) - 1) as f64;
        let hx = self.sample_height(x + e, z) - self.sample_height(x - e, z);
        let hz = self.sample_height(x, z + e) - self.sample_height(x, z - e);
        2.0 * e / (hx * hx + 4.0 * e * e + hz * hz).sqrt()
    }
}

/// `heightField( p )`.
struct HeightField<'a> {
    p: &'a TerrainGeneratorParameters,
    perlin: ImprovedNoise,
    /// `ImprovedNoise`'s permutation is fixed, so a seed can only move the
    /// sample window.
    offset_x: f64,
    offset_z: f64,
    slice: f64,
}

impl<'a> HeightField<'a> {
    fn new(p: &'a TerrainGeneratorParameters) -> Self {
        let mut random = create_random(p.seed);
        Self {
            p,
            perlin: ImprovedNoise::new(),
            offset_x: random.draw() * 256.0,
            offset_z: random.draw() * 256.0,
            slice: random.draw() * 256.0,
        }
    }

    /// `warpField( x, z, zr )`: the low-frequency sum that bends the sample
    /// position.
    fn warp_field(&self, x: f64, z: f64, zr: f64) -> f64 {
        let (mut freq, mut amp, mut sum, mut norm) = (1.0, 1.0, 0.0, 0.0);
        for i in 0..2 {
            sum += amp
                * self.perlin.noise(
                    x * freq + self.offset_x,
                    z * freq + self.offset_z,
                    zr + f64::from(i) * 1.7,
                );
            norm += amp;
            freq *= self.p.lacunarity;
            amp *= self.p.gain;
        }
        sum / norm
    }

    /// `eroded( x, z )`: a fractal sum whose octaves are divided down where the
    /// running gradient is already steep.
    fn eroded(&self, x: f64, z: f64) -> f64 {
        const E: f64 = 0.004;
        let (mut sum, mut amp, mut freq) = (0.0, 1.0, 1.0);
        let (mut d_x, mut d_z) = (0.0, 0.0);
        let (mut px, mut pz) = (x, z);
        for i in 0..self.p.octaves {
            let zr = self.slice + i as f64 * 1.7;
            let bx = px * freq + self.offset_x;
            let bz = pz * freq + self.offset_z;
            let n = self.perlin.noise(bx, bz, zr);
            let nx = self.perlin.noise(bx + E, bz, zr);
            let nz = self.perlin.noise(bx, bz + E, zr);
            d_x += (nx - n) / E * freq;
            d_z += (nz - n) / E * freq;
            sum += amp * n / (1.0 + self.p.erosion * (d_x * d_x + d_z * d_z));

            // The domain turns about 37 degrees between octaves.
            (px, pz) = (0.8 * px - 0.6 * pz, 0.6 * px + 0.8 * pz);
            freq *= self.p.lacunarity;
            amp *= self.p.gain;
        }
        sum * 0.5 + 0.5
    }

    fn at(&self, world_x: f64, world_z: f64) -> f64 {
        let p = self.p;
        let (x, z) = (world_x * p.frequency, world_z * p.frequency);
        let wx = x + p.warp * self.warp_field(x + 1.3, z + 7.2, self.slice + 40.0);
        let wz = z + p.warp * self.warp_field(x + 5.2, z + 1.3, self.slice + 70.0);
        let h = (self.eroded(wx, wz) * 1.1).min(1.0).powf(p.valley_bias);
        (h - p.sea_level) * p.height_scale
    }
}

/// `thermalErode( h, N, cellSize, talus, passes )`: a cell that overhangs a
/// neighbour by more than the talus drop sheds half its steepest excess
/// downhill. The moves go through a delta buffer, so the cell order does not
/// matter to where the material ends up.
fn thermal_erode(h: &mut [f32], n: usize, cell_size: f64, talus: f64, passes: usize) {
    const CARRY: f64 = 0.5;
    let drop = talus * cell_size;
    let mut delta = vec![0.0_f32; n * n];
    for _ in 0..passes {
        delta.fill(0.0);
        for z in 0..n {
            for x in 0..n {
                let i = z * n + x;
                let hi = f64::from(h[i]);
                // A neighbour past the edge stands in as the cell itself,
                // which has no overhang.
                let neighbours = [
                    if x > 0 { i - 1 } else { i },
                    if x < n - 1 { i + 1 } else { i },
                    if z > 0 { i - n } else { i },
                    if z < n - 1 { i + n } else { i },
                ];
                let (mut sum, mut peak) = (0.0_f64, 0.0_f64);
                let excess = neighbours.map(|j| {
                    let d = if j == i {
                        0.0
                    } else {
                        (hi - f64::from(h[j]) - drop).max(0.0)
                    };
                    sum += d;
                    peak = peak.max(d);
                    d
                });
                if sum <= 0.0 {
                    continue;
                }
                let moved = CARRY * peak;
                delta[i] = (f64::from(delta[i]) - moved) as f32;
                for (j, d) in neighbours.into_iter().zip(excess) {
                    if d > 0.0 {
                        delta[j] = (f64::from(delta[j]) + moved * d / sum) as f32;
                    }
                }
            }
        }
        for (h, d) in h.iter_mut().zip(&delta) {
            *h += d;
        }
    }
}

/// `terrainMaterial( minHeight, maxHeight )`.
fn terrain_material(min_height: NodeRef, max_height: NodeRef) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
    let world = position_world();
    let distance = crate::nodes::tsl::distance(&world, camera_position());

    let altitude = world
        .y()
        .sub(&min_height)
        .div(max_height.sub(&min_height))
        .clamp(0.0, 1.0);
    // three's one `flatness` node reads two normals. The relief below is built
    // first, in the material's `NORMAL` sub-build, where `normalWorld` is still
    // the geometry's; `steep` and the snow mask are computed there and shared.
    // The colour's own reads of it come after, and see the relief's normal.
    let flatness = || normal_world().y().clamp(0.0, 1.0);
    let geometry_flatness = flatness();
    let steep = geometry_flatness.one_minus();

    // `macro` is a Rust keyword, so three's third noise is `broad` here.
    let noise = |scale: f64| mx_noise_float(world.xz().mul(scale), 1.0, 0.0);
    let detail = noise(0.05);
    let grain = noise(0.18);
    let broad = noise(0.012);

    let grass = color(0x6e7253);
    let dry_grass = color(0x8a8550);
    let forest = color(0x39402f);
    let rock = color(0x716e68);
    let scree = color(0x837a6f);
    let lichen = color(0x6c7355);
    let snow = color(0xe9ecf0);
    let snow_deep = color(0xccd6e2);

    // Two band frequencies of lighter and darker stone.
    let band_a = world
        .y()
        .mul(0.5)
        .add(world.x().mul(0.08))
        .add(world.z().mul(0.05))
        .add(detail.mul(3.0))
        .add(broad.mul(4.0))
        .sin();
    let band_b = world.y().mul(1.4).add(grain.mul(2.0)).sin();
    let strata = band_a.mul(0.6).add(band_b.mul(0.4)).mul(0.5).add(0.5);

    let lichen_mask = smoothstep(0.45, 0.72, &grain)
        .mul(smoothstep(0.62, 0.32, &steep))
        .mul(smoothstep(0.66, 0.34, &altitude));
    let rock_shade = mix(rock, lichen, lichen_mask.mul(0.45))
        .mul(strata.mul(0.36).add(0.8))
        .mul(grain.mul(0.18).add(1.0));

    let snow_mask = smoothstep(
        0.56,
        0.78,
        altitude.add(detail.mul(0.08)).add(grain.mul(0.05)),
    )
    .mul(smoothstep(0.45, 0.75, &geometry_flatness));

    let (color_snow_mask, color_steep, color_distance) =
        (snow_mask.clone(), steep.clone(), distance.clone());
    let surface = move |flatness: NodeRef| {
        let mut surface = mix(
            &grass,
            &dry_grass,
            smoothstep(0.15, 0.75, &broad).mul(smoothstep(0.22, 0.5, &altitude)),
        );
        surface = mix(
            surface,
            &forest,
            smoothstep(0.16, 0.34, &altitude)
                .mul(smoothstep(0.5, 0.72, &flatness))
                .mul(0.75),
        );
        // Rock by altitude, and on every steep face whatever its height.
        surface = mix(
            surface,
            &rock_shade,
            smoothstep(0.46, 0.64, altitude.add(detail.mul(0.06))),
        );
        surface = mix(surface, &rock_shade, smoothstep(0.34, 0.62, &color_steep));

        let scree_mask = smoothstep(0.42, 0.7, &color_steep)
            .mul(smoothstep(0.35, 0.7, &flatness))
            .mul(detail.mul(0.5).add(0.5));
        surface = mix(surface, &scree, scree_mask.mul(0.5));

        let snow_color = mix(&snow, &snow_deep, smoothstep(0.2, 0.7, &grain).mul(0.6));
        surface = mix(surface, snow_color, &color_snow_mask);

        // Dark, damp ground in the low flat creases.
        let cavity = smoothstep(0.24, 0.06, &altitude).mul(&flatness);
        surface = surface.mul(cavity.mul(0.32).one_minus());
        surface = surface.mul(broad.mul(0.5).add(0.5).mul(0.3).add(0.84));
        surface = surface.mul(grain.mul(0.5).add(0.5).mul(0.12).add(0.94));

        // Aerial perspective.
        let aerial = smoothstep(180.0, 820.0, &color_distance);
        surface = saturation(surface, aerial.one_minus().mul(0.5).add(0.5));
        surface = mix(surface, color(0xcfc8ba), aerial.mul(0.62));
        surface
    };

    // A `Fn()`: `normalWorld` is the material's own, read as it is built.
    material.color_node = Some(call(
        &inline_fn(0, Type::Vec3, move |_| surface(flatness())),
        Vec::new(),
    ));
    material.roughness_node = Some(mix(float(0.95), float(0.72), &snow_mask));

    // Volumetric noise keeps the relief consistent on cliffs; the fine grain is
    // skipped in the distance.
    let detail_fade = smoothstep(420.0, 60.0, &distance);
    let grain_fade = smoothstep(180.0, 40.0, &distance);
    let relief_strength = mix(
        mix(float(0.25), float(0.55), &steep),
        float(0.04),
        &snow_mask,
    );
    let r = to_var(None, float(0.0));
    let relief = block(
        vec![
            r.clone(),
            if_then(
                detail_fade.greater_than(0.01),
                vec![
                    r.assign(mx_noise_float(world.mul(0.6), 1.0, 0.0)),
                    if_then(
                        grain_fade.greater_than(0.01),
                        vec![r.add_assign(
                            mx_noise_float(world.mul(1.7), 1.0, 0.0)
                                .mul(0.5)
                                .mul(&grain_fade),
                        )],
                    ),
                ],
            ),
        ],
        r,
    );
    material.normal_node = Some(bump_normal(
        relief,
        Some(relief_strength.mul(&detail_fade).mul(0.25)),
    ));
    material
}
