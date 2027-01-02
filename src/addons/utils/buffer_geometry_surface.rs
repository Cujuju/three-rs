//! Port of `three.js/examples/jsm/utils/BufferGeometryUtils.js` — the
//! functions that compute positions and normals.

use std::collections::HashMap;

use crate::addons::utils::{corner_vertices, invalid};
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::math::{Vector3, Vector4};
use crate::objects::Payload;
use crate::Error;

/// What [`compute_morphed_attributes`] returns.
#[derive(Clone, Debug)]
pub struct MorphedAttributes {
    /// `positionAttribute` — a copy of the geometry's own.
    pub position_attribute: BufferAttribute,
    /// `normalAttribute` — a copy of the geometry's own, if it has one.
    pub normal_attribute: Option<BufferAttribute>,
    /// `morphedPositionAttribute`.
    pub morphed_position_attribute: BufferAttribute,
    /// `morphedNormalAttribute`.
    pub morphed_normal_attribute: Option<BufferAttribute>,
}

/// `computeMorphedAttributes( object )` — the positions and normals of a mesh,
/// line or points after its morph targets and bones, for ray casts and decals.
/// Vertices that are not drawn stay at zero.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when the object has no geometry or that no
/// `position`, when an active morph target has fewer vertices than the
/// geometry, and when the index names a vertex there is not.
pub fn compute_morphed_attributes(object: &ObjectRef) -> Result<MorphedAttributes, Error> {
    let fail = |reason: &str| invalid(format!(".computeMorphedAttributes(): {reason}"));

    let object = object.borrow();
    let payload = &object.payload;
    let geometry = payload
        .geometry()
        .ok_or_else(|| fail("the object has no geometry"))?;
    let position = geometry
        .position()
        .ok_or_else(|| fail("the geometry has no position attribute"))?;
    let corners =
        corner_vertices(geometry).ok_or_else(|| fail("the index names a missing vertex"))?;

    let has_material_array = !payload.material_array().is_empty();
    let mut drawn = vec![false; position.count()];
    for corner in drawn_corners(geometry, has_material_array, corners.len()) {
        drawn[corners[corner]] = true;
    }

    let influences = payload.morph_target_influences();
    let morphed = |name: &str, attribute: &BufferAttribute| {
        let targets: Vec<(&BufferAttribute, f64)> = geometry
            .get_morph_attribute(name)
            .unwrap_or(&[])
            .iter()
            .zip(influences.iter().copied())
            .filter(|&(_, influence)| influence != 0.0)
            .collect();
        if targets.iter().any(|(t, _)| t.count() < attribute.count()) {
            return Err(fail("a morph target has too few vertices"));
        }

        let mut array = vec![0.0; attribute.count() * 3];
        for vertex in (0..attribute.count().min(drawn.len())).filter(|&v| drawn[v]) {
            let mut v = attribute.get_vector3(vertex);
            v.add(&morph_offset(geometry, &targets, vertex, &v));
            if let Payload::SkinnedMesh(skin) = payload {
                // a normal is a direction, which translations leave alone
                let w = if name == "normal" { 0.0 } else { 1.0 };
                let mut target = Vector4::new(v.x, v.y, v.z, w);
                skin.apply_bone_transform_vector4(vertex, &mut target);
                v = Vector3::new(target.x, target.y, target.z);
            }
            let item = v.to_array().map(|c| c as f32);
            array[vertex * 3..vertex * 3 + 3].copy_from_slice(&item);
        }
        Ok(BufferAttribute::new(array, 3))
    };

    let normal = geometry.normal();
    Ok(MorphedAttributes {
        position_attribute: position.clone(),
        normal_attribute: normal.cloned(),
        morphed_position_attribute: morphed("position", position)?,
        morphed_normal_attribute: normal.map(|n| morphed("normal", n)).transpose()?,
    })
}

/// The corners of the triangles that begin in the draw range and, for an
/// object with several materials, in a group.
fn drawn_corners(
    geometry: &BufferGeometry,
    has_material_array: bool,
    count: usize,
) -> impl Iterator<Item = usize> {
    let range = geometry.draw_range;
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

/// The sum of the morph `targets`, each times its influence.
fn morph_offset(
    geometry: &BufferGeometry,
    targets: &[(&BufferAttribute, f64)],
    vertex: usize,
    base: &Vector3,
) -> Vector3 {
    let mut offset = Vector3::new(0.0, 0.0, 0.0);
    for &(target, influence) in targets {
        let mut morph = target.get_vector3(vertex);
        if !geometry.morph_targets_relative {
            morph.sub(base);
        }
        offset.add_scaled_vector(&morph, influence);
    }
    offset
}

/// `toCreasedNormals( geometry, creaseAngle = Math.PI / 3, tolerance = 1e-4 )`
/// — a non-indexed copy whose normals are smooth, except where faces meet at
/// more than `crease_angle`. Positions that agree within `tolerance` are one
/// vertex.
///
/// three.js changes a geometry without an index in place.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when there is no `position`.
pub fn to_creased_normals(
    geometry: &BufferGeometry,
    crease_angle: f64,
    tolerance: f64,
) -> Result<BufferGeometry, Error> {
    /// Keeps a number like `0.29` from truncating to the step below.
    const EXCESS: f64 = 1e-10;
    let steps = (1.0 + EXCESS) / tolerance.max(f64::EPSILON);

    let mut result = geometry.to_non_indexed();
    let position = result
        .position()
        .ok_or_else(|| invalid(".toCreasedNormals() needs a position attribute."))?;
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
        if let Some(key) = position_key(vertex, steps) {
            faces_at.entry(key).or_default().push(i / 3);
        }
    }

    let crease_dot = crease_angle.cos();
    let mut normals = vec![0.0_f32; vertices.len() * 3];
    for (i, vertex) in vertices.as_chunks::<3>().0.iter().flatten().enumerate() {
        let own = &face_normals[i / 3];
        let alone = [i / 3];
        let faces = position_key(vertex, steps).map_or(&alone[..], |key| &faces_at[&key]);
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

/// The step of `1 / steps` that each coordinate is in. `None` for a NaN, which
/// equals no other.
fn position_key(v: &Vector3, steps: f64) -> Option<[u64; 3]> {
    let steps = v.to_array().map(|c| (c * steps).trunc());
    // adding zero turns -0 into 0, which it equals
    (!steps.iter().any(|s| s.is_nan())).then(|| steps.map(|s| (s + 0.0).to_bits()))
}
