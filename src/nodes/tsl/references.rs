//! `reference()`, `referenceBuffer()`, `materialReference()`,
//! `rendererReference()` and `builtin()` — `src/nodes/accessors/
//! {ReferenceNode,MaterialReferenceNode,RendererReferenceNode,BuiltinNode}.js`.
//!
//! Three picks what a reference becomes — uniform, array or texture — from
//! the value it finds while building. A port node has its type before the
//! build, so each of the three has its own function here.

use std::rc::Rc;

use super::arrays::pad_elements;
use super::{custom, texture, uniform, uniform_object, NodeRef, UniformArray};
use crate::nodes::node::{BufferSource, CustomNode, LiveValue, Node, ObjectUpdate, Type};
use crate::nodes::reference::{ReferenceObject, ReferenceValue, RendererProperty};
use crate::nodes::{NodeBuilder, UniformGroup, UniformSource};

/// Stride of a `mat3x3<f32>` column in a uniform block, in components.
const MAT3_COLUMN_STRIDE: usize = 4;

/// `value`'s components as a `ty` uniform stores them.
fn uniform_components(path: &str, ty: Type, value: Option<ReferenceValue>) -> Vec<f64> {
    let values = match value {
        Some(ReferenceValue::Components(values)) => values,
        Some(other) => panic!("three-rs: reference({path:?}) is not a {ty:?}: {other:?}"),
        None => panic!("three-rs: reference({path:?}): the object has no such property"),
    };
    assert_eq!(
        values.len(),
        ty.components(),
        "three-rs: reference({path:?}) read as a {ty:?}"
    );
    if ty != Type::Mat3 {
        return values;
    }
    let mut padded = Vec::with_capacity(MAT3_COLUMN_STRIDE * 3);
    for column in values.as_chunks::<3>().0 {
        padded.extend_from_slice(column);
        padded.push(0.0);
    }
    padded
}

/// The elements of an array-valued property, end to end.
fn array_components(path: &str, element_ty: Type, value: Option<ReferenceValue>) -> Vec<f64> {
    let flat = match value {
        Some(ReferenceValue::Array(elements)) => elements.concat(),
        // A typed array: `skeleton.boneMatrices`, `matrix.elements`.
        Some(ReferenceValue::Components(values)) => values,
        Some(other) => panic!("three-rs: reference({path:?}) is not an array: {other:?}"),
        None => panic!("three-rs: reference({path:?}): the object has no such property"),
    };
    assert_eq!(
        flat.len() % element_ty.components(),
        0,
        "three-rs: reference({path:?}) is not whole {element_ty:?} elements"
    );
    flat
}

/// `reference( property, type )` — a property of the object being drawn, read
/// before every draw, so objects sharing a material each show their own.
/// `property` is a dotted path in three's spelling: `"position.x"`,
/// `"renderOrder"`, `"userData.level"`, `"material.opacity"`.
///
/// See [`ReferenceObject`] for the properties there are. A path the drawn
/// object lacks, or whose value is not a `ty`, panics at the draw, where
/// three throws.
pub fn reference(property: &str, ty: Type) -> NodeRef {
    let path = property.to_owned();
    uniform_object(ty, move |object| {
        uniform_components(&path, ty, object.reference_value(&path))
    })
}

/// `reference( property, type, object )` — a property of `object`, read
/// before every draw. Pass a shared handle (`ObjectRef`,
/// `Rc<RefCell<serde_json::Value>>`, …) to see later changes to it.
///
/// ```
/// use three_rs::nodes::{tsl::reference_of, Type};
/// let settings = serde_json::json!({ "level": 0.5 });
/// let level = reference_of("level", Type::F32, settings);
/// ```
///
/// # Panics
///
/// When `object` has no such property, or it is not a `ty`.
pub fn reference_of(property: &str, ty: Type, object: impl ReferenceObject + 'static) -> NodeRef {
    let path = property.to_owned();
    let read = move || uniform_components(&path, ty, object.reference_value(&path));
    read();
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
/// When `object` has no such property, or it is not an array of `element_ty`.
pub fn reference_array(
    property: &str,
    element_ty: Type,
    object: impl ReferenceObject + 'static,
) -> UniformArray {
    let path = property.to_owned();
    let read = move || array_components(&path, element_ty, object.reference_value(&path));
    let count = read().len() / element_ty.components();
    UniformArray::with_source(
        element_ty,
        count,
        BufferSource::Live(LiveValue::new(move || pad_elements(element_ty, &read()))),
    )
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
    UniformArray::with_source(
        element_ty,
        count,
        BufferSource::ObjectUpdate(ObjectUpdate::new(move |object| {
            let flat = array_components(&path, element_ty, object.reference_value(&path));
            pad_elements(element_ty, &flat)
        })),
    )
}

/// `referenceBuffer( property, type, count, object )` — [`reference_buffer`]
/// over `object`.
///
/// # Panics
///
/// When `object` has no such property, or it is not an array of `element_ty`.
pub fn reference_buffer_of(
    property: &str,
    element_ty: Type,
    count: usize,
    object: impl ReferenceObject + 'static,
) -> UniformArray {
    let path = property.to_owned();
    let read = move || array_components(&path, element_ty, object.reference_value(&path));
    read();
    UniformArray::with_source(
        element_ty,
        count,
        BufferSource::Live(LiveValue::new(move || pad_elements(element_ty, &read()))),
    )
}

/// `reference( property, 'texture', object )` — the texture `object` has when
/// this is called. Three swaps the binding when the property later points at
/// another texture; the port needs a new node for that.
///
/// # Panics
///
/// When `property` is not a texture.
pub fn reference_texture(property: &str, object: &impl ReferenceObject) -> NodeRef {
    match object.reference_value(property) {
        Some(ReferenceValue::Texture(map)) => texture(&map),
        other => panic!("three-rs: reference({property:?}) is not a texture: {other:?}"),
    }
}

/// `materialReference( property, type )` — a property of the material being
/// drawn, read before every draw. For another material use [`reference_of`]
/// with a shared handle to it.
pub fn material_reference(property: &str, ty: Type) -> NodeRef {
    uniform(
        UniformSource::MaterialReference {
            property: property.into(),
            ty,
        },
        ty,
        UniformGroup::Object,
        None,
    )
}

/// The value [`material_reference`] writes for `material`.
pub(crate) fn material_reference_value(
    material: &crate::materials::MeshBasicNodeMaterial,
    property: &str,
    ty: Type,
) -> Vec<f64> {
    uniform_components(property, ty, material.reference_value(property))
}

/// `materialReference( property, 'texture' )` — a map of the material being
/// built, sampled with the map's own uv: one node shared by several materials
/// samples each one's map. As for a map of its own, swapping the texture
/// takes [`set_needs_update`](crate::materials::MeshBasicNodeMaterial::set_needs_update).
///
/// The build panics when the material has no such map, where three throws.
pub fn material_reference_texture(property: &'static str) -> NodeRef {
    custom(MaterialTexture(property))
}

struct MaterialTexture(&'static str);

impl CustomNode for MaterialTexture {
    fn type_name(&self) -> &'static str {
        "MaterialReferenceNode"
    }

    fn node_type(&self) -> Type {
        Type::Vec4
    }

    /// `ReferenceNode.isCacheable()`; the texture read has its own variable.
    fn is_cacheable(&self) -> bool {
        false
    }

    fn setup(&self, builder: &NodeBuilder) -> NodeRef {
        let map = builder.material_texture(self.0).unwrap_or_else(|| {
            panic!(
                "three-rs: materialReference({:?}): the material has no such map",
                self.0
            )
        });
        texture(&map).to(Type::Vec4)
    }
}

/// `rendererReference( property, type )` — a property of the renderer, in the
/// render group. `property` is three's spelling of a [`RendererProperty`].
///
/// # Panics
///
/// When the renderer has no such property.
pub fn renderer_reference(property: &str, ty: Type) -> NodeRef {
    let property = RendererProperty::from_name(property)
        .unwrap_or_else(|| panic!("three-rs: rendererReference({property:?}): no such property"));
    uniform(
        UniformSource::RendererReference(property),
        ty,
        UniformGroup::Render,
        None,
    )
}

/// `builtin( name )` — `name` written into the shader as it is, as an `f32`:
/// a WGSL value the generated entry point has in scope. Nothing checks that
/// it exists until the shader is compiled.
pub fn builtin(name: impl Into<Rc<str>>) -> NodeRef {
    NodeRef::new(Node::NamedBuiltin { name: name.into() })
}
