//! Port of `three.js/examples/jsm/utils/BufferGeometryUtils.js` — the part
//! [`unwrap_uvs`](super::unwrap_uvs) needs.

use std::collections::HashMap;
use std::rc::Rc;

use crate::core::{BufferAttribute, InterleavedBuffer, StorageBufferAttribute, TypedArray};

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

#[cfg(test)]
mod tests {
    use super::*;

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
