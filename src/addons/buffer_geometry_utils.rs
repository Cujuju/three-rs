//! Port of `three.js/examples/jsm/utils/BufferGeometryUtils.js` (at 5f610f5).
//!
//! Where the merge functions of three.js log with `console.error` and return `null`, or throw on
//! missing required attributes, the port returns
//! [`Err(Error::MergeGeometry)`](Error::MergeGeometry) (see decision 5 of
//! `docs/api.md`).
//!
//! # `Float16` attributes
//!
//! In `three-rs`, half-float data is its own [`ArrayKind::F16`] variant holding
//! IEEE binary16 bits in `Vec<u16>`, distinct from [`ArrayKind::U16`]:
//!
//! - [`merge_attributes`] and [`merge_geometries`] preserve `ArrayKind::F16`
//!   and copy the exact binary16 bits (three.js constructs a plain
//!   `BufferAttribute` over `Uint16Array`, keeping the same raw bits), and
//!   reject mixing `F16` with `U16`.
//! - [`merge_vertices`] preserves `ArrayKind::F16` (matching three.js'
//!   `new attribute.constructor(...)`), decoding through `from_half_float` and
//!   re-encoding through `to_half_float`; out-of-range reads yield `0.0`,
//!   matching three.js' `fromHalfFloat( undefined ) === 0`.

use std::collections::HashMap;
use std::rc::Rc;

pub use super::buffer_geometry_convert::{
    compute_mikktspace_tangents, deep_clone_attribute, deinterleave_attribute,
    deinterleave_geometry, estimate_bytes_used, interleave_attributes,
};
pub use super::buffer_geometry_surface::{
    compute_morphed_attributes, to_creased_normals, MorphedAttributes, DEFAULT_CREASE_ANGLE,
};
use crate::core::{ArrayKind, BufferAttribute, BufferGeometry, InterleavedBuffer, TypedArray};
use crate::math::math_utils::js_max;
use crate::Error;

/// Default vertex-merging tolerance in `BufferGeometryUtils.mergeVertices`.
const DEFAULT_MERGE_TOLERANCE: f64 = 1e-4;

fn merge_err(reason: impl Into<String>) -> Error {
    Error::MergeGeometry {
        reason: reason.into(),
    }
}

pub(super) fn has_external_data(geometry: &BufferGeometry) -> bool {
    geometry
        .index
        .as_ref()
        .is_some_and(BufferAttribute::is_external)
        || geometry.attributes().any(|(_, a)| a.is_external())
        || geometry
            .morph_attributes()
            .any(|(_, list)| list.iter().any(BufferAttribute::is_external))
}

/// `BufferGeometryUtils.mergeGeometries( geometries, useGroups = false )` —
/// merges compatible geometries into one [`BufferGeometry`].
///
/// All geometries must either all be indexed or all be non-indexed, share the
/// exact same attribute names, `morph_targets_relative` flag, morph attribute
/// names and per-attribute morph target counts, and have compatible attributes
/// under [`merge_attributes`]. When `use_groups` is `true`, one draw group is
/// added per input geometry with `material_index` equal to its slice index.
///
/// # Upstream quirks kept
///
/// At three.js 5f610f5, `mergeGeometries` checks that `morphTargetsRelative`
/// matches across all inputs but does not copy it onto the returned geometry
/// (leaving it `false`). That behaviour is kept so results match three.js.
///
/// # Errors
///
/// Returns [`Error::MergeGeometry`] when `geometries` is empty, any input fails
/// the compatibility checks above, an indexed geometry has no `position`, an
/// `index` or `position` has a zero `item_size`, or a merged index exceeds
/// `u32::MAX`. With `use_groups`, also when an input has neither an `index` nor
/// a `position`.
pub fn merge_geometries(
    geometries: &[&BufferGeometry],
    use_groups: bool,
) -> Result<BufferGeometry, Error> {
    let Some(&first) = geometries.first() else {
        return Err(merge_err(
            ".mergeGeometries() failed: geometries slice is empty.",
        ));
    };

    let is_indexed = first.index.is_some();
    let morph_targets_relative = first.morph_targets_relative;

    // Preserve `geometries[0]`'s insertion order for attributes and morph attributes.
    let mut attributes: Vec<(&str, Vec<&BufferAttribute>)> = first
        .attributes()
        .map(|(name, _)| (name, Vec::with_capacity(geometries.len())))
        .collect();
    let mut morph_attributes: Vec<(&str, usize, Vec<&[BufferAttribute]>)> = first
        .morph_attributes()
        .map(|(name, list)| (name, list.len(), Vec::with_capacity(geometries.len())))
        .collect();

    let mut merged_geometry = BufferGeometry::new();
    let mut group_offset = 0usize;

    for (i, &geometry) in geometries.iter().enumerate() {
        if has_external_data(geometry) {
            return Err(merge_err(format!(
                ".mergeGeometries() failed with geometry at index {i}: external GPU buffers have no CPU data."
            )));
        }
        // Ensure that all geometries are indexed, or none.
        if is_indexed != geometry.index.is_some() {
            return Err(merge_err(format!(
                ".mergeGeometries() failed with geometry at index {i}. All geometries must have \
                 compatible attributes; make sure index attribute exists among all geometries, or \
                 in none of them."
            )));
        }

        // Gather attributes in insertion order, rejecting extras or missing keys.
        let mut attributes_count = 0usize;
        for (name, attribute) in geometry.attributes() {
            let Some((_, list)) = attributes.iter_mut().find(|(k, _)| *k == name) else {
                return Err(merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}. All geometries must \
                     have compatible attributes; make sure \"{name}\" attribute exists among all \
                     geometries, or in none of them."
                )));
            };
            list.push(attribute);
            attributes_count += 1;
        }
        if attributes_count != attributes.len() {
            return Err(merge_err(format!(
                ".mergeGeometries() failed with geometry at index {i}. Make sure all geometries \
                 have the same number of attributes."
            )));
        }

        // Gather morph attributes and check `morphTargetsRelative`.
        if morph_targets_relative != geometry.morph_targets_relative {
            return Err(merge_err(format!(
                ".mergeGeometries() failed with geometry at index {i}. .morphTargetsRelative \
                 must be consistent throughout all geometries."
            )));
        }

        let mut morph_attributes_count = 0usize;
        for (name, morph_list) in geometry.morph_attributes() {
            let Some((_, expected_len, lists)) =
                morph_attributes.iter_mut().find(|(k, _, _)| *k == name)
            else {
                // Keep three.js' double space after the period verbatim.
                return Err(merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}.  .morphAttributes must \
                     be consistent throughout all geometries."
                )));
            };
            if morph_list.len() != *expected_len {
                return Err(merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}. All geometries must \
                     have the same number of morph targets for the \"{name}\" morph attribute."
                )));
            }
            lists.push(morph_list);
            morph_attributes_count += 1;
        }
        if morph_attributes_count != morph_attributes.len() {
            return Err(merge_err(format!(
                ".mergeGeometries() failed with geometry at index {i}. Make sure all geometries \
                 have the same number of morph attributes."
            )));
        }

        if use_groups {
            let count = if let Some(index) = geometry.index.as_ref() {
                if index.item_size == 0 {
                    return Err(merge_err(format!(
                        ".mergeGeometries() failed with geometry at index {i}. Index attribute \
                         itemSize must be greater than zero."
                    )));
                }
                attr_count(index)
            } else if let Some(position) = geometry.position() {
                if position.item_size == 0 {
                    return Err(merge_err(format!(
                        ".mergeGeometries() failed with geometry at index {i}. Position \
                         attribute itemSize must be greater than zero."
                    )));
                }
                attr_count(position)
            } else {
                return Err(merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}. The geometry must have \
                     either an index or a position attribute"
                )));
            };

            merged_geometry.add_group(group_offset, count, i);
            group_offset += count;
        }
    }

    // Merge indices.
    if is_indexed {
        let mut index_offset = 0usize;
        let mut merged_index = Vec::new();
        for (i, &geometry) in geometries.iter().enumerate() {
            let index = geometry
                .index
                .as_ref()
                .expect("three-rs: is_indexed validated for every geometry");
            if index.item_size == 0 {
                return Err(merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}. Index attribute \
                     itemSize must be greater than zero."
                )));
            }
            let position = geometry.position().ok_or_else(|| {
                merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}. Indexed geometries \
                     must have a position attribute."
                ))
            })?;
            if position.item_size == 0 {
                return Err(merge_err(format!(
                    ".mergeGeometries() failed with geometry at index {i}. Position attribute \
                     itemSize must be greater than zero."
                )));
            }
            let index_count = attr_count(index);
            merged_index.reserve(index_count);
            for j in 0..index_count {
                let raw = get_component_js(index, j, 0);
                let base = if raw.is_finite() && raw >= 0.0 {
                    raw.trunc() as usize
                } else {
                    0
                };
                let shifted = base.checked_add(index_offset).ok_or_else(|| {
                    merge_err(".mergeGeometries() failed: merged vertex index overflow.")
                })?;
                let shifted_u32 = u32::try_from(shifted).map_err(|_| {
                    merge_err(".mergeGeometries() failed: merged vertex index exceeds u32::MAX.")
                })?;
                merged_index.push(shifted_u32);
            }
            index_offset = index_offset
                .checked_add(attr_count(position))
                .ok_or_else(|| {
                    merge_err(".mergeGeometries() failed: merged vertex count overflow.")
                })?;
        }
        merged_geometry.set_index(&merged_index);
    }

    // Merge attributes (propagating merge_attributes' error directly so the
    // message matches three.js' first console.error).
    for (name, attr_list) in &attributes {
        let merged_attribute = merge_attributes(attr_list)?;
        merged_geometry.set_attribute(name, merged_attribute);
    }

    // Merge morph attributes.
    for (name, num_morph_targets, morph_lists) in &morph_attributes {
        if *num_morph_targets == 0 {
            continue;
        }
        let mut merged_targets = Vec::with_capacity(*num_morph_targets);
        let mut target_attrs = Vec::with_capacity(morph_lists.len());
        for target in 0..*num_morph_targets {
            target_attrs.clear();
            for list in morph_lists {
                target_attrs.push(&list[target]);
            }
            let merged_morph = merge_attributes(&target_attrs)?;
            merged_targets.push(merged_morph);
        }
        merged_geometry.set_morph_attribute(name, merged_targets);
    }

    // Note: three.js 5f610f5 intentionally leaves `mergedGeometry.morphTargetsRelative`
    // at its default `false` even when all inputs had it `true`.
    Ok(merged_geometry)
}

/// `BufferGeometryUtils.mergeAttributes( attributes )` — concatenates
/// compatible [`BufferAttribute`]s into one non-interleaved attribute.
///
/// Every attribute must share the same [`ArrayKind`], `item_size` (> 0),
/// `normalized` flag and interleaving state. In three.js,
/// `InterleavedBufferAttribute` has `gpuType === undefined` while
/// `BufferAttribute` has `gpuType === FloatType`, so all-interleaved inputs
/// succeed (de-interleaved through `get_component` / `set_component`) whereas
/// mixing interleaved and non-interleaved inputs fails; this port matches that.
///
/// `Float16` attributes keep [`ArrayKind::F16`] with their exact binary16 bits
/// (three.js returns a plain `Uint16Array` `BufferAttribute` with the same raw
/// bits) and cannot be merged with [`ArrayKind::U16`].
///
/// # Errors
///
/// Returns [`Error::MergeGeometry`] when `attributes` is empty or any attribute
/// differs in array kind, `item_size`, `normalized` or interleaving.
pub fn merge_attributes(attributes: &[&BufferAttribute]) -> Result<BufferAttribute, Error> {
    let Some(&first) = attributes.first() else {
        return Err(merge_err(
            ".mergeAttributes() failed: attributes slice is empty.",
        ));
    };

    let kind = first.kind();
    let item_size = first.item_size;
    let normalized = first.normalized;
    let is_interleaved = first.is_interleaved();
    let mut array_length = 0usize;

    for &attribute in attributes {
        if attribute.is_external() {
            return Err(merge_err(
                ".mergeAttributes() failed: external GPU buffer attributes have no CPU data.",
            ));
        }
        if attribute.kind() != kind {
            return Err(merge_err(
                ".mergeAttributes() failed. BufferAttribute.array must be of consistent array \
                 types across matching attributes.",
            ));
        }
        if attribute.item_size != item_size {
            return Err(merge_err(
                ".mergeAttributes() failed. BufferAttribute.itemSize must be consistent across \
                 matching attributes.",
            ));
        }
        if attribute.item_size == 0 {
            return Err(merge_err(
                ".mergeAttributes() failed. BufferAttribute.itemSize must be greater than zero.",
            ));
        }
        if attribute.normalized != normalized {
            return Err(merge_err(
                ".mergeAttributes() failed. BufferAttribute.normalized must be consistent across \
                 matching attributes.",
            ));
        }
        if attribute.is_interleaved() != is_interleaved {
            return Err(merge_err(
                ".mergeAttributes() failed. BufferAttribute.gpuType must be consistent across \
                 matching attributes.",
            ));
        }
        array_length = array_length
            .checked_add(attr_count(attribute) * item_size)
            .ok_or_else(|| merge_err(".mergeAttributes() failed: merged array length overflow."))?;
    }

    if is_interleaved && kind == ArrayKind::F16 {
        // Three's array is a plain `Uint16Array` here, so its bits survive
        // `getComponent` / `setComponent`; decoding would clamp ±Infinity.
        let mut bits = Vec::with_capacity(array_length);
        for &attribute in attributes {
            let data = attribute.data();
            let TypedArray::F16(source) = &*data else {
                unreachable!("three-rs: merge_attributes validated matching ArrayKind");
            };
            for j in 0..attr_count(attribute) {
                for c in 0..item_size {
                    bits.push(component_slot(attribute, j, c).map_or(0, |slot| source[slot]));
                }
            }
        }
        Ok(BufferAttribute::from_typed(
            TypedArray::F16(bits),
            item_size,
            normalized,
        ))
    } else if is_interleaved {
        let mut result = BufferAttribute::from_typed(
            TypedArray::zeros(kind, array_length),
            item_size,
            normalized,
        );
        let mut tuple_offset = 0usize;
        for &attribute in attributes {
            let count = attr_count(attribute);
            for j in 0..count {
                for c in 0..item_size {
                    let value = get_component_js(attribute, j, c);
                    set_component_js(&mut result, j + tuple_offset, c, value);
                }
            }
            tuple_offset += count;
        }
        Ok(result)
    } else {
        let mut out = empty_typed_array_with_capacity(kind, array_length);
        for &attribute in attributes {
            let elem_count = attr_count(attribute) * item_size;
            let src = attribute.data();
            append_typed_array(&mut out, &src, elem_count);
        }
        Ok(BufferAttribute::from_typed(out, item_size, normalized))
    }
}

/// `BufferGeometryUtils.mergeVertices( geometry )` with three.js' default
/// tolerance (`1e-4`).
///
/// # Errors
///
/// See [`merge_vertices`].
pub fn merge_vertices_default(geometry: &BufferGeometry) -> Result<BufferGeometry, Error> {
    merge_vertices(geometry, DEFAULT_MERGE_TOLERANCE)
}

/// `BufferGeometryUtils.mergeVertices( geometry, tolerance = 1e-4 )` — returns
/// a new indexed [`BufferGeometry`] whose vertices with identical quantised
/// attributes (within `tolerance`) are merged in first-seen order.
///
/// Preserves groups, draw range, `morph_targets_relative`, morph attributes
/// (for keys present in `attributes`), typed/normalized/`Float16` arrays and
/// shared [`InterleavedBuffer`] layouts (including padding elements), matching
/// three.js' `Math.trunc( value * hashMultiplier + hashAdditive )` hashing and
/// index construction. Out-of-range reads (e.g. shorter instanced attributes or
/// morph targets with smaller `item_size`) follow JavaScript typed-array
/// semantics (`NaN` for floats, `0` for integers and `Float16`), and
/// out-of-range writes are ignored.
///
/// Rust's `f64::log10` can differ from V8's in the last bit for unusual
/// tolerances that land right on a rounding boundary; the default tolerance
/// (`1e-4`) matches exactly.
///
/// # Errors
///
/// Returns [`Error::MergeGeometry`] when `geometry` has neither an `index` nor
/// a `position` attribute, has a zero `item_size` on `index`/`position`, or
/// exceeds `u32::MAX` unique vertices.
pub fn merge_vertices(geometry: &BufferGeometry, tolerance: f64) -> Result<BufferGeometry, Error> {
    if has_external_data(geometry) {
        return Err(merge_err(
            ".mergeVertices() failed: external GPU buffers have no CPU data.",
        ));
    }

    let tolerance = js_max(tolerance, f64::EPSILON);

    let indices = geometry.index.as_ref();
    let vertex_count = if let Some(index) = indices {
        if index.item_size == 0 {
            return Err(merge_err(
                ".mergeVertices() failed. Index attribute itemSize must be greater than zero.",
            ));
        }
        attr_count(index)
    } else if let Some(position) = geometry.position() {
        if position.item_size == 0 {
            return Err(merge_err(
                ".mergeVertices() failed. Position attribute itemSize must be greater than zero.",
            ));
        }
        attr_count(position)
    } else {
        return Err(merge_err(
            ".mergeVertices() failed. The geometry must have either an index or a position \
             attribute.",
        ));
    };

    let mut next_index = 0usize;
    let mut tmp_buffers: HashMap<usize, Rc<InterleavedBuffer>> = HashMap::new();
    let mut result_buffers: HashMap<usize, Rc<InterleavedBuffer>> = HashMap::new();

    // Allocate conservative temporary attributes in `geometry.attributes` order.
    let mut tmp_attributes: Vec<(&str, BufferAttribute, Option<Vec<BufferAttribute>>)> = geometry
        .attributes()
        .map(|(name, attr)| {
            let count = attr_count(attr);
            let tmp_attr = create_attribute(attr, count, &mut tmp_buffers);
            let tmp_morph = geometry.get_morph_attribute(name).map(|morph_list| {
                morph_list
                    .iter()
                    .map(|morph_attr| {
                        create_attribute(morph_attr, attr_count(morph_attr), &mut tmp_buffers)
                    })
                    .collect()
            });
            (name, tmp_attr, tmp_morph)
        })
        .collect();

    let total_components: usize = geometry.attributes().map(|(_, attr)| attr.item_size).sum();
    let mut hash_to_index: HashMap<Vec<u64>, u32> = HashMap::new();
    let mut new_indices: Vec<u32> = Vec::with_capacity(vertex_count);
    let mut hash_key: Vec<u64> = Vec::with_capacity(total_components);

    // Match three.js' tolerance-to-multiplier arithmetic verbatim.
    let half_tolerance = tolerance * 0.5;
    let exponent = (1.0 / tolerance).log10();
    let hash_multiplier = 10.0_f64.powf(exponent);
    let hash_additive = half_tolerance * hash_multiplier;

    for i in 0..vertex_count {
        let index = match indices {
            Some(idx) => {
                let raw = get_component_js(idx, i, 0);
                if raw.is_finite() && raw >= 0.0 {
                    raw.trunc() as usize
                } else {
                    usize::MAX
                }
            }
            None => i,
        };

        // Quantise every component of every attribute in insertion order.
        hash_key.clear();
        for (_, attribute) in geometry.attributes() {
            for k in 0..attribute.item_size {
                let value = get_component_js(attribute, index, k);
                hash_key.push(quantised_bits(value * hash_multiplier + hash_additive));
            }
        }

        if let Some(&existing) = hash_to_index.get(&hash_key) {
            new_indices.push(existing);
        } else {
            for (slot, (name, attribute)) in geometry.attributes().enumerate() {
                let morph_attributes = geometry.get_morph_attribute(name);
                let (_, new_array, new_morph_arrays) = &mut tmp_attributes[slot];
                for k in 0..attribute.item_size {
                    let value = get_component_js(attribute, index, k);
                    set_component_js(new_array, next_index, k, value);
                    if let (Some(src_morphs), Some(dst_morphs)) =
                        (morph_attributes, new_morph_arrays.as_mut())
                    {
                        for (src_morph, dst_morph) in src_morphs.iter().zip(dst_morphs.iter_mut()) {
                            let morph_value = get_component_js(src_morph, index, k);
                            set_component_js(dst_morph, next_index, k, morph_value);
                        }
                    }
                }
            }

            let idx_u32 = u32::try_from(next_index).map_err(|_| {
                merge_err(".mergeVertices() failed: vertex count exceeds u32::MAX.")
            })?;
            hash_to_index.insert(hash_key.clone(), idx_u32);
            new_indices.push(idx_u32);
            next_index += 1;
        }
    }

    let mut result = geometry.clone_without_index();
    for (name, tmp_attr, tmp_morph) in &tmp_attributes {
        result.set_attribute(
            name,
            create_attribute(tmp_attr, next_index, &mut result_buffers),
        );
        if let Some(tmp_morph_list) = tmp_morph {
            let trimmed: Vec<BufferAttribute> = tmp_morph_list
                .iter()
                .map(|m| create_attribute(m, next_index, &mut result_buffers))
                .collect();
            result.set_morph_attribute(name, trimmed);
        }
    }

    result.set_index(&new_indices);
    Ok(result)
}

/// `BufferGeometryUtils.mergeGroups( geometry )` — sorts the groups by
/// `material_index`, reorders the index to match, and joins neighbours that
/// share a material, so each material is drawn once.
///
/// A non-indexed geometry gets an index. One without groups is left as it is,
/// with a warning, as in three.js.
///
/// # Panics
///
/// If a group reaches past the end of the index, or the geometry has neither
/// an index nor a `position`.
pub fn merge_groups(geometry: &mut BufferGeometry) {
    if geometry.groups.is_empty() {
        eprintln!(
            "THREE.BufferGeometryUtils.mergeGroups(): No groups are defined. Nothing to merge."
        );
        return;
    }

    // Sort groups by material index.
    let mut groups = std::mem::take(&mut geometry.groups);
    groups.sort_by_key(|group| (group.material_index, group.start));

    // Create an index for non-indexed geometries, in whole triangles.
    let index: Vec<u32> = match &geometry.index {
        Some(index) => (0..index.count()).map(|i| index.get_x(i) as u32).collect(),
        None => {
            let count = geometry
                .position()
                .expect("three-rs: mergeGroups needs an index or a position attribute")
                .count();
            (0..count.next_multiple_of(3) as u32).collect()
        }
    };

    // Sort the index.
    let new_indices: Vec<u32> = groups
        .iter()
        .flat_map(|group| &index[group.start..group.start + group.count])
        .copied()
        .collect();
    geometry.set_index(&new_indices);

    // Update the groups' starts, joining equal materials.
    let mut start = 0;
    for mut group in groups {
        group.start = start;
        start += group.count;
        match geometry.groups.last_mut() {
            Some(last) if last.material_index == group.material_index => last.count += group.count,
            _ => geometry.groups.push(group),
        }
    }
}

fn attr_count(attribute: &BufferAttribute) -> usize {
    if let Some(data) = attribute.data_buffer() {
        if data.stride() == 0 {
            0
        } else {
            data.count()
        }
    } else if attribute.item_size == 0 {
        0
    } else {
        attribute.count()
    }
}

pub(super) fn component_slot(
    attribute: &BufferAttribute,
    index: usize,
    component: usize,
) -> Option<usize> {
    let (stride, offset) = match attribute.data_buffer() {
        Some(data) => (data.stride(), attribute.offset()),
        None => (attribute.item_size, 0),
    };
    let slot = index
        .checked_mul(stride)?
        .checked_add(offset)?
        .checked_add(component)?;
    (slot < attribute.data().len()).then_some(slot)
}

/// JS-faithful `attribute.getComponent( index, component )`: an out-of-range
/// typed-array read yields `undefined`, which `fromHalfFloat` maps to `0.0`
/// and float/integer conversions treat as `NaN` (`0` when stored into integers).
pub(super) fn get_component_js(attribute: &BufferAttribute, index: usize, component: usize) -> f64 {
    if component_slot(attribute, index, component).is_some() {
        attribute.get_component(index, component)
    } else if attribute.kind() == ArrayKind::F16 {
        0.0
    } else {
        f64::NAN
    }
}

/// JS-faithful `attribute.setComponent( index, component, value )`: an
/// out-of-range write into a typed array is silently ignored.
fn set_component_js(attribute: &mut BufferAttribute, index: usize, component: usize, value: f64) {
    if component_slot(attribute, index, component).is_some() {
        attribute.set_component(index, component, value);
    }
}

/// Canonicalised `f64` bits matching JS `` `${Math.trunc(value)},` ``:
/// collapses `-0.0` to `+0.0` (`"-0"` formats as `"0"` in JS) and all `NaN`
/// payloads to one bit pattern (`"NaN"`).
fn quantised_bits(value: f64) -> u64 {
    let truncated = value.trunc();
    if truncated == 0.0 {
        0.0_f64.to_bits()
    } else if truncated.is_nan() {
        f64::NAN.to_bits()
    } else {
        truncated.to_bits()
    }
}

/// Port of `BufferGeometryUtils`'s internal `createAttribute( attribute, count,
/// buffers )`: slices an attribute's backing array to `count` items, preserving
/// shared [`InterleavedBuffer`] instances through `buffers`.
fn create_attribute(
    attribute: &BufferAttribute,
    count: usize,
    buffers: &mut HashMap<usize, Rc<InterleavedBuffer>>,
) -> BufferAttribute {
    if let Some(data) = attribute.data_buffer() {
        let stride = data.stride();
        let new_data = buffers
            .entry(data.id())
            .or_insert_with(|| {
                let sliced = slice_typed_array(&data.data(), count.saturating_mul(stride));
                Rc::new(InterleavedBuffer::new(sliced, stride))
            })
            .clone();
        BufferAttribute::interleaved(
            new_data,
            attribute.item_size,
            attribute.offset(),
            attribute.normalized,
        )
    } else {
        let sliced =
            slice_typed_array(&attribute.data(), count.saturating_mul(attribute.item_size));
        if attribute.is_instanced() {
            BufferAttribute::from_typed_instanced(sliced, attribute.item_size, attribute.normalized)
        } else {
            BufferAttribute::from_typed(sliced, attribute.item_size, attribute.normalized)
        }
    }
}

fn slice_typed_array(array: &TypedArray, len: usize) -> TypedArray {
    let end = len.min(array.len());
    match array {
        TypedArray::F32(v) => TypedArray::F32(v[..end].to_vec()),
        TypedArray::F16(v) => TypedArray::F16(v[..end].to_vec()),
        TypedArray::F64(v) => TypedArray::F64(v[..end].to_vec()),
        TypedArray::I8(v) => TypedArray::I8(v[..end].to_vec()),
        TypedArray::U8(v) => TypedArray::U8(v[..end].to_vec()),
        TypedArray::U8Clamped(v) => TypedArray::U8Clamped(v[..end].to_vec()),
        TypedArray::I16(v) => TypedArray::I16(v[..end].to_vec()),
        TypedArray::U16(v) => TypedArray::U16(v[..end].to_vec()),
        TypedArray::I32(v) => TypedArray::I32(v[..end].to_vec()),
        TypedArray::U32(v) => TypedArray::U32(v[..end].to_vec()),
    }
}

fn empty_typed_array_with_capacity(kind: ArrayKind, capacity: usize) -> TypedArray {
    match kind {
        ArrayKind::F32 => TypedArray::F32(Vec::with_capacity(capacity)),
        ArrayKind::F16 => TypedArray::F16(Vec::with_capacity(capacity)),
        ArrayKind::F64 => TypedArray::F64(Vec::with_capacity(capacity)),
        ArrayKind::I8 => TypedArray::I8(Vec::with_capacity(capacity)),
        ArrayKind::U8 => TypedArray::U8(Vec::with_capacity(capacity)),
        ArrayKind::U8Clamped => TypedArray::U8Clamped(Vec::with_capacity(capacity)),
        ArrayKind::I16 => TypedArray::I16(Vec::with_capacity(capacity)),
        ArrayKind::U16 => TypedArray::U16(Vec::with_capacity(capacity)),
        ArrayKind::I32 => TypedArray::I32(Vec::with_capacity(capacity)),
        ArrayKind::U32 => TypedArray::U32(Vec::with_capacity(capacity)),
    }
}

fn append_typed_array(dst: &mut TypedArray, src: &TypedArray, count: usize) {
    match (dst, src) {
        (TypedArray::F32(d), TypedArray::F32(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::F16(d), TypedArray::F16(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::F64(d), TypedArray::F64(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::I8(d), TypedArray::I8(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::U8(d), TypedArray::U8(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::U8Clamped(d), TypedArray::U8Clamped(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::I16(d), TypedArray::I16(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::U16(d), TypedArray::U16(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::I32(d), TypedArray::I32(s)) => d.extend_from_slice(&s[..count]),
        (TypedArray::U32(d), TypedArray::U32(s)) => d.extend_from_slice(&s[..count]),
        _ => unreachable!("three-rs: merge_attributes validated matching ArrayKind"),
    }
}

/// The `drawMode` [`to_triangles_draw_mode`] converts from: the triangle
/// layouts that are not a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawMode {
    /// `TriangleStripDrawMode`.
    TriangleStrip,
    /// `TriangleFanDrawMode`.
    TriangleFan,
}

/// `BufferGeometryUtils.toTrianglesDrawMode( geometry, drawMode )` — rewrites
/// the index of a strip or fan as a triangle list, in place, and drops the
/// groups. Every second triangle of a strip is reversed to keep its winding.
///
/// An external index or a missing index and position leaves the geometry unchanged.
/// three.js' `TrianglesDrawMode` argument, a warning and a no-op, has no
/// [`DrawMode`].
pub fn to_triangles_draw_mode(geometry: &mut BufferGeometry, draw_mode: DrawMode) {
    let index: Vec<u32> = match (&geometry.index, geometry.get_attribute("position")) {
        (Some(index), _) if index.is_external() => return,
        (Some(index), _) => (0..index.count()).map(|i| index.get_x(i) as u32).collect(),
        (None, Some(position)) => (0..position.count() as u32).collect(),
        (None, None) => return,
    };

    let indices: Vec<u32> = index
        .windows(3)
        .enumerate()
        .flat_map(|(i, triangle)| match draw_mode {
            DrawMode::TriangleFan => [index[0], triangle[1], triangle[2]],
            DrawMode::TriangleStrip if i % 2 == 0 => [triangle[0], triangle[1], triangle[2]],
            DrawMode::TriangleStrip => [triangle[2], triangle[1], triangle[0]],
        })
        .collect();

    geometry.set_index(&indices);
    geometry.clear_groups();
}
