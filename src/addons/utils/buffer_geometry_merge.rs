//! Port of `three.js/examples/jsm/utils/BufferGeometryUtils.js` — the
//! functions that join geometries, attributes and groups.

use crate::addons::utils::{deinterleave_attribute, invalid};
use crate::core::{BufferAttribute, BufferGeometry, Group, TypedArray};
use crate::Error;

/// `mergeGeometries( geometries, useGroups = false )` — one geometry with the
/// vertices of all. `use_groups` adds a group per input, whose material index
/// is the input's position in `geometries`.
///
/// # Errors
///
/// [`Error::InvalidGeometry`], with the message three.js logs before it
/// returns `null`, when the geometries do not all have an index or all none,
/// the same attributes, the same morph targets and the same
/// `morph_targets_relative`. Also when there are none, when an indexed one has
/// no `position`, and when a merged index does not fit in 32 bits.
pub fn merge_geometries(
    geometries: &[&BufferGeometry],
    use_groups: bool,
) -> Result<BufferGeometry, Error> {
    let [first, ..] = geometries else {
        return Err(invalid(".mergeGeometries() needs at least one geometry."));
    };

    let mut merged = BufferGeometry::new();
    merged.morph_targets_relative = first.morph_targets_relative;

    let mut offset = 0;
    for (i, geometry) in geometries.iter().enumerate() {
        check_compatible(first, geometry).map_err(|reason| fail_at(i, &reason))?;

        if use_groups {
            let count = match (&geometry.index, geometry.position()) {
                (Some(index), _) => index.count(),
                (None, Some(position)) => position.count(),
                (None, None) => {
                    return Err(fail_at(
                        i,
                        " The geometry must have either an index or a position attribute",
                    ))
                }
            };
            merged.add_group(offset, count, i);
            offset += count;
        }
    }

    // merge indices
    if first.index.is_some() {
        let mut indices = Vec::new();
        let mut index_offset = 0;
        for (i, geometry) in geometries.iter().enumerate() {
            let (Some(index), Some(position)) = (&geometry.index, geometry.position()) else {
                return Err(fail_at(
                    i,
                    " An indexed geometry must have a position attribute.",
                ));
            };
            for j in 0..index.count() {
                let vertex = u32::try_from(index.get_x(j) + index_offset)
                    .map_err(|_| fail_at(i, " The merged index does not fit in 32 bits."))?;
                indices.push(vertex);
            }
            index_offset += position.count();
        }
        merged.set_index(&indices);
    }

    // merge attributes
    for (name, _) in first.attributes() {
        let attributes: Vec<&BufferAttribute> = geometries
            .iter()
            .filter_map(|geometry| geometry.get_attribute(name))
            .collect();
        merged.set_attribute(name, merge_attributes(&attributes)?);
    }

    // merge morph attributes
    for (name, targets) in first.morph_attributes() {
        if targets.is_empty() {
            continue;
        }
        let targets = (0..targets.len())
            .map(|i| {
                let attributes: Vec<&BufferAttribute> = geometries
                    .iter()
                    .filter_map(|geometry| geometry.get_morph_attribute(name)?.get(i))
                    .collect();
                merge_attributes(&attributes)
            })
            .collect::<Result<_, _>>()?;
        merged.set_morph_attribute(name, targets);
    }

    Ok(merged)
}

fn fail_at(i: usize, reason: &str) -> Error {
    invalid(format!(
        ".mergeGeometries() failed with geometry at index {i}.{reason}"
    ))
}

/// Why `geometry` cannot be merged with `first`, as three.js words it.
fn check_compatible(first: &BufferGeometry, geometry: &BufferGeometry) -> Result<(), String> {
    const ATTRIBUTES: &str = " All geometries must have compatible attributes; make sure";
    const MORPHS: &str = ".morphAttributes must be consistent throughout all geometries.";

    if first.index.is_some() != geometry.index.is_some() {
        return Err(format!(
            "{ATTRIBUTES} index attribute exists among all geometries, or in none of them."
        ));
    }

    for (name, _) in geometry.attributes() {
        if !first.has_attribute(name) {
            return Err(format!(
                "{ATTRIBUTES} \"{name}\" attribute exists among all geometries, or in none of them."
            ));
        }
    }
    if geometry.attributes().count() != first.attributes().count() {
        return Err(" Make sure all geometries have the same number of attributes.".into());
    }

    if first.morph_targets_relative != geometry.morph_targets_relative {
        return Err(" .morphTargetsRelative must be consistent throughout all geometries.".into());
    }
    for (name, targets) in geometry.morph_attributes() {
        let Some(expected) = first.get_morph_attribute(name) else {
            return Err(format!("  {MORPHS}"));
        };
        if targets.len() != expected.len() {
            return Err(format!(
                " All geometries must have the same number of morph targets for the \"{name}\" morph attribute."
            ));
        }
    }
    if geometry.morph_attributes().count() != first.morph_attributes().count() {
        return Err(" Make sure all geometries have the same number of morph attributes.".into());
    }
    Ok(())
}

/// `mergeAttributes( attributes )` — one attribute with the items of all, in
/// order. It has an array of its own, and is not instanced.
///
/// # Errors
///
/// [`Error::InvalidGeometry`], with the message three.js logs before it
/// returns `null`, when the array type, item size or `normalized` differs; and
/// when there are none.
pub fn merge_attributes(attributes: &[&BufferAttribute]) -> Result<BufferAttribute, Error> {
    let [first, ..] = attributes else {
        return Err(invalid(".mergeAttributes() needs at least one attribute."));
    };
    let fail = |field: &str| {
        Err(invalid(format!(
            ".mergeAttributes() failed. BufferAttribute.{field} across matching attributes."
        )))
    };

    let mut array = TypedArray::zeros(first.kind(), 0);
    for attribute in attributes {
        if attribute.kind() != first.kind() {
            return fail("array must be of consistent array types");
        }
        if attribute.item_size != first.item_size {
            return fail("itemSize must be consistent");
        }
        if attribute.normalized != first.normalized {
            return fail("normalized must be consistent");
        }
        if attribute.is_interleaved() {
            extend(&mut array, &deinterleave_attribute(attribute).data());
        } else {
            extend(&mut array, &attribute.data());
        }
    }
    Ok(BufferAttribute::from_typed(
        array,
        first.item_size,
        first.normalized,
    ))
}

fn extend(array: &mut TypedArray, other: &TypedArray) {
    match (array, other) {
        (TypedArray::F32(a), TypedArray::F32(b)) => a.extend(b),
        (TypedArray::F16(a), TypedArray::F16(b)) => a.extend(b),
        (TypedArray::I8(a), TypedArray::I8(b)) => a.extend(b),
        (TypedArray::U8(a), TypedArray::U8(b)) => a.extend(b),
        (TypedArray::U8Clamped(a), TypedArray::U8Clamped(b)) => a.extend(b),
        (TypedArray::I16(a), TypedArray::I16(b)) => a.extend(b),
        (TypedArray::U16(a), TypedArray::U16(b)) => a.extend(b),
        (TypedArray::I32(a), TypedArray::I32(b)) => a.extend(b),
        (TypedArray::U32(a), TypedArray::U32(b)) => a.extend(b),
        _ => unreachable!("three-rs: merge_attributes() checks the array types"),
    }
}

/// `mergeGroups( geometry )` — sorts the groups by material, reorders the
/// index to match and joins the groups that share a material, so that each
/// material is drawn once. Without an index the geometry gets one.
///
/// A geometry without groups stays as it is. A group ends at the end of the
/// index at the latest.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when there are groups but neither an index nor a
/// `position`. three.js throws.
pub fn merge_groups(geometry: &mut BufferGeometry) -> Result<(), Error> {
    if geometry.groups.is_empty() {
        return Ok(());
    }
    let index: Vec<u32> = match (&geometry.index, geometry.position()) {
        (Some(index), _) => (0..index.count()).map(|i| index.get_x(i) as u32).collect(),
        // in whole triangles
        (None, Some(position)) => (0..position.count().next_multiple_of(3) as u32).collect(),
        (None, None) => {
            return Err(invalid(
                ".mergeGroups() needs an index or a position attribute.",
            ))
        }
    };

    // sort groups by material index
    let mut groups = std::mem::take(&mut geometry.groups);
    groups.sort_by_key(|group| (group.material_index, group.start));

    // sort index, and merge groups
    let mut indices = Vec::with_capacity(index.len());
    for Group {
        start,
        count,
        material_index,
    } in groups
    {
        let end = start.saturating_add(count).min(index.len());
        let drawn = index.get(start..end).unwrap_or(&[]);
        match geometry.groups.last_mut() {
            Some(last) if last.material_index == material_index => last.count += drawn.len(),
            _ => geometry.add_group(indices.len(), drawn.len(), material_index),
        }
        indices.extend(drawn);
    }
    geometry.set_index(&indices);
    Ok(())
}

/// The `drawMode` that [`to_triangles_draw_mode`] converts from: three.js'
/// constants, less `TrianglesDrawMode`, which needs no conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawMode {
    /// `TriangleStripDrawMode`.
    TriangleStrip,
    /// `TriangleFanDrawMode`.
    TriangleFan,
}

/// `toTrianglesDrawMode( geometry, drawMode )` — rewrites the index of a strip
/// or fan as a triangle list, in place, and drops the groups. Every second
/// triangle of a strip is reversed, which keeps its winding.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when the geometry has neither an index nor a
/// `position`. three.js logs and returns it unchanged.
pub fn to_triangles_draw_mode(
    geometry: &mut BufferGeometry,
    draw_mode: DrawMode,
) -> Result<(), Error> {
    let index: Vec<u32> =
        match (&geometry.index, geometry.position()) {
            (Some(index), _) => (0..index.count()).map(|i| index.get_x(i) as u32).collect(),
            (None, Some(position)) => (0..position.count() as u32).collect(),
            (None, None) => return Err(invalid(
                ".toTrianglesDrawMode(): Undefined position attribute. Processing not possible.",
            )),
        };

    let indices: Vec<u32> = index
        .windows(3)
        .enumerate()
        .flat_map(|(i, corners)| match draw_mode {
            DrawMode::TriangleFan => [index[0], corners[1], corners[2]],
            DrawMode::TriangleStrip if i % 2 == 0 => [corners[0], corners[1], corners[2]],
            DrawMode::TriangleStrip => [corners[2], corners[1], corners[0]],
        })
        .collect();

    geometry.set_index(&indices);
    geometry.clear_groups();
    Ok(())
}
