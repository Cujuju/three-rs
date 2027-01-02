//! Port of `three.js/examples/jsm/utils/BufferGeometryUtils.js` —
//! `remapAttribute()` and `mergeVertices()`. The other functions are in the
//! `buffer_geometry_*` files beside this one.

use std::collections::HashMap;
use std::rc::Rc;

use crate::core::{
    BufferAttribute, BufferGeometry, Index, InterleavedBuffer, StorageBufferAttribute, TypedArray,
};

/// The interleaved buffers a run of [`remap_attribute`] calls has already
/// remapped, by the id of the original, so that attributes which shared a
/// buffer still share one.
pub type RemappedBuffers = HashMap<usize, Rc<InterleavedBuffer>>;

/// `remapAttribute( attribute, sourceIndices, buffers )` — a new attribute
/// whose element `i` is element `source_indices[ i ]` of `attribute`, raw
/// values, item size, normalization and instancing kept.
///
/// An interleaved attribute takes its whole buffer along: pass the same
/// `buffers` for every attribute of a geometry.
pub fn remap_attribute(
    attribute: &BufferAttribute,
    source_indices: &[u32],
    buffers: &mut RemappedBuffers,
) -> BufferAttribute {
    if let Some(source) = attribute.data_buffer() {
        let data = buffers.entry(source.id()).or_insert_with(|| {
            let array = remap_array(&source.data(), source.stride(), source_indices);
            Rc::new(if source.is_instanced() {
                InterleavedBuffer::new_instanced(
                    array,
                    source.stride(),
                    source.mesh_per_attribute(),
                )
            } else {
                InterleavedBuffer::new(array, source.stride())
            })
        });
        return BufferAttribute::interleaved(
            data.clone(),
            attribute.item_size,
            attribute.offset(),
            attribute.normalized,
        );
    }

    let array = remap_array(&attribute.data(), attribute.item_size, source_indices);
    let item_size = attribute.item_size;

    let mut result = if attribute.storage_buffer().is_some() {
        let kind = array.kind();
        let storage = if attribute.is_instanced() {
            StorageBufferAttribute::new_instanced(array, item_size, kind)
        } else {
            StorageBufferAttribute::new(array, item_size, kind)
        };
        let mut result = BufferAttribute::from(storage);
        result.normalized = attribute.normalized;
        result
    } else if attribute.is_instanced() {
        BufferAttribute::from_typed_instanced(array, item_size, attribute.normalized)
    } else {
        BufferAttribute::from_typed(array, item_size, attribute.normalized)
    };
    result.set_mesh_per_attribute(attribute.mesh_per_attribute());
    result
}

/// The vertex of every triangle corner. `None` without positions, or when the
/// index names a vertex there is not.
pub(crate) fn corner_vertices(geometry: &BufferGeometry) -> Option<Vec<usize>> {
    let count = geometry.position()?.count();
    let Some(index) = &geometry.index else {
        return Some((0..count).collect());
    };
    (0..index.count())
        .map(|i| Some(index.get_x(i)).filter(|&vertex| vertex < count))
        .collect()
}

fn remap_array(array: &TypedArray, stride: usize, source_indices: &[u32]) -> TypedArray {
    fn pick<T: Copy>(array: &[T], stride: usize, source_indices: &[u32]) -> Vec<T> {
        source_indices
            .iter()
            .flat_map(|&i| &array[i as usize * stride..(i as usize + 1) * stride])
            .copied()
            .collect()
    }

    match array {
        TypedArray::F32(a) => TypedArray::F32(pick(a, stride, source_indices)),
        TypedArray::F16(a) => TypedArray::F16(pick(a, stride, source_indices)),
        TypedArray::I8(a) => TypedArray::I8(pick(a, stride, source_indices)),
        TypedArray::U8(a) => TypedArray::U8(pick(a, stride, source_indices)),
        TypedArray::U8Clamped(a) => TypedArray::U8Clamped(pick(a, stride, source_indices)),
        TypedArray::I16(a) => TypedArray::I16(pick(a, stride, source_indices)),
        TypedArray::U16(a) => TypedArray::U16(pick(a, stride, source_indices)),
        TypedArray::I32(a) => TypedArray::I32(pick(a, stride, source_indices)),
        TypedArray::U32(a) => TypedArray::U32(pick(a, stride, source_indices)),
    }
}

/// `mergeVertices( geometry, tolerance = 1e-4 )` — `geometry` indexed, with one
/// vertex for every set of vertices whose attributes all quantise to the same
/// steps of `tolerance`. The first vertex of a set, in index order, is kept
/// with its own values.
pub fn merge_vertices(geometry: &BufferGeometry, tolerance: f64) -> BufferGeometry {
    let tolerance = tolerance.max(f64::EPSILON);

    let attributes: Vec<&BufferAttribute> = geometry.attributes().map(|(_, a)| a).collect();
    let stride: usize = attributes.iter().map(|a| a.item_size).sum();
    let source_count = attributes.first().map_or(0, |a| a.count());
    let vertex_count = geometry
        .index
        .as_ref()
        .map_or(source_count, |index| index.count());

    // quantize source attributes to the tolerance grid
    let half_tolerance = tolerance * 0.5;
    let hash_multiplier = 10f64.powf((1.0 / tolerance).log10());
    let hash_additive = half_tolerance * hash_multiplier;

    let mut quantized = vec![0f64; source_count * stride];
    let mut offset = 0;
    for attr in &attributes {
        for i in 0..source_count {
            for k in 0..attr.item_size {
                // `+ 0` turns a negative zero positive, so equal steps have
                // equal bits; a NaN compares equal to itself as 0.5.
                let v = (attr.get_component(i, k) * hash_multiplier + hash_additive).trunc() + 0.0;
                quantized[i * stride + offset + k] = if v.is_nan() { 0.5 } else { v };
            }
        }
        offset += attr.item_size;
    }

    // Three's open-addressed hash table, as a `HashMap` over the same key.
    let mut table: HashMap<Vec<u64>, u32> = HashMap::new();
    let mut remap: Vec<Option<u32>> = vec![None; source_count];
    let mut source_indices: Vec<u32> = Vec::new();
    let mut new_indices: Vec<u32> = Vec::with_capacity(vertex_count);
    for i in 0..vertex_count {
        let index = geometry
            .index
            .as_ref()
            .map_or(i, |indices| indices.get_x(i));
        let merged = *remap[index].get_or_insert_with(|| {
            let key = quantized[index * stride..(index + 1) * stride]
                .iter()
                .map(|v| v.to_bits())
                .collect();
            *table.entry(key).or_insert_with(|| {
                source_indices.push(index as u32);
                source_indices.len() as u32 - 1
            })
        });
        new_indices.push(merged);
    }

    // generate result BufferGeometry
    let mut buffers = RemappedBuffers::new();
    let mut result = geometry.clone();
    for (name, attribute) in geometry.attributes() {
        result.set_attribute(
            name,
            remap_attribute(attribute, &source_indices, &mut buffers),
        );
    }
    for (name, targets) in geometry.morph_attributes() {
        let targets = targets
            .iter()
            .map(|a| remap_attribute(a, &source_indices, &mut buffers))
            .collect();
        result.set_morph_attribute(name, targets);
    }

    // indices
    result.set_index_attribute(if source_indices.len() > 65535 {
        Index::U32(new_indices)
    } else {
        Index::U16(new_indices.iter().map(|&i| i as u16).collect())
    });

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometries::icosahedron_geometry;

    /// The fluid page's particle: with `uv` gone, the smooth normals of an
    /// icosahedron subdivided once weld its 80 faces to 42 vertices.
    #[test]
    fn merge_vertices_welds_a_subdivided_icosahedron() {
        let mut source = icosahedron_geometry(0.008, 1);
        source.delete_attribute("uv");
        let corners = source.position().unwrap().count();
        assert!(source.index.is_none());

        let merged = merge_vertices(&source, 1e-4);

        let index = merged.index.as_ref().unwrap();
        assert!(matches!(index, Index::U16(_)));
        assert_eq!((corners, index.count()), (240, 240));
        assert_eq!(merged.position().unwrap().count(), 42);
        assert_eq!(merged.normal().unwrap().count(), 42);
        for i in 0..corners {
            for k in 0..3 {
                let (a, b) = (source.position().unwrap(), merged.position().unwrap());
                let distance = a.get_component(i, k) - b.get_component(index.get_x(i), k);
                assert!(distance.abs() <= 1e-4);
            }
        }
    }

    /// An index is followed, vertices nothing refers to are dropped, and
    /// vertices that differ in any one attribute stay apart.
    #[test]
    fn merge_vertices_compares_every_attribute_through_the_index() {
        let mut source = BufferGeometry::new();
        let position = vec![9.0, 9.0, 9.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -0.0, 0.0, 0.0];
        source.set_attribute("position", BufferAttribute::new(position, 3));
        source.set_attribute("tone", BufferAttribute::new(vec![0.0, 0.0, 0.0, 0.0], 1));
        source.set_index(&[1, 2, 3]);

        let merged = merge_vertices(&source, 1e-4);
        assert_eq!(merged.position().unwrap().count(), 2);
        let index = merged.index.as_ref().unwrap();
        assert_eq!([0, 1, 2].map(|i| index.get_x(i)), [0, 1, 0]);

        source.set_attribute("tone", BufferAttribute::new(vec![0.0, 0.0, 0.0, 1.0], 1));
        let merged = merge_vertices(&source, 1e-4);
        assert_eq!(merged.position().unwrap().count(), 3);
    }

    /// `BufferGeometryUtils.tests.js`, 'remapAttribute preserves raw values
    /// and metadata'.
    #[test]
    fn remap_attribute_preserves_raw_values_and_metadata() {
        let mut source = BufferAttribute::from_typed_instanced(
            TypedArray::U8(vec![0, 255, 10, 20, 30, 40]),
            2,
            true,
        );
        source.set_mesh_per_attribute(3);

        let result = remap_attribute(&source, &[2, 0, 2], &mut HashMap::new());

        assert!(matches!(&*result.data(), TypedArray::U8(a) if *a == [30, 40, 0, 255, 30, 40]));
        assert_eq!(result.item_size, 2);
        assert!(result.normalized && result.is_instanced());
        assert_eq!(result.mesh_per_attribute(), 3);
    }

    /// 'remapAttribute preserves shared interleaved buffers'.
    #[test]
    fn remap_attribute_preserves_shared_interleaved_buffers() {
        let buffer = Rc::new(InterleavedBuffer::new(vec![1i16, 2, 3, 4, 5, 6], 3));
        let a = BufferAttribute::interleaved(buffer.clone(), 1, 0, true);
        let b = BufferAttribute::interleaved(buffer, 2, 1, false);
        let mut buffers = HashMap::new();

        let a = remap_attribute(&a, &[1, 0], &mut buffers);
        let b = remap_attribute(&b, &[1, 0], &mut buffers);

        let data = a.data_buffer().unwrap();
        assert!(Rc::ptr_eq(data, b.data_buffer().unwrap()));
        assert!(matches!(&*data.data(), TypedArray::I16(a) if *a == [4, 5, 6, 1, 2, 3]));
        assert_eq!((a.offset(), a.item_size, a.normalized), (0, 1, true));
        assert_eq!((b.offset(), b.item_size, b.normalized), (1, 2, false));
        assert_eq!((b.get_x(0), b.get_y(0)), (5.0, 6.0));
    }
}
