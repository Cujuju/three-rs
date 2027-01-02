//! Shared primitives and meshes in `GltfLoader`, compared with three.js r188.

use std::path::PathBuf;
use std::rc::Rc;

use serde_json::json;
use three_rs::loaders::GltfLoader;

#[path = "support/gltf_scene.rs"]
mod gltf_scene;
use gltf_scene::assert_matches_three;

const TRI_URI: &str =
    "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA";

#[test]
fn nodes_and_meshes_with_identical_primitives_share_one_geometry() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "uri": TRI_URI, "byteLength": 36 }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }
        ],
        "materials": [
            { "pbrMetallicRoughness": { "baseColorFactor": [1.0, 0.0, 0.0, 1.0] } },
            { "pbrMetallicRoughness": { "baseColorFactor": [0.0, 1.0, 0.0, 1.0] } }
        ],
        "meshes": [
            { "name": "TriA", "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] },
            { "name": "TriB", "primitives": [{ "attributes": { "POSITION": 0 }, "material": 1 }] },
            { "name": "TriC", "primitives": [{ "attributes": { "POSITION": 1 }, "material": 0 }] }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3] }],
        "nodes": [
            { "name": "NodeA1", "mesh": 0 },
            { "name": "NodeA2", "mesh": 0 },
            { "name": "NodeB", "mesh": 1 },
            { "name": "NodeC", "mesh": 2 }
        ]
    });

    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let children = gltf.scene.children();
    let g_a1 = children[0].borrow().geometry().unwrap().clone();
    let g_a2 = children[1].borrow().geometry().unwrap().clone();
    let g_b = children[2].borrow().geometry().unwrap().clone();
    let g_c = children[3].borrow().geometry().unwrap().clone();

    // NodeA1, NodeA2 (same mesh) and NodeB (same accessors, different material)
    // all share one Rc<BufferGeometry>; NodeC (different accessor index) is distinct.
    assert!(Rc::ptr_eq(&g_a1, &g_a2));
    assert!(Rc::ptr_eq(&g_a1, &g_b));
    assert!(!Rc::ptr_eq(&g_a1, &g_c));
}

/// Accessor 0 is the triangle; 1 is its first component alone, as keyframe
/// times and weights.
#[test]
fn meshes_match_three() {
    let triangle = json!({ "attributes": { "POSITION": 0 } });
    let morphed = json!({ "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 0 }] });
    let also_normals = json!({
        "attributes": { "NORMAL": 0, "POSITION": 0 },
        "targets": [{ "POSITION": 0 }]
    });
    assert_matches_three(&json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "uri": TRI_URI, "byteLength": 36 }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 0, "componentType": 5126, "count": 1, "type": "SCALAR" }
        ],
        "meshes": [
            { "name": "Shared", "primitives": [triangle] },
            { "name": "Shared", "primitives": [triangle], "extras": { "from": "mesh", "kept": 1 } },
            { "name": "Pair", "primitives": [triangle, triangle] },
            {
                "name": "Morph",
                "weights": [0.5],
                "extras": { "targetNames": ["smile"] },
                "primitives": [morphed, also_normals]
            },
            { "primitives": [triangle] },
            { "name": "Single", "primitives": [morphed] }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3, 4, 6, 7, 8, 9, 10] }],
        "nodes": [
            { "mesh": 0 },
            { "mesh": 0, "translation": [1.0, 2.0, 3.0] },
            { "name": "Named", "mesh": 0 },
            { "name": "Extras", "mesh": 1, "extras": { "from": "node" } },
            { "mesh": 2, "children": [5] },
            { "name": "Child" },
            { "mesh": 3 },
            { "name": "Weights", "mesh": 3, "weights": [0.9] },
            { "mesh": 4 },
            { "name": "Single node", "mesh": 5 },
            { "name": "Named" }
        ],
        "animations": [{
            "samplers": [{ "input": 1, "output": 1 }],
            "channels": [
                { "sampler": 0, "target": { "node": 6, "path": "weights" } },
                { "sampler": 0, "target": { "node": 9, "path": "weights" } }
            ]
        }]
    }));
}
