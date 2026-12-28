//! Port of `three.js/examples/jsm/objects/MarchingCubes.js`.

mod tables;

use std::cell::RefMut;
use std::rc::Rc;

use crate::core::{BoundingSphere, BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, Vector3};
use crate::objects::Mesh;

pub use tables::{EDGE_TABLE, TRI_TABLE};

/// `this.isolation`'s initial value.
const DEFAULT_ISOLATION: f64 = 80.0;
/// Edges of a cube, each of which can carry one vertex of the surface.
const CUBE_EDGES: usize = 12;
/// Entries of [`TRI_TABLE`] per case.
const TRI_TABLE_STRIDE: usize = 16;
/// Keeps `addBall()` finite at the ball's centre.
const BALL_EPSILON: f64 = 0.000001;
/// Keeps `addPlane*()` finite on the plane.
const PLANE_EPSILON: f64 = 0.0001;

/// `new MarchingCubes( resolution, material, enableUvs, enableColors,
/// maxPolyCount )` — a mesh of the surface where a scalar field on a cubic
/// grid crosses [`isolation`](Self::isolation), such as metaballs.
///
/// The mesh spans -1 to 1 on each axis. Each frame, [`reset`](Self::reset) the
/// field, add balls and planes to it, and [`update`](Self::update) the mesh.
pub struct MarchingCubes {
    /// The `Mesh` itself.
    pub node: ObjectRef,
    /// `maxPolyCount`: how many triangles the buffers hold.
    max_poly_count: usize,
    /// `this.isolation` — the field value the surface follows.
    pub isolation: f64,
    /// `this.size`, or `resolution`: grid points per axis.
    size: usize,
    /// `this.field`, `size³` values with x fastest, then y.
    pub field: Vec<f32>,
    /// `this.normal_cache`: the field's gradient, where already computed.
    normal_cache: Vec<f32>,
    /// `this.palette`: a colour per grid point.
    pub palette: Vec<f32>,
    /// `this.count`: vertices the last [`update`](Self::update) produced,
    /// those that did not fit included.
    count: usize,
}

/// `vlist`, `nlist` and `clist`: position, normal and colour per cube edge.
#[derive(Default)]
struct EdgeVertices {
    positions: [[f32; 3]; CUBE_EDGES],
    normals: [[f32; 3]; CUBE_EDGES],
    colors: [[f32; 3]; CUBE_EDGES],
}

/// The attribute arrays one `update()` fills.
struct Output<'a> {
    positions: RefMut<'a, Vec<f32>>,
    normals: RefMut<'a, Vec<f32>>,
    uvs: Option<RefMut<'a, Vec<f32>>>,
    colors: Option<RefMut<'a, Vec<f32>>>,
    flat_shading: bool,
}

/// `array[ index * N ] = values`, ignored past the end as in a typed array.
fn store<const N: usize>(array: &mut [f32], index: usize, values: [f32; N]) {
    if let Some(slot) = array.get_mut(index * N..(index + 1) * N) {
        slot.copy_from_slice(&values);
    }
}

fn lerp(a: f32, b: f32, t: f64) -> f32 {
    let (a, b) = (f64::from(a), f64::from(b));
    (a + (b - a) * t) as f32
}

/// The three components at `index`, blended from `a` to `b`.
fn lerp3(array: &[f32], a: usize, b: usize, t: f64) -> [f32; 3] {
    std::array::from_fn(|i| lerp(array[a * 3 + i], array[b * 3 + i], t))
}

impl Output<'_> {
    /// `posnormtriv()` — one triangle, from three edges of the cube.
    fn push_triangle(&mut self, edges: &EdgeVertices, triangle: [usize; 3], count: usize) {
        let flat_normal: Option<[f32; 3]> = self.flat_shading.then(|| {
            std::array::from_fn(|i| {
                let sum: f64 = triangle
                    .iter()
                    .map(|&edge| f64::from(edges.normals[edge][i]))
                    .sum();
                (sum / 3.0) as f32
            })
        });
        for (i, &edge) in triangle.iter().enumerate() {
            let vertex = count + i;
            let position = edges.positions[edge];
            store(&mut self.positions, vertex, position);
            store(
                &mut self.normals,
                vertex,
                flat_normal.unwrap_or(edges.normals[edge]),
            );
            if let Some(uvs) = &mut self.uvs {
                store(uvs, vertex, [position[0], position[2]]);
            }
            if let Some(colors) = &mut self.colors {
                store(colors, vertex, edges.colors[edge]);
            }
        }
    }
}

impl MarchingCubes {
    /// `MarchingCubes.isMarchingCubes`.
    pub const IS_MARCHING_CUBES: bool = true;
    /// The `maxPolyCount` three.js defaults to.
    pub const DEFAULT_MAX_POLY_COUNT: usize = 10000;

    /// `new MarchingCubes( resolution, material, enableUvs = false,
    /// enableColors = false, maxPolyCount = 10000 )`.
    ///
    /// Colours show with a material whose `vertex_colors` is on.
    pub fn new(
        resolution: usize,
        material: MeshBasicNodeMaterial,
        enable_uvs: bool,
        enable_colors: bool,
        max_poly_count: usize,
    ) -> Self {
        let max_vertex_count = max_poly_count * 3;
        let zeros =
            |item_size| BufferAttribute::new(vec![0.0; max_vertex_count * item_size], item_size);
        let mut geometry = BufferGeometry::new();
        geometry.add_generated_attribute("position", zeros(3));
        geometry.add_generated_attribute("normal", zeros(3));
        if enable_uvs {
            geometry.add_generated_attribute("uv", zeros(2));
        }
        if enable_colors {
            geometry.add_generated_attribute("color", zeros(3));
        }
        geometry.bounding_sphere = Some(BoundingSphere {
            center: Vector3::ZERO,
            radius: 1.0,
        });

        let node = Mesh::new(Rc::new(geometry), material);
        let mut cubes = Self {
            node,
            max_poly_count,
            isolation: DEFAULT_ISOLATION,
            size: 0,
            field: Vec::new(),
            normal_cache: Vec::new(),
            palette: Vec::new(),
            count: 0,
        };
        cubes.init(resolution);
        cubes
    }

    /// `init( resolution )` — starts over with an empty field of
    /// `resolution³` points, keeping the geometry.
    pub fn init(&mut self, resolution: usize) {
        self.isolation = DEFAULT_ISOLATION;
        self.size = resolution;
        let size3 = resolution.pow(3);
        self.field = vec![0.0; size3];
        self.normal_cache = vec![0.0; size3 * 3];
        self.palette = vec![0.0; size3 * 3];
        self.count = 0;

        if let Some(geometry) = self.node.borrow().geometry() {
            geometry.restore_generated_attributes();
            for (_, attribute) in geometry.generated_attributes() {
                if attribute.is_external() {
                    continue;
                }
                if let crate::core::TypedArray::F32(values) = &mut *attribute.data_mut() {
                    values.fill(0.0);
                }
                attribute.set_needs_update();
            }
        }
    }

    /// `this.resolution` — grid points per axis.
    pub fn resolution(&self) -> usize {
        self.size
    }

    /// `this.count` — how many vertices the last [`update`](Self::update)
    /// produced, those beyond the buffers' end included.
    pub fn count(&self) -> usize {
        self.count
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        self.size * self.size * z + self.size * y + x
    }

    /// `addBall( ballx, bally, ballz, strength, subtract, colors )` — adds a
    /// ball centred at `x`, `y`, `z`, each from 0 to 1 across the grid.
    /// Negative `strength` carves instead. Without `color`, the position is
    /// the colour.
    pub fn add_ball(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        strength: f64,
        subtract: f64,
        color: Option<&Color>,
    ) {
        // `Math.sign( 0 )` is 0, but a ball of strength 0 adds nothing anyway.
        let sign = strength.signum();
        let strength = strength.abs();
        let color = color.copied().unwrap_or(Color::new(x, y, z)).to_array();

        // Solve 1.0 / (0.000001 + radius^2) * strength - subtract = 0 for the
        // radius, ignoring the epsilon.
        let size = self.size as f64;
        let radius = size * (strength / subtract).sqrt();
        let center = [x * size, y * size, z * size];
        // Don't polygonize in the outer layer because normals aren't
        // well-defined there.
        let last = self.size.saturating_sub(1);
        let [xs, ys, zs] = center.map(|c| {
            let min = (c - radius).floor().max(1.0) as usize;
            let max = (c + radius).floor().max(0.0) as usize;
            min..max.min(last)
        });

        for iz in zs {
            let fz = iz as f64 / size - z;
            let fz2 = fz * fz;
            for iy in ys.clone() {
                let fy = iy as f64 / size - y;
                let fy2 = fy * fy;
                for ix in xs.clone() {
                    let fx = ix as f64 / size - x;
                    let val = strength / (BALL_EPSILON + fx * fx + fy2 + fz2) - subtract;
                    if val > 0.0 {
                        let index = self.index(ix, iy, iz);
                        add(&mut self.field[index], val * sign);

                        // http://www.geisswerks.com/ryan/BLOBS/blobs.html
                        let [dx, dy, dz] = [
                            ix as f64 - center[0],
                            iy as f64 - center[1],
                            iz as f64 - center[2],
                        ];
                        let ratio = (dx * dx + dy * dy + dz * dz).sqrt() / radius;
                        let contrib =
                            1.0 - ratio * ratio * ratio * (ratio * (ratio * 6.0 - 15.0) + 10.0);
                        for (i, c) in color.iter().enumerate() {
                            add(&mut self.palette[index * 3 + i], c * contrib);
                        }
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
        let size = self.size as f64;
        let reach = size * (strength / subtract).sqrt();
        // JavaScript's `distance < NaN` is false: no plane.
        let reach = if reach.is_nan() { 0.0 } else { reach.min(size) };
        for distance in 0..reach.ceil() as usize {
            let div = distance as f64 / size;
            let val = strength / (PLANE_EPSILON + div * div) - subtract;
            if val > 0.0 {
                for a in 0..self.size {
                    for b in 0..self.size {
                        let [x, y, z] = cell(distance, a, b);
                        let index = self.index(x, y, z);
                        add(&mut self.field[index], val);
                    }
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

    /// `blur( intensity = 1 )` — moves each cell towards its eight diagonal
    /// neighbours.
    pub fn blur(&mut self, intensity: f64) {
        let field_copy = self.field.clone();
        let size = self.size;
        let neighbours = |c: usize| {
            [c.checked_sub(1), Some(c + 1).filter(|&c| c < size)]
                .into_iter()
                .flatten()
        };
        for x in 0..size {
            for y in 0..size {
                for z in 0..size {
                    let index = self.index(x, y, z);
                    let mut val = f64::from(field_copy[index]);
                    let mut count = 1.0;
                    for x3 in neighbours(x) {
                        for y3 in neighbours(y) {
                            for z3 in neighbours(z) {
                                let val2 = f64::from(field_copy[self.index(x3, y3, z3)]);
                                count += 1.0;
                                val += intensity * (val2 - val) / count;
                            }
                        }
                    }
                    self.field[index] = val as f32;
                }
            }
        }
    }

    /// `reset()` — clears the field, the palette and the cached normals.
    pub fn reset(&mut self) {
        self.field.fill(0.0);
        self.normal_cache.fill(0.0);
        self.palette.fill(0.0);
    }

    /// `update()` — rebuilds the mesh from the field. Triangles beyond
    /// `max_poly_count` are dropped with a warning.
    ///
    /// As in three.js, normals stay cached until [`reset`](Self::reset), so
    /// call that before changing a field that was already drawn.
    pub fn update(&mut self) {
        self.count = 0;
        let (geometry, flat_shading) = {
            let object = self.node.borrow();
            let flat_shading = object.material().is_some_and(|m| m.flat_shading);
            (object.geometry().cloned(), flat_shading)
        };
        let Some(geometry) = geometry else { return };

        {
            let array = |name| {
                let (_, attribute) = geometry
                    .generated_attributes()
                    .find(|(key, _)| *key == name)?;
                if attribute.is_external() {
                    return None;
                }
                RefMut::filter_map(attribute.data_mut(), |data| match data {
                    crate::core::TypedArray::F32(values) => Some(values),
                    _ => None,
                })
                .ok()
            };
            let (Some(positions), Some(normals)) = (array("position"), array("normal")) else {
                return;
            };
            let mut output = Output {
                positions,
                normals,
                uvs: array("uv"),
                colors: array("color"),
                flat_shading,
            };

            let half_size = self.size as f64 / 2.0;
            let coordinate = |i: usize| (i as f64 - half_size) / half_size;
            let cells = 1..self.size.saturating_sub(2);
            for z in cells.clone() {
                for y in cells.clone() {
                    for x in cells.clone() {
                        let corner = [coordinate(x), coordinate(y), coordinate(z)];
                        self.polygonize(corner, self.index(x, y, z), &mut output);
                    }
                }
            }
        }

        for (name, _) in geometry.generated_attributes() {
            if let Some(attribute) = geometry.get_attribute(name) {
                attribute.set_needs_update();
            }
        }

        // Draw only the processed triangles. The renderer stops at the end of
        // the buffers.
        geometry.set_draw_range(0, self.count);
        if self.count > self.max_poly_count * 3 {
            eprintln!(
                "THREE.MarchingCubes: Geometry buffers too small for rendering. Please create an \
                 instance with a higher poly count."
            );
        }
    }

    /// `compNorm( q )` — the field's gradient at `q`, unless cached.
    fn compute_normal(&mut self, q: usize) {
        if self.normal_cache[q * 3] == 0.0 {
            let strides = [1, self.size, self.size * self.size];
            for (i, stride) in strides.into_iter().enumerate() {
                let difference =
                    f64::from(self.field[q - stride]) - f64::from(self.field[q + stride]);
                self.normal_cache[q * 3 + i] = difference as f32;
            }
        }
    }

    /// `polygonize( fx, fy, fz, q, isol )` — the triangles of the cube whose
    /// lowest corner is grid point `q`, at `corner`.
    fn polygonize(&mut self, corner: [f64; 3], q: usize, output: &mut Output) {
        let (yd, zd) = (self.size, self.size * self.size);
        let isolation = self.isolation;

        // The cube's corners in the tables' order, as x, y, z offsets.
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
        // Each edge's two corners, lower first, and the axis it runs along.
        const EDGES: [(usize, usize, usize); CUBE_EDGES] = [
            (0, 1, 0),
            (1, 2, 1),
            (3, 2, 0),
            (0, 3, 1),
            (4, 5, 0),
            (5, 6, 1),
            (7, 6, 0),
            (4, 7, 1),
            (0, 4, 2),
            (1, 5, 2),
            (2, 6, 2),
            (3, 7, 2),
        ];

        let points = CORNERS.map(|[x, y, z]| q + x + y * yd + z * zd);
        let values = points.map(|point| f64::from(self.field[point]));
        let case = values
            .iter()
            .enumerate()
            .filter(|(_, &value)| value < isolation)
            .fold(0, |case, (i, _)| case | 1 << i);

        // If the cube is entirely in or out of the surface, draw nothing.
        let bits = EDGE_TABLE[case];
        if bits == 0 {
            return;
        }

        let delta = 2.0 / self.size as f64;
        let mut edges = EdgeVertices::default();
        for (i, &(from, to, axis)) in EDGES.iter().enumerate() {
            if bits & (1 << i) == 0 {
                continue;
            }
            let (a, b) = (points[from], points[to]);
            self.compute_normal(a);
            self.compute_normal(b);

            let mu = (isolation - values[from]) / (values[to] - values[from]);
            edges.positions[i] = std::array::from_fn(|k| {
                let start = if CORNERS[from][k] == 1 {
                    corner[k] + delta
                } else {
                    corner[k]
                };
                let along = if k == axis { mu * delta } else { 0.0 };
                (start + along) as f32
            });
            edges.normals[i] = lerp3(&self.normal_cache, a, b, mu);
            edges.colors[i] = lerp3(&self.palette, a, b, mu);
        }

        let triangles = &TRI_TABLE[case * TRI_TABLE_STRIDE..][..TRI_TABLE_STRIDE];
        for triangle in triangles
            .as_chunks::<3>()
            .0
            .iter()
            .take_while(|t| t[0] != -1)
        {
            let triangle = triangle.map(|edge| edge as usize);
            output.push_triangle(&edges, triangle, self.count);
            self.count += 3;
        }
    }
}

/// `array[ i ] += value`, summed in `f64` and stored as `f32`.
fn add(slot: &mut f32, value: f64) {
    *slot = (f64::from(*slot) + value) as f32;
}
