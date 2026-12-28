//! `array()`, `uniformArray()` and the `.setX()` … `.setXYZW()` swizzle
//! setters — `src/nodes/core/ArrayNode.js`, `accessors/UniformArrayNode.js`
//! and `utils/SetNode.js`.

use std::rc::Rc;

use super::{constant, NodeRef, SettableValue};
use crate::nodes::node::{BufferId, BufferNode, BufferSource, LiveValue, Node, Type};

/// `array( [ node, … ] )` — a WGSL array value whose elements take the first
/// one's type. Index it with [`NodeRef::element`] or
/// [`NodeRef::element_node`]; read more than once, it is held in one variable.
///
/// ```
/// use three_rs::nodes::tsl::{array, float, uv};
/// let ramp = array(vec![uv().x(), float(0.5), uv().y()]);
/// let last = ramp.element(2);
/// ```
///
/// # Panics
///
/// When `values` is empty: there is no element to take the type from. Use
/// [`array_of_type`].
pub fn array(values: Vec<NodeRef>) -> NodeRef {
    let element_ty = values
        .first()
        .expect("three-rs: array() needs at least one element")
        .ty();
    NodeRef::new(Node::Array {
        element_ty,
        count: values.len(),
        values: Some(values),
    })
}

/// `array( type, count )` — `count` elements holding `type`'s default value.
pub fn array_of_type(element_ty: Type, count: usize) -> NodeRef {
    NodeRef::new(Node::Array {
        element_ty,
        count,
        values: None,
    })
}

impl NodeRef {
    /// ArrayNode.getElementType and getArrayCount, including transparent wrappers.
    pub(crate) fn array_shape(&self) -> Option<(Type, usize)> {
        match self.node() {
            Node::Array {
                element_ty, count, ..
            } => Some((*element_ty, *count)),
            Node::ConstArray { element_ty, values } | Node::ArrayVar { element_ty, values } => {
                Some((*element_ty, values.len() / element_ty.components().max(1)))
            }
            Node::Workgroup(def) => Some((def.element_ty, def.count)),
            Node::Var(v) | Node::VarIntent(v) | Node::Let(v) => v.value.array_shape(),
            Node::Context { node, .. }
            | Node::Isolate { node }
            | Node::IsolateRoot { node }
            | Node::Debug { node, .. }
            | Node::Block { result: node, .. } => node.array_shape(),
            _ => None,
        }
    }

    /// `node.toArray( count )` — an [`array()`] of `count` copies of this node.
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

/// `uniformArray( values )` — an array in a uniform block.
///
/// Held by the caller like a [`StorageArray`](super::StorageArray), because
/// its identity is the buffer: every `element()` of one array reaches the same
/// `NodeBuffer_N` binding.
#[derive(Clone)]
pub struct UniformArray {
    buffer: Rc<BufferNode>,
    /// `UniformArrayNode.elementType`; the buffer holds [`padded_type`].
    element_ty: Type,
    /// The unpadded elements of a [`uniform_array`], for
    /// [`set_values`](UniformArray::set_values).
    values: Option<SettableValue>,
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

/// `UniformArrayNode.updateBuffer()`: `values`, `element_ty`'s components in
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
            for (column, source) in element.as_chunks::<3>().0.iter().enumerate() {
                slot[column * 4..column * 4 + 3].copy_from_slice(source);
            }
            slot[15] = 1.0;
        } else {
            slot[..width].copy_from_slice(element);
        }
    }
    out
}

/// `uniformArray( values, elementType )` — `values` holds each element's
/// components in turn, a matrix's by column. The buffer is written again for
/// every draw, so [`UniformArray::set_values`] shows in the next one.
///
/// # Panics
///
/// When `values` is not a whole number of elements, or `element_ty` is a
/// boolean type.
pub fn uniform_array(element_ty: Type, values: Vec<f64>) -> UniformArray {
    assert_whole_elements(element_ty, &values);
    let count = values.len() / element_ty.components();
    let values = SettableValue::new(values);
    let read = values.clone();
    UniformArray {
        values: Some(values),
        ..UniformArray::with_source(
            element_ty,
            count,
            BufferSource::Live(LiveValue::new(move || {
                pad_elements(element_ty, &read.get())
            })),
        )
    }
}

fn assert_whole_elements(element_ty: Type, values: &[f64]) {
    assert_eq!(
        values.len() % element_ty.components().max(1),
        0,
        "three-rs: uniformArray() takes whole {element_ty:?} elements"
    );
}

/// A [`uniform_array`] whose values never change: uploaded once.
fn constant_uniform_array(element_ty: Type, values: &[f64]) -> UniformArray {
    let padded = pad_elements(element_ty, values);
    UniformArray::with_source(
        element_ty,
        values.len() / element_ty.components(),
        BufferSource::UniformArray(Rc::new(padded.iter().map(|&v| v as f32).collect())),
    )
}

/// `uniformArray( [ Vector3, … ] )`, uploaded once.
pub fn uniform_array_vec3(values: &[[f64; 3]]) -> UniformArray {
    constant_uniform_array(Type::Vec3, values.as_flattened())
}

/// `uniformArray( [ Vector2, … ] )`, uploaded once: `DepthOfFieldNode`'s two
/// bokeh kernels.
pub fn uniform_array_vec2(values: &[[f64; 2]]) -> UniformArray {
    constant_uniform_array(Type::Vec2, values.as_flattened())
}

/// `uniformArray( [ 1.0, 1.5, … ] )`, uploaded once.
pub fn uniform_array_f32(values: &[f64]) -> UniformArray {
    constant_uniform_array(Type::F32, values)
}

impl UniformArray {
    /// An array over any buffer source whose contents are already padded.
    pub(crate) fn with_source(element_ty: Type, count: usize, source: BufferSource) -> Self {
        Self {
            buffer: Rc::new(BufferNode {
                id: BufferId::next(),
                source,
                element_ty: padded_type(element_ty),
                count,
            }),
            element_ty,
            values: None,
        }
    }

    /// `.element( i )` — the element in the array's own type.
    pub fn element(&self, index: usize) -> NodeRef {
        self.element_node(constant(Type::U32, vec![index as f64]))
    }

    /// `.element( node )` — [`element`](Self::element) at an index only the
    /// shader knows, such as a loop's `i`.
    pub fn element_node(&self, index: NodeRef) -> NodeRef {
        self.padded_element(index).to(self.element_ty)
    }

    /// `uniformArray.array = values` — the same number of elements, for the
    /// next draw on.
    ///
    /// # Panics
    ///
    /// When the length differs, which the compiled shader cannot follow, or
    /// the array is one of the uploaded-once kinds.
    pub fn set_values(&self, values: Vec<f64>) {
        let cell = self
            .values
            .as_ref()
            .expect("three-rs: only a uniform_array() can be written again");
        assert_eq!(
            values.len(),
            self.buffer.count * self.element_ty.components(),
            "three-rs: a uniformArray() keeps its length"
        );
        cell.set(values);
    }

    fn padded_element(&self, index: NodeRef) -> NodeRef {
        NodeRef::new(Node::BufferElement {
            buffer: self.buffer.clone(),
            index,
        })
    }

    /// `.element( i )` on a `Vector2` array — `NodeBuffer_N.value[ i ].xy`.
    pub fn element_xy(&self, index: NodeRef) -> NodeRef {
        self.padded_element(index).xy()
    }

    /// `.element( i )` on a `Vector3` array — `NodeBuffer_N.value[ i ].xyz`.
    pub fn element_xyz(&self, index: NodeRef) -> NodeRef {
        self.padded_element(index).xyz()
    }

    /// `.element( i )` on a float array — `NodeBuffer_N.value[ i ].x`.
    pub fn element_x(&self, index: NodeRef) -> NodeRef {
        self.padded_element(index).x()
    }
}

/// `uniformArray( array )` over a `Vector3` array the application keeps
/// changing — `LightProbeHelper`'s `uniformArray( lightProbe.sh.coefficients
/// )`. `read` returns the elements already padded, four floats each, and is
/// called every draw; `count` is the element count the WGSL declares.
pub(crate) fn uniform_array_live(
    count: usize,
    read: impl Fn() -> Vec<f64> + 'static,
) -> UniformArray {
    UniformArray::with_source(Type::Vec3, count, BufferSource::Live(LiveValue::new(read)))
}

/// `LightProbeNode.lightProbe` — the nine coefficients, times the light's
/// intensity, of the probe at `index` of the renderer's light list.
pub(crate) fn light_probe_sh(index: usize) -> UniformArray {
    /// Order-2 spherical harmonics have nine coefficients.
    const SH_COEFFICIENTS: usize = 9;
    UniformArray::with_source(Type::Vec3, SH_COEFFICIENTS, BufferSource::LightProbe(index))
}
