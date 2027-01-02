//! Tests for `KHR_lights_punctual` in `GltfLoader`, checked against three.js
//! r188 via `tools/gltf_lights_reference.mjs`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use three_rs::core::ObjectRef;
use three_rs::lights::LightKind;
use three_rs::loaders::GltfLoader;
use three_rs::testing::three_js_dir;
use three_rs::{Error, GltfError};

fn three_reference(gltf_json: &Value) -> Value {
    let dir = three_js_dir();
    assert!(
        dir.exists(),
        "THREE_JS_DIR does not exist: {}",
        dir.display()
    );
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/gltf_lights_reference.mjs");
    let mut child = Command::new("node")
        .arg(&script)
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("node must be available to run the r188 reference oracle");

    child
        .stdin
        .take()
        .unwrap()
        .write_all(gltf_json.to_string().as_bytes())
        .unwrap();

    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "gltf_lights_reference.mjs failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("valid JSON from reference script")
}

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn assert_vec3_eq(actual: [f64; 3], expected: &Value) {
    let arr = expected.as_array().unwrap();
    for i in 0..3 {
        let exp = arr[i].as_f64().unwrap();
        assert!(
            approx_eq(actual[i], exp),
            "component {i}: got {}, expected {exp}",
            actual[i]
        );
    }
}

fn find_by_name(root: &ObjectRef, name: &str) -> Option<ObjectRef> {
    if root.borrow().name == name {
        return Some(root.clone());
    }
    for child in root.children() {
        if let Some(found) = find_by_name(&child, name) {
            return Some(found);
        }
    }
    None
}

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

    let reference = three_reference(&doc);
    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    gltf.scene.update_matrix_world(true);

    let ref_children = reference["children"].as_array().unwrap();
    let rust_children = gltf.scene.children();
    assert_eq!(rust_children.len(), ref_children.len());

    for (rust_node, ref_node) in rust_children.iter().zip(ref_children) {
        let obj = rust_node.borrow();
        assert_eq!(obj.object_type, ref_node["type"].as_str().unwrap());
        assert_eq!(obj.name, ref_node["name"].as_str().unwrap());
        assert_vec3_eq(
            [obj.position.x, obj.position.y, obj.position.z],
            &ref_node["position"],
        );
        let light = obj.light().expect("expected a light payload");
        let ref_light = &ref_node["light"];
        assert_vec3_eq(
            [
                light.light.color.r,
                light.light.color.g,
                light.light.color.b,
            ],
            &ref_light["color"],
        );
        assert!(approx_eq(
            light.light.intensity,
            ref_light["intensity"].as_f64().unwrap()
        ));
        assert!(approx_eq(
            light.distance,
            ref_light["distance"].as_f64().unwrap()
        ));
        if let Some(angle) = ref_light["angle"].as_f64() {
            assert!(approx_eq(light.angle, angle));
        }
        if let Some(penumbra) = ref_light["penumbra"].as_f64() {
            assert!(approx_eq(light.penumbra, penumbra));
        }
        if let Some(target_pos) = ref_light["targetPosition"].as_array() {
            let target = light.target.as_ref().expect("light target");
            let tp = target.borrow().position;
            assert_vec3_eq([tp.x, tp.y, tp.z], &Value::Array(target_pos.clone()));
            assert_eq!(rust_node.children().len(), 1);
            assert!(ObjectRef::ptr_eq(&rust_node.children()[0], target));
        }
    }

    // Extras on light 0 were copied to user_data.
    assert_eq!(
        rust_children[0].borrow().user_data.get("role"),
        Some(&json!("key"))
    );
}

#[test]
fn shared_light_instances_and_multi_attachment_group() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [
                    { "name": "SharedDir", "type": "directional", "intensity": 3.0 }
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
        "scenes": [{ "nodes": [0, 1] }],
        "nodes": [
            {
                "translation": [1.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            },
            {
                "name": "Combo",
                "mesh": 0,
                "translation": [-2.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            }
        ]
    });

    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let children = gltf.scene.children();
    assert_eq!(children.len(), 2);

    // Node 0: shared light instance 1 directly on node.
    assert_eq!(children[0].borrow().name, "SharedDir_instance_1");
    assert_eq!(children[0].borrow().object_type, "DirectionalLight");
    let target0 = children[0]
        .borrow()
        .light()
        .unwrap()
        .target
        .clone()
        .unwrap();
    assert!(ObjectRef::ptr_eq(&children[0].children()[0], &target0));

    // Node 1: Group containing the mesh and shared light instance 2.
    assert_eq!(children[1].borrow().name, "Combo");
    assert_eq!(children[1].borrow().object_type, "Group");
    let light1 = find_by_name(&children[1], "SharedDir_instance_2").expect("cloned light child");
    assert_eq!(
        light1.borrow().light().unwrap().kind,
        LightKind::Directional
    );
    let target1 = light1.borrow().light().unwrap().target.clone().unwrap();
    assert!(ObjectRef::ptr_eq(&light1.children()[0], &target1));
    assert!(!ObjectRef::ptr_eq(&target0, &target1));
    assert!(find_by_name(&children[1], "Tri").is_some());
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
