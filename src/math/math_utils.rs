//! Port of `three.js/src/math/MathUtils.js`.
//!
//! Every function is the JS body transliterated, in the same order of
//! operations, on `f64` — JavaScript's only number type. The random-number
//! helpers draw from one `Math.random()` seam, which
//! [`testing::pin_random`](crate::testing::pin_random) replaces with the
//! grader's deterministic generator.

use std::cell::Cell;

use crate::core::ArrayKind;
use crate::math::Quaternion;
use crate::utils::random::random;

/// `MathUtils.DEG2RAD`.
pub const DEG2RAD: f64 = std::f64::consts::PI / 180.0;
/// `MathUtils.RAD2DEG`.
pub const RAD2DEG: f64 = 180.0 / std::f64::consts::PI;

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

/// `MathUtils.generateUUID()` — an RFC 4122 version 4 UUID in lower case.
/// Not for cryptography: it is as random as `Math.random()`.
pub fn generate_uuid() -> String {
    // `Math.random() * 0xffffffff | 0`: the same 32 bits, unsigned.
    let draw = || ((random() * f64::from(u32::MAX)) as u32).to_le_bytes();
    let (d0, d1, d2, d3) = (draw(), draw(), draw(), draw());
    // Byte 6 carries the version (4), byte 8 the RFC 4122 variant (0b10).
    let version = d1[2] & 0x0f | 0x40;
    let variant = d2[0] & 0x3f | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        d0[0], d0[1], d0[2], d0[3],
        d1[0], d1[1],
        version, d1[3],
        variant, d2[1],
        d2[2], d2[3], d3[0], d3[1], d3[2], d3[3],
    )
}

/// `MathUtils.randInt()` — an integer in `[ low, high ]`.
pub fn rand_int(low: f64, high: f64) -> f64 {
    low + (random() * (high - low + 1.0)).floor()
}

/// `MathUtils.randFloat()` — a float in `[ low, high )`.
pub fn rand_float(low: f64, high: f64) -> f64 {
    low + random() * (high - low)
}

/// `MathUtils.randFloatSpread()` — a float in `( -range / 2, range / 2 ]`.
pub fn rand_float_spread(range: f64) -> f64 {
    range * (0.5 - random())
}

/// `MathUtils.seededRandom()` — the next Mulberry32 value in `[ 0, 1 )`.
/// `Some( seed )` restarts the sequence; `None` continues it. The sequence is
/// per thread, as three's module-level `_seed` is per page.
pub fn seeded_random(seed: Option<f64>) -> f64 {
    /// three's initial `_seed`.
    const INITIAL_SEED: f64 = 1234567.0;
    /// Mulberry32's increment.
    const INCREMENT: f64 = 0x6D2B79F5_u32 as f64;
    /// `2^32`, which scales a `u32` into `[ 0, 1 )`.
    const TWO_POW_32: f64 = 4294967296.0;

    thread_local! {
        static SEED: Cell<f64> = const { Cell::new(INITIAL_SEED) };
    }

    // three's seed is a plain number that never wraps.
    let state = seed.unwrap_or_else(|| SEED.get()) + INCREMENT;
    SEED.set(state);

    // `ToUint32`, which JS' bitwise operators apply.
    let mut t = if state.is_finite() {
        state.trunc().rem_euclid(TWO_POW_32) as u32
    } else {
        0
    };
    t = (t ^ t >> 15).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(t | 61));
    f64::from(t ^ t >> 14) / TWO_POW_32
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
    2.0f64.powf((value.ln() / std::f64::consts::LN_2).ceil())
}

/// `MathUtils.floorPowerOfTwo()`.
pub fn floor_power_of_two(value: f64) -> f64 {
    2.0f64.powf((value.ln() / std::f64::consts::LN_2).floor())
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

/// Total order on `f64` for [`slice::sort_by`]: non-`NaN` values keep their
/// numeric order with `-0.0` equal to `+0.0`, and every `NaN` ties after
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
    use std::cmp::Ordering;

    use super::cmp_f64;

    #[test]
    fn cmp_f64_is_a_total_order_with_signed_zeros_equal_and_nan_last() {
        // Negative and positive quiet NaNs with distinct payloads must all tie.
        const POS_QNAN_PAYLOAD: u64 = 0x7ff8_0000_0000_0042;
        const NEG_QNAN_PAYLOAD: u64 = 0xfff8_0000_0000_0001;
        let samples = [
            f64::NEG_INFINITY,
            -100.0,
            -1.0,
            -f64::MIN_POSITIVE,
            -0.0,
            0.0,
            f64::MIN_POSITIVE,
            1.0,
            100.0,
            f64::INFINITY,
            f64::NAN,
            -f64::NAN,
            f64::from_bits(POS_QNAN_PAYLOAD),
            f64::from_bits(NEG_QNAN_PAYLOAD),
        ];

        // Reflexivity, antisymmetry, and transitivity across every triple.
        for &a in &samples {
            assert_eq!(cmp_f64(a, a), Ordering::Equal);
            for &b in &samples {
                assert_eq!(cmp_f64(a, b), cmp_f64(b, a).reverse());
                for &c in &samples {
                    if cmp_f64(a, b) != Ordering::Greater && cmp_f64(b, c) != Ordering::Greater {
                        assert_ne!(cmp_f64(a, c), Ordering::Greater);
                    }
                }
            }
        }

        assert_eq!(cmp_f64(-0.0, 0.0), Ordering::Equal);
        assert_eq!(cmp_f64(0.0, -0.0), Ordering::Equal);
        assert_eq!(cmp_f64(f64::INFINITY, f64::NAN), Ordering::Less);
        assert_eq!(cmp_f64(f64::NAN, -f64::NAN), Ordering::Equal);
        assert_eq!(
            cmp_f64(
                f64::from_bits(POS_QNAN_PAYLOAD),
                f64::from_bits(NEG_QNAN_PAYLOAD),
            ),
            Ordering::Equal
        );
    }
}
