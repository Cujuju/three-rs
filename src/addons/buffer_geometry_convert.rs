//! The functions of `three.js/examples/jsm/utils/BufferGeometryUtils.js` that
//! convert or measure one geometry or a set of attributes. They are re-exported
//! by [`buffer_geometry_utils`](super::buffer_geometry_utils).

use std::rc::Rc;

use super::libs::mikktspace;
use crate::core::{BufferAttribute, BufferGeometry, InterleavedBuffer, TypedArray};
use crate::Error;

fn invalid(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::InvalidGeometry {
        operation,
        reason: reason.into(),
    }
}

/// `BufferGeometryUtils.computeMikkTSpaceTangents( geometry, MikkTSpace,
/// negateSign )` — sets the `tangent` attribute that most modelling tools and
/// normal map bakers compute. An indexed geometry becomes non-indexed.
///
/// `negate_sign` flips the handedness in `w`, as glTF needs it; it is true by
/// default in three.js. The library argument is gone:
/// [`mikktspace`] is built in.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when `position`, `normal` or `uv` is missing, is
/// in a caller-owned GPU buffer or does not hold whole triangles.
pub fn compute_mikktspace_tangents(
    geometry: &mut BufferGeometry,
    negate_sign: bool,
) -> Result<(), Error> {
    const OPERATION: &str = "BufferGeometryUtils.computeMikkTSpaceTangents()";

    let unindexed = super::geometry_access::expand_index(geometry, OPERATION)?;
    let source = unindexed.as_ref().unwrap_or(geometry);

    let read = |name: &str, size: usize| -> Result<Vec<f32>, Error> {
        let attribute = source
            .get_attribute(name)
            .filter(|a| !a.is_external() && a.item_size >= size)
            .ok_or_else(|| {
                invalid(
                    OPERATION,
                    r#"Tangents require "position", "normal", and "uv" attributes."#,
                )
            })?;
        Ok((0..attribute.count())
            .flat_map(|i| (0..size).map(move |c| attribute.get_component(i, c) as f32))
            .collect())
    };
    let (position, normal, uv) = (read("position", 3)?, read("normal", 3)?, read("uv", 2)?);

    let mut tangents = mikktspace::generate_tangents(&position, &normal, &uv)?;
    if negate_sign {
        for tangent in tangents.as_chunks_mut::<4>().0 {
            tangent[3] = -tangent[3];
        }
    }

    if let Some(mut unindexed) = unindexed {
        // `geometry.copy( _geometry )` leaves the object, and so its id
        std::mem::swap(&mut unindexed.id, &mut geometry.id);
        *geometry = unindexed;
    }
    geometry.set_attribute("tangent", BufferAttribute::new(tangents, 4));
    Ok(())
}

/// `BufferGeometryUtils.deepCloneAttribute( attribute )` — a copy with data of
/// its own; that of an interleaved attribute is no longer interleaved.
pub fn deep_clone_attribute(attribute: &BufferAttribute) -> BufferAttribute {
    if attribute.is_interleaved() {
        deinterleave_attribute(attribute)
    } else {
        attribute.clone()
    }
}

/// `BufferGeometryUtils.interleaveAttributes( attributes )` — the attributes
/// as views of one new [`InterleavedBuffer`].
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when `attributes` is empty, when their array
/// types differ, or when one is in a caller-owned GPU buffer. three.js returns
/// `null` for the second.
pub fn interleave_attributes(
    attributes: &[&BufferAttribute],
) -> Result<Vec<BufferAttribute>, Error> {
    const OPERATION: &str = "BufferGeometryUtils.interleaveAttributes()";

    let kind = match attributes.first() {
        Some(first) if attributes.iter().all(|a| !a.is_external()) => first.kind(),
        _ => return Err(invalid(OPERATION, "needs attributes that the CPU can read")),
    };
    if attributes.iter().any(|a| a.kind() != kind) {
        return Err(invalid(
            OPERATION,
            "AttributeBuffers of different types cannot be interleaved",
        ));
    }

    let stride: usize = attributes.iter().map(|a| a.item_size).sum();
    let count = attributes.iter().map(|a| a.count()).max().unwrap_or(0);
    // three.js adds up the array lengths, which truncates unequal counts
    let length: usize = attributes.iter().map(|a| a.data().len()).sum();
    let mut array = TypedArray::zeros(kind, length.max(count * stride));

    let mut offset = 0;
    let mut views = Vec::with_capacity(attributes.len());
    for attribute in attributes {
        for i in 0..attribute.count() {
            for c in 0..attribute.item_size {
                array.set(i * stride + offset + c, raw_component(attribute, i, c));
            }
        }
        views.push((attribute.item_size, offset, attribute.normalized));
        offset += attribute.item_size;
    }

    let buffer = Rc::new(InterleavedBuffer::new(array, stride));
    Ok(views
        .into_iter()
        .map(|(size, offset, normalized)| {
            BufferAttribute::interleaved(buffer.clone(), size, offset, normalized)
        })
        .collect())
}

/// An array element as stored, without `denormalize()`.
pub(super) fn raw_component(attribute: &BufferAttribute, index: usize, component: usize) -> f64 {
    let stride = attribute
        .data_buffer()
        .map_or(attribute.item_size, |data| data.stride());
    let offset = if attribute.is_interleaved() {
        attribute.offset()
    } else {
        0
    };
    let data = attribute.data();
    let slot = index * stride + offset + component;
    if slot < data.len() {
        data.get(slot)
    } else {
        f64::NAN
    }
}

/// `BufferGeometryUtils.deinterleaveAttribute( attribute )` — the attribute
/// with an array of its own.
///
/// An attribute that steps every several instances comes back as the only view
/// of its own buffer: only an [`InterleavedBuffer`] holds `meshPerAttribute`.
pub fn deinterleave_attribute(attribute: &BufferAttribute) -> BufferAttribute {
    let plain = attribute.clone();
    match attribute.data_buffer() {
        Some(data)
            if data.is_instanced() && data.mesh_per_attribute() != 1 && !data.is_external() =>
        {
            let array = plain.data().clone();
            let size = attribute.item_size;
            let buffer = InterleavedBuffer::new_instanced(array, size, data.mesh_per_attribute());
            BufferAttribute::interleaved(Rc::new(buffer), size, 0, attribute.normalized)
        }
        _ => plain,
    }
}

/// `BufferGeometryUtils.deinterleaveGeometry( geometry )` — gives every
/// interleaved attribute an array of its own. Morph targets stay as they are,
/// as in three.js, which looks for them in a property that no longer exists.
pub fn deinterleave_geometry(geometry: &mut BufferGeometry) {
    let plain: Vec<(String, BufferAttribute)> = geometry
        .attributes()
        .filter(|(_, attribute)| attribute.is_interleaved())
        .map(|(name, attribute)| (name.to_owned(), deinterleave_attribute(attribute)))
        .collect();
    for (name, attribute) in plain {
        geometry.set_attribute(&name, attribute);
    }
}

/// `BufferGeometryUtils.estimateBytesUsed( geometry )` — the size of the
/// attributes and the index. Morph targets do not count, as in three.js.
pub fn estimate_bytes_used(geometry: &BufferGeometry) -> usize {
    let bytes = |attribute: &BufferAttribute| {
        attribute.count() * attribute.item_size * attribute.kind().bytes_per_element()
    };
    geometry
        .attributes()
        .map(|(_, attribute)| attribute)
        .chain(geometry.index.as_ref())
        .map(bytes)
        .sum()
}
