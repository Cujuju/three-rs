//! `KHR_lights_punctual` in `GltfLoader`, compared with three.js r188.

use std::path::PathBuf;

use serde_json::json;
use three_rs::loaders::GltfLoader;
use three_rs::{Error, GltfError};

#[path = "support/gltf_scene.rs"]
mod gltf_scene;
use gltf_scene::assert_matches_three;

#[test]
fn directional_point_and_spot_lights_match_three_r188() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensionsRequired": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [
                    {
                        "name": "Sun",
                        "type": "directional",
                        "color": [0.8, 0.6, 0.4],
                        "intensity": 2.5,
                        "extras": { "role": "key" }
                    },
                    {
                        "type": "point",
                        "color": [0.2, 0.4, 0.9],
                        "intensity": 10.0,
                        "range": 15.0
                    },
                    {
                        "name": "Lamp",
                        "type": "spot",
                        "intensity": 4.0,
                        "range": 25.0,
                        "spot": {
                            "innerConeAngle": 0.2,
                            "outerConeAngle": 0.8
                        }
                    },
                    {
                        "type": "spot"
                    }
                ]
            }
        },
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3] }],
        "nodes": [
            {
                "name": "SunNode",
                "translation": [1.0, 2.0, 3.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            },
            {
                "translation": [4.0, 5.0, 6.0],
                "extensions": { "KHR_lights_punctual": { "light": 1 } }
            },
            {
                "name": "LampNode",
                "extensions": { "KHR_lights_punctual": { "light": 2 } }
            },
            {
                "extensions": { "KHR_lights_punctual": { "light": 3 } }
            }
        ]
    });

    assert_matches_three(&doc);
}

#[test]
fn shared_lights_and_nodes_holding_several_objects_match_three() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [
                    {
                        "name": "SharedDir",
                        "type": "directional",
                        "intensity": 3.0,
                        "extras": { "from": "light", "kept": true }
                    },
                    { "name": "Lamp", "type": "spot", "extras": { "name": "overridden" } },
                    { "name": "Sun", "type": "point" }
                ]
            }
        },
        "buffers": [{
            "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA",
            "byteLength": 36
        }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
        "accessors": [{
            "bufferView": 0,
            "componentType": 5126,
            "count": 3,
            "type": "VEC3"
        }],
        "meshes": [{
            "name": "Tri",
            "primitives": [{ "attributes": { "POSITION": 0 } }]
        }],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 3, 5, 6, 7] }],
        "nodes": [
            {
                "translation": [1.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } },
                "extras": { "from": "node" }
            },
            {
                "name": "Combo",
                "mesh": 0,
                "translation": [-2.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } },
                "children": [2]
            },
            { "name": "Child" },
            {
                "name": "Joint",
                "extensions": { "KHR_lights_punctual": { "light": 0 } },
                "children": [4]
            },
            { "name": "JointChild" },
            {
                "name": "Named light",
                "rotation": [0.0, 0.6, 0.0, 0.8],
                "extensions": { "KHR_lights_punctual": { "light": 1 } }
            },
            { "extensions": { "KHR_lights_punctual": { "light": 2 } } },
            { "name": "Sun" }
        ],
        "skins": [{ "joints": [3, 4] }]
    });

    assert_matches_three(&doc);
}

#[test]
fn unsupported_light_type_and_missing_light_index_return_errors() {
    let bad_type = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [{ "type": "area" }]
            }
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "extensions": { "KHR_lights_punctual": { "light": 0 } } }]
    });
    let err = GltfLoader::parse(bad_type.to_string().as_bytes(), PathBuf::from("."))
        .err()
        .expect("expected UnsupportedLightType");
    assert!(matches!(
        err,
        Error::Gltf(GltfError::UnsupportedLightType(ref t)) if t == "area"
    ));

    let missing = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": { "KHR_lights_punctual": { "lights": [] } },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "extensions": { "KHR_lights_punctual": { "light": 5 } } }]
    });
    let err = GltfLoader::parse(missing.to_string().as_bytes(), PathBuf::from("."))
        .err()
        .expect("expected MissingIndex");
    assert!(matches!(
        err,
        Error::Gltf(GltfError::MissingIndex {
            kind: "light",
            index: 5
        })
    ));
}
