//! Tests for all glTF 2.0 primitive modes (`0..=6`) in `GltfLoader`.

use std::path::PathBuf;

use serde_json::json;
use three_rs::core::Index;
use three_rs::loaders::GltfLoader;
use three_rs::materials::MaterialKind;
use three_rs::objects::Payload;
use three_rs::{Error, GltfError};

// Four VEC3 float32 vertices: (0,0,0), (1,0,0), (0,1,0), (1,1,0) = 48 bytes.
const FOUR_VERTS_URI: &str = "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAACAPwAAgD8AAAAA";

fn doc_with_mode(mode: u64) -> serde_json::Value {
    json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "uri": FOUR_VERTS_URI, "byteLength": 48 }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 48 }],
        "accessors": [{
            "bufferView": 0,
            "componentType": 5126,
            "count": 4,
            "type": "VEC3"
        }],
        "materials": [{
            "pbrMetallicRoughness": { "baseColorFactor": [1.0, 0.5, 0.25, 1.0] }
        }],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "material": 0,
                "mode": mode
            }]
        }],
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": "Prim", "mesh": 0 }]
    })
}

fn index_u32s(index: &Index) -> Vec<u32> {
    match index {
        Index::U16(v) => v.iter().map(|&x| x as u32).collect(),
        Index::U32(v) => v.clone(),
    }
}

#[test]
fn points_mode_builds_points_object_with_points_material() {
    let gltf =
        GltfLoader::parse(doc_with_mode(0).to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let node = &gltf.scene.children()[0];
    let obj = node.borrow();
    assert_eq!(obj.object_type, "Points");
    let Payload::Points(points) = &obj.payload else {
        panic!("expected Payload::Points");
    };
    let mat = points.material.as_ref().expect("points material");
    assert_eq!(mat.kind, MaterialKind::Points);
    assert!(!mat.size_attenuation);
}

#[test]
fn line_loop_closes_index_ring() {
    let gltf =
        GltfLoader::parse(doc_with_mode(2).to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let node = &gltf.scene.children()[0];
    let obj = node.borrow();
    assert_eq!(obj.object_type, "Line");
    let Payload::Line(line) = &obj.payload else {
        panic!("expected Payload::Line");
    };
    assert!(!line.is_line_segments);
    assert_eq!(
        index_u32s(line.geometry.index.as_ref().unwrap()),
        vec![0, 1, 2, 3, 0]
    );
}

#[test]
fn triangle_strip_and_fan_convert_to_triangle_lists() {
    let strip =
        GltfLoader::parse(doc_with_mode(5).to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let strip_geom = strip.primitives[0].geometry.clone();
    assert_eq!(
        index_u32s(strip_geom.index.as_ref().unwrap()),
        vec![0, 1, 2, 2, 1, 3]
    );

    let fan =
        GltfLoader::parse(doc_with_mode(6).to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let fan_geom = fan.primitives[0].geometry.clone();
    assert_eq!(
        index_u32s(fan_geom.index.as_ref().unwrap()),
        vec![0, 1, 2, 0, 2, 3]
    );
}

#[test]
fn unknown_primitive_mode_returns_error() {
    let err = GltfLoader::parse(doc_with_mode(9).to_string().as_bytes(), PathBuf::from("."))
        .err()
        .expect("expected UnsupportedPrimitiveMode");
    assert!(matches!(
        err,
        Error::Gltf(GltfError::UnsupportedPrimitiveMode(ref m)) if m == "9"
    ));
}
