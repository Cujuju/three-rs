//! glTF primitive modes in `GltfLoader`, compared with three.js r188.

use std::path::PathBuf;

use serde_json::json;
use three_rs::core::Index;
use three_rs::loaders::GltfLoader;
use three_rs::objects::Payload;
use three_rs::{Error, GltfError};

#[path = "support/gltf_scene.rs"]
mod gltf_scene;
use gltf_scene::assert_matches_three;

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

/// Every mode but the line loop, with a masked, an unlit and no material, and
/// with one material under meshes, lines and points.
#[test]
fn modes_match_three() {
    for mode in [0, 1, 3, 4, 5, 6] {
        let mut document = doc_with_mode(mode);
        document["extensionsUsed"] = json!(["KHR_materials_unlit"]);
        document["materials"] = json!([
            {
                "name": "Masked",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 0.5, 0.25, 0.5],
                    "roughnessFactor": 0.3
                },
                "alphaMode": "MASK",
                "alphaCutoff": 0.3,
                "doubleSided": true
            },
            { "alphaMode": "BLEND", "extensions": { "KHR_materials_unlit": {} } }
        ]);
        document["meshes"] = json!([{
            "primitives": [
                { "attributes": { "POSITION": 0 }, "mode": mode, "material": 0 },
                { "attributes": { "POSITION": 0, "COLOR_0": 0 }, "mode": mode, "material": 1 },
                { "attributes": { "POSITION": 0, "NORMAL": 0 }, "mode": mode },
                { "attributes": { "POSITION": 0 }, "mode": mode, "material": 0 },
                { "attributes": { "POSITION": 0 }, "material": 0 }
            ]
        }]);
        assert_matches_three(&document);
    }
}

/// three builds a `LineLoop`, which its `WebGPURenderer` does not draw.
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
    assert!(matches!(&line.geometry.index, Some(Index::U16(index)) if *index == [0, 1, 2, 3, 0]));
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
