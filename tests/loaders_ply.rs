//! `PlyLoader` against three.js' own `PLYLoader`.
//!
//! No GPU: `parse()` is CPU work. `tests/ply/oracle.json` is written by
//! `tests/ply/gen.mjs`, which runs `PLYLoader.parse` under node over the PLY
//! models in three's tree and over inputs for its rules: aliases, every scalar
//! type and both endiannesses, the three line endings, quads, per-face uvs and
//! colours, the two name mappings, and files that end early or throw.
//!
//! The models are read from the vendor tree rather than copied in.
//!
//! Regenerate with `node tests/ply/gen.mjs` after a vendor bump.

use serde_json::Value;
use three_rs::core::{ArrayKind, BufferGeometry, Index, TypedArray};
use three_rs::loaders::PlyLoader;
use three_rs::testing::three_js_dir;

fn oracle() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ply/oracle.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the oracle is in the tree"))
        .expect("the oracle is JSON")
}

// FNV-1a 64 over bytes, as `gen.mjs` computes it.
fn fnv1a64(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn le_bytes(array: &TypedArray) -> Vec<u8> {
    match array {
        TypedArray::F32(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        TypedArray::I8(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        TypedArray::U8(v) => v.clone(),
        TypedArray::I16(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        TypedArray::U16(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        TypedArray::I32(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        TypedArray::U32(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        other => panic!("PLYLoader makes no {:?}", other.kind()),
    }
}

fn check_array(case: &str, array: &TypedArray, want: &Value) {
    let kind = match want["type"].as_str().unwrap() {
        "Int8Array" => ArrayKind::I8,
        "Uint8Array" => ArrayKind::U8,
        "Int16Array" => ArrayKind::I16,
        "Uint16Array" => ArrayKind::U16,
        "Int32Array" => ArrayKind::I32,
        "Uint32Array" => ArrayKind::U32,
        // The port stores doubles as floats, and the oracle hashes them so.
        "Float32Array" | "Float64Array" => ArrayKind::F32,
        other => panic!("{case}: {other}"),
    };
    assert_eq!(array.kind(), kind, "{case}: array type");
    let head = want["head"].as_array().unwrap();
    for (i, want) in head.iter().enumerate() {
        let got = array.get(i);
        match want.as_f64() {
            // serde_json's parse is a last place off some doubles; the hash
            // below is what compares every bit.
            Some(want) => assert!(
                (got - want).abs() <= want.abs() * 1e-12,
                "{case}: value {i}: {got} vs {want}"
            ),
            None => assert!(got.is_nan(), "{case}: value {i} is {got}, not NaN"),
        }
    }
    assert_eq!(
        fnv1a64(&le_bytes(array)),
        want["hash"].as_str().unwrap(),
        "{case}: hash"
    );
}

fn check(case: &str, got: Result<BufferGeometry, three_rs::Error>, want: &Value) {
    if let Some(message) = want["throws"].as_str() {
        assert!(got.is_err(), "{case}: three throws {message}");
        return;
    }
    let geometry = got.unwrap_or_else(|e| panic!("{case}: {e}"));

    match &geometry.index {
        None => assert!(want["index"].is_null(), "{case}: no index"),
        Some(Index::U16(v)) => check_array(
            &format!("{case}: index"),
            &TypedArray::U16(v.clone()),
            &want["index"],
        ),
        Some(Index::U32(v)) => check_array(
            &format!("{case}: index"),
            &TypedArray::U32(v.clone()),
            &want["index"],
        ),
    }

    let attributes = want["attributes"].as_object().unwrap();
    let mut got_names: Vec<&str> = geometry.attributes().map(|(name, _)| name).collect();
    let mut want_names: Vec<&str> = attributes.keys().map(String::as_str).collect();
    got_names.sort_unstable();
    want_names.sort_unstable();
    assert_eq!(got_names, want_names, "{case}: attribute names");
    for (name, want) in attributes {
        let attribute = geometry.get_attribute(name).unwrap();
        let case = format!("{case}: {name}");
        assert_eq!(
            attribute.item_size as u64,
            want["itemSize"].as_u64().unwrap(),
            "{case}: itemSize"
        );
        assert_eq!(
            attribute.normalized,
            want["normalized"].as_bool().unwrap(),
            "{case}: normalized"
        );
        assert_eq!(
            attribute.count() as u64,
            want["count"].as_u64().unwrap(),
            "{case}: count"
        );
        check_array(&case, &attribute.data(), want);
    }
}

fn loader(case: &Value) -> PlyLoader {
    let mut loader = PlyLoader::new();
    if let Some(names) = case["names"].as_object() {
        loader.set_property_name_mapping(
            names
                .iter()
                .map(|(from, to)| (from.as_str(), to.as_str().unwrap())),
        );
    }
    if let Some(custom) = case["custom"].as_object() {
        loader.set_custom_property_name_mapping(custom.iter().map(|(name, properties)| {
            let properties = properties.as_array().unwrap();
            (
                name.as_str(),
                properties.iter().map(|p| p.as_str().unwrap()).collect(),
            )
        }));
    }
    loader
}

#[test]
fn three_s_models_match_three() {
    for (name, want) in oracle()["models"].as_object().unwrap() {
        let path = three_js_dir().join("examples/models/ply").join(name);
        check(name, PlyLoader::new().load(path), want);
    }
}

#[test]
fn ascii_inputs_match_three() {
    for (name, case) in oracle()["synthetic"].as_object().unwrap() {
        let text = case["text"].as_str().unwrap();
        let loader = loader(case);
        check(
            &format!("{name} (bytes)"),
            loader.parse(text.as_bytes()),
            &case["fromBuffer"],
        );
        check(
            &format!("{name} (text)"),
            loader.parse_text(text),
            &case["fromString"],
        );
    }
}

#[test]
fn binary_inputs_match_three() {
    for (name, case) in oracle()["binary"].as_object().unwrap() {
        let bytes: Vec<u8> = case["bytes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_u64().unwrap() as u8)
            .collect();
        check(name, loader(case).parse(&bytes), &case["want"]);
    }
}
