//! Tests for glTF camera loading in `GltfLoader`, checked against three.js r188
//! via `tools/gltf_cameras_reference.mjs`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use three_rs::cameras::RenderCamera;
use three_rs::core::ObjectRef;
use three_rs::loaders::GltfLoader;
use three_rs::testing::three_js_dir;

fn three_reference(gltf_json: &Value) -> Value {
    let dir = three_js_dir();
    assert!(
        dir.exists(),
        "THREE_JS_DIR does not exist: {}",
        dir.display()
    );
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/gltf_cameras_reference.mjs");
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
        "gltf_cameras_reference.mjs failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("valid JSON from reference script")
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() < tol
}

#[test]
fn perspective_and_orthographic_cameras_match_three_r188() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "cameras": [
            {
                "name": "MainCam",
                "type": "perspective",
                "perspective": {
                    "aspectRatio": 1.5,
                    "yfov": std::f64::consts::FRAC_PI_4,
                    "znear": 0.1,
                    "zfar": 500.0
                },
                "extras": { "tag": "hero" }
            },
            {
                "type": "perspective",
                "perspective": {
                    "yfov": 1.0,
                    "znear": 0.0
                }
            },
            {
                "name": "OrthoCam",
                "type": "orthographic",
                "orthographic": {
                    "xmag": 4.0,
                    "ymag": 3.0,
                    "znear": 0.5,
                    "zfar": 100.0
                }
            }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2] }],
        "nodes": [
            { "name": "CamNode0", "translation": [0.0, 2.0, 5.0], "camera": 0 },
            { "translation": [1.0, 0.0, 0.0], "camera": 1 },
            { "name": "OrthoNode", "translation": [0.0, 10.0, 0.0], "camera": 2 }
        ]
    });

    let reference = three_reference(&doc);
    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let ref_cams = reference["cameras"].as_array().unwrap();
    assert_eq!(gltf.cameras.len(), ref_cams.len());

    for (cam, ref_cam) in gltf.cameras.iter().zip(ref_cams) {
        let node = cam.node().borrow();
        assert_eq!(node.object_type, ref_cam["type"].as_str().unwrap());
        assert_eq!(node.name, ref_cam["name"].as_str().unwrap());
        assert!(approx_eq(
            cam.near(),
            ref_cam["near"].as_f64().unwrap(),
            1e-6
        ));
        assert!(approx_eq(cam.far(), ref_cam["far"].as_f64().unwrap(), 1e-6));
        if let Some(p) = cam.as_perspective() {
            assert!(approx_eq(p.fov, ref_cam["fov"].as_f64().unwrap(), 1e-6));
            assert!(approx_eq(
                p.aspect,
                ref_cam["aspect"].as_f64().unwrap(),
                1e-6
            ));
        }
        if let Some(o) = cam.as_orthographic() {
            assert!(approx_eq(o.left, ref_cam["left"].as_f64().unwrap(), 1e-6));
            assert!(approx_eq(o.right, ref_cam["right"].as_f64().unwrap(), 1e-6));
            assert!(approx_eq(o.top, ref_cam["top"].as_f64().unwrap(), 1e-6));
            assert!(approx_eq(
                o.bottom,
                ref_cam["bottom"].as_f64().unwrap(),
                1e-6
            ));
        }
        let inv = cam.matrix_world_inverse().to_array();
        let ref_inv = ref_cam["matrixWorldInverse"].as_array().unwrap();
        for i in 0..16 {
            assert!(
                approx_eq(inv[i], ref_inv[i].as_f64().unwrap(), 1e-6),
                "matrixWorldInverse[{i}] mismatch: {} vs {}",
                inv[i],
                ref_inv[i]
            );
        }
    }

    assert_eq!(
        gltf.cameras[0].node().borrow().user_data.get("tag"),
        Some(&json!("hero"))
    );
    assert!(ObjectRef::ptr_eq(
        gltf.cameras[0].node(),
        &gltf.scene.children()[0]
    ));
    assert!(gltf.camera_for_node(&gltf.scene.children()[2]).is_some());
}

#[test]
fn shared_camera_and_missing_parameters_are_handled() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "cameras": [
            {
                "name": "SharedCam",
                "type": "perspective",
                "perspective": { "yfov": 0.8, "znear": 0.1, "zfar": 100.0 }
            },
            {
                "name": "BrokenCam",
                "type": "perspective"
            }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2] }],
        "nodes": [
            { "translation": [1.0, 0.0, 0.0], "camera": 0 },
            { "translation": [2.0, 0.0, 0.0], "camera": 0 },
            { "camera": 1 }
        ]
    });

    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    // BrokenCam was skipped with a warning; SharedCam template stays in gltf.cameras.
    assert_eq!(gltf.cameras.len(), 1);
    let children = gltf.scene.children();
    assert_eq!(children[0].borrow().name, "SharedCam_instance_1");
    assert_eq!(children[1].borrow().name, "SharedCam_instance_2");
    assert!(!ObjectRef::ptr_eq(&children[0], &children[1]));
    assert!(gltf.camera_for_node(&children[0]).is_some());
    assert!(gltf.camera_for_node(&children[1]).is_some());
}
