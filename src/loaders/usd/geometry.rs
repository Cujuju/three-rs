//! `_buildGeometry()` and `_buildGeometryWithSubsets()`: a mesh's attributes,
//! with the vertices of each triangle its own.

use std::rc::Rc;

use super::error;
use super::stage::Attributes;
use super::triangulate::{vertex_normals, Faces, Triangles, TRIANGLE};
use super::value::{at, Value};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::loaders::pcd_loader::to_uint32;

type Array = Rc<[f64]>;

/// How many joints move a vertex.
const JOINTS: usize = 4;
const JOINT_INDICES: &str = "primvars:skel:jointIndices";
const JOINT_WEIGHTS: &str = "primvars:skel:jointWeights";

fn array(attributes: &Attributes, name: &str) -> Option<Array> {
    attributes.get(name)?.numbers()
}

/// Either of two attributes, of which an empty one is still the first.
fn either(attributes: &Attributes, first: &str, second: &str) -> Option<Array> {
    array(attributes, first).or_else(|| array(attributes, second))
}

fn not_empty(array: Option<Array>) -> Option<Array> {
    array.filter(|array| !array.is_empty())
}

/// Whether a mesh has joints and weights.
pub(super) fn is_skinned(attributes: &Attributes) -> bool {
    [JOINT_INDICES, JOINT_WEIGHTS]
        .iter()
        .all(|name| not_empty(array(attributes, name)).is_some())
}

/// An attribute of the points or the faces' vertices, and its own indices.
struct Primvar {
    values: Array,
    indices: Option<Array>,
}

/// `_findUVPrimvar( fields )`: the first of the type for it, or `st`.
fn uv(attributes: &Attributes) -> Option<Primvar> {
    const FIELDS: [&str; 3] = [":typeName", ":elementSize", ":indices"];
    let is_uv = |name: &&str| {
        let is_own = name.starts_with("primvars:") && !name.contains("skel:");
        let type_name = attributes.get(&format!("{name}:typeName"));
        let type_name = type_name.and_then(Value::text).unwrap_or("");
        is_own
            && !FIELDS.iter().any(|field| name.ends_with(field))
            && type_name.contains("texCoord")
    };
    if let Some(name) = attributes.iter().map(|(name, _)| name).find(is_uv) {
        return Some(Primvar {
            values: array(attributes, name)?,
            indices: array(attributes, &format!("{name}:indices")),
        });
    }
    Some(Primvar {
        values: either(attributes, "primvars:st", "primvars:UVMap")?,
        indices: array(attributes, "primvars:st:indices"),
    })
}

/// `_findUV2Primvar( fields )`.
fn uv1(attributes: &Attributes) -> Option<Primvar> {
    Some(Primvar {
        values: array(attributes, "primvars:st1")?,
        indices: array(attributes, "primvars:st1:indices"),
    })
}

fn normals(attributes: &Attributes) -> Option<Primvar> {
    Some(Primvar {
        values: either(attributes, "normals", "primvars:normals")?,
        indices: either(attributes, "normals:indices", "primvars:normals:indices"),
    })
}

/// Whether a mesh without normals is smooth, and so gets the average of its
/// faces' at each point.
fn is_smooth(attributes: &Attributes) -> bool {
    let scheme = attributes.get("subdivisionScheme").and_then(Value::text);
    !matches!(scheme, Some("none" | "bilinear"))
}

/// `_expandAttribute( data, indices, itemSize )`.
fn expand(values: &[f64], indices: &[f64], size: usize) -> Vec<f64> {
    let item = |&index: &f64| {
        let start = index * size as f64;
        (0..size).map(move |i| at(values, start + i as f64))
    };
    indices.iter().flat_map(item).collect()
}

/// `_applyTriangulationPattern( indices, pattern )`.
fn apply(pattern: &[f64], indices: &[f64]) -> Vec<f64> {
    pattern.iter().map(|&place| at(indices, place)).collect()
}

/// `new BufferAttribute( new Float32Array( values ), itemSize )`.
fn attribute(values: impl IntoIterator<Item = f64>, size: usize) -> BufferAttribute {
    let values = values.into_iter().map(|value| value as f32);
    BufferAttribute::new(values.collect(), size)
}

fn faces<'a>(
    attributes: &Attributes,
    points: &'a [f64],
    indices: Option<&'a Array>,
    counts: &[f64],
) -> Result<Faces<'a>, Error> {
    let indices = indices.ok_or_else(|| error("a mesh has no faceVertexIndices"))?;
    let holes = array(attributes, "primvars:arnold:polygon_holes").unwrap_or_default();
    Faces::new(points, indices, counts, &holes)
}

/// The joints and weights of a mesh's points, or of its vertices.
struct Joints {
    indices: Array,
    weights: Array,
    /// How many of them each has.
    size: usize,
}

impl Joints {
    fn new(attributes: &Attributes) -> Result<Option<Self>, Error> {
        if !is_skinned(attributes) {
            return Ok(None);
        }
        let size = attributes.get(&format!("{JOINT_INDICES}:elementSize"));
        let size = size.filter(|size| size.is_truthy());
        let size = size.map_or(JOINTS as f64, Value::number);
        let indices = array(attributes, JOINT_INDICES).unwrap_or_default();
        if size.fract() != 0.0 || size < 1.0 || size > indices.len() as f64 {
            return Err(error("a mesh has no whole number of joints for a vertex"));
        }
        Ok(Some(Self {
            indices,
            weights: array(attributes, JOINT_WEIGHTS).unwrap_or_default(),
            size: size as usize,
        }))
    }

    /// `_selectTopWeights()`: the four heaviest joints of each vertex, given
    /// where its own are. `round` is what holds the weights until then.
    fn set(
        &self,
        geometry: &mut BufferGeometry,
        vertices: impl ExactSizeIterator<Item = f64>,
        round: impl Fn(f64) -> f64,
    ) {
        let or_zero = |value: f64| if value.is_nan() { 0.0 } else { value };
        let mut joints = Vec::with_capacity(vertices.len() * JOINTS);
        let mut weights = Vec::with_capacity(vertices.len() * JOINTS);
        for vertex in vertices {
            let place = |i: usize| vertex * self.size as f64 + i as f64;
            let joint = |i: usize| to_uint32(at(&self.indices, place(i))) as u16;
            let weight = |i: usize| or_zero(round(at(&self.weights, place(i))));
            let mut order: Vec<_> = (0..self.size).collect();
            if self.size <= JOINTS {
                order.iter().for_each(|&i| {
                    joints.push(joint(i));
                    weights.push(weight(i));
                });
                joints.resize(joints.len().next_multiple_of(JOINTS), 0);
                weights.resize(weights.len().next_multiple_of(JOINTS), 0.0);
                continue;
            }
            for k in 0..JOINTS {
                let mut heaviest = k;
                for j in k + 1..self.size {
                    if weight(order[j]) > weight(order[heaviest]) {
                        heaviest = j;
                    }
                }
                order.swap(k, heaviest);
            }
            let total: f64 = order[..JOINTS].iter().map(|&i| weight(i)).sum();
            for &i in &order[..JOINTS] {
                let is_moved = total > 0.0;
                joints.push(if is_moved { joint(i) } else { 0 });
                weights.push(if is_moved { weight(i) / total } else { 0.0 });
            }
        }
        geometry.set_attribute("skinIndex", BufferAttribute::uint16(joints, JOINTS, false));
        geometry.set_attribute("skinWeight", attribute(weights, JOINTS));
    }
}

/// `_buildGeometry( path, fields, hasSkinning )`.
pub(super) fn build(attributes: &Attributes) -> Result<BufferGeometry, Error> {
    let mut geometry = BufferGeometry::new();
    let Some(points) = not_empty(array(attributes, "points")) else {
        return Ok(geometry);
    };
    let face_indices = array(attributes, "faceVertexIndices");
    let triangles = match not_empty(array(attributes, "faceVertexCounts")) {
        Some(counts) => {
            let faces = faces(attributes, &points, face_indices.as_ref(), &counts)?;
            Some(faces.triangulate())
        }
        None => None,
    };
    let (indices, pattern) = match &triangles {
        Some(Triangles { indices, pattern }) => (Some(indices.as_slice()), Some(pattern)),
        None => (face_indices.as_deref(), None),
    };
    let of_points = |values: &[f64], size| match indices {
        Some(indices) if !indices.is_empty() => expand(values, indices, size),
        _ => values.to_vec(),
    };
    // By its own indices, for each point, or for each vertex of the faces.
    let by_index = |primvar: &Primvar, size| {
        let indices = not_empty(primvar.indices.clone())?;
        Some(expand(&primvar.values, &apply(pattern?, &indices), size))
    };

    let positions = of_points(&points, 3);
    let vertices = positions.len() / 3;
    geometry.set_attribute("position", attribute(positions, 3));

    let normals = normals(attributes).filter(|normals| !normals.values.is_empty());
    let normals = if let Some(normals) = normals {
        Some(by_index(&normals, 3).unwrap_or_else(|| match pattern {
            _ if normals.values.len() == points.len() => of_points(&normals.values, 3),
            Some(pattern) => expand(&normals.values, pattern, 3),
            None => normals.values.to_vec(),
        }))
    } else if is_smooth(attributes) {
        let indices = indices.ok_or_else(|| error("a mesh has neither faces nor normals"))?;
        Some(expand(&vertex_normals(&points, indices), indices, 3))
    } else {
        None
    };
    if let Some(normals) = normals {
        geometry.set_attribute("normal", attribute(normals, 3));
    }

    for (name, uv) in [("uv", uv(attributes)), ("uv1", uv1(attributes))] {
        let Some(uv) = uv.filter(|uv| !uv.values.is_empty()) else {
            continue;
        };
        let face_vertices = face_indices.as_ref().map_or(0, |indices| indices.len());
        let values = by_index(&uv, 2).unwrap_or_else(|| match (indices, pattern) {
            (Some(indices), _) if uv.values.len() * 3 == points.len() * 2 => {
                expand(&uv.values, indices, 2)
            }
            (_, Some(pattern)) if uv.values.len() == face_vertices * 2 => {
                expand(&uv.values, pattern, 2)
            }
            _ => uv.values.to_vec(),
        });
        geometry.set_attribute(name, attribute(values, 2));
    }

    if let Some(joints) = Joints::new(attributes)? {
        let indices = indices.filter(|indices| !indices.is_empty());
        let of_vertex = |i| indices.map_or(i as f64, |indices| at(indices, i as f64));
        joints.set(&mut geometry, (0..vertices).map(of_vertex), |weight| weight);
    }
    Ok(geometry)
}

/// The triangles in the order of their subsets, those in none first.
struct Sorted {
    /// The place each had before, and its subset.
    triangles: Vec<(usize, Option<usize>)>,
}

impl Sorted {
    fn new(faces: &Faces, subsets: &[Array]) -> Self {
        let mut starts = Vec::with_capacity(faces.len());
        let mut count = 0_usize;
        for face in 0..faces.len() {
            starts.push(count);
            if faces.is_hole(face) {
                continue;
            }
            let holes = faces.holes(face).iter();
            let vertices = faces.count(face) + holes.map(|&hole| faces.count(hole)).sum::<usize>();
            count += vertices.saturating_sub(2);
        }
        let mut subset_of = vec![None; count];
        for (i, subset) in subsets.iter().enumerate() {
            for &face in subset.iter() {
                let Some(&start) = starts.get(face as usize).filter(|_| face >= 0.0) else {
                    continue;
                };
                let end = start + faces.count(face as usize).saturating_sub(2);
                subset_of[start.min(count)..end.min(count)].fill(Some(i));
            }
        }
        let mut triangles: Vec<_> = subset_of.into_iter().enumerate().collect();
        triangles.sort_by_key(|&(_, subset)| subset);
        Self { triangles }
    }

    fn add_groups(&self, geometry: &mut BufferGeometry) {
        let mut start = 0;
        for group in self.triangles.chunk_by(|(_, a), (_, b)| a == b) {
            if let (_, Some(subset)) = group[0] {
                geometry.add_group(start * TRIANGLE, group.len() * TRIANGLE, subset);
            }
            start += group.len();
        }
    }

    /// The place each vertex had before.
    fn vertices(&self) -> impl ExactSizeIterator<Item = f64> + '_ {
        (0..self.triangles.len() * TRIANGLE).map(|i| {
            let (triangle, _) = self.triangles[i / TRIANGLE];
            (triangle * TRIANGLE + i % TRIANGLE) as f64
        })
    }

    /// Each vertex's index of those the triangles had.
    fn sort(&self, indices: &[f64]) -> Vec<f64> {
        self.vertices().map(|vertex| at(indices, vertex)).collect()
    }
}

/// `_buildGeometryWithSubsets( fields, geomSubsets, hasSkinning )`, given the
/// faces of each subset.
pub(super) fn build_with_subsets(
    attributes: &Attributes,
    subsets: &[Array],
) -> Result<BufferGeometry, Error> {
    let mut geometry = BufferGeometry::new();
    let points = not_empty(array(attributes, "points"));
    let counts = not_empty(array(attributes, "faceVertexCounts"));
    let (Some(points), Some(counts)) = (points, counts) else {
        return Ok(geometry);
    };
    let face_indices = array(attributes, "faceVertexIndices");
    let faces = faces(attributes, &points, face_indices.as_ref(), &counts)?;
    let sorted = Sorted::new(&faces, subsets);
    sorted.add_groups(&mut geometry);
    let triangles = faces.triangulate();
    let indices = sorted.sort(&triangles.indices);
    let pattern = sorted.sort(&triangles.pattern);
    let vertices = indices.len();

    // By its own indices, for each vertex of the faces, or for each point;
    // zeros if it is of neither length.
    let reorder = |values: &[f64], own: Option<Vec<f64>>, size: usize| {
        let own = own.as_deref();
        let by_vertex = (values.len() == faces.vertices() * size).then_some(&*pattern);
        let by_point = (values.len() * 3 == points.len() * size).then_some(&*indices);
        match own.or(by_vertex).or(by_point) {
            Some(indices) => expand(values, indices, size),
            None => vec![0.0; vertices * size],
        }
    };
    geometry.set_attribute("position", attribute(expand(&points, &indices, 3), 3));
    for (name, uv) in [("uv", uv(attributes)), ("uv1", uv1(attributes))] {
        if let Some(uv) = uv {
            let own = uv.indices.map(|indices| apply(&pattern, &indices));
            geometry.set_attribute(name, attribute(reorder(&uv.values, own, 2), 2));
        }
    }
    let normals = if let Some(normals) = normals(attributes) {
        let own = not_empty(normals.indices).map(|indices| apply(&pattern, &indices));
        Some(reorder(&normals.values, own, 3))
    } else if is_smooth(attributes) && !triangles.indices.is_empty() {
        // In the faces' order, which the sums depend on.
        let normals = vertex_normals(&points, &triangles.indices);
        Some(expand(&normals, &indices, 3))
    } else {
        None
    };
    if let Some(normals) = normals {
        geometry.set_attribute("normal", attribute(normals, 3));
    }
    if let Some(joints) = Joints::new(attributes)? {
        let single = |weight: f64| f64::from(weight as f32);
        joints.set(&mut geometry, indices.iter().copied(), single);
    }
    Ok(geometry)
}
