//! `FbxLoader` against three.js' own `FBXLoader`.
//!
//! No GPU: `parse()` is CPU work. `tests/fbx/oracle.json` is written by
//! `tests/fbx/gen.mjs`, which runs `FBXLoader.parse` under node over the
//! vendor `models/fbx/stanford-bunny.fbx` and over synthetic files for what
//! the bunny does not use. Each attribute is recorded as its count, an
//! FNV-1a-64 over its `Float32Array` bytes, and its first values as bit
//! patterns so NaN survives JSON; the tree, the transforms, the groups and the
//! materials are recorded whole.
//!
//! `stanford-bunny.fbx` is read from the vendor tree rather than copied in.
//!
//! Regenerate with `node tests/fbx/gen.mjs` after a vendor bump.

use serde_json::Value;
use three_rs::core::ObjectRef;
use three_rs::loaders::FbxLoader;
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::objects::Payload;
use three_rs::testing::three_js_dir;

fn oracle() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fbx/oracle.json");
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

fn close(case: &str, what: &str, got: &[f64], want: &Value) {
    let want: Vec<f64> = want
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(got.len(), want.len(), "{case}: {what}");
    for (g, w) in got.iter().zip(&want) {
        assert!(
            (g - w).abs() < 1e-12,
            "{case}: {what}: {got:?}, three has {want:?}"
        );
    }
}

fn check_material(case: &str, material: &MeshBasicNodeMaterial, want: &Value) {
    let kind = match want["type"].as_str().unwrap() {
        "MeshPhongMaterial" => MaterialKind::Phong,
        "MeshLambertMaterial" => MaterialKind::Lambert,
        other => panic!("{case}: {other}"),
    };
    assert_eq!(material.kind, kind, "{case}");
    close(case, "color", &material.color.to_array(), &want["color"]);
    close(
        case,
        "emissive",
        &material.emissive.to_array(),
        &want["emissive"],
    );
    for (what, got) in [
        ("emissiveIntensity", material.emissive_intensity),
        ("opacity", material.opacity),
        ("reflectivity", material.reflectivity),
        ("bumpScale", material.bump_scale),
    ] {
        assert_eq!(got, want[what].as_f64().unwrap(), "{case}: {what}");
    }
    assert_eq!(material.transparent, want["transparent"], "{case}");
    assert_eq!(material.vertex_colors, want["vertexColors"], "{case}");
    if kind == MaterialKind::Phong {
        assert_eq!(
            material.shininess,
            want["shininess"].as_f64().unwrap(),
            "{case}"
        );
        close(
            case,
            "specular",
            &material.specular.to_array(),
            &want["specular"],
        );
    }
}

fn check(case: &str, object: &ObjectRef, want: &Value) {
    let node = object.borrow();
    let case = &format!("{case}/{}", node.name);
    assert_eq!(node.object_type, want["type"], "{case}: type");
    assert_eq!(node.name, want["name"].as_str().unwrap(), "{case}: name");
    for key in ["originalName", "unitScaleFactor"] {
        let got = node.user_data.get(key).cloned().unwrap_or_default();
        assert!(
            got == want[key] || got.as_f64().is_some_and(|n| want[key].as_f64() == Some(n)),
            "{case}: {key} {got}, three has {}",
            want[key]
        );
    }
    let (p, q, s) = (node.position, node.quaternion, node.scale);
    close(case, "position", &[p.x, p.y, p.z], &want["position"]);
    close(
        case,
        "quaternion",
        &[q.x, q.y, q.z, q.w],
        &want["quaternion"],
    );
    close(case, "scale", &[s.x, s.y, s.z], &want["scale"]);

    if let Some(light) = node.light() {
        close(case, "color", &light.light.color.to_array(), &want["color"]);
        assert_eq!(light.light.intensity, want["intensity"].as_f64().unwrap());
    }

    assert_eq!(
        matches!(node.payload, Payload::Mesh(_)),
        want.get("attributes").is_some(),
        "{case}: is a mesh"
    );
    if let Payload::Mesh(mesh) = &node.payload {
        let attributes = want["attributes"].as_object().unwrap();
        let mut got: Vec<&str> = mesh.geometry.attributes().map(|(name, _)| name).collect();
        let mut names: Vec<&str> = attributes.keys().map(String::as_str).collect();
        got.sort_unstable();
        names.sort_unstable();
        assert_eq!(got, names, "{case}: attributes");
        for (name, want) in attributes {
            let attribute = mesh.geometry.get_attribute(name).unwrap();
            // Every NaN is the one a `Float32Array` stores.
            let words: Vec<u32> = attribute
                .array()
                .iter()
                .map(|v| if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() })
                .collect();
            assert_eq!(attribute.count() as u64, want["count"], "{case}: {name}");
            let head: Vec<u32> = words.iter().copied().take(18).collect();
            let want_head: Vec<u32> = serde_json::from_value(want["head"].clone()).unwrap();
            assert_eq!(head, want_head, "{case}: {name} first values (f32 bits)");
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            assert_eq!(fnv1a64(&bytes), want["hash"], "{case}: {name} hash");
        }

        let groups: Vec<[usize; 3]> = mesh
            .geometry
            .groups
            .iter()
            .map(|g| [g.start, g.count, g.material_index])
            .collect();
        let want_groups: Vec<[usize; 3]> = serde_json::from_value(want["groups"].clone()).unwrap();
        assert_eq!(groups, want_groups, "{case}: groups");

        assert_eq!(!mesh.materials.is_empty(), want["array"], "{case}");
        let materials: Vec<&MeshBasicNodeMaterial> =
            mesh.material.iter().chain(&mesh.materials).collect();
        let want_materials = want["materials"].as_array().unwrap();
        assert_eq!(materials.len(), want_materials.len(), "{case}: materials");
        for (material, want) in materials.iter().zip(want_materials) {
            check_material(case, material, want);
        }
    }

    let want_children = want["children"].as_array().unwrap();
    assert_eq!(
        node.children.len(),
        want_children.len(),
        "{case}: child count"
    );
    for (child, want) in node.children.iter().zip(want_children) {
        check(case, child, want);
    }
}

#[test]
fn stanford_bunny_matches_three() {
    let path = three_js_dir().join("examples/models/fbx/stanford-bunny.fbx");
    let scene = FbxLoader::new().load(&path).expect("the bunny parses");
    check("bunny", &scene, &oracle()["bunny"]);
}

#[test]
fn synthetic_files_match_three() {
    for (case, want) in oracle()["synthetic"].as_object().unwrap() {
        let scene = FbxLoader::new()
            .parse(want["text"].as_str().unwrap().as_bytes())
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        check(case, &scene, &want["scene"]);
    }
}

/// What the port leaves out is an error, not a model with a part missing.
#[test]
fn unported_files_are_refused() {
    let models = three_js_dir().join("examples/models/fbx");
    for (file, reason) in [
        ("mixamo.fbx", "a binary file"),
        ("nurbs.fbx", "a NURBS curve"),
        ("ball_anims_asc_2018.fbx", "a skin or morph target"),
    ] {
        let error = FbxLoader::new().load(models.join(file)).err();
        let error = error.unwrap_or_else(|| panic!("{file} loads")).to_string();
        assert_eq!(error, format!("unsupported FBX: {reason}"), "{file}");
    }

    let oracle = oracle();
    let text = oracle["synthetic"]["single_group"]["text"]
        .as_str()
        .unwrap();
    for (from, to, reason) in [
        ("\"Null\"", "\"LimbNode\"", "LimbNode model"),
        ("\"Null\"", "\"Camera\"", "Camera model"),
        ("FBXVersion: 7500", "FBXVersion: 6100", "FileVersion: 6100"),
        (
            "Objects:  {\r\n",
            "Objects:  {\r\n\tAnimationCurve: 5, \"AnimCurve::\", \"\" {\r\n\t}\r\n",
            "an animation curve",
        ),
        ("; FBX", "K FBX", "Unknown format."),
        (
            "FBXVersion:",
            "FBXVersiom:",
            "Cannot find the version number for the file given.",
        ),
    ] {
        assert!(text.contains(from), "{from}");
        let error = FbxLoader::new()
            .parse(text.replacen(from, to, 1).as_bytes())
            .err()
            .unwrap_or_else(|| panic!("{to} loads"));
        assert_eq!(error.to_string(), format!("unsupported FBX: {reason}"));
    }
}
