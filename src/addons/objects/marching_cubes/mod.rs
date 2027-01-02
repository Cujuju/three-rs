//! Port of `three.js/examples/jsm/objects/MarchingCubes.js`.

mod tables;

use std::rc::Rc;

use crate::core::{BoundingSphere, BufferAttribute, BufferGeometry, Index, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, Vector3};
use crate::objects::Mesh;

pub use tables::{EDGE_TABLE, TRI_TABLE};

/// `this.isolation`'s initial value.
const DEFAULT_ISOLATION: f64 = 80.0;
/// Entries of [`TRI_TABLE`] per case.
const TRI_TABLE_STRIDE: usize = 16;
/// Keeps `addBall()` finite at the ball's centre.
const BALL_EPSILON: f64 = 0.000001;
/// Keeps `addPlane*()` finite on the plane.
const PLANE_EPSILON: f64 = 0.0001;
/// The smallest grid with a cell inside its one-point border.
const MIN_SIZE: usize = 4;

/// A cube's corners in the tables' order, as x, y, z offsets.
const CORNERS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];
/// A cube's edges in the tables' order: the lower corner, and the axis the
/// edge runs along.
const EDGES: [([usize; 3], usize); 12] = [
    ([0, 0, 0], 0),
    ([1, 0, 0], 1),
    ([0, 1, 0], 0),
    ([0, 0, 0], 1),
    ([0, 0, 1], 0),
    ([1, 0, 1], 1),
    ([0, 1, 1], 0),
    ([0, 0, 1], 1),
    ([0, 0, 0], 2),
    ([1, 0, 0], 2),
    ([1, 1, 0], 2),
    ([0, 1, 0], 2),
];

/// `new MarchingCubes( resolution, material, enableUvs, enableColors,
/// maxPolyCount )` — a mesh of the surface where a scalar field on a cubic
/// grid crosses [`isolation`](Self::isolation), such as metaballs.
///
/// The mesh spans -1 to 1 on each axis. Each frame, [`reset`](Self::reset) the
/// field, add balls and planes to it, and [`update`](Self::update) the mesh.
///
/// three.js fills arrays as long as `maxPolyCount` allows and draws a part of
/// them. Here each `update` gives the mesh a new geometry as long as the
/// surface needs.
pub struct MarchingCubes {
    /// The `Mesh` itself.
    pub node: ObjectRef,
    /// `this.isolation` — the field value the surface follows.
    pub isolation: f64,
    /// `this.enableUvs`: give the surface a `uv`, its x and z.
    pub enable_uvs: bool,
    /// `this.enableColors`: record the balls' colours and give the surface a
    /// `color`, which shows with a material whose `vertex_colors` is on.
    pub enable_colors: bool,
    /// `this.field`, `resolution³` values with x fastest, then y.
    pub field: Vec<f32>,
    /// `this.palette`: each grid point's colour, the sum of those of the balls
    /// around it. Empty until a colour is recorded.
    pub palette: Vec<f32>,
    /// `this._paletteWeight`: how much went into each colour of `palette`.
    palette_weight: Vec<f32>,
    /// `this.size`, or `resolution`: grid points per axis.
    size: usize,
    /// `maxPolyCount`.
    max_poly_count: usize,
}

/// `array[ i ] += value`, summed in `f64` and stored as `f32`.
fn add(slot: &mut f32, value: f64) {
    *slot = (f64::from(*slot) + value) as f32;
}

/// `v.normalize()`, leaving a zero vector as it is.
fn normalize(v: [f64; 3]) -> [f32; 3] {
    let length_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let scale = if length_sq > 0.0 {
        1.0 / length_sq.sqrt()
    } else {
        1.0
    };
    v.map(|c| (c * scale) as f32)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| {
        let (a, b) = (f64::from(a[i]), f64::from(b[i]));
        a + (b - a) * t
    })
}

/// The mean of `values[ i ]` and its neighbours `stride` away, of which there
/// is one at either end of the axis. `at` is the position along the axis.
fn box_blur(values: &[f32], i: usize, stride: usize, at: usize, last: usize) -> f64 {
    let value = |i: usize| f64::from(values[i]);
    if at == 0 {
        (value(i) + value(i + stride)) * 0.5
    } else if at == last {
        (value(i - stride) + value(i)) * 0.5
    } else {
        (value(i - stride) + value(i) + value(i + stride)) * (1.0 / 3.0)
    }
}

/// The attributes and index one `update()` fills.
#[derive(Default)]
struct Surface {
    positions: Vec<f32>,
    normals: Vec<f32>,
    uvs: Vec<f32>,
    colors: Vec<f32>,
    index: Vec<u32>,
}

/// The surface's vertices did not fit `maxPolyCount`.
struct Overflow;

impl MarchingCubes {
    /// `MarchingCubes.isMarchingCubes`.
    pub const IS_MARCHING_CUBES: bool = true;
    /// The `maxPolyCount` three.js defaults to.
    pub const DEFAULT_MAX_POLY_COUNT: usize = 10000;

    /// `new MarchingCubes( resolution, material, enableUvs = false,
    /// enableColors = false, maxPolyCount = 10000 )`.
    pub fn new(
        resolution: usize,
        material: MeshBasicNodeMaterial,
        enable_uvs: bool,
        enable_colors: bool,
        max_poly_count: usize,
    ) -> Self {
        let mut cubes = Self {
            node: Mesh::new(Rc::new(BufferGeometry::new()), material),
            isolation: DEFAULT_ISOLATION,
            enable_uvs,
            enable_colors,
            field: Vec::new(),
            palette: Vec::new(),
            palette_weight: Vec::new(),
            size: 0,
            max_poly_count,
        };
        cubes.init(resolution);
        cubes
    }

    /// `init( resolution )` — starts over with an empty field of
    /// `resolution³` points and an empty mesh.
    pub fn init(&mut self, resolution: usize) {
        self.size = resolution;
        self.field = vec![0.0; resolution.pow(3)];
        self.palette = Vec::new();
        self.palette_weight = Vec::new();
        self.set_surface(Surface::default());
    }

    /// `this.resolution` — grid points per axis.
    pub fn resolution(&self) -> usize {
        self.size
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        self.size * self.size * z + self.size * y + x
    }

    /// Makes room for the colours, once they are wanted.
    fn allocate_palette(&mut self) {
        self.palette.resize(self.field.len() * 3, 0.0);
        self.palette_weight.resize(self.field.len(), 0.0);
    }

    /// `addBall( ballx, bally, ballz, strength, subtract, colors )` — adds a
    /// ball centred at `x`, `y`, `z`, each from 0 to 1 across the grid.
    /// Negative `strength` carves instead, and leaves the colours alone.
    /// Without `color`, the position is the colour.
    pub fn add_ball(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        strength: f64,
        subtract: f64,
        color: Option<&Color>,
    ) {
        if strength == 0.0 || subtract <= 0.0 {
            return;
        }
        // Solve strength / (epsilon + r²) - subtract = 0.
        let radius_sq = strength.abs() / subtract;
        let max_d2 = radius_sq - BALL_EPSILON;
        if max_d2 <= 0.0 {
            return;
        }

        let size = self.size as f64;
        let radius_norm = radius_sq.sqrt();
        let radius = size * radius_norm;
        // Keep the outer layer at zero, so that the normals stay in bounds.
        let last = self.size.saturating_sub(1);
        let [_, ys, zs] = [x, y, z].map(|c| {
            let min = (c * size - radius).floor().max(1.0) as usize;
            let max = (c * size + radius).ceil().max(0.0) as usize;
            min..max.min(last)
        });

        let record_color = self.enable_colors && strength > 0.0;
        if record_color {
            self.allocate_palette();
        }
        let color = color.copied().unwrap_or(Color::new(x, y, z)).to_array();
        let inv_size = 1.0 / size;
        let inv_radius_norm = 1.0 / radius_norm;
        let signed_subtract = subtract * strength.signum();

        for iz in zs {
            let fz = iz as f64 * inv_size - z;
            for iy in ys.clone() {
                let fy = iy as f64 * inv_size - y;
                let fy2fz2 = fy * fy + fz * fz;
                let rem = max_d2 - fz * fz - fy * fy;
                if rem <= 0.0 {
                    continue;
                }
                // The part of the row inside the ball.
                let dx = rem.sqrt();
                let start = ((x - dx) * size).floor().max(1.0) as usize;
                let end = ((x + dx) * size).ceil().max(0.0) as usize;
                for ix in start..end.min(last) {
                    let fx = ix as f64 * inv_size - x;
                    let d2 = fx * fx + fy2fz2;
                    if d2 >= max_d2 {
                        continue;
                    }
                    let index = self.index(ix, iy, iz);
                    let value = strength / (BALL_EPSILON + d2) - signed_subtract;
                    add(&mut self.field[index], value);

                    if record_color {
                        // http://www.geisswerks.com/ryan/BLOBS/blobs.html
                        let ratio = d2.sqrt() * inv_radius_norm;
                        let contrib =
                            1.0 - ratio * ratio * ratio * (ratio * (ratio * 6.0 - 15.0) + 10.0);
                        for (i, c) in color.iter().enumerate() {
                            add(&mut self.palette[index * 3 + i], c * contrib);
                        }
                        add(&mut self.palette_weight[index], contrib);
                    }
                }
            }
        }
    }

    /// `addPlaneX( strength, subtract )` — a wall at the low x side.
    pub fn add_plane_x(&mut self, strength: f64, subtract: f64) {
        self.add_plane(strength, subtract, |distance, a, b| [distance, a, b]);
    }

    /// `addPlaneY( strength, subtract )` — a floor.
    pub fn add_plane_y(&mut self, strength: f64, subtract: f64) {
        self.add_plane(strength, subtract, |distance, a, b| [a, distance, b]);
    }

    /// `addPlaneZ( strength, subtract )` — a wall at the low z side.
    pub fn add_plane_z(&mut self, strength: f64, subtract: f64) {
        self.add_plane(strength, subtract, |distance, a, b| [a, b, distance]);
    }

    /// The three `addPlane*()` bodies: `cell` places a point `distance` from
    /// the plane.
    fn add_plane(
        &mut self,
        strength: f64,
        subtract: f64,
        cell: impl Fn(usize, usize, usize) -> [usize; 3],
    ) {
        if strength <= 0.0 || subtract <= 0.0 {
            return;
        }
        for distance in 0..self.size {
            let d = distance as f64 * (1.0 / self.size as f64);
            let value = strength / (PLANE_EPSILON + d * d) - subtract;
            if value <= 0.0 {
                break;
            }
            // three.js keeps the values in a `Float32Array`.
            let value = f64::from(value as f32);
            for a in 0..self.size {
                for b in 0..self.size {
                    let [x, y, z] = cell(distance, a, b);
                    let index = self.index(x, y, z);
                    add(&mut self.field[index], value);
                }
            }
        }
    }

    /// `setCell( x, y, z, value )`.
    ///
    /// # Panics
    ///
    /// If the cell is outside the grid.
    pub fn set_cell(&mut self, x: usize, y: usize, z: usize, value: f32) {
        let index = self.index(x, y, z);
        self.field[index] = value;
    }

    /// `getCell( x, y, z )`.
    ///
    /// # Panics
    ///
    /// If the cell is outside the grid.
    pub fn get_cell(&self, x: usize, y: usize, z: usize) -> f32 {
        self.field[self.index(x, y, z)]
    }

    /// `blur( intensity = 1 )` — moves each point towards the mean of the
    /// 3 × 3 × 3 box around it, all the way at 1.
    pub fn blur(&mut self, intensity: f64) {
        let size = self.size;
        if size <= 1 || intensity == 0.0 {
            return;
        }
        let last = size - 1;

        // One axis at a time, the last of them blended into the field.
        let mut blurred = self.field.clone();
        for axis in 0..2 {
            let stride = size.pow(axis);
            blurred = (0..blurred.len())
                .map(|i| box_blur(&blurred, i, stride, i / stride % size, last) as f32)
                .collect();
        }
        for (i, value) in self.field.iter_mut().enumerate() {
            let target = box_blur(&blurred, i, size * size, i / (size * size), last);
            if intensity == 1.0 {
                *value = target as f32;
            } else {
                add(value, intensity * (target - f64::from(*value)));
            }
        }
    }

    /// `reset()` — clears the field and the colours.
    pub fn reset(&mut self) {
        self.field.fill(0.0);
        self.palette.fill(0.0);
        self.palette_weight.fill(0.0);
    }

    /// `update()` — rebuilds the mesh from the field. It stops with a warning
    /// at `max_poly_count` triangles.
    pub fn update(&mut self) {
        if self.enable_colors {
            self.allocate_palette();
        }
        let mut surface = Surface::default();
        if self.polygonize(&mut surface).is_err() {
            eprintln!(
                "THREE.MarchingCubes: Geometry buffers too small for rendering. Please create an \
                 instance with a higher poly count."
            );
        }
        self.set_surface(surface);
    }

    /// Gives the mesh a geometry of `surface`.
    fn set_surface(&self, surface: Surface) {
        let mut geometry = BufferGeometry::new();
        geometry.set_draw_range(0, surface.index.len());
        // `Uint32Array` from the size up at which an index could be 65535,
        // which restarts a strip.
        geometry.set_index_attribute(if self.max_poly_count * 3 >= usize::from(u16::MAX) {
            Index::U32(surface.index)
        } else {
            Index::U16(surface.index.iter().map(|&i| i as u16).collect())
        });
        geometry.set_attribute("position", BufferAttribute::new(surface.positions, 3));
        geometry.set_attribute("normal", BufferAttribute::new(surface.normals, 3));
        if self.enable_uvs {
            geometry.set_attribute("uv", BufferAttribute::new(surface.uvs, 2));
        }
        if self.enable_colors {
            geometry.set_attribute("color", BufferAttribute::new(surface.colors, 3));
        }
        // That of the whole grid, whatever the surface.
        geometry.bounding_sphere = Some(BoundingSphere {
            center: Vector3::ZERO,
            radius: 3.0_f64.sqrt(),
        });
        if let Some(mesh) = self.node.borrow_mut().mesh_mut() {
            mesh.geometry = Rc::new(geometry);
        }
    }

    /// The triangles of every cell inside the grid's one-point border, x
    /// fastest. Cells share the vertices on their common edges.
    fn polygonize(&self, surface: &mut Surface) -> Result<(), Overflow> {
        if self.size < MIN_SIZE {
            return Ok(());
        }
        let size2 = self.size * self.size;
        let offsets = CORNERS.map(|[x, y, z]| self.index(x, y, z));
        // The vertex on the edge from a grid point along an axis, for the two
        // layers of points a cell touches.
        let mut vertices = vec![0u32; 3 * 2 * size2];
        let slot =
            |axis: usize, [x, y, z]: [usize; 3]| (axis * 2 + z % 2) * size2 + y * self.size + x;

        let cells = 1..self.size - 2;
        for z in cells.clone() {
            for y in cells.clone() {
                for x in cells.clone() {
                    let cell = [x, y, z];
                    let q = self.index(x, y, z);
                    let case = offsets
                        .iter()
                        .enumerate()
                        .filter(|(_, &offset)| f64::from(self.field[q + offset]) < self.isolation)
                        .fold(0, |case, (i, _)| case | 1 << i);
                    let bits = EDGE_TABLE[case];
                    if bits == 0 {
                        continue;
                    }

                    let mut edges = [0u32; EDGES.len()];
                    for (i, &(from, axis)) in EDGES.iter().enumerate() {
                        if bits & (1 << i) == 0 {
                            continue;
                        }
                        let point = std::array::from_fn(|k| cell[k] + from[k]);
                        // An earlier cell has the edge if it lies on the near
                        // side of this one and there is a cell beyond.
                        let shared = (0..3).any(|k| k != axis && from[k] == 0 && cell[k] > 1);
                        let vertex = &mut vertices[slot(axis, point)];
                        if !shared {
                            *vertex = self.emit_edge(cell, from, axis, surface)?;
                        }
                        edges[i] = *vertex;
                    }

                    let triangles = &TRI_TABLE[case * TRI_TABLE_STRIDE..][..TRI_TABLE_STRIDE];
                    for triangle in triangles.as_chunks::<3>().0 {
                        if triangle[0] == -1 {
                            break;
                        }
                        if surface.index.len() / 3 == self.max_poly_count {
                            return Err(Overflow);
                        }
                        surface
                            .index
                            .extend(triangle.map(|edge| edges[edge as usize]));
                    }
                }
            }
        }
        Ok(())
    }

    /// `_emitEdge()` — the vertex where the surface crosses the edge that runs
    /// along `axis` from corner `from` of `cell`.
    fn emit_edge(
        &self,
        cell: [usize; 3],
        from: [usize; 3],
        axis: usize,
        surface: &mut Surface,
    ) -> Result<u32, Overflow> {
        let vertex = surface.positions.len() / 3;
        if vertex == self.max_poly_count * 3 {
            return Err(Overflow);
        }

        let strides = [1, self.size, self.size * self.size];
        let a: usize = (0..3).map(|k| (cell[k] + from[k]) * strides[k]).sum();
        let b = a + strides[axis];
        let value = f64::from(self.field[a]);
        let mu = (self.isolation - value) / (f64::from(self.field[b]) - value);

        let delta = 2.0 / self.size as f64;
        let position: [f32; 3] = std::array::from_fn(|k| {
            let mut c = cell[k] as f64 * delta - 1.0;
            if from[k] == 1 {
                c += delta;
            }
            if k == axis {
                c += mu * delta;
            }
            c as f32
        });
        surface.positions.extend(position);

        // The field's gradient at each end.
        let gradient = |q: usize| {
            normalize(strides.map(|s| f64::from(self.field[q - s]) - f64::from(self.field[q + s])))
        };
        let normal = normalize(lerp3(gradient(a), gradient(b), mu));
        surface.normals.extend(normal);

        if self.enable_uvs {
            surface.uvs.extend([position[0], position[2]]);
        }
        if self.enable_colors {
            // Where balls overlap, the mean of their colours.
            let color = |q: usize| -> [f64; 3] {
                let scale = 1.0 / f64::from(self.palette_weight[q]).max(1.0);
                std::array::from_fn(|i| f64::from(self.palette[q * 3 + i]) * scale)
            };
            let (from, to) = (color(a), color(b));
            surface
                .colors
                .extend((0..3).map(|i| (from[i] + (to[i] - from[i]) * mu) as f32));
        }
        Ok(vertex as u32)
    }
}
