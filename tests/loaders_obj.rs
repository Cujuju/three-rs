//! `ObjLoader` against three.js' own `OBJLoader`.
//!
//! No GPU: `parse()` is CPU work. `tests/obj/oracle.json` is written by
//! `tests/obj/gen.mjs`, which runs `OBJLoader.parse` under node over the
//! vendor `models/obj/tree.obj` and over a few synthetic inputs that exercise
//! upstream's quirks. Each attribute is recorded as its count, an FNV-1a-64
//! over its `Float32Array` bytes, and its first values as bit patterns so NaN
//! survives JSON; groups and the materials' OBJ-derived fields are recorded
//! whole.
//!
//! The models are read from the vendor tree rather than copied in.
//!
//! Regenerate with `node tests/obj/gen.mjs` after a vendor bump.

use serde_json::{json, Value};
use three_rs::core::ObjectRef;
use three_rs::loaders::{MaterialCreator, MtlLoader, Obj, ObjLoader};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::objects::Payload;
use three_rs::testing::three_js_dir;
use three_rs::textures::Texture;

fn oracle() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/obj/oracle.json");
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

// The malformed face's cross product computes -∞ - -∞ for normal.z.
// Only the sign of that operation's default quiet NaN varies across CPUs.
// Use the same words for the prefix and the full hash, as in obj/gen.mjs.
fn attribute_bits(case: &str, name: &str, index: usize, bits: u32) -> u32 {
    if case == "malformed_numbers" && name == "normal" && index % 3 == 2 && bits == 0xffc0_0000 {
        0x7fc0_0000
    } else {
        bits
    }
}

#[test]
fn only_the_cross_product_nan_sign_is_portable() {
    let word = |i, bits| attribute_bits("malformed_numbers", "normal", i, bits);
    assert_eq!(word(2, 0xffc0_0000), 0x7fc0_0000);
    for bits in [
        0x8000_0000,
        0xbf80_0000,
        0xff80_0000,
        0xffc0_0001,
        0xff80_0001,
    ] {
        assert_eq!(word(2, bits), bits);
    }
    let nan = 0xffc0_0000;
    assert_eq!(word(1, nan), nan);
    assert_eq!(attribute_bits("malformed_numbers", "position", 2, nan), nan);
    assert_eq!(
        attribute_bits("negative_and_missing", "normal", 2, nan),
        nan
    );
}

fn check_mesh(case: &str, mesh: &ObjectRef, want: &Value) {
    let object = mesh.borrow();
    assert_eq!(
        object.object_type,
        want["type"].as_str().unwrap(),
        "{case}: type"
    );
    assert_eq!(object.name, want["name"].as_str().unwrap(), "{case}: name");
    let (geometry, single, many) = match &object.payload {
        Payload::Mesh(m) => (&m.geometry, &m.material, &m.materials),
        Payload::Line(l) => (&l.geometry, &l.material, &l.materials),
        Payload::Points(p) => (&p.geometry, &p.material, &p.materials),
        _ => panic!("{case}: not a mesh, line or points"),
    };

    let attributes = want["attributes"].as_object().unwrap();
    let names: Vec<&str> = geometry.attributes().map(|(name, _)| name).collect();
    let mut want_names: Vec<&str> = attributes.keys().map(String::as_str).collect();
    let mut got_names = names.clone();
    want_names.sort_unstable();
    got_names.sort_unstable();
    assert_eq!(got_names, want_names, "{case}: attribute names");

    for (name, want) in attributes {
        let attribute = geometry.get_attribute(name).unwrap();
        let array = attribute.array();
        let words = array
            .iter()
            .enumerate()
            .map(|(i, v)| attribute_bits(case, name, i, v.to_bits()));
        let bytes: Vec<u8> = words.clone().flat_map(u32::to_le_bytes).collect();
        assert_eq!(
            attribute.count() as u64,
            want["count"].as_u64().unwrap(),
            "{case}: {name} count"
        );
        let head: Vec<u64> = words.take(18).map(u64::from).collect();
        let want_head: Vec<u64> = want["head"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        assert_eq!(head, want_head, "{case}: {name} first values (f32 bits)");
        assert_eq!(
            fnv1a64(&bytes),
            want["hash"].as_str().unwrap(),
            "{case}: {name} hash"
        );
    }

    let groups: Vec<[u64; 3]> = geometry
        .groups
        .iter()
        .map(|g| [g.start as u64, g.count as u64, g.material_index as u64])
        .collect();
    let want_groups: Vec<[u64; 3]> = want["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            let g = g.as_array().unwrap();
            [0, 1, 2].map(|i| g[i].as_u64().unwrap())
        })
        .collect();
    assert_eq!(groups, want_groups, "{case}: groups");

    let materials: Vec<Value> = single.iter().chain(many).map(material).collect();
    assert_eq!(json!(materials), want["materials"], "{case}: materials");
}

/// The fields `gen.mjs` records of a material.
fn material(m: &MeshBasicNodeMaterial) -> Value {
    let mut got = json!({
        "type": match m.kind {
            MaterialKind::Phong => "MeshPhongMaterial",
            MaterialKind::Basic => "LineBasicMaterial",
            MaterialKind::Points => "PointsMaterial",
            other => panic!("the loader makes no {other:?}"),
        },
        "name": m.name,
        "flatShading": m.flat_shading,
        "vertexColors": m.vertex_colors,
        "color": ([m.color.r, m.color.g, m.color.b].map(js_number)),
        "opacity": js_number(m.opacity),
        "transparent": m.transparent,
        "hasMap": m.map.is_some(),
    });
    if m.kind == MaterialKind::Points {
        got["size"] = js_number(m.size);
        got["sizeAttenuation"] = json!(m.size_attenuation);
    }
    got
}

/// As `JSON.stringify` writes it: an integer has no fraction.
fn js_number(n: f64) -> Value {
    if n.fract() == 0.0 {
        json!(n as u64)
    } else {
        json!(n)
    }
}

/// `new MTLLoader().parse( mtl )` with textures that are not read.
fn library(mtl: &str) -> MaterialCreator {
    MtlLoader::new()
        .set_texture_loader(|_| Ok(Texture::new(1, 1, None)))
        .parse(mtl, "")
}

fn check(case: &str, obj: &Obj, want: &Value) {
    let libraries: Vec<&str> = want["materialLibraries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        obj.material_libraries, libraries,
        "{case}: materialLibraries"
    );
    let meshes = obj.group.children();
    let want_meshes = want["meshes"].as_array().unwrap();
    assert_eq!(meshes.len(), want_meshes.len(), "{case}: mesh count");
    for (mesh, want) in meshes.iter().zip(want_meshes) {
        check_mesh(case, mesh, want);
    }
}

#[test]
fn tree_obj_matches_three() {
    let path = three_js_dir().join("examples/models/obj/tree.obj");
    let obj = ObjLoader::new().load(&path).expect("tree.obj parses");
    check("tree", &obj, &oracle()["tree"]);
}

#[test]
fn synthetic_inputs_match_three() {
    let oracle = oracle();
    for (case, want) in oracle["synthetic"].as_object().unwrap() {
        let obj = ObjLoader::new()
            .parse(want["text"].as_str().unwrap())
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        check(case, &obj, want);
    }
}

#[test]
fn vendor_models_match_three() {
    let read = |file: &str| {
        let path = three_js_dir().join("examples/models/obj").join(file);
        std::fs::read_to_string(path).unwrap()
    };
    for (file, want) in oracle()["models"].as_object().unwrap() {
        let text = read(file);
        let obj = match want["mtl"].as_str() {
            Some(mtl) => ObjLoader.set_materials(library(&read(mtl))).parse(&text),
            None => ObjLoader.parse(&text),
        }
        .unwrap();
        check(file, &obj, want);
    }
}

#[test]
fn a_material_library_matches_three() {
    let want = &oracle()["library"];
    let loader = ObjLoader.set_materials(library(want["mtl"].as_str().unwrap()));
    let obj = loader.parse(want["text"].as_str().unwrap()).unwrap();
    check("library", &obj, want);
}

#[test]
fn line_and_points_copy_base_material_state() {
    let mut creator = library("newmtl paint\n");
    let mut source = creator.create("paint").unwrap();
    source.dithering = true;
    source.tone_mapped = false;
    source.allow_override = false;
    source.clip_intersection = true;
    source.clip_shadows = true;
    source.shadow_side = Some(three_rs::materials::Side::Back);
    source.blend_color = three_rs::Color::from_hex(0x123456);
    source.blend_alpha = 0.5;
    source.user_data = std::rc::Rc::new(json!({"finish":"matte"}));
    let mut expected = source.to_material_json();
    creator.materials.insert("paint".into(), source);
    let loader = ObjLoader.set_materials(creator);
    for primitive in ["l 1 2", "p 1"] {
        let obj = loader
            .parse(&format!("v 0 0 0\nv 1 0 0\nusemtl paint\n{primitive}\n"))
            .unwrap();
        let children = obj.group.children();
        let actual = children[0].borrow().material().unwrap().to_material_json();
        expected["uuid"] = actual["uuid"].clone();
        assert_eq!(actual, expected, "{primitive}");
    }
}
