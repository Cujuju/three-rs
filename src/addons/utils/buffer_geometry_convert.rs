//! Port of `three.js/examples/jsm/utils/BufferGeometryUtils.js` — the
//! functions that convert or measure one geometry or a set of attributes.

use std::rc::Rc;

use crate::addons::libs::mikktspace;
use crate::addons::utils::invalid;
use crate::core::{
    ArrayKind, BufferAttribute, BufferGeometry, Index, InterleavedBuffer, TypedArray,
};
use crate::Error;

/// `computeMikkTSpaceTangents( geometry, MikkTSpace, negateSign = true )` —
/// sets the `tangent` attribute that most modelling tools and normal map
/// bakers compute. An indexed geometry becomes non-indexed.
///
/// The tangents are stored like the normals: normalized 8 or 16 bit integers
/// when those are, `f32` otherwise. `negate_sign` flips the handedness in `w`,
/// as glTF needs it. The library argument is gone: the algorithm is built in.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when `position`, `normal` or `uv` is missing or
/// does not hold whole triangles.
pub fn compute_mikktspace_tangents(
    geometry: &mut BufferGeometry,
    negate_sign: bool,
) -> Result<(), Error> {
    let unindexed = geometry.index.is_some().then(|| geometry.to_non_indexed());
    let source = unindexed.as_ref().unwrap_or(geometry);

    let attribute = |name: &str, size: usize| {
        source
            .get_attribute(name)
            .filter(|attribute| attribute.item_size >= size)
            .ok_or_else(|| {
                invalid(r#"Tangents require "position", "normal", and "uv" attributes."#)
            })
    };
    let floats = |attribute: &BufferAttribute, size: usize| -> Vec<f32> {
        (0..attribute.count())
            .flat_map(|i| (0..size).map(move |c| attribute.get_component(i, c) as f32))
            .collect()
    };
    let normal = attribute("normal", 3)?;
    let mut tangents = mikktspace::generate_tangents(
        &floats(attribute("position", 3)?, 3),
        &floats(normal, 3),
        &floats(attribute("uv", 2)?, 2),
    )?;
    if negate_sign {
        for tangent in tangents.as_chunks_mut::<4>().0 {
            tangent[3] = -tangent[3];
        }
    }

    // quantized normals get tangents of the same precision
    let kind = normal.kind();
    let tangent = if normal.normalized && matches!(kind, ArrayKind::I8 | ArrayKind::I16) {
        let array = TypedArray::zeros(kind, tangents.len());
        let mut quantized = BufferAttribute::from_typed(array, 4, true);
        for (i, tangent) in tangents.as_chunks::<4>().0.iter().enumerate() {
            let [x, y, z, w] = tangent.map(f64::from);
            quantized.set_xyzw(i, x, y, z, w);
        }
        quantized
    } else {
        BufferAttribute::new(tangents, 4)
    };

    if let Some(mut unindexed) = unindexed {
        // `geometry.copy( _geometry )` leaves the object, and so its id
        std::mem::swap(&mut unindexed.id, &mut geometry.id);
        *geometry = unindexed;
    }
    geometry.set_attribute("tangent", tangent);
    Ok(())
}

/// `deepCloneAttribute( attribute )` — a copy with data of its own; that of an
/// interleaved attribute is no longer interleaved.
pub fn deep_clone_attribute(attribute: &BufferAttribute) -> BufferAttribute {
    deinterleave_attribute(attribute)
}

/// `interleaveAttributes( attributes )` — the attributes as views of one new
/// [`InterleavedBuffer`].
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when their array types differ, where three.js
/// returns `null`; and when there are none.
pub fn interleave_attributes(
    attributes: &[&BufferAttribute],
) -> Result<Vec<BufferAttribute>, Error> {
    let [first, ..] = attributes else {
        return Err(invalid(
            ".interleaveAttributes() needs at least one attribute.",
        ));
    };
    if attributes.iter().any(|a| a.kind() != first.kind()) {
        return Err(invalid(
            "AttributeBuffers of different types cannot be interleaved",
        ));
    }

    let stride: usize = attributes.iter().map(|a| a.item_size).sum();
    let count = attributes.iter().map(|a| a.count()).max().unwrap_or(0);
    // three.js adds up the array lengths, which truncates unequal counts
    let length: usize = attributes.iter().map(|a| a.data().len()).sum();
    let array = TypedArray::zeros(first.kind(), length.max(count * stride));
    let buffer = Rc::new(InterleavedBuffer::new(array, stride));

    let mut offset = 0;
    let mut views = Vec::with_capacity(attributes.len());
    for attribute in attributes {
        let size = attribute.item_size;
        let mut view =
            BufferAttribute::interleaved(buffer.clone(), size, offset, attribute.normalized);
        for i in 0..attribute.count() {
            for c in 0..size {
                view.set_component(i, c, attribute.get_component(i, c));
            }
        }
        views.push(view);
        offset += size;
    }
    Ok(views)
}

/// `deinterleaveAttribute( attribute )` — the attribute with an array of its
/// own.
pub fn deinterleave_attribute(attribute: &BufferAttribute) -> BufferAttribute {
    // a clone of an interleaved attribute has an array of its own, and steps
    // per vertex
    let plain = attribute.clone();
    if !(attribute.is_interleaved() && attribute.is_instanced()) {
        return plain;
    }
    let mut instanced = BufferAttribute::from_typed_instanced(
        plain.data().clone(),
        attribute.item_size,
        attribute.normalized,
    );
    instanced.set_mesh_per_attribute(attribute.mesh_per_attribute());
    instanced
}

/// `deinterleaveGeometry( geometry )` — gives every interleaved attribute and
/// morph target an array of its own.
pub fn deinterleave_geometry(geometry: &mut BufferGeometry) {
    let attributes: Vec<(String, BufferAttribute)> = geometry
        .attributes()
        .filter(|(_, attribute)| attribute.is_interleaved())
        .map(|(name, attribute)| (name.to_owned(), deinterleave_attribute(attribute)))
        .collect();
    for (name, attribute) in attributes {
        geometry.set_attribute(&name, attribute);
    }

    let morphs: Vec<(String, Vec<BufferAttribute>)> = geometry
        .morph_attributes()
        .filter(|(_, targets)| targets.iter().any(BufferAttribute::is_interleaved))
        .map(|(name, targets)| {
            let targets = targets.iter().map(deinterleave_attribute).collect();
            (name.to_owned(), targets)
        })
        .collect();
    for (name, targets) in morphs {
        geometry.set_morph_attribute(&name, targets);
    }
}

/// `estimateBytesUsed( geometry )` — the size of the attributes and the index.
/// Morph targets do not count, as in three.js.
pub fn estimate_bytes_used(geometry: &BufferGeometry) -> usize {
    let attributes: usize = geometry
        .attributes()
        .map(|(_, a)| a.count() * a.item_size * a.kind().bytes_per_element())
        .sum();
    let index = geometry.index.as_ref().map_or(0, |index| match index {
        Index::U16(v) => size_of_val(v.as_slice()),
        Index::U32(v) => size_of_val(v.as_slice()),
    });
    attributes + index
}
