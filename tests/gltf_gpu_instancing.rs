//! Tests for `EXT_mesh_gpu_instancing` in `GltfLoader`.

use std::path::PathBuf;

use serde_json::json;
use three_rs::loaders::GltfLoader;
use three_rs::math::{Matrix4, Quaternion, Vector3};
use three_rs::objects::Payload;

fn encode_f32s_base64(values: &[f32]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for &v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    format!("data:application/octet-stream;base64,{out}")
}

#[test]
fn ext_mesh_gpu_instancing_builds_instanced_mesh_with_trs_color_and_custom_attr() {
    // Buffer layout:
    // 0..36   : 3 VEC3 mesh positions (9 f32)
    // 36..60  : 2 VEC3 translations (6 f32)
    // 60..92  : 2 VEC4 rotations (8 f32)
    // 92..116 : 2 VEC3 scales (6 f32)
    // 116..140: 2 VEC3 colors (6 f32)
    // 140..148: 2 SCALAR custom ids (2 f32)
    let mut floats = Vec::new();
    floats.extend_from_slice(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    floats.extend_from_slice(&[1.0, 2.0, 3.0, -4.0, 5.0, 6.0]);
    floats.extend_from_slice(&[0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0]);
    floats.extend_from_slice(&[2.0, 2.0, 2.0, 0.5, 1.0, 1.5]);
    floats.extend_from_slice(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    floats.extend_from_slice(&[42.0, 99.0]);

    let uri = encode_f32s_base64(&floats);
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["EXT_mesh_gpu_instancing"],
        "extensionsRequired": ["EXT_mesh_gpu_instancing"],
        "buffers": [{ "uri": uri, "byteLength": floats.len() * 4 }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 24 },
            { "buffer": 0, "byteOffset": 60, "byteLength": 32 },
            { "buffer": 0, "byteOffset": 92, "byteLength": 24 },
            { "buffer": 0, "byteOffset": 116, "byteLength": 24 },
            { "buffer": 0, "byteOffset": 140, "byteLength": 8 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5126, "count": 2, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": 2, "type": "VEC4" },
            { "bufferView": 3, "componentType": 5126, "count": 2, "type": "VEC3" },
            { "bufferView": 4, "componentType": 5126, "count": 2, "type": "VEC3" },
            { "bufferView": 5, "componentType": 5126, "count": 2, "type": "SCALAR" }
        ],
        "meshes": [{
            "primitives": [{ "attributes": { "POSITION": 0 } }]
        }],
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{
            "name": "InstancedTri",
            "mesh": 0,
            "extensions": {
                "EXT_mesh_gpu_instancing": {
                    "attributes": {
                        "TRANSLATION": 1,
                        "ROTATION": 2,
                        "SCALE": 3,
                        "_COLOR_0": 4,
                        "_ID": 5
                    }
                }
            }
        }]
    });

    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let node = &gltf.scene.children()[0];
    let obj = node.borrow();
    assert_eq!(obj.object_type, "InstancedMesh");
    let Payload::InstancedMesh(instanced) = &obj.payload else {
        panic!("expected Payload::InstancedMesh");
    };
    assert_eq!(instanced.count, 2);

    let mut expected0 = Matrix4::identity();
    expected0.compose(
        &Vector3::new(1.0, 2.0, 3.0),
        &Quaternion::default(),
        &Vector3::new(2.0, 2.0, 2.0),
    );
    let mut expected1 = Matrix4::identity();
    expected1.compose(
        &Vector3::new(-4.0, 5.0, 6.0),
        &Quaternion::new(0.0, 1.0, 0.0, 0.0),
        &Vector3::new(0.5, 1.0, 1.5),
    );

    let m0 = instanced.matrix_at(0).to_array();
    let m1 = instanced.matrix_at(1).to_array();
    for i in 0..16 {
        assert!((m0[i] - expected0.to_array()[i]).abs() < 1e-5);
        assert!((m1[i] - expected1.to_array()[i]).abs() < 1e-5);
    }

    let color_attr = instanced.instance_color.as_ref().expect("instance_color");
    assert_eq!(color_attr.item_size, 3);
    assert_eq!(color_attr.array(), &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    let custom_attr = instanced
        .mesh
        .geometry
        .get_attribute("_ID")
        .expect("custom instanced attribute");
    assert_eq!(&custom_attr.array()[..], &[42.0, 99.0]);
}
