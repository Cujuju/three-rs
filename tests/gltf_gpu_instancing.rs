//! `EXT_mesh_gpu_instancing` in `GltfLoader`, compared with three.js r188.

use serde_json::{json, Value};

#[path = "support/gltf_scene.rs"]
mod gltf_scene;
use gltf_scene::assert_matches_three;

const UNSIGNED_BYTE: u32 = 5121;
const SHORT: u32 = 5122;
const FLOAT: u32 = 5126;

/// One buffer and the accessors into it.
#[derive(Default)]
struct Accessors {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Accessors {
    fn push(&mut self, bytes: &[u8], component: u32, kind: &str, count: usize) -> usize {
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len()
        }));
        self.bytes.extend_from_slice(bytes);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1,
            "componentType": component,
            "normalized": component != FLOAT,
            "count": count,
            "type": kind
        }));
        self.accessors.len() - 1
    }

    fn floats(&mut self, values: &[f32], kind: &str, count: usize) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.push(&bytes, FLOAT, kind, count)
    }

    fn uri(&self) -> String {
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::from("data:application/octet-stream;base64,");
        for chunk in self.bytes.chunks(3) {
            let group = chunk.iter().enumerate().fold(0, |group, (i, &byte)| {
                group | u32::from(byte) << (16 - 8 * i)
            });
            for digit in 0..4 {
                out.push(if digit <= chunk.len() {
                    DIGITS[(group >> (18 - 6 * digit)) as usize & 63] as char
                } else {
                    '='
                });
            }
        }
        out
    }
}

#[test]
fn instanced_nodes_match_three() {
    let mut data = Accessors::default();
    let triangle = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let position = data.floats(&triangle, "VEC3", 3);
    let translation = data.floats(&[1.0, 2.0, 3.0, -4.0, 5.0, 6.0], "VEC3", 2);
    let rotation = data.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.6, 0.0, 0.8], "VEC4", 2);
    let quarter = [0i16, 0, 0, 32767, 0, 23170, 0, 23170];
    let quarter: Vec<u8> = quarter.iter().flat_map(|v| v.to_le_bytes()).collect();
    let short_rotation = data.push(&quarter, SHORT, "VEC4", 2);
    let scale = data.floats(&[2.0, 2.0, 2.0, 0.5, 1.0, 1.5], "VEC3", 2);
    let color = data.floats(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0], "VEC3", 2);
    let rgba = [255u8, 0, 51, 255, 0, 128, 0, 255];
    let byte_color = data.push(&rgba, UNSIGNED_BYTE, "VEC4", 2);
    let id = data.floats(&[42.0, 99.0], "SCALAR", 2);
    let joints = data.push(&[0; 12], UNSIGNED_BYTE, "VEC4", 3);
    data.accessors[joints]["normalized"] = json!(false);
    let weights = data.floats(&[0.25; 12], "VEC4", 3);

    let instanced = |mesh: usize, attributes: Value| {
        json!({
            "mesh": mesh,
            "extensions": { "EXT_mesh_gpu_instancing": { "attributes": attributes } }
        })
    };
    let mut nodes = vec![
        instanced(
            0,
            json!({
                "TRANSLATION": translation, "ROTATION": rotation, "SCALE": scale,
                "_COLOR_0": color, "_ID": id
            }),
        ),
        instanced(
            0,
            json!({ "ROTATION": short_rotation, "_COLOR_0": byte_color }),
        ),
        // both primitives of a group
        instanced(1, json!({ "TRANSLATION": translation, "_ID": id })),
        // points and an empty list are not instanced
        instanced(2, json!({ "TRANSLATION": translation })),
        instanced(0, json!({})),
        // influences and the skin are lost
        instanced(3, json!({ "SCALE": scale })),
        instanced(4, json!({ "SCALE": scale })),
        json!({ "name": "Joint" }),
    ];
    nodes[0]["name"] = json!("Full");
    nodes[0]["translation"] = json!([9.0, 8.0, 7.0]);
    nodes[5]["weights"] = json!([0.7]);
    nodes[6]["skin"] = json!(0);

    let triangles = json!({ "attributes": { "POSITION": position } });
    let strip = json!({ "attributes": { "POSITION": position }, "mode": 5 });
    let points = json!({ "attributes": { "POSITION": position }, "mode": 0 });
    let morphed = json!({
        "attributes": { "POSITION": position },
        "targets": [{ "POSITION": position }]
    });
    let skinned = json!({
        "attributes": { "POSITION": position, "JOINTS_0": joints, "WEIGHTS_0": weights }
    });
    assert_matches_three(&json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["EXT_mesh_gpu_instancing"],
        "extensionsRequired": ["EXT_mesh_gpu_instancing"],
        "buffers": [{ "uri": data.uri(), "byteLength": data.bytes.len() }],
        "bufferViews": data.views,
        "accessors": data.accessors,
        "meshes": [
            { "name": "Mesh", "primitives": [triangles] },
            { "name": "Pair", "primitives": [triangles, strip] },
            { "name": "Points", "primitives": [points] },
            { "name": "Morphed", "weights": [0.5], "primitives": [morphed] },
            { "name": "Skinned", "primitives": [skinned] }
        ],
        "scene": 0,
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes,
        "skins": [{ "joints": [7] }]
    }));
}

/// The extension asks for equal counts. Without them three.js reads past the
/// end and gets `NaN`, which draws nothing.
#[test]
fn a_short_attribute_hides_its_instances() {
    let mut data = Accessors::default();
    let position = data.floats(&[0.0; 9], "VEC3", 3);
    let rotation = data.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], "VEC4", 2);
    let translation = data.floats(&[1.0, 2.0, 3.0], "VEC3", 1);
    assert_matches_three(&json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["EXT_mesh_gpu_instancing"],
        "buffers": [{ "uri": data.uri(), "byteLength": data.bytes.len() }],
        "bufferViews": data.views,
        "accessors": data.accessors,
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": position } }] }],
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{
            "mesh": 0,
            "extensions": { "EXT_mesh_gpu_instancing": {
                "attributes": { "ROTATION": rotation, "TRANSLATION": translation }
            } }
        }]
    }));
}
