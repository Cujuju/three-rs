//! `PlyLoader`, `StlLoader`, `XyzLoader`, `PcdLoader` and `MtlLoader` against
//! three.js' own.
//!
//! No GPU: `parse()` is CPU work. `tests/models/oracle.json` is written by
//! `tests/models/gen.mjs`, which runs the JavaScript loaders under node over
//! the vendor models and over synthetic inputs that exercise each grammar, its
//! quirks and its failures. An input three throws on must be an error here.
//!
//! Regenerate with `node tests/models/gen.mjs` after a vendor bump.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::core::{BufferAttribute, BufferGeometry, TypedArray};
use three_rs::loaders::{
    Loader, MtlLoader, MtlMaterialOptions, PcdLoader, PlyLoader, StlLoader, XyzLoader,
};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::{Color, ColorSpace};
use three_rs::objects::Payload;
use three_rs::testing::three_js_dir;
use three_rs::textures::{Texture, Wrapping};

/// The bytes `gen.mjs` records of each array beside its hash.
const HEAD_BYTES: usize = 72;

/// Runs `parse( data, options )` over a format's cases: `None` for an error.
fn check(format: &str, parse: impl Fn(&[u8], &Value) -> Option<Value>) {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/models/oracle.json");
    let oracle: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (case, want) in oracle[format].as_object().unwrap() {
        let data = match want["file"].as_str() {
            Some(file) => std::fs::read(three_js_dir().join(file)).unwrap(),
            None => want["hex"]
                .as_str()
                .unwrap()
                .as_bytes()
                .chunks(2)
                .map(|digits| u8::from_str_radix(std::str::from_utf8(digits).unwrap(), 16).unwrap())
                .collect(),
        };
        let got = parse(&data, &want["options"]);
        let want = &want["result"];
        match got {
            Some(got) if want["error"].is_null() => {
                assert_same(&format!("{format} {case}"), &got, want)
            }
            Some(_) => panic!("{format} {case}: three throws {}", want["error"]),
            None => assert!(want["error"].is_string(), "{format} {case}: three reads it"),
        }
    }
}

/// Equality with the path of the first difference. Numbers may differ by the
/// last bit of an `f64`: V8's `Math.pow` and Rust's `powf` round sRGB
/// conversions differently.
fn assert_same(at: &str, got: &Value, want: &Value) {
    match (got, want) {
        (Value::Object(got), Value::Object(want)) => {
            let (mut got_keys, mut want_keys): (Vec<_>, Vec<_>) =
                (got.keys().collect(), want.keys().collect());
            got_keys.sort();
            want_keys.sort();
            assert_eq!(got_keys, want_keys, "{at}: keys");
            for (key, want) in want {
                assert_same(&format!("{at}.{key}"), &got[key], want);
            }
        }
        (Value::Array(got), Value::Array(want)) => {
            assert_eq!(got.len(), want.len(), "{at}: length");
            for (i, (got, want)) in got.iter().zip(want).enumerate() {
                assert_same(&format!("{at}[{i}]"), got, want);
            }
        }
        (Value::Number(got), Value::Number(want)) => {
            let (got, want) = (got.as_f64().unwrap(), want.as_f64().unwrap());
            let last_bit = f64::EPSILON * want.abs();
            assert!((got - want).abs() <= last_bit, "{at}: {got} is not {want}");
        }
        _ => assert_eq!(got, want, "{at}"),
    }
}

fn fnv1a64(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The array's constructor name and little-endian bytes, every NaN canonical.
fn array_bytes(array: &TypedArray) -> (&'static str, Vec<u8>) {
    let f32_bits = |v: &f32| if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() };
    let f64_bits = |v: &f64| {
        if v.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            v.to_bits()
        }
    };
    match array {
        TypedArray::F32(v) => (
            "Float32Array",
            v.iter().flat_map(|v| f32_bits(v).to_le_bytes()).collect(),
        ),
        TypedArray::F64(v) => (
            "Float64Array",
            v.iter().flat_map(|v| f64_bits(v).to_le_bytes()).collect(),
        ),
        TypedArray::U8(v) => ("Uint8Array", v.clone()),
        TypedArray::I16(v) => (
            "Int16Array",
            v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ),
        TypedArray::U16(v) => (
            "Uint16Array",
            v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ),
        TypedArray::I32(v) => (
            "Int32Array",
            v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ),
        TypedArray::U32(v) => (
            "Uint32Array",
            v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ),
        other => panic!("no case has a {:?} array", other.kind()),
    }
}

fn attribute(attribute: &BufferAttribute) -> Value {
    let (array, bytes) = array_bytes(&attribute.data());
    let head: String = bytes
        .iter()
        .take(HEAD_BYTES)
        .map(|b| format!("{b:02x}"))
        .collect();
    json!({
        "array": array,
        "itemSize": attribute.item_size,
        "normalized": attribute.normalized,
        "count": attribute.count(),
        "hash": fnv1a64(&bytes),
        "head": head,
    })
}

fn geometry(geometry: &BufferGeometry) -> Value {
    let attributes: serde_json::Map<String, Value> = geometry
        .attributes()
        .map(|(name, a)| (name.to_string(), attribute(a)))
        .collect();
    let groups: Vec<_> = geometry
        .groups
        .iter()
        .map(|g| json!([g.start, g.count, g.material_index]))
        .collect();
    json!({
        "attributes": attributes,
        "index": geometry.index.as_ref().map(attribute),
        "groups": groups,
    })
}

#[test]
fn ply_matches_three() {
    check("ply", |data, options| {
        let mut loader = PlyLoader::new();
        if let Some(names) = options["propertyNames"].as_object() {
            loader.set_property_name_mapping(
                names
                    .iter()
                    .map(|(from, to)| (from.as_str(), to.as_str().unwrap())),
            );
        }
        if let Some(custom) = options["customProperties"].as_object() {
            loader.set_custom_property_name_mapping(custom.iter().map(|(attribute, names)| {
                let names: Vec<&str> = names
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_str().unwrap())
                    .collect();
                (attribute.as_str(), names)
            }));
        }
        loader.parse(data).ok().map(|g| geometry(&g))
    });
}

#[test]
fn stl_matches_three() {
    check("stl", |data, _| {
        let stl = StlLoader::new().parse(data).ok()?;
        let mut got = geometry(&stl.geometry);
        got["alpha"] = json!(stl.alpha);
        got["groupNames"] = json!(stl.group_names);
        Some(got)
    });
}

#[test]
fn xyz_matches_three() {
    check("xyz", |data, _| {
        let text = String::from_utf8_lossy(data);
        Some(geometry(&XyzLoader::new().parse(&text)))
    });
}

#[test]
fn pcd_matches_three() {
    check("pcd", |data, options| {
        let mut loader = PcdLoader::new();
        if let Some(little_endian) = options["littleEndian"].as_bool() {
            loader.little_endian = little_endian;
        }
        let object = loader.parse(data).ok()?;
        let object = object.borrow();
        let Payload::Points(points) = &object.payload else {
            panic!("not a Points");
        };
        let material = points.material.as_ref().unwrap();
        let mut got = geometry(&points.geometry);
        got["type"] = json!(object.object_type);
        got["material"] = json!({
            "size": material.size,
            "vertexColors": material.vertex_colors,
            "transparent": material.transparent,
            "sizeAttenuation": material.size_attenuation,
        });
        Some(got)
    });
}

/// A size no field needs is no reason to walk the points: this declares more
/// than memory holds, in a few bytes.
#[test]
fn pcd_point_counts_are_bounded_by_the_data() {
    let header = |fields: &str, size: u32| {
        format!("\nFIELDS {fields}\nSIZE {size}\nTYPE F\nPOINTS 1000000000000\nDATA binary\n")
    };
    let loader = PcdLoader::new();
    assert!(loader.parse(header("x", 0).as_bytes()).is_err());
    assert!(loader.parse(header("other", 4).as_bytes()).is_ok());

    // Two compressed bytes that claim to be 4 GiB.
    let mut compressed = b"\nFIELDS x\nSIZE 4\nTYPE F\nPOINTS 1\nDATA binary_compressed\n".to_vec();
    compressed.extend([2, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0]);
    assert!(loader.parse(&compressed).is_err());
}

/// An element without properties takes no data, so its count bounds nothing.
#[test]
fn ply_elements_without_properties_are_skipped() {
    for format in ["ascii", "binary_little_endian"] {
        let text =
            format!("ply\nformat {format} 1.0\nelement vertex 18446744073709551615\nend_header\n");
        let _ = PlyLoader::new().parse(text.as_bytes());
    }
}

/// JSON has no NaN; `gen.mjs` spells it.
fn number(n: f64) -> Value {
    if n.is_nan() {
        json!("NaN")
    } else {
        json!(n)
    }
}

fn color(color: &Color) -> Value {
    json!([number(color.r), number(color.g), number(color.b)])
}

/// `side`'s and `wrapS`'s numbers in `constants.js`.
fn side(side: Side) -> u32 {
    match side {
        Side::Front => 0,
        Side::Back => 1,
        Side::Double => 2,
    }
}

fn wrap(wrap: Wrapping) -> u32 {
    match wrap {
        Wrapping::Repeat => 1000,
        Wrapping::ClampToEdge => 1001,
        Wrapping::MirroredRepeat => 1002,
    }
}

fn material(material: &MeshBasicNodeMaterial, index: Option<usize>, urls: &[String]) -> Value {
    let mut maps = serde_json::Map::new();
    for (slot, texture) in [
        ("map", &material.map),
        ("specularMap", &material.specular_map),
        ("emissiveMap", &material.emissive_map),
        ("normalMap", &material.normal_map),
        ("bumpMap", &material.bump_map),
        ("displacementMap", &material.displacement_map),
        ("alphaMap", &material.alpha_map),
    ] {
        let Some(texture) = texture else { continue };
        let url = &urls[texture.size().0 as usize - 1];
        let t = texture.borrow();
        maps.insert(
            slot.to_string(),
            json!({
                "url": url,
                "repeat": [number(t.repeat.x), number(t.repeat.y)],
                "offset": [number(t.offset.x), number(t.offset.y)],
                "wrap": [wrap(t.wrap_s), wrap(t.wrap_t)],
                "srgb": t.color_space == ColorSpace::Srgb,
            }),
        );
    }
    json!({
        "name": material.name,
        "index": index,
        "side": side(material.side),
        "color": color(&material.color),
        "specular": color(&material.specular),
        "emissive": color(&material.emissive),
        "shininess": number(material.shininess),
        "opacity": number(material.opacity),
        "transparent": material.transparent,
        "bumpScale": number(material.bump_scale),
        "displacementScale": number(material.displacement_scale),
        "displacementBias": number(material.displacement_bias),
        "maps": maps,
    })
}

#[test]
fn mtl_matches_three() {
    check("mtl", |data, options| {
        // A texture's width is its place in `urls`, counted from 1.
        let urls = Rc::new(RefCell::new(Vec::new()));
        let requested = urls.clone();
        let mut loader = MtlLoader::new();
        loader.set_texture_loader(move |url| {
            let mut urls = requested.borrow_mut();
            urls.push(url.to_string());
            Ok(Texture::new(urls.len() as u32, 1, None))
        });
        if options["materialOptions"].is_object() {
            loader.set_material_options(MtlMaterialOptions {
                side: Some(Side::Double),
                wrap: Some(Wrapping::ClampToEdge),
                normalize_rgb: true,
                ignore_zero_rgbs: true,
                invert_tr_property: true,
            });
        }
        if let Some(path) = options["resourcePath"].as_str() {
            loader = loader.set_resource_path(path);
        }

        let mut creator = loader.parse(&String::from_utf8_lossy(data), "base/");
        creator.preload().unwrap();
        let mut names: Vec<String> = creator.names().map(str::to_string).collect();
        for name in options["create"].as_array().into_iter().flatten() {
            names.push(name.as_str().unwrap().to_string());
        }
        let materials: Vec<Value> = names
            .iter()
            .map(|name| {
                let made = creator.create(name).unwrap();
                material(&made, creator.get_index(name), &urls.borrow())
            })
            .collect();
        Some(json!({ "materials": materials }))
    });
}

/// `load()` finds the textures beside the library, and a missing one leaves
/// the material with one zeroed texel.
#[test]
fn mtl_load_reads_textures_beside_the_file() {
    let url = three_js_dir().join("examples/models/obj/female02/female02.mtl");
    let mut creator = MtlLoader::new().load(url.to_str().unwrap()).unwrap();
    creator.preload().unwrap();
    let maps: Vec<_> = creator
        .materials
        .values()
        .filter_map(|m| m.map.as_ref())
        .collect();
    assert!(!maps.is_empty() && maps.iter().all(|map| map.borrow().width > 1));

    let mut missing = MtlLoader::new().parse("newmtl a\nmap_Kd nowhere.png\n", "no/such/");
    let map = missing.create("a").unwrap().map.unwrap();
    assert_eq!(map.borrow().data, Some(vec![0; 4]));
}
