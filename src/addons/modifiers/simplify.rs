//! Port of `three.js/examples/jsm/modifiers/SimplifyModifier.js`.

use super::simplifier::{simplify, Input, Vec3};
use super::{invalid, position, MERGE_TOLERANCE};
use crate::addons::utils::{corner_vertices, merge_vertices};
use crate::core::{BufferAttribute, BufferGeometry, Index, TypedArray};
use crate::Error;

const NAME: &str = "SimplifyModifier";

/// What a change of the normal or of the texture coordinates counts, next to
/// one of the position.
const NORMAL_WEIGHT: f32 = 0.25;
const UV_WEIGHT: f32 = 0.5;

/// Relative to the size of the mesh: the vertex count is the only limit.
const TARGET_ERROR: f32 = 1.0;

/// `SimplifyModifier` — removes the vertices that matter least to the shape,
/// for example for a level of detail.
///
/// three.js runs [meshoptimizer](https://github.com/zeux/meshoptimizer) as
/// WebAssembly, and so asynchronously. The port has its algorithm in Rust.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimplifyModifier;

impl SimplifyModifier {
    /// `SimplifyModifier.modify( geometry, count )` — a new, indexed geometry
    /// without about `count` of the vertices. It has no groups and no morph
    /// targets, as in three.js.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidGeometry`] when `position` is missing, or when the index
    /// names a vertex there is not or does not hold one or more whole
    /// triangles.
    pub fn modify(&self, geometry: &BufferGeometry, count: usize) -> Result<BufferGeometry, Error> {
        position(geometry, NAME)?;
        let merged;
        let geometry = if geometry.index.is_none() {
            merged = merge_vertices(geometry, MERGE_TOLERANCE);
            &merged
        } else {
            geometry
        };

        let position = position(geometry, NAME)?;
        let vertex_count = position.count();
        let indices = corner_vertices(geometry)
            .filter(|v| !v.is_empty() && v.len() % 3 == 0)
            .ok_or_else(|| invalid(NAME, "the index must hold whole triangles, within range"))?;

        let positions: Vec<Vec3> = (0..vertex_count)
            .map(|i| [0, 1, 2].map(|c| position.get_component(i, c) as f32))
            .collect();
        let (attributes, weights) = weighted_attributes(geometry, vertex_count);
        let ratio = (1.0 - count as f64 / vertex_count as f64).clamp(0.0, 1.0);
        let target_triangles = (indices.len() as f64 * ratio / 3.0).floor() as usize;

        let mut simplified = simplify(&Input {
            indices: &indices,
            positions: &positions,
            attributes: &attributes,
            weights: &weights,
            target_index_count: target_triangles.max(1) * 3,
            target_error: TARGET_ERROR,
        });
        let kept = compact(&mut simplified, vertex_count);
        Ok(build(geometry, &simplified, &kept))
    }
}

/// The normals and texture coordinates per vertex, and the weight of each.
fn weighted_attributes(geometry: &BufferGeometry, vertex_count: usize) -> (Vec<f32>, Vec<f32>) {
    let used: Vec<(&BufferAttribute, usize, f32)> =
        [("normal", 3, NORMAL_WEIGHT), ("uv", 2, UV_WEIGHT)]
            .into_iter()
            .filter_map(|(name, size, weight)| Some((geometry.get_attribute(name)?, size, weight)))
            .collect();
    let mut values = Vec::new();
    for i in 0..vertex_count {
        for &(attribute, size, _) in &used {
            values.extend((0..size).map(|c| attribute.get_component(i, c) as f32));
        }
    }
    let weights = used
        .iter()
        .flat_map(|&(_, size, weight)| std::iter::repeat_n(weight, size))
        .collect();
    (values, weights)
}

/// `MeshoptSimplifier.compactMesh()`: numbers the vertices in the order of
/// their first use, and returns the old number of each.
fn compact(indices: &mut [usize], vertex_count: usize) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut remap = vec![None; vertex_count];
    for index in indices {
        *index = *remap[*index].get_or_insert_with(|| {
            kept.push(*index);
            kept.len() - 1
        });
    }
    kept
}

/// The `kept` vertices, and the index in the array type it had.
fn build(geometry: &BufferGeometry, indices: &[usize], kept: &[usize]) -> BufferGeometry {
    let mut result = BufferGeometry::new();
    for (name, attribute) in geometry.attributes() {
        let size = attribute.item_size;
        let zeros = TypedArray::zeros(attribute.kind(), kept.len() * size);
        let mut new = BufferAttribute::from_typed(zeros, size, attribute.normalized);
        for (to, &from) in kept.iter().enumerate() {
            for c in 0..size {
                new.set_component(to, c, attribute.get_component(from, c));
            }
        }
        result.set_attribute(name, new);
    }
    result.set_index_attribute(match geometry.index {
        Some(Index::U16(_)) => Index::U16(indices.iter().map(|&i| i as u16).collect()),
        _ => Index::U32(indices.iter().map(|&i| i as u32).collect()),
    });
    result
}
