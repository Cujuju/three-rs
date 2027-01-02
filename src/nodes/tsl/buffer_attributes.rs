//! `bufferAttribute()` and its dynamic and instanced forms
//! (`src/nodes/accessors/BufferAttributeNode.js`): a vertex attribute read
//! straight from its data rather than by name from the drawn geometry.
//!
//! Three takes a typed array, a `BufferAttribute` or an `InterleavedBuffer`,
//! with a stride and an offset. The port takes the [`BufferAttribute`] those
//! arguments build: [`BufferAttribute::interleaved`] is a view with an offset
//! into an [`InterleavedBuffer`](crate::core::InterleavedBuffer) that carries
//! the stride.

use std::rc::Rc;

use super::{instanced_attribute, join, NodeRef};
use crate::core::{ArrayKind, BufferAttribute};
use crate::nodes::node::{AttributeRef, BufferId, BufferSource, InstanceBuffer, Type};

/// Components of the largest vertex attribute, a `vec4`; a longer item is a
/// matrix read column by column.
const MAX_ATTRIBUTE_COMPONENTS: usize = 4;

/// `bufferAttribute( attribute )`, with `StaticDrawUsage`: the array is
/// uploaded again when the attribute's version moves
/// ([`set_needs_update`](BufferAttribute::set_needs_update)).
///
/// The node has the attribute's own type (`getTypeFromAttribute()`): `u32`
/// and `i32` for unnormalised integer arrays, `f32` otherwise. An item size of
/// 9 is a `mat3` and 16 a `mat4`, both over `f32` data. It steps per instance
/// if the attribute does ([`BufferAttribute::new_instanced`]). In the fragment
/// stage the value arrives through a varying.
///
/// # Panics
///
/// When the attribute is over a
/// [`StorageBufferAttribute`](crate::core::StorageBufferAttribute), which
/// [`storage()`](super::storage) reads, or its item size is not 1 to 4, 9 or
/// 16.
pub fn buffer_attribute(attribute: &Rc<BufferAttribute>) -> NodeRef {
    attribute_node(attribute, attribute.is_instanced(), false)
}

/// `dynamicBufferAttribute( attribute )`, with `DynamicDrawUsage`:
/// [`buffer_attribute`] uploaded once per render, with no version to move.
pub fn dynamic_buffer_attribute(attribute: &Rc<BufferAttribute>) -> NodeRef {
    attribute_node(attribute, attribute.is_instanced(), true)
}

/// `instancedDynamicBufferAttribute( attribute )`:
/// [`dynamic_buffer_attribute`] stepping once per instance, whether or not the
/// attribute was made with [`BufferAttribute::new_instanced`].
///
/// Three r188 takes the step mode from the array alone, so there a plain one
/// steps per vertex under this function too. The port keeps to the name.
pub fn instanced_dynamic_buffer_attribute(attribute: &Rc<BufferAttribute>) -> NodeRef {
    attribute_node(attribute, true, true)
}

fn attribute_node(attribute: &Rc<BufferAttribute>, instanced: bool, dynamic: bool) -> NodeRef {
    assert!(
        attribute.storage_buffer().is_none(),
        "three-rs: bufferAttribute() reads an attribute with an array of its own"
    );
    let item_size = attribute.item_size;
    let buffer = Rc::new(InstanceBuffer {
        id: BufferId::next(),
        source: BufferSource::VertexAttribute {
            attribute: AttributeRef(attribute.clone()),
            dynamic,
        },
        count: attribute.count(),
        item_size,
        per_vertex: !instanced,
    });
    if item_size <= MAX_ATTRIBUTE_COMPONENTS {
        let ty = attribute.desc("", 0).shader_type();
        return instanced_attribute(&buffer, 0, ty);
    }
    let (matrix, column) = match item_size {
        9 => (Type::Mat3, Type::Vec3),
        16 => (Type::Mat4, Type::Vec4),
        other => panic!("three-rs: bufferAttribute() has no type for an item size of {other}"),
    };
    assert!(
        attribute.kind() == ArrayKind::F32,
        "three-rs: a matrix bufferAttribute() reads f32 data"
    );
    let columns = (0..item_size).step_by(column.components());
    join(
        matrix,
        columns
            .map(|offset| instanced_attribute(&buffer, offset, column))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::InterleavedBuffer;
    use crate::materials::{setup, MeshBasicNodeMaterial, SetupContext};
    use crate::nodes::NodeBuilder;

    /// The same WGSL over a buffer laid out otherwise is another pipeline.
    #[test]
    fn the_layout_is_part_of_the_program_key() {
        let buffer = |stride: usize| Rc::new(InterleavedBuffer::new(vec![0.0f32; 24], stride));
        let key = |views: [(Rc<InterleavedBuffer>, usize); 2]| {
            let [a, b] = views.map(|(data, offset)| {
                buffer_attribute(&Rc::new(BufferAttribute::interleaved(
                    data, 2, offset, false,
                )))
            });
            let mut material = MeshBasicNodeMaterial::new();
            material.fragment_node = Some(join(Type::Vec4, vec![a, b]));
            NodeBuilder::new()
                .build(&setup(&material, &SetupContext::default(), None))
                .cache_key
        };
        let shared = |stride, offsets: [usize; 2]| {
            let data = buffer(stride);
            key(offsets.map(|offset| (data.clone(), offset)))
        };
        let first = shared(4, [0, 2]);
        assert_eq!(first, shared(4, [0, 2]));
        assert_ne!(first, shared(6, [0, 2]), "stride");
        assert_ne!(first, shared(4, [0, 1]), "offset");
        assert_ne!(first, key([(buffer(4), 0), (buffer(4), 2)]), "sharing");
    }
}
