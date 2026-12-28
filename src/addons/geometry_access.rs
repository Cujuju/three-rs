//! Reading a geometry's data on the CPU, for the addons that do: an attribute
//! or index in a caller-owned GPU buffer has no CPU copy to read.

use crate::core::{BufferAttribute, BufferGeometry};
use crate::math::Vector3;
use crate::Error;

/// Expanding an index reads every attribute, including morph targets.
pub(super) fn expand_index(
    geometry: &BufferGeometry,
    operation: &'static str,
) -> Result<Option<BufferGeometry>, Error> {
    if geometry.index.is_none() {
        return Ok(None);
    }
    if super::buffer_geometry_utils::has_external_data(geometry) {
        return Err(Error::InvalidGeometry {
            operation,
            reason: "index expansion requires CPU-readable buffers".into(),
        });
    }
    Ok(Some(geometry.to_non_indexed()))
}

/// The named attribute, if the CPU can read it.
pub(crate) fn cpu_attribute<'a>(
    geometry: &'a BufferGeometry,
    name: &str,
) -> Option<&'a BufferAttribute> {
    geometry.get_attribute(name).filter(|a| !a.is_external())
}

/// [`cpu_attribute`], or the error for `operation` when there is none.
pub(crate) fn require_attribute<'a>(
    geometry: &'a BufferGeometry,
    name: &'static str,
    operation: &'static str,
) -> Result<&'a BufferAttribute, Error> {
    cpu_attribute(geometry, name).ok_or_else(|| Error::InvalidGeometry {
        operation,
        reason: format!("geometry must have a \"{name}\" attribute that the CPU can read"),
    })
}

/// The vertex of every triangle corner: the index, or `0..position.count`
/// without one. Unreadable buffers and out-of-range indices return `None`.
pub(crate) fn corner_vertices(geometry: &BufferGeometry) -> Option<Vec<usize>> {
    let position = cpu_attribute(geometry, "position")?;
    let count = position.count();
    match &geometry.index {
        Some(index) if index.is_external() => None,
        Some(index) => (0..index.count())
            .map(|i| {
                let vertex = index.get_x(i) as usize;
                (vertex < count).then_some(vertex)
            })
            .collect(),
        None => Some((0..count).collect()),
    }
}

/// Appends `v` as three `f32`s, as `Float32BufferAttribute` narrows them.
pub(crate) fn push_vector3(array: &mut Vec<f32>, v: &Vector3) {
    array.extend(v.to_array().map(|c| c as f32));
}
