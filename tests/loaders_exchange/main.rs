//! The scene and interchange format loaders against three.js' own.
//!
//! No GPU: `parse()` is CPU work. `tests/exchange/<format>.json` is written by
//! `tests/exchange/gen.mjs`, which runs three's loader under node over vendor
//! assets and over synthetic inputs that exercise its quirks, and records what
//! it returns. Assets are read from the vendor tree rather than copied in.
//!
//! Regenerate with `node tests/exchange/gen.mjs` after a vendor bump.

mod amf;
mod animation;
mod bvh;
mod collada;
mod compressed;
mod damaged;
mod dds;
mod describe;
mod drc;
mod fbx;
mod kmz;
mod ksplat;
mod ktx;
mod material;
mod materials;
mod md2;
mod mdd;
mod nodes;
mod nrrd;
mod pcd;
mod pdb;
mod pvr;
mod splat;
mod spz;
mod svg;
mod tds;
mod tga;
mod three_mf;
mod tiff;
mod usd;
mod vox;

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
/// Slack for the `sums` of many coordinates, some of them rounded to `f32`.
const SUM_TOLERANCE: f64 = 1e-3;

fn compare(path: &str, got: &Value, want: &Value) {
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
            let slack = if path.contains(".samples[") {
                CANVAS_TOLERANCE
            } else if path.contains(".sums[") {
                SUM_TOLERANCE
            } else {
                TOLERANCE * a.abs().max(b.abs()).max(1.0)
            };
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

/// The cases of a format's oracle.
fn oracle(format: &str) -> serde_json::Map<String, Value> {
    let path = format!(
        "{}/tests/exchange/{format}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let oracle = std::fs::read_to_string(path).expect("the oracle is in the tree");
    serde_json::from_str(&oracle).expect("the oracle is a JSON object")
}

/// The bytes a case is about.
fn input(case: &Value) -> Vec<u8> {
    if let Some(asset) = case["asset"].as_str() {
        std::fs::read(three_js_dir().join("examples").join(asset)).unwrap()
    } else if let Some(file) = case["file"].as_str() {
        let files = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/exchange/files");
        std::fs::read(format!("{files}/{file}")).unwrap()
    } else if let Some(text) = case["hex"].as_str() {
        hex(text)
    } else {
        case["text"].as_str().unwrap().as_bytes().to_vec()
    }
}

/// Runs `parse( bytes, options, is_asset )` over every case of a format's
/// oracle.
fn check(format: &str, parse: impl Fn(&[u8], &Value, bool) -> Result<Value, Error>) {
    for (name, case) in &oracle(format) {
        let name = format!("{format}/{name}");
        let got = parse(&input(case), &case["options"], case["asset"].is_string());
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
