//! Triangles out of a mesh's faces.

use std::collections::{HashMap, HashSet};

use super::error;
use super::value::at;
use crate::error::Error;
use crate::extras::shape_utils::triangulate_shape;
use crate::math::{Vector2, Vector3};

/// How many vertices a triangle has.
pub(super) const TRIANGLE: usize = 3;
/// A normal this close to the y axis is no use with it for a basis.
const NEARLY_VERTICAL: f64 = 0.9;

/// A mesh's faces, with those that are holes in others.
pub(super) struct Faces<'a> {
    indices: &'a [f64],
    points: &'a [f64],
    /// Where each face's vertices start, and how many it has.
    ranges: Vec<(usize, usize)>,
    hole_faces: HashSet<usize>,
    holes: HashMap<usize, Vec<usize>>,
}

/// `_triangulateIndicesWithPattern()`'s result: for each corner of the
/// triangles the point, and the place in `faceVertexIndices` it is from.
pub(super) struct Triangles {
    pub indices: Vec<f64>,
    pub pattern: Vec<f64>,
}

fn point(points: &[f64], index: f64) -> Vector3 {
    let [x, y, z] = [0.0, 1.0, 2.0].map(|axis| at(points, index * 3.0 + axis));
    Vector3::new(x, y, z)
}

/// Projects onto the plane of a polygon, by Newell's method.
fn projection(polygon: &[Vector3]) -> impl Fn(&Vector3) -> Vector2 {
    let mut normal = Vector3::default();
    for (i, current) in polygon.iter().enumerate() {
        let next = &polygon[(i + 1) % polygon.len()];
        normal.x += (current.y - next.y) * (current.z + next.z);
        normal.y += (current.z - next.z) * (current.x + next.x);
        normal.z += (current.x - next.x) * (current.y + next.y);
    }
    normal.normalize();
    let axis = if normal.y.abs() > NEARLY_VERTICAL {
        Vector3::new(1.0, 0.0, 0.0)
    } else {
        Vector3::new(0.0, 1.0, 0.0)
    };
    let bitangent = normal.crossed(&axis).normalized();
    let tangent = bitangent.crossed(&normal).normalized();
    move |point| Vector2::new(point.dot(&tangent), point.dot(&bitangent))
}

/// A number that counts or names something.
fn index(value: f64) -> Option<usize> {
    let is_index = value >= 0.0 && value.fract() == 0.0 && value <= f64::from(u32::MAX);
    is_index.then_some(value as usize)
}

impl<'a> Faces<'a> {
    /// `holes` are pairs of a face and the one it is a hole in, as Arnold
    /// writes them.
    pub fn new(
        points: &'a [f64],
        indices: &'a [f64],
        counts: &[f64],
        holes: &[f64],
    ) -> Result<Self, Error> {
        let mut ranges = Vec::with_capacity(counts.len());
        let mut start = 0;
        for &count in counts {
            let count = index(count).filter(|count| start + count <= indices.len());
            let count = count.ok_or_else(|| error("a mesh has faces without indices"))?;
            ranges.push((start, count));
            start += count;
        }
        let mut faces = Self {
            indices,
            points,
            ranges,
            hole_faces: HashSet::new(),
            holes: HashMap::new(),
        };
        for pair in holes.chunks(2) {
            let face = |i| index(at(pair, i)).filter(|&face| face < faces.ranges.len());
            let (Some(hole), Some(parent)) = (face(0.0), face(1.0)) else {
                return Err(error("a mesh has a hole that is not one of its faces"));
            };
            faces.hole_faces.insert(hole);
            faces.holes.entry(parent).or_default().push(hole);
        }
        Ok(faces)
    }

    /// How many faces there are.
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    /// How many vertices all of the faces have.
    pub fn vertices(&self) -> usize {
        self.ranges.last().map_or(0, |(start, count)| start + count)
    }

    pub fn is_hole(&self, face: usize) -> bool {
        self.hole_faces.contains(&face)
    }

    pub fn count(&self, face: usize) -> usize {
        self.ranges[face].1
    }

    pub fn holes(&self, face: usize) -> &[usize] {
        self.holes.get(&face).map_or(&[], Vec::as_slice)
    }

    fn vertex_indices(&self, face: usize) -> &'a [f64] {
        let (start, count) = self.ranges[face];
        &self.indices[start..start + count]
    }

    /// Triangles of a face and its holes, as places in the vertices of the
    /// face followed by those of the holes.
    fn clip_ears(&self, face: usize, holes: &[usize]) -> Vec<[usize; 3]> {
        let contour = |face: usize| -> Vec<Vector3> {
            let indices = self.vertex_indices(face).iter();
            indices.map(|&i| point(self.points, i)).collect()
        };
        let outer = contour(face);
        let project = projection(&outer);
        let flat = |contour: Vec<Vector3>| contour.iter().map(&project).collect::<Vec<_>>();
        let mut holes: Vec<_> = holes.iter().map(|&hole| flat(contour(hole))).collect();
        triangulate_shape(&mut flat(outer.clone()), &mut holes)
    }

    /// `_triangulateIndicesWithPattern()`.
    pub fn triangulate(&self) -> Triangles {
        let mut triangles = Triangles {
            indices: Vec::new(),
            pattern: Vec::new(),
        };
        for (face, &(start, count)) in self.ranges.iter().enumerate() {
            if self.is_hole(face) {
                continue;
            }
            let holes = self.holes(face);
            if holes.is_empty() && count <= 4 {
                for i in 2..count {
                    triangles.add(self.indices, [start, start + i - 1, start + i]);
                }
                continue;
            }
            // As three has it, a point's place is the first it has in a face,
            // but the last it has in one with holes.
            let faces = std::iter::once(face).chain(holes.iter().copied());
            let places: Vec<_> = faces
                .flat_map(|face| {
                    let (start, count) = self.ranges[face];
                    start..start + count
                })
                .collect();
            let mut place_of = HashMap::new();
            for &place in &places {
                let point = self.indices[place].to_bits();
                if holes.is_empty() {
                    place_of.entry(point).or_insert(place);
                } else {
                    place_of.insert(point, place);
                }
            }
            for triangle in self.clip_ears(face, holes) {
                let corners = triangle.map(|corner| self.indices[places[corner]]);
                triangles.indices.extend(corners);
                let places = corners.map(|corner| place_of[&corner.to_bits()] as f64);
                triangles.pattern.extend(places);
            }
        }
        triangles
    }
}

impl Triangles {
    fn add(&mut self, indices: &[f64], places: [usize; 3]) {
        self.indices.extend(places.map(|place| indices[place]));
        self.pattern.extend(places.map(|place| place as f64));
    }
}

/// `_computeVertexNormals( points, indices )`.
pub(super) fn vertex_normals(points: &[f64], indices: &[f64]) -> Vec<f64> {
    let mut normals = vec![0.0_f32; points.len()];
    for triangle in indices.chunks(TRIANGLE) {
        let corners: [f64; 3] = std::array::from_fn(|i| at(triangle, i as f64));
        let [a, b, c] = corners.map(|corner| point(points, corner));
        let edge = |to: &Vector3| Vector3::new(to.x - a.x, to.y - a.y, to.z - a.z);
        let normal = edge(&b).crossed(&edge(&c));
        for corner in corners {
            let Some(corner) = index(corner) else {
                continue;
            };
            for (axis, value) in [normal.x, normal.y, normal.z].into_iter().enumerate() {
                if let Some(sum) = normals.get_mut(corner * 3 + axis) {
                    *sum = (f64::from(*sum) + value) as f32;
                }
            }
        }
    }
    for normal in normals.as_chunks_mut::<3>().0 {
        let [x, y, z] = normal.map(f64::from);
        let length = (x * x + y * y + z * z).sqrt();
        if length > 0.0 {
            *normal = [x, y, z].map(|value| (value / length) as f32);
        }
    }
    normals.into_iter().map(f64::from).collect()
}
