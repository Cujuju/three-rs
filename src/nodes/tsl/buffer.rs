//! `buffer( value, type, count )` — `src/nodes/accessors/BufferNode.js`.

use std::rc::Rc;

use super::*;
use crate::core::{TypedArray, UpdateRange};
use crate::nodes::node::BufferValue;

/// 32-bit words in one element of a uniform `array< T, N >`. WGSL wants the
/// stride to be a multiple of 16 bytes, so scalars and `vec2`s have none.
fn uniform_stride_words(ty: Type) -> usize {
    match ty {
        Type::Vec3 | Type::IVec3 | Type::UVec3 => 4,
        Type::Vec4 | Type::IVec4 | Type::UVec4 | Type::Mat2 => 4,
        Type::Mat3 => 12,
        Type::Mat4 => 16,
        _ => panic!(
            "three-rs: buffer() elements need a 16-byte stride in a uniform block, which {ty:?} \
             lacks; use uniformArray()"
        ),
    }
}

/// A `BufferNode`: a typed array bound as a uniform `array< type, count >`.
/// Clones share the array and the binding.
#[derive(Clone)]
pub struct UniformBuffer {
    node: Rc<BufferNode>,
    value: BufferValue,
}

/// `buffer( value, type, count )`. The array is uploaded as it is, so it must
/// already have WGSL's layout: a `vec3` takes four elements, a `mat3` twelve.
///
/// ```no_run
/// use three_rs::nodes::{tsl::*, Type};
///
/// let palette = buffer(vec![1.0f32; 16], Type::Vec4, 4);
/// let color = palette.element(uv().x().mul(4.0).clamp(0.0, 3.0).to(Type::I32));
/// // Later writes reach the next draw.
/// palette.update(|array| array.set(0, 0.5));
/// ```
///
/// # Panics
///
/// If `value` is not a 32-bit array of at least `count` elements, `count` is
/// 0, or `element_ty` has no 16-byte uniform stride.
pub fn buffer(value: impl Into<TypedArray>, element_ty: Type, count: usize) -> UniformBuffer {
    assert!(count > 0, "three-rs: buffer() of no elements");
    let value = BufferValue::new(
        value.into(),
        count
            .checked_mul(uniform_stride_words(element_ty))
            .expect("three-rs: buffer() element count overflow"),
    );
    UniformBuffer {
        node: Rc::new(BufferNode {
            id: crate::nodes::node::BufferId::next(),
            source: BufferSource::Value(value.clone()),
            element_ty,
            count,
        }),
        value,
    }
}

impl UniformBuffer {
    /// `.element( index )` — `NodeBuffer_N.value[ index ]`.
    pub fn element(&self, index: impl Into<NodeRef>) -> NodeRef {
        NodeRef::new(Node::BufferElement {
            buffer: self.node.clone(),
            index: index.into(),
        })
    }

    /// Change `bufferNode.value` in place; the next draw uploads it.
    ///
    /// # Panics
    ///
    /// If `write` leaves an array [`buffer`] would have refused.
    pub fn update(&self, write: impl FnOnce(&mut TypedArray)) {
        self.value.update(write);
    }

    /// `bufferNode.addUpdateRange( start, count )`, in array elements: the
    /// next upload writes only the ranges added since the last one.
    pub fn add_update_range(&self, start: usize, count: usize) {
        self.value
            .update_ranges()
            .borrow_mut()
            .push(UpdateRange { start, count });
    }

    /// `bufferNode.clearUpdateRanges()`.
    pub fn clear_update_ranges(&self) {
        self.value.update_ranges().borrow_mut().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_binding_stops_at_the_declared_extent() {
        let words = uniform_stride_words(Type::Vec4);
        let palette = buffer(vec![1.0f32; words * 2], Type::Vec4, 1);
        assert_eq!(palette.value.bytes(), 1.0f32.to_le_bytes().repeat(words));
        palette.update(|array| *array = vec![2.0f32; words * 3].into());
        assert_eq!(palette.value.bytes(), 2.0f32.to_le_bytes().repeat(words));
    }
}
