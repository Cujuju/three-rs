//! `array( type, count )`, `.toArray()`, `uniformArray()` over any element
//! type and the `.setX()` … `.setXYZW()` swizzle setters —
//! `src/nodes/core/ArrayNode.js`, `accessors/UniformArrayNode.js` and
//! `utils/SetNode.js`.

use std::rc::Rc;

use super::{array, constant, expression, NodeRef, SettableValue, UniformArray};
use crate::nodes::node::{BufferId, BufferNode, BufferSource, LiveValue, Node, Type};
use crate::nodes::wgsl;

/// Components in one `vec4`, the narrowest element a uniform array can have.
const VEC4: usize = 4;

/// `array( type, count )` — `count` elements holding `type`'s default value:
/// zero, but a `vec4`'s `w`, which is one.
///
/// # Panics
///
/// When `count` is zero.
pub fn array_of_type(element_ty: Type, count: usize) -> NodeRef {
    let default = expression(&wgsl::default_constant(element_ty), element_ty);
    array(vec![default; count])
}

/// `UniformArrayNode.getPaddedType()`: the element type the uniform block
/// declares, whose stride WGSL's uniform address space accepts.
pub(crate) fn padded_type(element_ty: Type) -> Type {
    match element_ty {
        Type::Mat2 => Type::Mat2,
        Type::Mat3 | Type::Mat4 => Type::Mat4,
        _ => match element_ty.component_type() {
            Type::I32 => Type::IVec4,
            Type::U32 => Type::UVec4,
            Type::F32 => Type::Vec4,
            other => panic!("three-rs: uniformArray() cannot hold {other:?} elements"),
        },
    }
}

/// `UniformArrayNode.updateBuffer()`: `values`, each element's components in
/// turn, laid out at the padded stride.
pub(crate) fn pad_elements(element_ty: Type, values: &[f64]) -> Vec<f64> {
    let width = element_ty.components();
    let padded_width = padded_type(element_ty).components();
    let mut out = Vec::with_capacity(values.len() / width * padded_width);
    for element in values.chunks_exact(width) {
        let start = out.len();
        out.resize(start + padded_width, 0.0);
        let slot = &mut out[start..];
        if element_ty == Type::Mat3 {
            let columns = slot.as_chunks_mut::<VEC4>().0.iter_mut();
            for (column, source) in columns.zip(element.as_chunks::<3>().0) {
                column[..3].copy_from_slice(source);
            }
            slot[padded_width - 1] = 1.0;
        } else {
            slot[..width].copy_from_slice(element);
        }
    }
    out
}

/// Padded components as the words a uniform buffer of `ty` holds: an integer
/// array's are integers, as three's `Int32Array` and `Uint32Array` are.
pub(crate) fn buffer_words(ty: Type, values: impl IntoIterator<Item = f64>) -> Vec<u32> {
    let word: fn(f64) -> u32 = match ty.component_type() {
        Type::I32 => |v| (v as i32).cast_unsigned(),
        Type::U32 => |v| v as u32,
        _ => |v| (v as f32).to_bits(),
    };
    values.into_iter().map(word).collect()
}

fn element_count(element_ty: Type, values: &[f64]) -> usize {
    let width = element_ty.components().max(1);
    assert!(
        values.len().is_multiple_of(width),
        "three-rs: uniformArray() takes whole {element_ty:?} elements"
    );
    values.len() / width
}

/// `uniformArray( values, elementType )` — `values` holds each element's
/// components in turn, a matrix's by column. They are uploaded once;
/// [`uniform_array_settable`] is the form that can change.
///
/// ```
/// use three_rs::nodes::{tsl::{instance_index, uniform_array}, Type};
/// let speeds = uniform_array(Type::U32, vec![1.0, 2.0, 4.0]);
/// let speed = speeds.element_node(instance_index());
/// ```
///
/// # Panics
///
/// When `values` is not a whole number of elements, or `element_ty` is a
/// boolean type.
pub fn uniform_array(element_ty: Type, values: Vec<f64>) -> UniformArray {
    let count = element_count(element_ty, &values);
    let words = buffer_words(element_ty, pad_elements(element_ty, &values));
    let data = words.into_iter().map(f32::from_bits).collect();
    UniformArray::with_source(element_ty, count, BufferSource::UniformArray(Rc::new(data)))
}

/// [`uniform_array`] whose elements can be written between draws:
/// `UniformArrayNode.array`, which three pads and uploads again every render.
/// The cell holds the components end to end. The shader keeps the first
/// length: elements past it are not read, and missing ones are zero.
///
/// # Panics
///
/// As [`uniform_array`].
pub fn uniform_array_settable(element_ty: Type, values: Vec<f64>) -> (UniformArray, SettableValue) {
    let count = element_count(element_ty, &values);
    padded_type(element_ty);
    let cell = SettableValue::new(values);
    let read = cell.clone();
    let source = BufferSource::Live(LiveValue::new(move || {
        pad_elements(element_ty, &read.get())
    }));
    (UniformArray::with_source(element_ty, count, source), cell)
}

impl UniformArray {
    /// An array of `element_ty` over a source whose contents are padded.
    pub(crate) fn with_source(element_ty: Type, count: usize, source: BufferSource) -> Self {
        Self {
            buffer: Rc::new(BufferNode {
                id: BufferId::next(),
                source,
                element_ty: padded_type(element_ty),
                count,
                name: Default::default(),
            }),
            element_ty,
        }
    }

    /// `.element( i )`, in the array's element type.
    pub fn element(&self, index: usize) -> NodeRef {
        self.element_node(constant(Type::U32, vec![index as f64]))
    }

    /// `.element( node )` — [`element`](Self::element) at an index only the
    /// shader knows, such as a loop's `i`.
    pub fn element_node(&self, index: NodeRef) -> NodeRef {
        let element = self.padded_element(index);
        match self.element_ty.components() {
            _ if self.element_ty.is_matrix() => element.to(self.element_ty),
            1 => element.x(),
            2 => element.xy(),
            3 => element.xyz(),
            _ => element,
        }
    }
}

impl NodeRef {
    /// `node.toArray( count )` — an [`array()`] of `count` copies of this node.
    ///
    /// # Panics
    ///
    /// When `count` is zero.
    pub fn to_array(&self, count: usize) -> NodeRef {
        array(vec![self.clone(); count])
    }

    /// `node.setXY( value )` and its siblings — `SetNode`: this vector with
    /// `components` replaced by `value`. `components` takes any of three's
    /// spellings (`xyzw`, `rgba`, `stpq`) and is sorted into that order first,
    /// so `"zy"` writes `y` then `z`.
    ///
    /// A run is written from its first component on, as three writes it:
    /// `"xz"` replaces `x` and `y`.
    ///
    /// # Panics
    ///
    /// When `components` is empty, names an unknown component, or runs past
    /// the end of this vector.
    pub fn set(&self, components: &str, value: impl Into<NodeRef>) -> NodeRef {
        let mut indices: Vec<usize> = components
            .chars()
            .map(|c| match c {
                'x' | 'r' | 's' => 0,
                'y' | 'g' | 't' => 1,
                'z' | 'b' | 'p' => 2,
                'w' | 'a' | 'q' => 3,
                other => panic!("three-rs: set(): unknown component {other:?}"),
            })
            .collect();
        indices.sort_unstable();
        let start = *indices
            .first()
            .expect("three-rs: set() needs a component to write");
        assert!(
            start + indices.len() <= self.ty().components(),
            "three-rs: set({components:?}) runs past the end of a {:?}",
            self.ty()
        );
        NodeRef::new(Node::Set {
            source: self.clone(),
            start,
            len: indices.len(),
            value: value.into(),
        })
    }

    /// `node.setX( value )`.
    pub fn set_x(&self, x: impl Into<NodeRef>) -> NodeRef {
        self.set("x", x)
    }

    /// `node.setY( value )`.
    pub fn set_y(&self, y: impl Into<NodeRef>) -> NodeRef {
        self.set("y", y)
    }

    /// `node.setZ( value )`.
    pub fn set_z(&self, z: impl Into<NodeRef>) -> NodeRef {
        self.set("z", z)
    }

    /// `node.setW( value )`.
    pub fn set_w(&self, w: impl Into<NodeRef>) -> NodeRef {
        self.set("w", w)
    }
}
