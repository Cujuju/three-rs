//! Keyframe tracks out of curves.

use std::collections::HashMap;

use super::animation::{Curve, Curves};
use super::at;
use crate::animation::{InterpolationMode, KeyframeTrack};
use crate::error::Error;
use crate::math::{BezierHandles, Matrix4, Quaternion, Vector3};

/// As storing them in a `Float32Array` rounds them.
fn round(values: &[f64]) -> Vec<f64> {
    values.iter().map(|&v| f64::from(v as f32)).collect()
}

/// `getTimesForAllAxes( channelData )`.
fn all_times(curves: &Curves) -> Vec<f64> {
    let members = ["X", "Y", "Z", "ANGLE", "default"];
    let curves = members.iter().filter_map(|member| curves.get(member));
    let mut times: Vec<_> = curves.flat_map(|curve| curve.times.clone()).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    times
}

/// `getValueAtTime( componentData, time, defaultValue )`.
fn value_at(curve: Option<&Curve>, time: f64, default: f64) -> f64 {
    let Some(curve) = curve else {
        return default;
    };
    let Curve { times, values, .. } = curve;
    let value = |i: usize| at(values, i as f64);
    for (i, &t1) in times.iter().enumerate() {
        if t1 == time {
            return value(i);
        }
        if t1 > time {
            let Some(before) = i.checked_sub(1) else {
                return value(0);
            };
            let t0 = times[before];
            let interpolation = curve.interpolation.as_ref();
            let interpolation = interpolation.and_then(|list| list.get(before));
            return match interpolation.map(String::as_str) {
                Some("STEP") => value(before),
                Some("BEZIER") if curve.in_tangent.is_some() && curve.out_tangent.is_some() => {
                    bezier(curve, before, t0, t1, time)
                }
                _ => {
                    let t = (time - t0) / (t1 - t0);
                    value(before) + t * (value(i) - value(before))
                }
            };
        }
    }
    value(values.len().wrapping_sub(1))
}

/// `evaluateBezierComponent()`, between the keys `i` and `i + 1`.
fn bezier(curve: &Curve, i: usize, t0: f64, t1: f64, time: f64) -> f64 {
    /// Of the Newton-Raphson search for the time.
    const MAX_STEPS: usize = 8;
    const EPSILON: f64 = 1e-10;
    let tangent = |list: &Option<Vec<f64>>, index: usize| {
        list.as_ref()
            .map_or(f64::NAN, |list| at(list, index as f64))
    };
    let (incoming, outgoing) = (&curve.in_tangent, &curve.out_tangent);
    let v0 = at(&curve.values, i as f64);
    let v1 = at(&curve.values, (i + 1) as f64);
    let [c0x, c0y, c1x, c1y] = if curve.tangent_stride == 2.0 {
        [
            tangent(outgoing, i * 2),
            tangent(outgoing, i * 2 + 1),
            tangent(incoming, (i + 1) * 2),
            tangent(incoming, (i + 1) * 2 + 1),
        ]
    } else {
        // The tangents only have values: their times are a third apart.
        [
            t0 + (t1 - t0) / 3.0,
            tangent(outgoing, i),
            t1 - (t1 - t0) / 3.0,
            tangent(incoming, i + 1),
        ]
    };
    let blend = |s: f64, [a, b, c, d]: [f64; 4]| {
        let (s2, r) = (s * s, 1.0 - s);
        let (s3, r2) = (s2 * s, r * r);
        r2 * r * a + 3.0 * r2 * s * b + 3.0 * r * s2 * c + s3 * d
    };
    let mut s = (time - t0) / (t1 - t0);
    for _ in 0..MAX_STEPS {
        let r = 1.0 - s;
        let slope =
            3.0 * (r * r) * (c0x - t0) + 6.0 * r * s * (c1x - c0x) + 3.0 * (s * s) * (t1 - c1x);
        if slope.abs() < EPSILON {
            break;
        }
        let error = blend(s, [t0, c0x, c1x, t1]) - time;
        if error.abs() < EPSILON {
            break;
        }
        s = (s - error / slope).clamp(0.0, 1.0);
    }
    blend(s, [v0, c0y, c1y, v1])
}

/// `getInterpolationInfo()`: the way all keys are interpolated, if one is.
fn interpolation(curves: &Curves) -> Option<&str> {
    let members = ["X", "Y", "Z", "ANGLE", "default"];
    let curves = members.iter().filter_map(|member| curves.get(member));
    let mut keys = curves
        .filter_map(|curve| curve.interpolation.as_ref())
        .flatten();
    let first = keys.next()?;
    keys.all(|key| key == first).then_some(first.as_str())
}

/// `applyInterpolation()`. `whole`: the curve whose keys the track has as they
/// are, which can keep its tangents.
fn apply_interpolation(
    track: &mut KeyframeTrack,
    curves: &Curves,
    whole: Option<&Curve>,
) -> Result<(), Error> {
    match interpolation(curves) {
        Some("STEP") => track.set_interpolation(InterpolationMode::Discrete),
        Some("BEZIER") => {
            let tangents = whole.and_then(|c| c.in_tangent.as_ref().zip(c.out_tangent.as_ref()));
            let Some((incoming, outgoing)) = tangents else {
                return Ok(());
            };
            track.set_interpolation(InterpolationMode::Bezier)?;
            let pairs = |list: &[f64]| -> Vec<[f64; 2]> { round(list).as_chunks::<2>().0.to_vec() };
            let (incoming, outgoing) = (pairs(incoming), pairs(outgoing));
            // Preserve short tangent arrays. BezierInterpolation returns NaN for a missing pair.
            track.bezier_handles = incoming
                .into_iter()
                .zip(outgoing)
                .map(|(incoming, outgoing)| BezierHandles { incoming, outgoing })
                .collect();
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `buildTranslateTrack()`, `buildScaleTrack()` and those of a hierarchy.
/// `default`: what a component without a curve is.
pub(super) fn vector(
    name: &str,
    curves: &Curves,
    default: Vector3,
) -> Result<Option<KeyframeTrack>, Error> {
    if let Some(whole) = curves.get("default").filter(|curve| curve.stride == 3.0) {
        let (times, values) = (round(&whole.times), round(&whole.values));
        let mut track = KeyframeTrack::vector(name, times, values, None)?;
        apply_interpolation(&mut track, curves, Some(whole))?;
        return Ok(Some(track));
    }
    let times = all_times(curves);
    if times.is_empty() {
        return Ok(None);
    }
    let axes = ["X", "Y", "Z"].into_iter().zip(default.to_array());
    let axes: Vec<_> = axes
        .map(|(axis, default)| (curves.get(axis), default))
        .collect();
    let mut values = Vec::with_capacity(times.len() * axes.len());
    for &time in &times {
        values.extend(
            axes.iter()
                .map(|(curve, default)| value_at(*curve, time, *default)),
        );
    }
    let mut track = KeyframeTrack::vector(name, round(&times), round(&values), None)?;
    apply_interpolation(&mut track, curves, None)?;
    Ok(Some(track))
}

/// `buildRotateTrack()` and `buildHierarchyRotateTrack()`. `turn` gives the
/// rotation for the animated angle, in degrees.
pub(super) fn rotation(
    name: &str,
    curves: &Curves,
    turn: impl Fn(f64) -> Quaternion,
) -> Result<Option<KeyframeTrack>, Error> {
    let angle = curves.get("ANGLE").or_else(|| curves.get("default"));
    let Some(angle) = angle.filter(|angle| !angle.times.is_empty()) else {
        return Ok(None);
    };
    let mut values = Vec::with_capacity(angle.times.len() * 4);
    let mut previous: Option<Quaternion> = None;
    for &time in &angle.times {
        let mut q = turn(value_at(Some(angle), time, f64::NAN));
        // The shorter way round.
        if previous.is_some_and(|previous| previous.dot(&q) < 0.0) {
            q.set(-q.x, -q.y, -q.z, -q.w);
        }
        previous = Some(q);
        values.extend([q.x, q.y, q.z, q.w]);
    }
    let times = round(&angle.times);
    let mut track = KeyframeTrack::quaternion(name, times, round(&values), None)?;
    apply_interpolation(&mut track, curves, None)?;
    Ok(Some(track))
}

const ELEMENTS: usize = 16;

/// A key of a matrix, its elements by row.
struct MatrixKey {
    time: f64,
    elements: [Option<f64>; ELEMENTS],
}

/// `buildMatrixTracks()`: position, rotation and scale of an animated matrix.
/// `default`: the node's own.
pub(super) fn matrix(
    target: &str,
    curves: &Curves,
    default: &Matrix4,
) -> Result<Vec<KeyframeTrack>, Error> {
    let mut keys: Vec<MatrixKey> = Vec::new();
    let mut positions = HashMap::new();
    for (_, curve) in curves.for_in() {
        for (i, &time) in curve.times.iter().enumerate() {
            // Adding zero makes one of its two.
            let position = *positions
                .entry((time + 0.0).to_bits())
                .or_insert(keys.len());
            if position == keys.len() {
                let elements = [None; ELEMENTS];
                keys.push(MatrixKey { time, elements });
            }
            let elements = &mut keys[position].elements;
            let start = i as f64 * curve.stride;
            let mut set = |element: f64, value: f64| {
                let is_element = element >= 0.0 && element.fract() == 0.0;
                if let Some(slot) = elements.get_mut(element as usize).filter(|_| is_element) {
                    let value = at(&curve.values, value);
                    *slot = (!value.is_nan()).then_some(value);
                }
            };
            if let Some(indices) = &curve.indices {
                set(at(indices, 0.0) + 4.0 * at(indices, 1.0), start);
            } else if curve.stride >= 1.0 {
                for j in 0..(curve.stride as usize).min(ELEMENTS) {
                    set(j as f64, start + j as f64);
                }
            }
        }
    }
    keys.sort_by(|a, b| a.time.total_cmp(&b.time));

    let mut default = *default;
    default.transpose();
    for (element, value) in default.elements.into_iter().enumerate() {
        fill(&mut keys, element, value);
    }

    let (mut positions, mut quaternions, mut scales) = (Vec::new(), Vec::new(), Vec::new());
    for key in &keys {
        let mut matrix = Matrix4::identity();
        matrix.from_array(&key.elements.map(|v| v.unwrap_or(f64::NAN)), 0);
        matrix.transpose();
        let mut q = Quaternion::default();
        let (mut p, mut s) = (Vector3::default(), Vector3::default());
        matrix.decompose(&mut p, &mut q, &mut s);
        positions.extend(p.to_array());
        quaternions.extend([q.x, q.y, q.z, q.w]);
        scales.extend(s.to_array());
    }
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let times: Vec<_> = keys.iter().map(|key| key.time).collect();
    let times = round(&times);
    let name = |property: &str| format!("{target}.{property}");
    let position = round(&positions);
    let quaternion = round(&quaternions);
    Ok(vec![
        KeyframeTrack::vector(&name("position"), times.clone(), position, None)?,
        KeyframeTrack::quaternion(&name("quaternion"), times.clone(), quaternion, None)?,
        KeyframeTrack::vector(&name("scale"), times, round(&scales), None)?,
    ])
}

/// `transformAnimationData()`: gives the keys that lack an element one, on the
/// line between the keys around it.
fn fill(keys: &mut [MatrixKey], element: usize, default: f64) {
    if keys.iter().all(|key| key.elements[element].is_none()) {
        for key in keys {
            key.elements[element] = Some(default);
        }
        return;
    }
    for i in 0..keys.len() {
        if keys[i].elements[element].is_some() {
            continue;
        }
        let value = |key: &MatrixKey| Some((key.time, key.elements[element]?));
        let previous = i.checked_sub(1).and_then(|i| value(&keys[i]));
        let next = keys[i..].iter().find_map(value);
        let time = keys[i].time;
        keys[i].elements[element] = match (previous, next) {
            (Some((t0, v0)), Some((t1, _))) if t1 - t0 == 0.0 => Some(v0),
            (Some((t0, v0)), Some((t1, v1))) => Some((time - t0) * (v1 - v0) / (t1 - t0) + v0),
            (Some((_, v)), None) | (None, Some((_, v))) => Some(v),
            (None, None) => unreachable!("some key has one"),
        };
    }
}
