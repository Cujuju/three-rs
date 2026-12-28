//! The scene and interchange format loaders against three.js' own.
//!
//! No GPU: `parse()` is CPU work. `tests/exchange/<format>.json` is written by
//! `tests/exchange/gen.mjs`, which runs three's loader under node over vendor
//! assets and over synthetic inputs that exercise its quirks, and records what
//! it returns. Assets are read from the vendor tree rather than copied in.
//!
//! Regenerate with `node tests/exchange/gen.mjs` after a vendor bump.

mod collada;
mod describe;
mod fbx;
mod formats;
mod materials;
mod nodes;
mod packages;
mod svg;

use serde_json::Value;
use three_rs::testing::three_js_dir;
use three_rs::Error;

/// Relative slack for the numbers recorded as such, which pass through `sin()`
/// and `cos()`: engines and libm disagree in the last place. Arrays are
/// compared bit for bit.
const TOLERANCE: f64 = 1e-12;
/// Slack for the `samples` read back from a canvas, in 8-bit steps: it may
/// round either way.
const CANVAS_TOLERANCE: f64 = 2.0;

fn compare(path: &str, got: &Value, want: &Value) {
    let absolute = if path.contains(".samples[") {
        CANVAS_TOLERANCE
    } else {
        0.0
    };
    match (got, want) {
        (Value::Object(got), Value::Object(want)) => {
            for (key, want) in want {
                let got = got.get(key).unwrap_or(&Value::Null);
                compare(&format!("{path}.{key}"), got, want);
            }
            let extra: Vec<_> = got.keys().filter(|key| !want.contains_key(*key)).collect();
            assert!(extra.is_empty(), "{path}: three has no {extra:?}");
        }
        (Value::Array(got), Value::Array(want)) => {
            assert_eq!(got.len(), want.len(), "{path}: length");
            for (i, (got, want)) in got.iter().zip(want).enumerate() {
                compare(&format!("{path}[{i}]"), got, want);
            }
        }
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            let slack = (TOLERANCE * a.abs().max(b.abs()).max(1.0)).max(absolute);
            assert!((a - b).abs() <= slack, "{path}: {a}, three has {b}");
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn hex(text: &str) -> Vec<u8> {
    let nibble = |b: u8| char::from(b).to_digit(16).unwrap() as u8;
    let pairs = text.as_bytes().as_chunks::<2>().0.iter();
    pairs.map(|&[a, b]| nibble(a) << 4 | nibble(b)).collect()
}

/// Runs `parse( bytes, options, is_asset )` over every case of a format's
/// oracle.
fn check(format: &str, parse: impl Fn(&[u8], &Value, bool) -> Result<Value, Error>) {
    let path = format!(
        "{}/tests/exchange/{format}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let oracle = std::fs::read_to_string(path).expect("the oracle is in the tree");
    let oracle: Value = serde_json::from_str(&oracle).expect("the oracle is JSON");

    for (name, case) in oracle.as_object().unwrap() {
        let name = format!("{format}/{name}");
        let bytes = if let Some(asset) = case["asset"].as_str() {
            std::fs::read(three_js_dir().join("examples").join(asset)).unwrap()
        } else if let Some(text) = case["hex"].as_str() {
            hex(text)
        } else {
            case["text"].as_str().unwrap().as_bytes().to_vec()
        };
        let got = parse(&bytes, &case["options"], case["asset"].is_string());
        if case["rejected"] == true {
            assert!(got.is_err(), "{name}: three rejects it");
        } else {
            let got = got.unwrap_or_else(|e| panic!("{name}: {e}"));
            compare(&name, &got, &case["want"]);
        }
    }
}

/// The text of a case that is not binary.
fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}
