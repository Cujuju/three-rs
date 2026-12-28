//! Port of `three.js/examples/jsm/modifiers/EdgeSplitModifier.js`.

use crate::addons::buffer_geometry_convert::raw_component;
use crate::addons::buffer_geometry_utils::merge_vertices_default;
use crate::addons::geometry_access::{corner_vertices, require_attribute};
use crate::core::{BufferAttribute, BufferGeometry, TypedArray};
use crate::math::Vector3;
use crate::Error;

const OPERATION: &str = "EdgeSplitModifier";

/// Widens the cut-off, so that rounding does not split faces right at it.
const CUT_OFF_TOLERANCE: f64 = 0.001;

/// `EdgeSplitModifier` — gives the faces at a sharp edge vertices of their own,
/// so that `computeVertexNormals()` does not smooth the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeSplitModifier;

/// Corners that move from the vertex of the `original` corner to a new one.
struct Split {
    original: usize,
    corners: Vec<usize>,
}

impl EdgeSplitModifier {
    /// `EdgeSplitModifier.modify( geometry, cutOffAngle, tryKeepNormals )` — a
    /// new, indexed geometry. three.js' default for `try_keep_normals` is true.
    ///
    /// As in three.js, a geometry without normals gets none, and the result
    /// has neither groups nor morph targets. Vertices that no face uses are
    /// kept, where three.js throws a `TypeError`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidGeometry`] when `position` is missing, an attribute or
    /// the index is in a caller-owned GPU buffer, or an index is out of range;
    /// [`Error::MergeGeometry`] when the vertices cannot be merged.
    pub fn modify(
        &self,
        geometry: &BufferGeometry,
        cut_off_angle: f64,
        try_keep_normals: bool,
    ) -> Result<BufferGeometry, Error> {
        require_attribute(geometry, "position", OPERATION)?;
        let had_normals = geometry.has_attribute("normal");
        let old_normals = (had_normals && try_keep_normals && geometry.index.is_some())
            .then(|| require_attribute(geometry, "normal", OPERATION).cloned())
            .transpose()?;

        let mut geometry = geometry.clone();
        geometry.delete_attribute("normal");
        if geometry.index.is_none() {
            geometry = merge_vertices_default(&geometry)?;
        }

        let position = require_attribute(&geometry, "position", OPERATION)?;
        let vertices = corner_vertices(&geometry).ok_or_else(|| Error::InvalidGeometry {
            operation: OPERATION,
            reason: "the index must be readable by the CPU and within range".into(),
        })?;

        let normals = corner_normals(position, &vertices);
        let mut vertex_corners = vec![Vec::new(); position.count()];
        for (corner, &vertex) in vertices.iter().enumerate() {
            vertex_corners[vertex].push(corner);
        }

        let cut_off = cut_off_angle.cos() - CUT_OFF_TOLERANCE;
        let mut splits = Vec::new();
        for corners in vertex_corners {
            split_corners(corners, &normals, cut_off, &mut splits);
        }

        let mut result = split_geometry(&geometry, &vertices, &splits)?;
        if had_normals {
            result.compute_vertex_normals();
            if let Some(old) = old_normals {
                restore_normals(&mut result, &old, &splits);
            }
        }
        Ok(result)
    }
}

/// The normal of its face for each corner, rounded as in a `Float32Array`.
fn corner_normals(position: &BufferAttribute, vertices: &[usize]) -> Vec<Vector3> {
    let mut normals = Vec::with_capacity(vertices.len());
    for face in vertices.as_chunks::<3>().0 {
        let [a, b, c] = face.map(|v| {
            let [x, y, z] = [0, 1, 2].map(|c| raw_component(position, v, c));
            Vector3::new(x, y, z)
        });
        let mut cb = c;
        cb.sub(&b);
        let mut ab = a;
        ab.sub(&b);
        let normal = cb.crossed(&ab).normalized();
        let [x, y, z] = normal.to_array().map(|v| f64::from(v as f32));
        normals.extend([Vector3::new(x, y, z).normalized(); 3]);
    }
    // corners of an incomplete last face
    normals.resize(vertices.len(), Vector3::new(f64::NAN, f64::NAN, f64::NAN));
    normals
}

/// `edgeSplit()` for one vertex: the largest set of corners within the cut-off
/// of one of them stays, and the rest splits again.
fn split_corners(
    mut corners: Vec<usize>,
    normals: &[Vector3],
    cut_off: f64,
    splits: &mut Vec<Split>,
) {
    let mut original = None;
    while !corners.is_empty() {
        let mut best: Option<(Vec<usize>, Vec<usize>)> = None;
        for &first in &corners {
            let (mut kept, mut split) = (vec![first], Vec::new());
            for &corner in corners.iter().filter(|&&corner| corner != first) {
                if normals[corner].dot(&normals[first]) < cut_off {
                    split.push(corner);
                } else {
                    kept.push(corner);
                }
            }
            if best.as_ref().is_none_or(|(b, _)| kept.len() > b.len()) {
                best = Some((kept, split));
            }
        }
        let Some((kept, split)) = best else { break };

        let first = kept[0];
        if let Some(original) = original {
            splits.push(Split {
                original,
                corners: kept,
            });
        }
        // `original || currentGroup[ 0 ]`: corner 0 counts as none
        original = original.filter(|&corner| corner != 0).or(Some(first));
        corners = split;
    }
}

/// Copies every attribute and appends one vertex per split, after as many
/// slots as there are corners.
fn split_geometry(
    geometry: &BufferGeometry,
    vertices: &[usize],
    splits: &[Split],
) -> Result<BufferGeometry, Error> {
    let mut result = BufferGeometry::new();
    // three.js throws when the vertices outnumber the corners
    let position_count = geometry.position().map_or(0, BufferAttribute::count);
    let first_new = vertices.len().max(position_count);

    let mut indices: Vec<u32> = vertices.iter().map(|&v| v as u32).collect();
    for (i, split) in splits.iter().enumerate() {
        for &corner in &split.corners {
            indices[corner] = (first_new + i) as u32;
        }
    }
    result.set_index_attribute(BufferAttribute::from_typed(
        TypedArray::U32(indices),
        1,
        false,
    ));

    let names: Vec<String> = geometry.attributes().map(|(n, _)| n.to_owned()).collect();
    for name in &names {
        let Some(old) = geometry.get_attribute(name).filter(|a| !a.is_external()) else {
            return Err(Error::InvalidGeometry {
                operation: OPERATION,
                reason: format!("attribute \"{name}\" is in a caller-owned GPU buffer"),
            });
        };
        let size = old.item_size;
        let zeros = TypedArray::zeros(old.kind(), (first_new + splits.len()) * size);
        let mut new = BufferAttribute::from_typed(zeros, size, old.normalized);
        let mut copy = |to: usize, from: usize| {
            for c in 0..size {
                new.set_component(to, c, old.get_component(from, c));
            }
        };
        for vertex in 0..old.count().min(first_new) {
            copy(vertex, vertex);
        }
        for (i, split) in splits.iter().enumerate() {
            let from = vertices[split.original];
            if from < old.count() {
                copy(first_new + i, from);
            }
        }
        result.set_attribute(name, new);
    }
    Ok(result)
}

/// Puts back the old normals. three.js marks the changed ones by the number of
/// a *corner* and reads the marks by vertex, so a split vertex can get its old
/// normal back, and an unsplit one can lose it. Kept.
fn restore_normals(geometry: &mut BufferGeometry, old: &BufferAttribute, splits: &[Split]) {
    let mut changed = vec![false; old.count()];
    for split in splits {
        if let Some(changed) = changed.get_mut(split.original) {
            *changed = true;
        }
    }
    let Some(normal) = geometry.get_attribute_mut("normal") else {
        return;
    };
    for i in (0..old.count().min(normal.count())).filter(|&i| !changed[i]) {
        let [x, y, z] = [0, 1, 2].map(|c| raw_component(old, i, c));
        normal.set_xyz(i, x, y, z);
    }
}
