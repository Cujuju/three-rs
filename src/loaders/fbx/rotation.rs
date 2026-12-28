//! `generateRotationTrack()`: Euler angle curves as quaternions.

use std::borrow::Cow;

use super::animation::Curve;
use super::transform::{euler, DEFAULT_ORDER};
use super::tree::error;
use crate::error::Error;
use crate::math::math_utils::deg_to_rad;
use crate::math::{Euler, EulerOrder, Quaternion};

/// Past this many degrees a quaternion takes the other way round, so longer
/// turns are cut up.
const LARGEST_TURN: f64 = 180.0;
/// More half turns between two keys than this is a damaged file, not a motion.
const MAX_SUBDIVISIONS: f64 = 65_536.0;

pub(super) struct RotationTrack {
    pub pre_rotation: Option<[f64; 3]>,
    pub post_rotation: Option<[f64; 3]>,
    pub euler_order: Option<EulerOrder>,
    /// The angles of the axes without a curve.
    pub initial: [f64; 3],
}

fn quaternion_of(euler: &Euler) -> Quaternion {
    let mut quaternion = Quaternion::default();
    quaternion.set_from_euler(euler);
    quaternion
}

/// Turns `quaternion` to the hemisphere of `last`.
fn unroll(quaternion: &mut Quaternion, last: &Quaternion) {
    if last.dot(quaternion) < 0.0 {
        let q = *quaternion;
        quaternion.set(-q.x, -q.y, -q.z, -q.w);
    }
}

/// The times and quaternions of a rotation's curves.
pub(super) fn track(
    track: &RotationTrack,
    axes: &[Option<Curve>; 3],
    merged_times: Vec<f64>,
) -> Result<(Vec<f64>, Vec<f64>), Error> {
    let [x, y, z] =
        [0, 1, 2].map(|axis| synchronize(axes[axis].as_ref(), &merged_times, track.initial[axis]));
    let times = x.times;
    // `Euler.DEFAULT_ORDER`, which is not FBX's.
    let order = track.euler_order.unwrap_or_default();
    let (times, angles) = interpolate(&times, [&x.values, &y.values, &z.values], order)?;

    let offset = |degrees: Option<[f64; 3]>| {
        degrees.map(|degrees| quaternion_of(&euler(degrees, DEFAULT_ORDER)))
    };
    let pre_rotation = offset(track.pre_rotation);
    let mut post_rotation = offset(track.post_rotation);
    if let Some(post_rotation) = &mut post_rotation {
        post_rotation.invert();
    }
    let mut last: Option<Quaternion> = None;
    let mut values = Vec::with_capacity(angles.len() * 4);
    for [x, y, z] in angles {
        let mut quaternion = quaternion_of(&Euler::new_with_order(x, y, z, order));
        if let Some(pre_rotation) = &pre_rotation {
            quaternion.premultiply(pre_rotation);
        }
        if let Some(post_rotation) = &post_rotation {
            quaternion.multiply(post_rotation);
        }
        if let Some(last) = &last {
            unroll(&mut quaternion, last);
        }
        values.extend(quaternion.to_array());
        last = Some(quaternion);
    }
    Ok((times, values))
}

struct Synchronized<'a> {
    times: Cow<'a, [f64]>,
    values: Cow<'a, [f64]>,
}

/// `synchronizeCurve( curve, targetTimes, initialValue )`.
fn synchronize<'a>(curve: Option<&'a Curve>, times: &'a [f64], initial: f64) -> Synchronized<'a> {
    let values: Cow<[f64]> = match curve {
        None => vec![initial; times.len()].into(),
        // As many keys are taken to be the same keys.
        Some(curve) if curve.times.len() == times.len() => {
            return Synchronized {
                times: (&curve.times).into(),
                values: (&curve.values).into(),
            };
        }
        Some(curve) => times.iter().map(|&t| sample(curve, t, initial)).collect(),
    };
    Synchronized {
        times: times.into(),
        values,
    }
}

/// `sampleCurveValue( curve, time, initialValue )`.
fn sample(curve: &Curve, time: f64, initial: f64) -> f64 {
    let Curve { times, values } = curve;
    let value = |i: usize| values.get(i).copied().unwrap_or(f64::NAN);
    let (Some(&first), Some(&last)) = (times.first(), times.last()) else {
        return initial;
    };
    if time <= first {
        return value(0);
    }
    if time >= last {
        return values.last().copied().unwrap_or(f64::NAN);
    }
    // Keys are in order; the first interval that ends at or after `time`.
    let next = times.partition_point(|&key| key < time);
    if next == 0 || next == times.len() {
        return initial;
    }
    let (from, to) = (times[next - 1], times[next]);
    let alpha = (time - from) / (to - from);
    value(next - 1) * (1.0 - alpha) + value(next) * alpha
}

/// `interpolateRotations( curvex, curvey, curvez, eulerOrder )`: angles in
/// radians, with keys added where one turns too far.
fn interpolate(
    times: &[f64],
    axes: [&[f64]; 3],
    order: EulerOrder,
) -> Result<(Vec<f64>, Vec<[f64; 3]>), Error> {
    let at = |values: &[f64], i: usize| values.get(i).copied().unwrap_or(f64::NAN);
    let degrees = |i: usize| axes.map(|axis| at(axis, i));
    let mut new_times = vec![at(times, 0)];
    let mut angles = vec![degrees(0).map(deg_to_rad)];
    for i in 1..axes[0].len() {
        let (from, to) = (degrees(i - 1), degrees(i));
        if from.iter().chain(&to).any(|angle| angle.is_nan()) {
            continue;
        }
        let spans = [0, 1, 2].map(|axis| (to[axis] - from[axis]).abs());
        let largest = spans.into_iter().fold(0.0, f64::max);
        if largest < LARGEST_TURN {
            new_times.push(at(times, i));
            angles.push(to.map(deg_to_rad));
            continue;
        }
        let count = largest / LARGEST_TURN;
        if count > MAX_SUBDIVISIONS {
            return Err(error("A rotation turns too far between two keys"));
        }
        let start = quaternion_of(&euler(from, order));
        let mut end = quaternion_of(&euler(to, order));
        unroll(&mut end, &start);
        let start_time = at(times, i - 1);
        let duration = at(times, i) - start_time;
        let mut t = 0.0;
        while t < 1.0 {
            let mut between = start;
            between.slerp(&end, t);
            new_times.push(start_time + t * duration);
            let mut angle = Euler::default();
            angle.set_from_quaternion(&between, order);
            angles.push([angle.x, angle.y, angle.z]);
            t += 1.0 / count;
        }
    }
    Ok((new_times, angles))
}
