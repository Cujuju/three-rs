//! `bufferAttribute()` and its dynamic and instanced forms —
//! `src/nodes/accessors/BufferAttributeNode.js`: a vertex attribute read
//! straight from its data rather than by name from the drawn geometry.
//!
//! Three takes a typed array, a `BufferAttribute` or an `InterleavedBuffer`,
//! with a stride and an offset. The port takes the [`BufferAttribute`] those
//! arguments build: [`BufferAttribute::interleaved`] is a view with an offset
//! into an [`InterleavedBuffer`](crate::core::InterleavedBuffer) that carries
//! the stride. Per instance or per vertex comes from the attribute too
//! (`isInstancedBufferAttribute`), as it does in three for every type but the
//! two matrices.

use std::rc::Rc;

use super::{join, NodeRef};
use crate::core::BufferAttribute;
use crate::nodes::node::{AttributeRef, BufferId, BufferSource, InstanceBuffer, Node, Type};

/// Components of the largest vertex attribute, a `vec4`; a longer item is a
/// matrix read column by column.
const MAX_ATTRIBUTE_COMPONENTS: usize = 4;

/// `bufferAttribute( attribute )` — `StaticDrawUsage`: the array is uploaded
/// again when the attribute's version moves
/// ([`set_needs_update`](BufferAttribute::set_needs_update)).
///
/// The node has the attribute's own type (`getTypeFromAttribute()`): `u32`
/// and `i32` for unnormalised integer arrays, `f32` otherwise. An item size of
/// 9 is a `mat3` and 16 a `mat4`, both over `f32` data. In the fragment stage
/// the value arrives through a varying.
///
/// # Panics
///
/// When the attribute is external or a storage attribute, or its item size is
/// not 1–4, 9 or 16.
pub fn buffer_attribute(attribute: &Rc<BufferAttribute>) -> NodeRef {
    attribute_node(attribute, attribute.is_instanced(), false)
}

/// `dynamicBufferAttribute( attribute )` — `DynamicDrawUsage`: the array is
/// uploaded once per pass, with no version to move.
pub fn dynamic_buffer_attribute(attribute: &Rc<BufferAttribute>) -> NodeRef {
    attribute_node(attribute, attribute.is_instanced(), true)
}

/// `instancedDynamicBufferAttribute( attribute )` —
/// [`dynamic_buffer_attribute`] stepping once per instance, whether or not the
/// attribute was made with [`BufferAttribute::new_instanced`].
pub fn instanced_dynamic_buffer_attribute(attribute: &Rc<BufferAttribute>) -> NodeRef {
    attribute_node(attribute, true, true)
}

fn attribute_node(attribute: &Rc<BufferAttribute>, instanced: bool, dynamic: bool) -> NodeRef {
    assert!(
        !attribute.is_external() && attribute.storage_buffer().is_none(),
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
    let view = |offset, ty| {
        NodeRef::new(Node::InstancedAttribute {
            buffer: buffer.clone(),
            offset,
            ty,
        })
    };
    if item_size <= MAX_ATTRIBUTE_COMPONENTS {
        let ty = attribute.desc("", 0).shader_type();
        return view(0, ty);
    }
    let (matrix, column) = match item_size {
        9 => (Type::Mat3, Type::Vec3),
        16 => (Type::Mat4, Type::Vec4),
        other => panic!("three-rs: bufferAttribute() has no type for an item size of {other}"),
    };
    assert!(
        attribute.data().as_f32().is_some(),
        "three-rs: a matrix bufferAttribute() reads f32 data"
    );
    let width = column.components();
    let columns = (0..item_size).step_by(width);
    join(matrix, columns.map(|offset| view(offset, column)).collect())
}
