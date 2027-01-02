//! Runs the `tools/addons_*_reference.mjs` oracles against the vendored
//! three.js and compares their JSON with the port's.
//! `tools/addons_reference_lib.mjs` is the JavaScript counterpart.

use std::path::Path;
use std::process::Command;

use serde_json::{json, Map, Value};
use three_rs::core::{BufferAttribute, BufferGeometry, Index};
use three_rs::math::Vector3;

/// Far below one `f32` step, so `Float32Array`s compare exactly. Leaves room
/// for JSON parsing and for `sin`, `cos` and `acos` of another libm.
const TOLERANCE: f64 = 1e-12;

/// The oracle's output. Without Node or the pinned checkout there is no gate,
/// so either missing is a failure.
pub fn run(script: &str) -> Value {
    let three = three_rs::testing::three_js_dir();
    assert!(
        three.join("build/three.module.js").is_file(),
        "missing three.js at {} (set THREE_JS_DIR)",
        three.display()
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tools")
        .join(script);
    let output = Command::new("node")
        .arg(path)
        .arg(three)
        .output()
        .unwrap_or_else(|err| panic!("{script} needs node on PATH: {err}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{script}: {stderr}");
    serde_json::from_slice(&output.stdout).expect("the oracle prints JSON")
}

/// Asserts that two JSON values have the same shape and numbers.
#[track_caller]
pub fn assert_same(actual: &Value, expected: &Value, what: &str) {
    assert_near(actual, expected, TOLERANCE, what);
}

/// [`assert_same`] with a tolerance, relative above 1 and absolute below.
#[track_caller]
pub fn assert_near(actual: &Value, expected: &Value, tolerance: f64, what: &str) {
    if let Some(difference) = difference(actual, expected, tolerance) {
        panic!("{what}{difference}");
    }
}

fn difference(actual: &Value, expected: &Value, tolerance: f64) -> Option<String> {
    match (actual, expected) {
        (Value::Number(a), Value::Number(e)) => {
            let (a, e) = (a.as_f64()?, e.as_f64()?);
            let allowed = tolerance * e.abs().max(1.0);
            ((a - e).abs() > allowed).then(|| format!(": {a}, three.js has {e}"))
        }
        (Value::Array(a), Value::Array(e)) => {
            if a.len() != e.len() {
                return Some(format!(": length {}, three.js has {}", a.len(), e.len()));
            }
            a.iter().zip(e).enumerate().find_map(|(i, (a, e))| {
                difference(a, e, tolerance).map(|rest| format!("[{i}]{rest}"))
            })
        }
        (Value::Object(a), Value::Object(e)) => {
            if let Some(key) = a.keys().find(|key| !e.contains_key(*key)) {
                return Some(format!(".{key}: three.js has none"));
            }
            e.iter().find_map(|(key, e)| {
                difference(a.get(key).unwrap_or(&Value::Null), e, tolerance)
                    .map(|rest| format!(".{key}{rest}"))
            })
        }
        _ => (actual != expected).then(|| format!(": {actual}, three.js has {expected}")),
    }
}

/// `Vector3.toArray()`.
pub fn vector(v: &Vector3) -> Value {
    json!(v.to_array())
}

/// `null`, or `f` of the value.
pub fn optional<T>(value: Option<T>, f: impl FnOnce(T) -> Value) -> Value {
    value.map_or(Value::Null, f)
}

/// An attribute's array and layout.
pub fn attribute(attribute: &BufferAttribute) -> Value {
    let data = attribute.data();
    let array: Vec<f64> = (0..data.len()).map(|i| data.get(i)).collect();
    json!({
        "kind": format!("{:?}", attribute.kind()),
        "itemSize": attribute.item_size,
        "normalized": attribute.normalized,
        "array": array,
    })
}

/// A geometry's index, as [`attribute`] has it.
fn index(index: &Index) -> Value {
    let kind = match index {
        Index::U16(_) => "U16",
        Index::U32(_) => "U32",
    };
    let array: Vec<usize> = (0..index.count()).map(|i| index.get_x(i)).collect();
    json!({ "kind": kind, "itemSize": 1, "normalized": false, "array": array })
}

/// A geometry's index, attributes, morph attributes and groups.
pub fn geometry(geometry: &BufferGeometry) -> Value {
    let attributes: Map<String, Value> = geometry
        .attributes()
        .map(|(name, a)| (name.to_string(), attribute(a)))
        .collect();
    let morph_attributes: Map<String, Value> = geometry
        .morph_attributes()
        .map(|(name, targets)| (name.to_string(), targets.iter().map(attribute).collect()))
        .collect();
    let groups: Vec<[usize; 3]> = geometry
        .groups
        .iter()
        .map(|g| [g.start, g.count, g.material_index])
        .collect();
    json!({
        "index": optional(geometry.index.as_ref(), index),
        "attributes": attributes,
        "morphAttributes": morph_attributes,
        "groups": groups,
    })
}

/// `randomSource( seed )`: Lehmer's generator.
pub fn random_source(seed: u32) -> impl FnMut() -> f64 {
    const MULTIPLIER: f64 = 16807.0;
    const MODULUS: f64 = 2147483647.0;
    let mut state = f64::from(seed);
    move || {
        state = state * MULTIPLIER % MODULUS;
        state / MODULUS
    }
}

/// `randomVector( random, scale )`.
pub fn random_vector(random: &mut dyn FnMut() -> f64, scale: f64) -> Vector3 {
    let [x, y, z] = std::array::from_fn(|_| (random() - 0.5) * scale);
    Vector3::new(x, y, z)
}
