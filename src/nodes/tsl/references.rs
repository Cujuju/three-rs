//! `reference()`, `referenceBuffer()` and `rendererReference()` —
//! `src/nodes/accessors/{ReferenceNode,RendererReferenceNode}.js`.
//!
//! Three picks what a reference becomes — a uniform or an array — from the
//! value it finds while building. A port node has its type before the build,
//! so each has its own function here.

use super::arrays::pad_elements;
use super::{uniform, uniform_object, NodeRef, UniformArray};
use crate::nodes::node::{BufferSource, LiveValue, ObjectUpdate, Type};
use crate::nodes::reference::{ReferenceObject, ReferenceValue, RendererProperty};
use crate::nodes::{UniformGroup, UniformSource};

/// `value`'s components as a `ty` uniform stores them: a `mat3`'s columns are
/// padded to `vec4`s. A missing one is zero.
fn uniform_components(ty: Type, value: Option<ReferenceValue>) -> Vec<f64> {
    let mut values = match value {
        Some(ReferenceValue::Components(values)) => values,
        Some(ReferenceValue::Array(elements)) => elements.concat(),
        None => Vec::new(),
    };
    values.resize(ty.components(), 0.0);
    if ty == Type::Mat3 {
        let columns = values.as_chunks::<3>().0;
        return columns
            .iter()
            .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
            .collect();
    }
    values
}

/// The elements of an array property as a `uniformArray()` holds them. A
/// typed array (`matrix.elements`) is its elements end to end.
fn array_elements(element_ty: Type, value: Option<ReferenceValue>) -> Vec<f64> {
    let flat = match value {
        Some(ReferenceValue::Array(elements)) => elements.concat(),
        Some(ReferenceValue::Components(values)) => values,
        None => Vec::new(),
    };
    pad_elements(element_ty, &flat)
}

/// `reference( property, type )` — a property of the object being drawn, read
/// before every draw, so objects sharing a material each show their own.
/// `property` is a dotted path in three's spelling: `"position.x"`,
/// `"renderOrder"`, `"userData.level"`, `"material.opacity"`. See
/// [`ReferenceObject`] for what has properties.
///
/// A property the object lacks reads as zero, as
/// [`user_data`](super::user_data)'s does.
///
/// ```
/// use three_rs::nodes::{tsl::reference, Type};
/// let height = reference("position.y", Type::F32);
/// ```
pub fn reference(property: &str, ty: Type) -> NodeRef {
    let path = property.to_owned();
    uniform_object(ty, move |object| {
        uniform_components(ty, object.reference_value(&path))
    })
}

/// `reference( property, type, object )` — [`reference()`] to a property of
/// `object`. Pass a shared handle (an [`ObjectRef`](crate::ObjectRef), an
/// `Rc<RefCell<serde_json::Value>>`, …) to see later changes to it.
///
/// ```
/// use three_rs::nodes::{tsl::reference_of, Type};
/// let settings = serde_json::json!({ "level": 0.5 });
/// let level = reference_of("level", Type::F32, settings);
/// ```
pub fn reference_of(property: &str, ty: Type, object: impl ReferenceObject + 'static) -> NodeRef {
    let path = property.to_owned();
    let read = move || uniform_components(ty, object.reference_value(&path));
    uniform(
        UniformSource::Live(LiveValue::new(read)),
        ty,
        UniformGroup::Object,
        None,
    )
}

/// `reference( property, elementType, object )` over an array property: a
/// `uniformArray()` read before every draw. The length is the array's when
/// this is called.
///
/// # Panics
///
/// When `object` has no such property or the array is empty: WGSL has no array
/// of no elements.
pub fn reference_array(
    property: &str,
    element_ty: Type,
    object: impl ReferenceObject + 'static,
) -> UniformArray {
    let count = match object.reference_value(property) {
        Some(ReferenceValue::Array(elements)) => elements.len(),
        Some(ReferenceValue::Components(values)) => values.len() / element_ty.components(),
        None => 0,
    };
    assert!(
        count > 0,
        "three-rs: reference({property:?}) finds no {element_ty:?} array"
    );
    reference_buffer_of(property, element_ty, count, object)
}

/// `referenceBuffer( property, type, count )` — `count` elements of an array
/// property of the object being drawn, read before every draw. Elements past
/// the end of a shorter array are zero.
///
/// Three binds the array's bytes as they are, which WGSL accepts only for
/// types with a 16-byte stride. The port pads the rest as `uniformArray()`
/// does.
pub fn reference_buffer(property: &str, element_ty: Type, count: usize) -> UniformArray {
    let path = property.to_owned();
    let update =
        ObjectUpdate::new(move |object| array_elements(element_ty, object.reference_value(&path)));
    UniformArray::with_source(element_ty, count, BufferSource::ObjectUpdate(update))
}

/// `referenceBuffer( property, type, count, object )` — [`reference_buffer`]
/// over `object`.
pub fn reference_buffer_of(
    property: &str,
    element_ty: Type,
    count: usize,
    object: impl ReferenceObject + 'static,
) -> UniformArray {
    let path = property.to_owned();
    let read = move || array_elements(element_ty, object.reference_value(&path));
    UniformArray::with_source(element_ty, count, BufferSource::Live(LiveValue::new(read)))
}

/// `rendererReference( property, 'float' )` — a property of the renderer, in
/// the render group. A boolean reads as one or zero.
pub fn renderer_reference(property: RendererProperty) -> NodeRef {
    uniform(
        UniformSource::RendererReference(property),
        Type::F32,
        UniformGroup::Render,
        None,
    )
}
