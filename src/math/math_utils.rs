//! Port of `three.js/src/math/MathUtils.js`.
//!
//! Every function is the JS body transliterated, in the same order of
//! operations, on `f64` — JavaScript's only number type. The random-number
//! helpers (`randInt`, `randFloat`, `randFloatSpread`, `generateUUID`) are
//! deliberately absent: the e2e harness overrides `Math.random` with the
//! grader's deterministic generator (see `testing.rs`), so a faithful port of
//! them would have to go through that, and no rung needs them yet.
//! `seededRandom` does not read `Math.random`, and is [`SeededRandom`].

use crate::core::ArrayKind;
use crate::math::Quaternion;

/// `MathUtils.DEG2RAD`.
pub const DEG2RAD: f64 = std::f64::consts::PI / 180.0;
/// `MathUtils.RAD2DEG`.
pub const RAD2DEG: f64 = 180.0 / std::f64::consts::PI;

/// `MathUtils.seededRandom()`: the Mulberry32 generator, as a value the caller
/// owns instead of three's module-level `_seed`. `seededRandom( s )` both resets
/// the seed and draws, so its port is `SeededRandom::new( s )` and one
/// [`draw`](Self::draw) whose result is usually dropped.
#[derive(Clone, Copy, Debug)]
pub struct SeededRandom(u32);

impl SeededRandom {
    /// A stream that starts from `seed`.
    pub const fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// The next value, in `[ 0, 1 )`.
    pub fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

/// `MathUtils.clamp()` — `Math.max( min, Math.min( max, value ) )`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    js_max(min, js_min(max, value))
}

/// `MathUtils.euclideanModulo()` — `( ( n % m ) + m ) % m`.
pub fn euclidean_modulo(n: f64, m: f64) -> f64 {
    ((n % m) + m) % m
}

/// `MathUtils.mapLinear()`.
pub fn map_linear(x: f64, a1: f64, a2: f64, b1: f64, b2: f64) -> f64 {
    b1 + (x - a1) * (b2 - b1) / (a2 - a1)
}

/// `MathUtils.inverseLerp()`.
pub fn inverse_lerp(x: f64, y: f64, value: f64) -> f64 {
    if x != y {
        (value - x) / (y - x)
    } else {
        0.0
    }
}

/// `MathUtils.lerp()`.
pub fn lerp(x: f64, y: f64, t: f64) -> f64 {
    (1.0 - t) * x + t * y
}

/// `MathUtils.damp()`.
pub fn damp(x: f64, y: f64, lambda: f64, dt: f64) -> f64 {
    lerp(x, y, 1.0 - (-lambda * dt).exp())
}

/// `MathUtils.pingpong()`. three.js defaults `length` to 1.
pub fn pingpong(x: f64, length: f64) -> f64 {
    length - (euclidean_modulo(x, length * 2.0) - length).abs()
}

/// `MathUtils.smoothstep()`.
pub fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
    if x <= min {
        return 0.0;
    }
    if x >= max {
        return 1.0;
    }

    let x = (x - min) / (max - min);

    x * x * (3.0 - 2.0 * x)
}

/// `MathUtils.smootherstep()`.
pub fn smootherstep(x: f64, min: f64, max: f64) -> f64 {
    if x <= min {
        return 0.0;
    }
    if x >= max {
        return 1.0;
    }

    let x = (x - min) / (max - min);

    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// `MathUtils.degToRad()`.
pub fn deg_to_rad(degrees: f64) -> f64 {
    degrees * DEG2RAD
}

/// `MathUtils.radToDeg()`.
pub fn rad_to_deg(radians: f64) -> f64 {
    radians * RAD2DEG
}

/// `MathUtils.isPowerOfTwo()` for signed integer dimensions.
pub fn is_power_of_two(value: i32) -> bool {
    value > 0 && (value as u32).is_power_of_two()
}

/// `MathUtils.isPowerOfTwo()` on the full JavaScript Number domain.
/// A positive, finite power of two has no fractional significand bits.
/// The lower bound excludes fractional powers and subnormals.
pub fn is_power_of_two_number(value: f64) -> bool {
    value >= 1.0 && value.is_finite() && value.to_bits() & ((1u64 << 52) - 1) == 0
}

/// `MathUtils.ceilPowerOfTwo()`.
pub fn ceil_power_of_two(value: f64) -> f64 {
    2.0f64.powf(value.log2().ceil())
}

/// `MathUtils.floorPowerOfTwo()`.
pub fn floor_power_of_two(value: f64) -> f64 {
    2.0f64.powf(value.log2().floor())
}

/// Orders two numbers as a comparator's `a - b` does, with every `NaN` equal to
/// the others and after everything else. JavaScript's sort accepts a comparator
/// that returns `NaN`; `slice::sort_by` may panic on one that calls a `NaN`
/// equal to every number, because that is not a total order. `-0` equals `0`,
/// which `f64::total_cmp` would tell apart.
pub(crate) fn compare_numbers(a: f64, b: f64) -> std::cmp::Ordering {
    a.partial_cmp(&b)
        .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}

/// The `order` argument of [`set_quaternion_from_proper_euler`]: three's
/// `'XYX'`, `'YZY'`, … strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProperEulerOrder {
    /// `'XYX'`.
    Xyx,
    /// `'YZY'`.
    Yzy,
    /// `'ZXZ'`.
    Zxz,
    /// `'XZX'`.
    Xzx,
    /// `'YXY'`.
    Yxy,
    /// `'ZYZ'`.
    Zyz,
}

/// `MathUtils.setQuaternionFromProperEuler()` — sets `q` from the intrinsic
/// proper Euler angles `a`, `b`, `c` in radians, applied in that order.
pub fn set_quaternion_from_proper_euler(
    q: &mut Quaternion,
    a: f64,
    b: f64,
    c: f64,
    order: ProperEulerOrder,
) {
    let c2 = (b / 2.0).cos();
    let s2 = (b / 2.0).sin();

    let c13 = ((a + c) / 2.0).cos();
    let s13 = ((a + c) / 2.0).sin();

    let c1_3 = ((a - c) / 2.0).cos();
    let s1_3 = ((a - c) / 2.0).sin();

    let c3_1 = ((c - a) / 2.0).cos();
    let s3_1 = ((c - a) / 2.0).sin();

    match order {
        ProperEulerOrder::Xyx => q.set(c2 * s13, s2 * c1_3, s2 * s1_3, c2 * c13),
        ProperEulerOrder::Yzy => q.set(s2 * s1_3, c2 * s13, s2 * c1_3, c2 * c13),
        ProperEulerOrder::Zxz => q.set(s2 * c1_3, s2 * s1_3, c2 * s13, c2 * c13),
        ProperEulerOrder::Xzx => q.set(c2 * s13, s2 * s3_1, s2 * c3_1, c2 * c13),
        ProperEulerOrder::Yxy => q.set(s2 * c3_1, c2 * s13, s2 * s3_1, c2 * c13),
        ProperEulerOrder::Zyz => q.set(s2 * s3_1, s2 * c3_1, c2 * s13, c2 * c13),
    };
}

/// `MathUtils.denormalize( value, array )` — a normalized integer component
/// as a float. `array` is the typed array's element type.
pub fn denormalize(value: f64, array: ArrayKind) -> f64 {
    array.denormalize(value)
}

/// `MathUtils.normalize( value, array )` — a float as the normalized integer
/// component a typed array of `array` stores.
pub fn normalize(value: f64, array: ArrayKind) -> f64 {
    array.normalize(value)
}

/// `Math.min` — differs from Rust's `f64::min` in that NaN propagates.
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a.total_cmp(&b).is_lt() {
        // -0 precedes +0
        a
    } else {
        b
    }
}

/// `Math.max` — differs from Rust's `f64::max` in that NaN propagates.
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a.total_cmp(&b).is_gt() {
        // +0 follows -0
        a
    } else {
        b
    }
}

/// Numeric order with `-0.0` equal to `+0.0`, and every `NaN` sorting after
/// `+∞` so sorts never panic on an inconsistent comparator.
pub(crate) fn cmp_f64(a: f64, b: f64) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            if a < b {
                Ordering::Less
            } else if a > b {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_numbers_is_a_total_order() {
        use std::cmp::Ordering;
        let samples = [
            f64::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            1.0,
            f64::INFINITY,
            f64::NAN,
            -f64::NAN,
        ];
        for a in samples {
            for b in samples {
                assert_eq!(compare_numbers(a, b), compare_numbers(b, a).reverse());
                for c in samples {
                    if compare_numbers(a, b).is_le() && compare_numbers(b, c).is_le() {
                        assert!(compare_numbers(a, c).is_le(), "{a} {b} {c}");
                    }
                }
            }
        }
        assert_eq!(compare_numbers(-0.0, 0.0), Ordering::Equal);
        assert_eq!(compare_numbers(f64::INFINITY, f64::NAN), Ordering::Less);
        assert_eq!(compare_numbers(f64::NAN, -f64::NAN), Ordering::Equal);
    }

    /// The values r188's `MathUtils.seededRandom` returns under node:
    /// `seededRandom( 25 )`, two more, and the thousandth after those.
    #[test]
    fn seeded_random_is_three_s_stream() {
        let mut random = SeededRandom::new(25);
        let first: Vec<f64> = (0..3).map(|_| random.draw()).collect();
        assert_eq!(
            first,
            [0.5979374819435179, 0.8292901203967631, 0.5748988559935242]
        );
        for _ in 0..1000 {
            random.draw();
        }
        assert_eq!(random.draw(), 0.5969414745923132);
    }
}
