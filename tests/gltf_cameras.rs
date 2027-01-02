//! Cameras in `GltfLoader`, compared with three.js r188.

use std::path::PathBuf;

use serde_json::json;
use three_rs::core::ObjectRef;
use three_rs::loaders::GltfLoader;

#[path = "support/gltf_scene.rs"]
mod gltf_scene;
use gltf_scene::assert_matches_three;

#[test]
fn cameras_match_three() {
    let perspective = |name: &str| {
        json!({
            "name": name,
            "type": "perspective",
            "perspective": { "aspectRatio": 1.5, "yfov": 0.8, "znear": 0.1, "zfar": 500.0 },
            "extras": { "from": "camera", "kept": true }
        })
    };
    assert_matches_three(&json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": { "lights": [{ "name": "Lamp", "type": "point" }] }
        },
        "cameras": [
            perspective("Shared"),
            // three's defaults for `aspectRatio`, `znear` and `zfar`
            { "type": "perspective", "perspective": { "yfov": 1.0, "znear": 0.0 } },
            {
                "name": "Orthographic",
                "type": "orthographic",
                "orthographic": { "xmag": 4.0, "ymag": 3.0, "znear": 0.5, "zfar": 100.0 }
            },
            perspective("Unused"),
            perspective("Joint camera"),
            perspective("With light")
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3, 4, 6] }],
        "nodes": [
            { "camera": 0, "translation": [1.0, 2.0, 3.0] },
            { "name": "Second", "camera": 0, "extras": { "from": "node" } },
            { "camera": 1, "scale": [2.0, 2.0, 2.0] },
            { "name": "Top", "camera": 2, "rotation": [0.0, 0.6, 0.0, 0.8] },
            { "name": "Joint", "camera": 4, "children": [5] },
            { "name": "Joint child" },
            {
                "name": "Both",
                "camera": 5,
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            }
        ],
        "skins": [{ "joints": [4, 5] }]
    }));
}

/// The camera of a node follows it, and three.js cannot load a node whose
/// camera lacks its parameters.
#[test]
fn cameras_are_their_nodes() {
    let document = json!({
        "asset": { "version": "2.0" },
        "cameras": [
            { "type": "perspective" },
            { "type": "perspective", "perspective": { "yfov": 0.8, "znear": 0.1 } }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1] }],
        "nodes": [
            { "name": "No camera", "camera": 0 },
            { "name": "Camera", "camera": 1, "translation": [0.0, 2.0, 5.0] }
        ]
    });
    let gltf = GltfLoader::parse(document.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let nodes = gltf.scene.children();

    assert_eq!(gltf.cameras.len(), 1);
    assert!(ObjectRef::ptr_eq(gltf.cameras[0].node(), &nodes[1]));
    assert!(gltf.camera_for_node(&nodes[0]).is_none());

    let inverse = match &gltf.cameras[0] {
        three_rs::loaders::GltfCamera::Perspective(camera) => camera.matrix_world_inverse,
        three_rs::loaders::GltfCamera::Orthographic { .. } => unreachable!(),
    };
    assert_eq!(inverse.to_array()[12..15], [0.0, -2.0, -5.0]);
}
