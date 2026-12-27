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
//!
//! `three_js_oracle_matches_all_vendor_models_and_synthetic_cases` runs three's
//! loader itself instead (`tools/ply_reference.mjs`), where node is installed,
//! and compares every component and the bounding sphere.

use std::{path::Path, process::Command};

use serde_json::Value;
use three_rs::core::{ArrayKind, BufferGeometry, Index, TypedArray};
use three_rs::loaders::PlyLoader;
use three_rs::testing::three_js_dir;

const TRI: &str = "ply
format ascii 1.0
element vertex 3
property float x
property float y
property float z
element face 1
property list uchar int vertex_indices
end_header
0 0 0
1 0 0
0 1 0
3 0 1 2";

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

#[test]
fn ascii_quad_expands_face_colors_and_uvs_in_triangle_order() {
    let text = "ply
format ascii 1.0
element vertex 4
property short px
property short py
property short pz
element face 1
property list uchar int vertex_index
property list uchar float texcoord
property uchar red
property uchar green
property uchar blue
end_header
0 0 0
1 0 0
1 1 0
0 1 0
4 0 1 2 3 8 0 0 1 0 1 1 0 1 128 255 0";
    let geometry = PlyLoader::new().parse(text.as_bytes()).unwrap();
    assert!(geometry.index.is_none());
    let p = geometry.position().unwrap();
    assert_eq!(p.count(), 6);
    assert_eq!(p.data().kind(), ArrayKind::I16);
    let uv = geometry.get_attribute("uv").unwrap();
    assert_eq!(
        &uv.array()[..],
        &[0., 0., 1., 0., 1., 1., 0., 0., 1., 1., 0., 1.]
    );
    let color = geometry.get_attribute("color").unwrap();
    assert!(color.normalized);
    assert_eq!(color.data().kind(), ArrayKind::U8);
    for i in 0..6 {
        assert_eq!(p.get_x(i), uv.get_x(i));
        assert_eq!(p.get_y(i), uv.get_y(i));
        assert_eq!(color.data().get(i * 3), 55.);
        assert_eq!(color.data().get(i * 3 + 1), 255.);
        assert_eq!(color.data().get(i * 3 + 2), 0.);
    }
}

#[test]
fn both_byte_orders_decode_double_positions_and_reject_every_short_body() {
    for little in [false, true] {
        let order = if little { "little" } else { "big" };
        let mut data=format!("ply\r\nformat binary_{order}_endian 1.0\r\nelement vertex 1\r\nproperty double x\r\nproperty float64 y\r\nproperty double z\r\nend_header\r\n").into_bytes();
        let header = data.len();
        for v in [1.125f64, -9., 0.1] {
            data.extend(if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            });
        }
        let loader = PlyLoader::new();
        let geometry = loader.parse(&data).unwrap();
        assert_eq!(
            &geometry.position().unwrap().array()[..],
            &[1.125, -9., 0.1]
        );
        for n in header..data.len() {
            assert!(loader.parse(&data[..n]).is_err(), "accepted {n} bytes");
        }
    }
}

#[test]
fn custom_attributes_and_renamed_columns_remain_aligned_after_expansion() {
    let mut loader = PlyLoader::new();
    loader.set_property_name_mapping([("height", "y")]);
    loader.set_custom_property_name_mapping([("labels", vec!["x", "y"])]);
    let text = TRI
        .replace("float y", "float height")
        .replace(
            "vertex_indices",
            "vertex_indices\nproperty list uchar float texcoord",
        )
        .replace("3 0 1 2", "3 2 0 1 6 0 0 1 1 2 2");
    let geometry = loader.parse(text.as_bytes()).unwrap();
    assert!(geometry.index.is_none());
    assert_eq!(
        &geometry.get_attribute("labels").unwrap().array()[..],
        &[0., 1., 0., 0., 1., 0.]
    );
}

/// What three throws on, and an index its `toNonIndexed()` would read past the
/// vertices with. Three takes most other malformed input as it comes, which
/// the oracle's inputs cover.
#[test]
fn unreadable_files_are_errors_and_not_panics() {
    let loader = PlyLoader::new();
    assert!(loader.parse(TRI.as_bytes()).unwrap().index.is_some());
    let with_uvs = TRI.replace(
        "vertex_indices",
        "vertex_indices\nproperty list uchar float texcoord",
    );
    for bad in [
        TRI.replace("float x", "unknown x"),
        TRI.replace("vertex_indices", "extras"),
        with_uvs.replace("3 0 1 2", "3 0 1 3 6 0 0 0 0 1 1"),
        with_uvs.replace("3 0 1 2", "3 -1 0 1 6 0 0 0 0 1 1"),
    ] {
        assert!(loader.parse(bad.as_bytes()).is_err(), "accepted {bad}");
    }
    // Without per-face data the index is kept, as in three.
    let indexed = loader.parse(TRI.replace("3 0 1 2", "3 0 1 3").as_bytes());
    assert_eq!(indexed.unwrap().index.unwrap().get_x(2), 3);
}

#[test]
fn three_js_oracle_matches_all_vendor_models_and_synthetic_cases() {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/PLYLoader.js").is_file() {
        assert!(
            std::env::var_os("CI").is_none(),
            "missing three.js at {}",
            three.display()
        );
        eprintln!("skipped PLY oracle: set THREE_JS_DIR");
        return;
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/ply_reference.mjs");
    let output = match Command::new("node").arg(script).arg(&three).output() {
        Ok(output) => output,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::env::var_os("CI").is_none() => {
            eprintln!("skipped PLY oracle: install Node");
            return;
        }
        Err(e) => panic!("cannot run Three.js oracle: {e}"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cases: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let mut loader = PlyLoader::new();
        if case["mapped"].as_bool().unwrap() {
            loader.set_property_name_mapping([("vertical", "y")]);
            loader.set_custom_property_name_mapping([
                ("labels", vec!["a", "b"]),
                ("mixed", vec!["x", "a"]),
            ]);
        }
        let result = if let Some(file) = case["file"].as_str() {
            loader.load(three.join("examples/models/ply").join(file))
        } else {
            let bytes: Vec<u8> = serde_json::from_value(case["input"].clone()).unwrap();
            loader.parse(&bytes)
        };
        let geometry = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        if let Some(index) = &geometry.index {
            let ty = match index {
                Index::U16(_) => "Uint16Array",
                Index::U32(_) => "Uint32Array",
            };
            assert_eq!(case["indexType"], ty, "{name}");
            let values = case["index"].as_array().unwrap();
            assert_eq!(index.count(), values.len());
            for (i, want) in values.iter().enumerate() {
                assert_eq!(
                    index.get_x(i) as u64,
                    want.as_u64().unwrap(),
                    "{name} index[{i}]"
                );
            }
        } else {
            assert!(case["index"].is_null(), "{name}");
        }
        let sphere = geometry.compute_bounding_sphere().unwrap();
        for (i, value) in [
            sphere.center.x,
            sphere.center.y,
            sphere.center.z,
            sphere.radius,
        ]
        .iter()
        .enumerate()
        {
            assert!(
                (value - case["sphere"][i].as_f64().unwrap()).abs() < 1e-10,
                "{name} sphere[{i}]"
            );
        }
        assert_eq!(
            geometry.attributes().count(),
            case["attributes"].as_object().unwrap().len(),
            "{name}"
        );
        for (key, a) in geometry.attributes() {
            let attribute = &case["attributes"][key];
            let array = a.data();
            let ty = match array.kind() {
                ArrayKind::F32 => "Float32Array",
                ArrayKind::I8 => "Int8Array",
                ArrayKind::U8 => "Uint8Array",
                ArrayKind::I16 => "Int16Array",
                ArrayKind::U16 => "Uint16Array",
                ArrayKind::I32 => "Int32Array",
                ArrayKind::U32 => "Uint32Array",
                other => panic!("unexpected type {other:?}"),
            };
            assert_eq!(attribute["type"], ty, "{name} {key}");
            assert_eq!(attribute["normalized"], a.normalized, "{name} {key}");
            assert_eq!(attribute["itemSize"], a.item_size, "{name} {key}");
            let words = attribute["words"].as_array().unwrap();
            assert_eq!(array.len(), words.len(), "{name} {key}");
            for (i, word) in words.iter().enumerate() {
                let actual = if let Some(values) = array.as_f32() {
                    i64::from(values[i].to_bits())
                } else {
                    array.get(i) as i64
                };
                assert_eq!(actual, word.as_i64().unwrap(), "{name} {key}[{i}]");
            }
        }
    }
}
