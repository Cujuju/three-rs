//! Unit tests (including ported QUnit cases from three.js'
//! `test/unit/addons/utils/BufferGeometryUtils.tests.js`) and a live,
//! bit-exact comparison of `merge_geometries`, `merge_attributes` and
//! `merge_vertices` against three.js under Node.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::rc::Rc;

use serde_json::Value;
use three_rs::addons::buffer_geometry_utils::{
    merge_attributes, merge_geometries, merge_vertices, merge_vertices_default,
};
use three_rs::core::{
    ArrayKind, BufferAttribute, BufferGeometry, DrawRange, Group, InterleavedBuffer, TypedArray,
};
use three_rs::Error;

fn square_with_morph() -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    let vertices = vec![
        -1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0,
    ];
    let morph_vertices = vec![0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_morph_attribute("position", vec![BufferAttribute::new(morph_vertices, 3)]);
    geometry
}

#[test]
fn qunit_merge_geometries_morph_cases() {
    // Rejects missing / unexpected morph attributes.
    let g1 = square_with_morph();
    let mut g2 = BufferGeometry::new();
    g2.set_attribute("position", g1.position().unwrap().clone());
    assert!(matches!(
        merge_geometries(&[&g1, &g2], false),
        Err(Error::MergeGeometry { .. })
    ));
    assert!(matches!(
        merge_geometries(&[&g2, &g1], false),
        Err(Error::MergeGeometry { .. })
    ));

    // Rejects inconsistent morph target counts.
    for (count1, count2) in [(2, 1), (1, 2), (0, 1), (1, 0)] {
        let mut a = square_with_morph();
        let mut b = square_with_morph();
        let pos_a = a.position().unwrap().clone();
        let pos_b = b.position().unwrap().clone();
        a.set_morph_attribute("position", (0..count1).map(|_| pos_a.clone()).collect());
        b.set_morph_attribute("position", (0..count2).map(|_| pos_b.clone()).collect());
        assert!(matches!(
            merge_geometries(&[&a, &b], false),
            Err(Error::MergeGeometry { .. })
        ));
    }

    // Merges compatible morph targets.
    let mut g1 = square_with_morph();
    let mut g2 = square_with_morph();
    for (i, geometry) in [&mut g1, &mut g2].into_iter().enumerate() {
        let pos = geometry.position().unwrap().clone();
        geometry.set_attribute("normal", pos.clone());
        let mut morph_pos = geometry.get_morph_attribute("position").unwrap().to_vec();
        morph_pos.push(pos.clone());
        for (j, attr) in morph_pos.iter().enumerate() {
            attr.array_mut().fill(((i + 1) * 10 + j) as f32);
        }
        geometry.set_morph_attribute("position", morph_pos);
        let morph_norm = geometry.normal().unwrap().clone();
        morph_norm.array_mut().fill(((i + 1) * 10) as f32);
        geometry.set_morph_attribute("normal", vec![morph_norm]);
    }
    let merged = merge_geometries(&[&g1, &g2], false).unwrap();
    assert_eq!(merged.position().unwrap().count(), 8);
    let morph_keys: Vec<&str> = merged.morph_attributes().map(|(k, _)| k).collect();
    assert_eq!(morph_keys, vec!["position", "normal"]);
    for (name, list) in g1.morph_attributes() {
        let merged_list = merged.get_morph_attribute(name).unwrap();
        assert_eq!(merged_list.len(), list.len());
        for (t, merged_attr) in merged_list.iter().enumerate() {
            assert_eq!(
                merged_attr.count(),
                merged.get_attribute(name).unwrap().count()
            );
            let mut expected = g1.get_morph_attribute(name).unwrap()[t].array().clone();
            expected.extend_from_slice(&g2.get_morph_attribute(name).unwrap()[t].array());
            assert_eq!(*merged_attr.array(), expected);
        }
    }

    // Merges geometries without morph attributes.
    let mut plain = BufferGeometry::new();
    plain.set_attribute("position", g1.position().unwrap().clone());
    let merged_plain = merge_geometries(&[&plain, &plain], false).unwrap();
    assert_eq!(merged_plain.position().unwrap().count(), 8);
    assert_eq!(merged_plain.morph_attributes().count(), 0);

    // Merges geometries with empty morph target arrays.
    let mut empty_morph = square_with_morph();
    empty_morph.set_morph_attribute("position", vec![]);
    let merged_empty = merge_geometries(&[&empty_morph, &empty_morph], false).unwrap();
    assert_eq!(merged_empty.position().unwrap().count(), 8);
    assert_eq!(merged_empty.morph_attributes().count(), 0);
}

#[test]
fn qunit_merge_vertices_cases() {
    // Can handle morphAttributes without crashing.
    let geometry = square_with_morph();
    let indexed = merge_vertices_default(&geometry).unwrap();
    assert_eq!(
        *indexed.get_morph_attribute("position").unwrap()[0].array(),
        *geometry.get_morph_attribute("position").unwrap()[0].array()
    );
    assert!(indexed.index.is_some());

    // Preserves distinct vertices with zero tolerance.
    let mut g = BufferGeometry::new();
    g.set_attribute(
        "position",
        BufferAttribute::new(vec![11.0, 0.0, 0.0, 12.0, 0.0, 0.0, 11.0, 0.0, 0.0], 3),
    );
    let merged = merge_vertices(&g, 0.0).unwrap();
    assert_eq!(merged.position().unwrap().count(), 2);
    assert_eq!(index_vec(&merged), Some(vec![0, 1, 0]));

    // Preserves interleaved attributes and shared interleaved buffers.
    let mut interleaved = BufferGeometry::new();
    let shared = Rc::new(InterleavedBuffer::new(
        vec![
            0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            1.0,
        ],
        6,
    ));
    interleaved.set_attribute(
        "position",
        BufferAttribute::interleaved(shared.clone(), 3, 0, false),
    );
    interleaved.set_attribute("normal", BufferAttribute::interleaved(shared, 3, 3, false));
    let morph_buf = Rc::new(InterleavedBuffer::new(
        vec![0.0, 1.0, 0.0, 9.0, 1.0, 1.0, 0.0, 9.0, 0.0, 1.0, 0.0, 9.0],
        4,
    ));
    interleaved.set_morph_attribute(
        "position",
        vec![BufferAttribute::interleaved(morph_buf, 3, 0, false)],
    );

    let out = merge_vertices_default(&interleaved).unwrap();
    assert_eq!(index_vec(&out), Some(vec![0, 1, 0]));
    let pos = out.position().unwrap();
    let norm = out.normal().unwrap();
    let morph_pos = &out.get_morph_attribute("position").unwrap()[0];
    assert!(pos.is_interleaved() && norm.is_interleaved());
    assert!(Rc::ptr_eq(
        pos.data_buffer().unwrap(),
        norm.data_buffer().unwrap()
    ));
    assert_eq!(pos.data_buffer().unwrap().stride(), 6);
    assert_eq!(norm.offset(), 3);
    assert!(morph_pos.is_interleaved());
    assert_eq!(morph_pos.data_buffer().unwrap().stride(), 4);
    assert_eq!(components(pos), vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(components(norm), vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    assert_eq!(components(morph_pos), vec![0.0, 1.0, 0.0, 1.0, 1.0, 0.0]);
}

#[test]
fn empty_and_edge_errors_return_merge_geometry_error() {
    assert!(matches!(
        merge_geometries(&[], false),
        Err(Error::MergeGeometry { .. })
    ));
    assert!(matches!(
        merge_attributes(&[]),
        Err(Error::MergeGeometry { .. })
    ));

    // Indexed geometry without position attribute returns Err instead of panicking.
    let mut no_pos = BufferGeometry::new();
    no_pos.set_attribute("uv", BufferAttribute::new(vec![0.0, 0.0, 1.0, 1.0], 2));
    no_pos.set_index(&[0, 1]);
    assert!(matches!(
        merge_geometries(&[&no_pos], false),
        Err(Error::MergeGeometry { .. })
    ));

    // item_size == 0 returns Err instead of dividing by zero.
    let zero_size = BufferAttribute::new(vec![], 0);
    assert!(matches!(
        merge_attributes(&[&zero_size]),
        Err(Error::MergeGeometry { .. })
    ));

    // Geometry with neither an index nor a position attribute returns Err in merge_vertices.
    let empty = BufferGeometry::new();
    assert!(matches!(
        merge_vertices_default(&empty),
        Err(Error::MergeGeometry { .. })
    ));
    let mut uv_only = BufferGeometry::new();
    uv_only.set_attribute("uv", BufferAttribute::new(vec![0.0, 0.0, 1.0, 1.0], 2));
    assert!(matches!(
        merge_vertices_default(&uv_only),
        Err(Error::MergeGeometry { .. })
    ));
}

/// The two inputs' bits back to back, as three.js' `Uint16Array` gives them:
/// ±Infinity, NaN and subnormals, `normalized` or not.
#[test]
fn interleaved_f16_keeps_its_bits() {
    let first = [0x7c00, 0x3e00, 0x7e01];
    let second = [0xfc00, 0x3c00, 0x0001];
    for normalized in [false, true] {
        let [a, b] = [first, second].map(|bits| {
            let buffer = InterleavedBuffer::new(TypedArray::F16(bits.to_vec()), 3);
            BufferAttribute::interleaved(Rc::new(buffer), 3, 0, normalized)
        });
        let merged = merge_attributes(&[&a, &b]).unwrap();
        assert_eq!(
            *merged.data(),
            TypedArray::F16([first, second].concat()),
            "normalized: {normalized}"
        );
    }
}

fn index_vec(geometry: &BufferGeometry) -> Option<Vec<u32>> {
    geometry.index.as_ref().map(|idx| match &*idx.data() {
        TypedArray::U16(v) => v.iter().map(|&x| x as u32).collect(),
        TypedArray::U32(v) => v.clone(),
        other => panic!("unexpected index array kind {:?}", other.kind()),
    })
}

fn components(attr: &BufferAttribute) -> Vec<f64> {
    (0..attr.count())
        .flat_map(|i| (0..attr.item_size).map(move |c| attr.get_component(i, c)))
        .collect()
}

fn parse_typed_array(kind: &str, raw: &[Value]) -> TypedArray {
    match kind {
        "F32" => TypedArray::F32(
            raw.iter()
                .map(|v| f32::from_bits(v.as_u64().unwrap() as u32))
                .collect(),
        ),
        "F16" => TypedArray::F16(raw.iter().map(|v| v.as_u64().unwrap() as u16).collect()),
        "F64" => TypedArray::F64(raw.iter().map(|v| v.as_f64().unwrap()).collect()),
        "I8" => TypedArray::I8(raw.iter().map(|v| v.as_i64().unwrap() as i8).collect()),
        "U8" => TypedArray::U8(raw.iter().map(|v| v.as_u64().unwrap() as u8).collect()),
        "U8Clamped" => {
            TypedArray::U8Clamped(raw.iter().map(|v| v.as_u64().unwrap() as u8).collect())
        }
        "I16" => TypedArray::I16(raw.iter().map(|v| v.as_i64().unwrap() as i16).collect()),
        "U16" => TypedArray::U16(raw.iter().map(|v| v.as_u64().unwrap() as u16).collect()),
        "I32" => TypedArray::I32(raw.iter().map(|v| v.as_i64().unwrap() as i32).collect()),
        "U32" => TypedArray::U32(raw.iter().map(|v| v.as_u64().unwrap() as u32).collect()),
        other => panic!("unexpected typed array kind {other}"),
    }
}

fn parse_attribute(
    value: &Value,
    buffers: &mut HashMap<usize, Rc<InterleavedBuffer>>,
) -> BufferAttribute {
    let kind = value["kind"].as_str().unwrap();
    let item_size = value["itemSize"].as_u64().unwrap() as usize;
    let normalized = value["normalized"].as_bool().unwrap();
    let instanced = value["instanced"].as_bool().unwrap_or(false);
    let raw = value["raw"].as_array().unwrap();
    if let Some(interleaved) = value["interleaved"].as_object() {
        let buffer_id = interleaved["bufferId"].as_u64().unwrap() as usize;
        let stride = interleaved["stride"].as_u64().unwrap() as usize;
        let offset = interleaved["offset"].as_u64().unwrap() as usize;
        let data = buffers
            .entry(buffer_id)
            .or_insert_with(|| {
                Rc::new(InterleavedBuffer::new(parse_typed_array(kind, raw), stride))
            })
            .clone();
        BufferAttribute::interleaved(data, item_size, offset, normalized)
    } else if instanced {
        BufferAttribute::from_typed_instanced(parse_typed_array(kind, raw), item_size, normalized)
    } else {
        BufferAttribute::from_typed(parse_typed_array(kind, raw), item_size, normalized)
    }
}

fn parse_geometry(value: &Value) -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    let mut buffers = HashMap::new();
    for entry in value["attributes"].as_array().unwrap() {
        let pair = entry.as_array().unwrap();
        let name = pair[0].as_str().unwrap();
        let attr = parse_attribute(&pair[1], &mut buffers);
        geometry.set_attribute(name, attr);
    }
    for entry in value["morphAttributes"].as_array().unwrap() {
        let pair = entry.as_array().unwrap();
        let name = pair[0].as_str().unwrap();
        let list: Vec<BufferAttribute> = pair[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| parse_attribute(a, &mut buffers))
            .collect();
        geometry.set_morph_attribute(name, list);
    }
    if !value["index"].is_null() {
        let idx_attr = parse_attribute(&value["index"], &mut buffers);
        geometry.set_index_attribute(idx_attr);
    }
    geometry.morph_targets_relative = value["morphTargetsRelative"].as_bool().unwrap();
    for g in value["groups"].as_array().unwrap() {
        let arr = g.as_array().unwrap();
        geometry.add_group(
            arr[0].as_u64().unwrap() as usize,
            arr[1].as_u64().unwrap() as usize,
            arr[2].as_u64().unwrap() as usize,
        );
    }
    let dr = value["drawRange"].as_array().unwrap();
    geometry.draw_range.set(DrawRange {
        start: dr[0].as_u64().unwrap() as usize,
        count: dr[1].as_u64().map(|n| n as usize),
    });
    geometry
}

fn array_kind_str(kind: ArrayKind) -> &'static str {
    match kind {
        ArrayKind::F32 => "F32",
        ArrayKind::F16 => "F16",
        ArrayKind::F64 => "F64",
        ArrayKind::I8 => "I8",
        ArrayKind::U8 => "U8",
        ArrayKind::U8Clamped => "U8Clamped",
        ArrayKind::I16 => "I16",
        ArrayKind::U16 => "U16",
        ArrayKind::I32 => "I32",
        ArrayKind::U32 => "U32",
    }
}

fn check_attribute(
    actual: &BufferAttribute,
    expected: &Value,
    buffer_map: &mut HashMap<usize, usize>,
    allow_f16_as_u16: bool,
    label: &str,
) {
    let expected_kind = expected["kind"].as_str().unwrap();
    let expected_item_size = expected["itemSize"].as_u64().unwrap() as usize;
    let expected_normalized = expected["normalized"].as_bool().unwrap();
    let expected_count = expected["count"].as_u64().unwrap() as usize;

    let kind_ok = array_kind_str(actual.kind()) == expected_kind
        // three.js' mergeAttributes drops the Float16BufferAttribute subclass
        // (returning a plain BufferAttribute over Uint16Array); three-rs keeps
        // ArrayKind::F16 with the exact same binary16 bits.
        || (allow_f16_as_u16 && actual.kind() == ArrayKind::F16 && expected_kind == "U16");
    assert!(
        kind_ok,
        "{label}: kind mismatch: actual {:?} vs expected {expected_kind}",
        actual.kind()
    );
    assert_eq!(actual.item_size, expected_item_size, "{label}: item_size");
    assert_eq!(
        actual.normalized, expected_normalized,
        "{label}: normalized"
    );
    assert_eq!(actual.count(), expected_count, "{label}: count");
    assert_eq!(
        actual.is_instanced(),
        expected["instanced"].as_bool().unwrap(),
        "{label}: instanced"
    );

    if let Some(interleaved) = expected["interleaved"].as_object() {
        let data = actual
            .data_buffer()
            .unwrap_or_else(|| panic!("{label}: expected interleaved attribute"));
        assert_eq!(
            data.stride(),
            interleaved["stride"].as_u64().unwrap() as usize,
            "{label}: stride"
        );
        assert_eq!(
            actual.offset(),
            interleaved["offset"].as_u64().unwrap() as usize,
            "{label}: offset"
        );
        let expected_buf_id = interleaved["bufferId"].as_u64().unwrap() as usize;
        let seen_actual_id = *buffer_map.entry(expected_buf_id).or_insert(data.id());
        assert_eq!(
            data.id(),
            seen_actual_id,
            "{label}: interleaved buffer sharing mismatch"
        );
    } else {
        assert!(
            !actual.is_interleaved(),
            "{label}: expected non-interleaved attribute"
        );
    }

    let expected_raw = expected["raw"].as_array().unwrap();
    let actual_data = actual.data();
    match &*actual_data {
        TypedArray::F32(v) => {
            assert_eq!(v.len(), expected_raw.len(), "{label}: f32 len");
            for (i, (&a, b_val)) in v.iter().zip(expected_raw).enumerate() {
                let b_bits = b_val.as_u64().unwrap() as u32;
                if a.is_nan() && f32::from_bits(b_bits).is_nan() {
                    continue;
                }
                assert_eq!(a.to_bits(), b_bits, "{label}: f32 word {i}");
            }
        }
        TypedArray::F16(v) | TypedArray::U16(v) => {
            let exp: Vec<u16> = expected_raw
                .iter()
                .map(|x| x.as_u64().unwrap() as u16)
                .collect();
            assert_eq!(*v, exp, "{label}: u16/f16 elements");
        }
        TypedArray::F64(v) => {
            let exp: Vec<f64> = expected_raw.iter().map(|x| x.as_f64().unwrap()).collect();
            assert_eq!(*v, exp, "{label}: f64 elements");
        }
        TypedArray::I8(v) => {
            let exp: Vec<i8> = expected_raw
                .iter()
                .map(|x| x.as_i64().unwrap() as i8)
                .collect();
            assert_eq!(*v, exp, "{label}: i8 elements");
        }
        TypedArray::U8(v) | TypedArray::U8Clamped(v) => {
            let exp: Vec<u8> = expected_raw
                .iter()
                .map(|x| x.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(*v, exp, "{label}: u8 elements");
        }
        TypedArray::I16(v) => {
            let exp: Vec<i16> = expected_raw
                .iter()
                .map(|x| x.as_i64().unwrap() as i16)
                .collect();
            assert_eq!(*v, exp, "{label}: i16 elements");
        }
        TypedArray::I32(v) => {
            let exp: Vec<i32> = expected_raw
                .iter()
                .map(|x| x.as_i64().unwrap() as i32)
                .collect();
            assert_eq!(*v, exp, "{label}: i32 elements");
        }
        TypedArray::U32(v) => {
            let exp: Vec<u32> = expected_raw
                .iter()
                .map(|x| x.as_u64().unwrap() as u32)
                .collect();
            assert_eq!(*v, exp, "{label}: u32 elements");
        }
    }
}

fn check_geometry(actual: &BufferGeometry, expected: &Value, allow_f16_as_u16: bool, label: &str) {
    let mut buffer_map = HashMap::new();

    if expected["index"].is_null() {
        assert!(actual.index.is_none(), "{label}: expected no index");
    } else {
        let actual_index = actual
            .index
            .as_ref()
            .unwrap_or_else(|| panic!("{label}: expected index"));
        check_attribute(
            actual_index,
            &expected["index"],
            &mut buffer_map,
            false,
            &format!("{label}.index"),
        );
    }

    assert_eq!(
        actual.morph_targets_relative,
        expected["morphTargetsRelative"].as_bool().unwrap(),
        "{label}: morphTargetsRelative"
    );

    let expected_groups: Vec<Group> = expected["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            let arr = g.as_array().unwrap();
            Group {
                start: arr[0].as_u64().unwrap() as usize,
                count: arr[1].as_u64().unwrap() as usize,
                material_index: arr[2].as_u64().unwrap() as usize,
            }
        })
        .collect();
    assert_eq!(actual.groups, expected_groups, "{label}: groups");

    let dr = expected["drawRange"].as_array().unwrap();
    let expected_draw_range = DrawRange {
        start: dr[0].as_u64().unwrap() as usize,
        count: dr[1].as_u64().map(|n| n as usize),
    };
    assert_eq!(
        actual.draw_range.get(),
        expected_draw_range,
        "{label}: drawRange"
    );

    // Check attribute names and order verbatim.
    let expected_attrs = expected["attributes"].as_array().unwrap();
    let actual_attrs: Vec<(&str, &BufferAttribute)> = actual.attributes().collect();
    assert_eq!(
        actual_attrs.len(),
        expected_attrs.len(),
        "{label}: attribute count"
    );
    for ((actual_name, actual_attr), expected_entry) in actual_attrs.iter().zip(expected_attrs) {
        let pair = expected_entry.as_array().unwrap();
        let expected_name = pair[0].as_str().unwrap();
        assert_eq!(*actual_name, expected_name, "{label}: attribute order/name");
        check_attribute(
            actual_attr,
            &pair[1],
            &mut buffer_map,
            allow_f16_as_u16,
            &format!("{label}.attributes.{actual_name}"),
        );
    }

    // Check morph attribute names, target counts and order verbatim.
    let expected_morphs = expected["morphAttributes"].as_array().unwrap();
    let actual_morphs: Vec<(&str, &[BufferAttribute])> = actual.morph_attributes().collect();
    assert_eq!(
        actual_morphs.len(),
        expected_morphs.len(),
        "{label}: morph attribute count"
    );
    for ((actual_name, actual_list), expected_entry) in actual_morphs.iter().zip(expected_morphs) {
        let pair = expected_entry.as_array().unwrap();
        let expected_name = pair[0].as_str().unwrap();
        assert_eq!(
            *actual_name, expected_name,
            "{label}: morph attribute order/name"
        );
        let expected_list = pair[1].as_array().unwrap();
        assert_eq!(
            actual_list.len(),
            expected_list.len(),
            "{label}.morphAttributes.{actual_name}: target count"
        );
        for (t, (a_attr, e_attr)) in actual_list.iter().zip(expected_list).enumerate() {
            check_attribute(
                a_attr,
                e_attr,
                &mut buffer_map,
                allow_f16_as_u16,
                &format!("{label}.morphAttributes.{actual_name}[{t}]"),
            );
        }
    }
}

#[test]
fn merge_geometries_and_merge_vertices_match_three_js() {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/utils/BufferGeometryUtils.js")
        .is_file()
    {
        assert!(
            std::env::var_os("CI").is_none(),
            "missing three.js at {}",
            three.display()
        );
        eprintln!("skipped BufferGeometryUtils oracle: set THREE_JS_DIR");
        return;
    }
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/buffer_geometry_utils_reference.mjs");
    let output = match Command::new("node").arg(script).arg(three).output() {
        Ok(output) => output,
        Err(err)
            if err.kind() == std::io::ErrorKind::NotFound && std::env::var_os("CI").is_none() =>
        {
            eprintln!("skipped BufferGeometryUtils oracle: install Node");
            return;
        }
        Err(err) => panic!("cannot run Three.js oracle: {err}"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let data: Value = serde_json::from_slice(&output.stdout).unwrap();

    // 1. mergeGeometries
    let merge_cases = data["mergeCases"].as_array().unwrap();
    assert_eq!(merge_cases.len(), 25);
    for case in merge_cases {
        let name = case["name"].as_str().unwrap();
        let use_groups = case["useGroups"].as_bool().unwrap();
        let geos: Vec<BufferGeometry> = case["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(parse_geometry)
            .collect();
        let refs: Vec<&BufferGeometry> = geos.iter().collect();
        let actual = merge_geometries(&refs, use_groups);
        if case["result"].is_null() {
            let err = actual.expect_err(&format!(
                "mergeGeometries({name}): expected Err(Error::MergeGeometry), got Ok"
            ));
            assert!(
                matches!(err, Error::MergeGeometry { .. }),
                "mergeGeometries({name}): unexpected error variant {err:?}"
            );
            let expected_err = case["error"].as_str().unwrap();
            assert_eq!(
                err.to_string(),
                expected_err,
                "mergeGeometries({name}): error text mismatch"
            );
        } else {
            let merged = actual.unwrap_or_else(|e| panic!("mergeGeometries({name}) failed: {e}"));
            check_geometry(
                &merged,
                &case["result"],
                true,
                &format!("mergeGeometries({name})"),
            );
        }
    }

    // 2. mergeGeometries 65535 index-array-type boundary cases
    let index_limit_cases = data["indexLimitCases"].as_array().unwrap();
    assert_eq!(index_limit_cases.len(), 2);
    for case in index_limit_cases {
        let name = case["name"].as_str().unwrap();
        let count_a = case["countA"].as_u64().unwrap() as usize;
        let count_b = case["countB"].as_u64().unwrap() as usize;
        let mut g_a = BufferGeometry::new();
        g_a.set_attribute("position", BufferAttribute::new(vec![0.0; count_a * 3], 3));
        g_a.set_index(&[0, 1, (count_a - 1) as u32]);
        let mut g_b = BufferGeometry::new();
        g_b.set_attribute("position", BufferAttribute::new(vec![0.0; count_b * 3], 3));
        g_b.set_index(&[0, 1, (count_b - 1) as u32]);

        let merged = merge_geometries(&[&g_a, &g_b], true)
            .unwrap_or_else(|e| panic!("indexLimit({name}) failed: {e}"));
        let idx = merged.index.as_ref().unwrap();
        assert_eq!(
            array_kind_str(idx.kind()),
            case["indexKind"].as_str().unwrap(),
            "indexLimit({name}): index array kind"
        );
        let expected_vals: Vec<u32> = case["indexValues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        assert_eq!(
            index_vec(&merged),
            Some(expected_vals),
            "indexLimit({name}): index values"
        );
    }

    // 3. mergeAttributes
    let attr_cases = data["attrCases"].as_array().unwrap();
    assert_eq!(attr_cases.len(), 7);
    for case in attr_cases {
        let name = case["name"].as_str().unwrap();
        let attrs: Vec<BufferAttribute> = case["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| parse_attribute(a, &mut HashMap::new()))
            .collect();
        let refs: Vec<&BufferAttribute> = attrs.iter().collect();
        let actual = merge_attributes(&refs);
        if case["result"].is_null() {
            let err = actual.expect_err(&format!(
                "mergeAttributes({name}): expected Err(Error::MergeGeometry), got Ok"
            ));
            assert!(
                matches!(err, Error::MergeGeometry { .. }),
                "mergeAttributes({name}): unexpected error variant {err:?}"
            );
            let expected_err = case["error"].as_str().unwrap();
            assert_eq!(
                err.to_string(),
                expected_err,
                "mergeAttributes({name}): error text mismatch"
            );
        } else {
            let merged = actual.unwrap_or_else(|e| panic!("mergeAttributes({name}) failed: {e}"));
            check_attribute(
                &merged,
                &case["result"],
                &mut HashMap::new(),
                true,
                &format!("mergeAttributes({name})"),
            );
        }
    }

    // 4. mergeVertices
    let vertex_cases = data["vertexCases"].as_array().unwrap();
    assert_eq!(vertex_cases.len(), 28);
    for case in vertex_cases {
        let name = case["name"].as_str().unwrap();
        let input = parse_geometry(&case["input"]);
        let actual = if case["tolerance"].is_null() {
            merge_vertices_default(&input)
        } else if let Some(s) = case["tolerance"].as_str() {
            match s {
                "Infinity" => merge_vertices(&input, f64::INFINITY),
                "NaN" => merge_vertices(&input, f64::NAN),
                other => panic!("unexpected tolerance string {other}"),
            }
        } else {
            merge_vertices(&input, case["tolerance"].as_f64().unwrap())
        }
        .unwrap_or_else(|e| panic!("mergeVertices({name}) failed: {e}"));
        check_geometry(
            &actual,
            &case["result"],
            false,
            &format!("mergeVertices({name})"),
        );
    }

    // 5. mergeVertices 65535 index-array-type boundary cases
    let vertex_limit_cases = data["vertexIndexLimitCases"].as_array().unwrap();
    assert_eq!(vertex_limit_cases.len(), 2);
    for case in vertex_limit_cases {
        let name = case["name"].as_str().unwrap();
        let count = case["count"].as_u64().unwrap() as usize;
        let mut g = BufferGeometry::new();
        g.set_attribute(
            "position",
            BufferAttribute::uint32((0..count as u32).collect(), 1, false),
        );
        let merged =
            merge_vertices(&g, 0.1).unwrap_or_else(|e| panic!("vertexLimit({name}) failed: {e}"));
        let idx = merged.index.as_ref().unwrap();
        assert_eq!(
            array_kind_str(idx.kind()),
            case["indexKind"].as_str().unwrap(),
            "vertexLimit({name}): index array kind"
        );
        assert_eq!(
            idx.count(),
            case["indexCount"].as_u64().unwrap() as usize,
            "vertexLimit({name}): index count"
        );
        assert_eq!(
            idx.get_x(0) as u64,
            case["firstIndex"].as_u64().unwrap(),
            "vertexLimit({name}): first index"
        );
        assert_eq!(
            idx.get_x(idx.count() - 1) as u64,
            case["lastIndex"].as_u64().unwrap(),
            "vertexLimit({name}): last index"
        );
    }
}
