//! Tests for primitive-key geometry deduplication (shared meshes) in `GltfLoader`.

use std::path::PathBuf;
use std::rc::Rc;

use serde_json::json;
use three_rs::loaders::GltfLoader;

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
