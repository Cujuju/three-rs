//! Extra precision at path joins, where a one-ulp difference can add a line or duplicate a point.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

// Low part of π after rounding to f64.
const PI_LOW: f64 = 1.2246467991473532e-16;

// Low parts of 1/(2k)! and 1/(2k+1)!. On [−π/2, π/2] terms from degree 16 have magnitude below 7e-11.
const COS_LOW: [f64; 8] = [
    0.0,
    0.0,
    2.3129646346357427e-18,
    -5.300543954373577e-20,
    2.1511947866775882e-23,
    2.3767714622250297e-23,
    -1.20734505911326e-25,
    2.0655512752830745e-28,
];
const SINC_LOW: [f64; 8] = [
    0.0,
    9.25185853854297e-18,
    1.1564823173178714e-19,
    1.7209558293420705e-22,
    -1.858393274046472e-22,
    -1.448814070935912e-24,
    1.2585294588752098e-26,
    7.03872877733453e-30,
];

// The first omitted term is bounded by (π/2)^30 / 30! < 3e-27 for both cosine and sin(x)/x.
const TERMS: usize = 15;
const fn coefficients(first_degree: usize) -> [f64; TERMS] {
    let mut result = [1.0; TERMS];
    let mut factorial = 1.0;
    let mut i = 1;
    while i < TERMS {
        let k = first_degree + 2 * i;
        factorial *= (k * (k - 1)) as f64;
        result[i] = 1.0 / factorial;
        i += 1;
    }
    result
}

fn series(angle: f64, high: &[f64; TERMS], low: &[f64; 8]) -> (f64, f64) {
    let z = -angle * angle;
    let z_error = (-angle).mul_add(angle, -z);
    let mut value = 0.0;
    for &coefficient in high[low.len()..].iter().rev() {
        value = coefficient + z * value;
    }
    // Compensated Horner evaluation. Each coefficient dominates the remaining product on this interval.
    let mut error = 0.0;
    for k in (0..low.len()).rev() {
        let product = z * value;
        let product_error = z.mul_add(value, -product) + z_error * value + z * error;
        value = high[k] + product;
        error = (high[k] - value + product) + (product_error + low[k]);
    }
    (value, error)
}

// Refine acos with one Newton step, retaining the low bits of cos(angle) - x.
pub(crate) fn arc_acos(x: f64) -> f64 {
    const COS: [f64; TERMS] = coefficients(0);
    let y = x.abs();
    if y == 1.0 || !x.is_finite() {
        return x.acos();
    }
    let angle = y.acos();
    let (value, error) = series(angle, &COS, &COS_LOW);
    let correction = ((value - y) + error) / ((1.0 - y) * (1.0 + y)).sqrt();
    if x < 0.0 {
        let reflected = PI - angle;
        reflected + (((PI - reflected) - angle) + (PI_LOW - correction))
    } else {
        angle + correction
    }
}

pub(crate) fn join_sin(angle: f64) -> f64 {
    const SINC: [f64; TERMS] = coefficients(1);
    // Within one turn, subtracting the nearest multiple of π is exact for its high part.
    let x = angle.abs();
    if x > TAU || x == 0.0 {
        return angle.sin();
    }
    let (reduced, tail, sign) = if x <= FRAC_PI_2 {
        (x, 0.0, 1.0)
    } else {
        // π - PI - PI_LOW matters when the reduced argument is within a few ulps of zero.
        const PI_REMAINDER: f64 = -2.9947698097183397e-33;
        let (half_turns, sign) = if x <= PI + FRAC_PI_2 {
            (1.0, -1.0)
        } else {
            (2.0, 1.0)
        };
        let high = x - half_turns * PI;
        let low = -half_turns * PI_LOW;
        let reduced = high + low;
        let tail = ((high - reduced) + low) - half_turns * PI_REMAINDER;
        (reduced, tail, sign)
    };
    let (value, error) = series(reduced, &SINC, &SINC_LOW);
    let correction = reduced * error + tail * reduced.cos();
    angle.signum() * sign * reduced.mul_add(value, correction)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_just_past_half_turn() {
        assert_eq!(join_sin(PI.next_up()), -3.216245299353273e-16);
    }
}
