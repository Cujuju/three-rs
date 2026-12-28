//! Port of `three.js/test/unit/src/math/MathUtils.tests.js`, and the helpers
//! it leaves out against values three itself printed
//! (`tools/math_core_reference.mjs`).

use serde_json::Value;
use three_rs::core::ArrayKind;
use three_rs::math::math_utils as m;
use three_rs::math::Quaternion;
use three_rs::testing::{pin_random, pin_random_draws, DeterministicRandom};

/// The `math_utils` section of the reference tool's output.
fn fixture() -> Value {
    let text = include_str!("fixtures/math_core/three_r187dev.json");
    let mut value: Value = serde_json::from_str(text).expect("the fixture is JSON");
    assert_eq!(value["revision"], "187dev");
    value["math_utils"].take()
}

fn numbers(value: &Value) -> Vec<f64> {
    let values = value.as_array().expect("an array");
    values.iter().map(|v| v.as_f64().unwrap()).collect()
}

#[track_caller]
fn assert_close(actual: &[f64], expected: &Value, what: &str) {
    let expected = numbers(expected);
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (a, e) in actual.iter().zip(&expected) {
        let tolerance = 1e-12 * e.abs().max(1.0);
        assert!(
            (a - e).abs() <= tolerance,
            "{what}: {actual:?} != {expected:?}"
        );
    }
}

#[test]
fn clamp() {
    assert_eq!(m::clamp(0.5, 0.0, 1.0), 0.5, "Value already within limits");
    assert_eq!(m::clamp(0.0, 0.0, 1.0), 0.0, "Value equal to one limit");
    assert_eq!(m::clamp(-0.1, 0.0, 1.0), 0.0, "Value too low");
    assert_eq!(m::clamp(1.1, 0.0, 1.0), 1.0, "Value too high");
}

#[test]
fn euclidean_modulo() {
    assert!(
        m::euclidean_modulo(6.0, 0.0).is_nan(),
        "Division by zero returns NaN"
    );
    assert_eq!(m::euclidean_modulo(6.0, 1.0), 0.0);
    assert_eq!(m::euclidean_modulo(6.0, 2.0), 0.0);
    assert_eq!(m::euclidean_modulo(6.0, 5.0), 1.0);
    assert_eq!(m::euclidean_modulo(6.0, 6.0), 0.0);
    assert_eq!(m::euclidean_modulo(6.0, 7.0), 6.0);
}

#[test]
fn map_linear() {
    assert_eq!(m::map_linear(0.5, 0.0, 1.0, 0.0, 10.0), 5.0);
    assert_eq!(m::map_linear(0.0, 0.0, 1.0, 0.0, 10.0), 0.0);
    assert_eq!(m::map_linear(1.0, 0.0, 1.0, 0.0, 10.0), 10.0);
}

#[test]
fn inverse_lerp() {
    assert_eq!(m::inverse_lerp(1.0, 2.0, 1.5), 0.5);
    assert_eq!(m::inverse_lerp(1.0, 2.0, 2.0), 1.0);
    assert_eq!(m::inverse_lerp(1.0, 2.0, 1.0), 0.0);
    assert_eq!(
        m::inverse_lerp(1.0, 1.0, 1.0),
        0.0,
        "0% Percentage, no NaN value"
    );
}

#[test]
fn lerp() {
    assert_eq!(m::lerp(1.0, 2.0, 0.0), 1.0);
    assert_eq!(m::lerp(1.0, 2.0, 1.0), 2.0);
    assert_eq!(m::lerp(1.0, 2.0, 0.4), 1.4);
}

#[test]
fn damp() {
    assert_eq!(m::damp(1.0, 2.0, 0.0, 0.016), 1.0);
    assert_eq!(m::damp(1.0, 2.0, 10.0, 0.016), 1.1478562110337887);
}

#[test]
fn pingpong() {
    assert_eq!(m::pingpong(2.5, 1.0), 0.5, "Value at 2.5 is 0.5");
    assert_eq!(
        m::pingpong(2.5, 2.0),
        1.5,
        "Value at 2.5 with length of 2 is 1.5"
    );
    assert_eq!(m::pingpong(-1.5, 1.0), 0.5, "Value at -1.5 is 0.5");
}

#[test]
fn smoothstep() {
    assert_eq!(m::smoothstep(-1.0, 0.0, 2.0), 0.0);
    assert_eq!(m::smoothstep(0.0, 0.0, 2.0), 0.0);
    assert_eq!(m::smoothstep(0.5, 0.0, 2.0), 0.15625);
    assert_eq!(m::smoothstep(1.0, 0.0, 2.0), 0.5);
    assert_eq!(m::smoothstep(1.5, 0.0, 2.0), 0.84375);
    assert_eq!(m::smoothstep(2.0, 0.0, 2.0), 1.0);
    assert_eq!(m::smoothstep(3.0, 0.0, 2.0), 1.0);
}

#[test]
fn smootherstep() {
    assert_eq!(m::smootherstep(-1.0, 0.0, 2.0), 0.0);
    assert_eq!(m::smootherstep(0.0, 0.0, 2.0), 0.0);
    assert_eq!(m::smootherstep(0.5, 0.0, 2.0), 0.103515625);
    assert_eq!(m::smootherstep(1.0, 0.0, 2.0), 0.5);
    assert_eq!(m::smootherstep(1.5, 0.0, 2.0), 0.896484375);
    assert_eq!(m::smootherstep(2.0, 0.0, 2.0), 1.0);
    assert_eq!(m::smootherstep(3.0, 0.0, 2.0), 1.0);
}

#[test]
fn deg_to_rad() {
    assert_eq!(m::deg_to_rad(0.0), 0.0);
    assert_eq!(m::deg_to_rad(90.0), std::f64::consts::PI / 2.0);
    assert_eq!(m::deg_to_rad(180.0), std::f64::consts::PI);
    assert_eq!(m::deg_to_rad(360.0), std::f64::consts::PI * 2.0);
}

#[test]
fn rad_to_deg() {
    assert_eq!(m::rad_to_deg(0.0), 0.0);
    assert_eq!(m::rad_to_deg(std::f64::consts::PI / 2.0), 90.0);
    assert_eq!(m::rad_to_deg(std::f64::consts::PI), 180.0);
    assert_eq!(m::rad_to_deg(std::f64::consts::PI * 2.0), 360.0);
}

#[test]
fn is_power_of_two() {
    assert!(!m::is_power_of_two(0));
    assert!(m::is_power_of_two(1));
    assert!(m::is_power_of_two(2));
    assert!(!m::is_power_of_two(3));
    assert!(m::is_power_of_two(4));
}

#[test]
fn ceil_power_of_two() {
    assert_eq!(m::ceil_power_of_two(1.0), 1.0);
    assert_eq!(m::ceil_power_of_two(3.0), 4.0);
    assert_eq!(m::ceil_power_of_two(4.0), 4.0);
}

#[test]
fn floor_power_of_two() {
    assert_eq!(m::floor_power_of_two(1.0), 1.0);
    assert_eq!(m::floor_power_of_two(3.0), 2.0);
    assert_eq!(m::floor_power_of_two(4.0), 4.0);
}

#[test]
fn clamp_keeps_the_javascript_zero_sign() {
    assert_eq!(m::clamp(-0.0, 0.0, 1.0).to_bits(), 0.0f64.to_bits());
    assert_eq!(m::clamp(0.0, -1.0, -0.0).to_bits(), (-0.0f64).to_bits());
    assert!(m::clamp(f64::NAN, 0.0, 1.0).is_nan());
}

#[test]
fn negative_powers_are_not_texture_sizes() {
    assert!(!m::is_power_of_two(i32::MIN));
    assert!(!m::is_power_of_two(-1));
    assert!(m::is_power_of_two(1 << 30));
}

#[test]
fn powers_of_two_use_the_full_number_domain() {
    for exponent in 0..=1023 {
        let power = 2.0f64.powi(exponent);
        assert!(m::is_power_of_two_number(power));
        assert!(!m::is_power_of_two_number(power.next_up()));
        assert!(!m::is_power_of_two_number(power.next_down()));
    }
    for value in [
        0.0,
        -0.0,
        -1.0,
        0.5,
        1.5,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        assert!(!m::is_power_of_two_number(value));
    }
}

#[test]
fn generate_uuid() {
    let uuid = m::generate_uuid();
    let groups: Vec<&str> = uuid.split('-').collect();
    let lengths: Vec<usize> = groups.iter().map(|g| g.len()).collect();
    assert_eq!(lengths, [8, 4, 4, 4, 12], "{uuid}");
    assert!(groups.concat().bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(groups[2].starts_with('4'), "{uuid} is not version 4");
    assert_ne!(uuid, m::generate_uuid());
}

#[test]
fn rand_int() {
    for _ in 0..1000 {
        let value = m::rand_int(1.0, 3.0);
        assert!([1.0, 2.0, 3.0].contains(&value), "{value}");
    }
}

#[test]
fn rand_float() {
    for _ in 0..1000 {
        assert!((1.0..3.0).contains(&m::rand_float(1.0, 3.0)));
    }
}

#[test]
fn rand_float_spread() {
    for _ in 0..1000 {
        let value = m::rand_float_spread(3.0);
        assert!(value > -1.5 && value <= 1.5, "{value}");
    }
}

/// The unpinned generator fills `[ 0, 1 )` rather than a corner of it.
#[test]
fn unpinned_random_is_spread_out() {
    const BINS: usize = 8;
    const DRAWS: usize = 8000;
    let mut counts = [0; BINS];
    for _ in 0..DRAWS {
        counts[(m::rand_float(0.0, 1.0) * BINS as f64) as usize] += 1;
    }
    // 1000 expected a bin with a standard deviation near 30.
    assert!(counts.iter().all(|c| (700..1300).contains(c)), "{counts:?}");
}

/// Check the injected sequence independently of the helpers. Native sin and
/// JavaScript Math.sin can round differently before scaling by 10000.
#[test]
fn injected_random_follows_the_harness_sequence() {
    let mut random = DeterministicRandom::new();
    let mut seed = std::f64::consts::FRAC_PI_4;
    for _ in fixture()["random_draws"].as_array().unwrap() {
        let x = seed.sin() * 10000.0;
        assert_eq!(random.next(), x - x.floor(), "seed {seed}");
        seed += 1.0;
    }
}

#[test]
#[should_panic(expected = "pinned random draws exhausted")]
fn replay_never_falls_back_to_native_random() {
    pin_random_draws(vec![0.25]);
    assert_eq!(m::rand_float(0.0, 1.0), 0.25);
    m::rand_float(0.0, 1.0);
}

#[test]
fn random_helpers_match_three_under_the_injected_random() {
    let fixture = fixture();
    let draws: Vec<f64> = fixture["random_draws"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().parse().unwrap())
        .collect();

    pin_random(Some(DeterministicRandom::new()));
    let actual: Vec<_> = draws.iter().map(|_| m::rand_int(-2.0, 6.0)).collect();
    assert_eq!(actual, numbers(&fixture["rand_int"]));

    // Replay the exact inputs three used, independent of native sin rounding.
    pin_random_draws(draws.clone());
    let actual: Vec<_> = draws.iter().map(|_| m::rand_float(-2.0, 6.0)).collect();
    assert_close(&actual, &fixture["rand_float"], "randFloat");
    pin_random_draws(draws.clone());
    let actual: Vec<_> = draws.iter().map(|_| m::rand_float_spread(3.0)).collect();
    assert_close(&actual, &fixture["rand_float_spread"], "randFloatSpread");

    pin_random(Some(DeterministicRandom::new()));
    for expected in fixture["uuid"].as_array().unwrap() {
        assert_eq!(m::generate_uuid(), expected.as_str().unwrap());
    }
    pin_random(None);
}

#[test]
fn seeded_random_matches_three() {
    let fixture = fixture();
    const MULBERRY_RANGE: f64 = 4294967296.0;
    let expected = |values: &Value| {
        numbers(values)
            .into_iter()
            .map(|n| n / MULBERRY_RANGE)
            .collect::<Vec<_>>()
    };
    // The initial seed is per thread, and each test has its own.
    let unseeded: Vec<f64> = (0..4).map(|_| m::seeded_random(None)).collect();
    assert_eq!(unseeded, expected(&fixture["seeded_random_unseeded"]));

    for case in fixture["seeded_random"].as_array().unwrap() {
        let seed = case["seed"].as_f64().unwrap();
        let mut actual = vec![m::seeded_random(Some(seed))];
        actual.extend((0..4).map(|_| m::seeded_random(None)));
        assert_eq!(actual, expected(&case["values"]), "seed {seed}");
    }
}

#[test]
fn set_quaternion_from_proper_euler_matches_three() {
    use m::ProperEulerOrder::*;
    let fixture = fixture();
    let cases = fixture["proper_euler"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    for case in cases {
        let order = match case["order"].as_str().unwrap() {
            "XYX" => Xyx,
            "YZY" => Yzy,
            "ZXZ" => Zxz,
            "XZX" => Xzx,
            "YXY" => Yxy,
            "ZYZ" => Zyz,
            other => panic!("order {other}"),
        };
        let angles = numbers(&case["angles"]);
        let mut q = Quaternion::default();
        m::set_quaternion_from_proper_euler(&mut q, angles[0], angles[1], angles[2], order);
        assert_close(
            &[q.x, q.y, q.z, q.w],
            &case["quaternion"],
            &format!("{order:?}"),
        );
    }
}

#[test]
fn signed_denormalization_preserves_nan() {
    for kind in [ArrayKind::I8, ArrayKind::I16, ArrayKind::I32] {
        assert!(m::denormalize(f64::NAN, kind).is_nan());
    }
}

#[test]
fn normalize_and_denormalize_match_three() {
    let fixture = fixture();
    let cases = fixture["normalize"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        let array = match case["array"].as_str().unwrap() {
            "F32" => ArrayKind::F32,
            "U32" => ArrayKind::U32,
            "U16" => ArrayKind::U16,
            "U8" => ArrayKind::U8,
            "I32" => ArrayKind::I32,
            "I16" => ArrayKind::I16,
            "I8" => ArrayKind::I8,
            other => panic!("array {other}"),
        };
        let normalized: Vec<f64> = numbers(&case["values"])
            .into_iter()
            .map(|v| m::normalize(v, array))
            .collect();
        assert_eq!(normalized, numbers(&case["normalized"]), "{array:?}");
        let denormalized: Vec<f64> = normalized
            .into_iter()
            .map(|v| m::denormalize(v, array))
            .collect();
        assert_close(&denormalized, &case["denormalized"], &format!("{array:?}"));
    }
}
