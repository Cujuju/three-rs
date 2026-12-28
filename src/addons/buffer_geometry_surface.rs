//! The functions of `three.js/examples/jsm/utils/BufferGeometryUtils.js` that
//! compute positions and normals. They are re-exported by
//! [`buffer_geometry_utils`](super::buffer_geometry_utils).

use std::collections::HashMap;

use crate::addons::geometry_access::{corner_vertices, require_attribute};
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::math::Vector3;
use crate::objects::Payload;
use crate::Error;

/// What [`compute_morphed_attributes`] returns.
#[derive(Clone, Debug)]
pub struct MorphedAttributes {
    /// `positionAttribute` — a copy of the geometry's own.
    pub position_attribute: BufferAttribute,
    /// `normalAttribute` — a copy of the geometry's own.
    pub normal_attribute: BufferAttribute,
    /// `morphedPositionAttribute`.
    pub morphed_position_attribute: BufferAttribute,
    /// `morphedNormalAttribute`.
    pub morphed_normal_attribute: BufferAttribute,
}

/// `BufferGeometryUtils.computeMorphedAttributes( object )` — the positions and
/// normals of a mesh, line or points after its morph targets and bones, for
/// ray casts and decals. Vertices that are not drawn stay at zero.
///
/// Bones move a normal like a position, translation included, as in three.js.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when the object has no geometry, or `position`,
/// `normal`, active morph targets or indices cannot be read as vertex data.
pub fn compute_morphed_attributes(object: &ObjectRef) -> Result<MorphedAttributes, Error> {
    const OPERATION: &str = "BufferGeometryUtils.computeMorphedAttributes()";

    let object = object.borrow();
    let payload = &object.payload;
    let invalid = |reason: &str| Error::InvalidGeometry {
        operation: OPERATION,
        reason: reason.into(),
    };
    let geometry = payload
        .geometry()
        .ok_or_else(|| invalid("the object has no geometry"))?;
    let position = require_attribute(geometry, "position", OPERATION)?;
    let normal = require_attribute(geometry, "normal", OPERATION)?;
    if position.item_size < 3 || normal.item_size < 3 {
        return Err(invalid(
            "position and normal must have at least three components",
        ));
    }
    let corners = corner_vertices(geometry)
        .ok_or_else(|| invalid("the index must be CPU-readable and within range"))?;

    let drawn = drawn_corners(
        geometry,
        !payload.material_array().is_empty(),
        corners.len(),
    );
    let mut vertices: Vec<usize> = drawn.map(|corner| corners[corner]).collect();
    vertices.sort_unstable();
    vertices.dedup();

    let influences = payload.morph_target_influences();
    for name in ["position", "normal"] {
        for (target, &weight) in geometry
            .get_morph_attribute(name)
            .unwrap_or(&[])
            .iter()
            .zip(&influences)
        {
            if weight != 0.0
                && (target.is_external()
                    || target.item_size < 3
                    || vertices.last().is_some_and(|&v| v >= target.count()))
            {
                return Err(invalid(
                    "active morph targets must provide a readable 3D vector for every drawn vertex",
                ));
            }
        }
    }
    let morphed = |name: &str, attribute: &BufferAttribute| {
        let targets = geometry.get_morph_attribute(name).unwrap_or(&[]);
        let mut array = vec![0.0; attribute.count() * 3];
        for &vertex in vertices.iter().filter(|&&v| v < attribute.count()) {
            let mut v = attribute.get_vector3(vertex);
            v.add(&morph_offset(geometry, targets, &influences, vertex, &v));
            if let Payload::SkinnedMesh(skin) = payload {
                skin.apply_bone_transform(vertex, &mut v);
            }
            let item = v.to_array().map(|c| c as f32);
            array[vertex * 3..vertex * 3 + 3].copy_from_slice(&item);
        }
        BufferAttribute::new(array, 3)
    };

    Ok(MorphedAttributes {
        position_attribute: position.clone(),
        normal_attribute: normal.clone(),
        morphed_position_attribute: morphed("position", position),
        morphed_normal_attribute: morphed("normal", normal),
    })
}

/// The corners of the triangles that begin in the draw range and, for an
/// object with several materials, in a group.
fn drawn_corners(
    geometry: &BufferGeometry,
    has_material_array: bool,
    count: usize,
) -> impl Iterator<Item = usize> {
    let range = geometry.draw_range.get();
    let range_end = range.count.map_or(count, |c| range.start.saturating_add(c));
    let spans: Vec<(usize, usize)> = if has_material_array {
        let of_group = |g: &crate::core::Group| (g.start, g.start.saturating_add(g.count));
        geometry.groups.iter().map(of_group).collect()
    } else {
        vec![(0, count)]
    };
    spans.into_iter().flat_map(move |(start, end)| {
        (start.max(range.start)..end.min(range_end))
            .step_by(3)
            .flat_map(|first| first..first + 3)
            .filter(move |&corner| corner < count)
    })
}

fn morph_offset(
    geometry: &BufferGeometry,
    targets: &[BufferAttribute],
    influences: &[f64],
    vertex: usize,
    base: &Vector3,
) -> Vector3 {
    let mut offset = Vector3::new(0.0, 0.0, 0.0);
    for (target, &influence) in targets.iter().zip(influences) {
        if influence == 0.0 {
            continue;
        }
        let mut morph = target.get_vector3(vertex);
        if !geometry.morph_targets_relative {
            morph.sub(base);
        }
        offset.add_scaled_vector(&morph, influence);
    }
    offset
}

/// three.js' default `creaseAngle` for [`to_creased_normals`], 60 degrees.
pub const DEFAULT_CREASE_ANGLE: f64 = std::f64::consts::PI / 3.0;

/// Positions that agree in this many steps per unit are one vertex. The small
/// excess keeps a number like `0.29` from truncating to the step below.
const POSITION_STEPS: f64 = (1.0 + 1e-10) * 1e2;

/// `BufferGeometryUtils.toCreasedNormals( geometry, creaseAngle )` — a
/// non-indexed copy whose normals are smooth, except where faces meet at more
/// than `crease_angle` ([`DEFAULT_CREASE_ANGLE`] by default in three.js).
///
/// three.js changes a geometry without an index in place.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when there is no `position` that the CPU can
/// read.
pub fn to_creased_normals(
    geometry: &BufferGeometry,
    crease_angle: f64,
) -> Result<BufferGeometry, Error> {
    const OPERATION: &str = "BufferGeometryUtils.toCreasedNormals()";
    require_attribute(geometry, "position", OPERATION)?;
    let mut result = super::geometry_access::expand_index(geometry, OPERATION)?
        .unwrap_or_else(|| geometry.clone());

    let position = require_attribute(&result, "position", OPERATION)?;
    let vertices: Vec<Vector3> = (0..position.count())
        .map(|i| position.get_vector3(i))
        .collect();
    let face_normals: Vec<Vector3> = vertices
        .as_chunks::<3>()
        .0
        .iter()
        .map(face_normal)
        .collect();

    let mut faces_at: HashMap<[u64; 3], Vec<usize>> = HashMap::with_capacity(vertices.len());
    for (i, vertex) in vertices.as_chunks::<3>().0.iter().flatten().enumerate() {
        if let Some(key) = position_key(vertex) {
            faces_at.entry(key).or_default().push(i / 3);
        }
    }

    let crease_dot = crease_angle.cos();
    let mut normals = vec![0.0_f32; vertices.len() * 3];
    for (i, vertex) in vertices.as_chunks::<3>().0.iter().flatten().enumerate() {
        let own = &face_normals[i / 3];
        let alone = [i / 3];
        // a position with a NaN equals no other
        let faces = position_key(vertex).map_or(&alone[..], |key| &faces_at[&key]);
        let mut sum = Vector3::new(0.0, 0.0, 0.0);
        for other in faces.iter().map(|&f| &face_normals[f]) {
            if own.dot(other) > crease_dot {
                sum.add(other);
            }
        }
        let normal = scaled_to_unit(sum).to_array().map(|c| c as f32);
        normals[i * 3..i * 3 + 3].copy_from_slice(&normal);
    }

    result.set_attribute("normal", BufferAttribute::new(normals, 3));
    Ok(result)
}

fn face_normal(face: &[Vector3; 3]) -> Vector3 {
    let mut cb = face[2];
    cb.sub(&face[1]);
    let mut ab = face[0];
    ab.sub(&face[1]);
    scaled_to_unit(cb.crossed(&ab))
}

/// `v * ( 1 / ( length || 1 ) )`, where a NaN length counts as 1 too.
fn scaled_to_unit(mut v: Vector3) -> Vector3 {
    let length = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    let divisor = if length == 0.0 || length.is_nan() {
        1.0
    } else {
        length
    };
    v.multiply_scalar(1.0 / divisor);
    v
}

fn position_key(v: &Vector3) -> Option<[u64; 3]> {
    let steps = v.to_array().map(|c| (c * POSITION_STEPS).trunc());
    // adding zero turns -0 into 0, which it equals
    (!steps.iter().any(|s| s.is_nan())).then(|| steps.map(|s| (s + 0.0).to_bits()))
}
