//! Compares the scenes [`GltfLoader`] and three's `GLTFLoader` build from one
//! document, the latter through `tools/gltf_scene_reference.mjs`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use three_rs::cameras::RenderCamera;
use three_rs::core::ObjectRef;
use three_rs::lights::LightKind;
use three_rs::loaders::{Gltf, GltfCamera, GltfLoader};
use three_rs::testing::three_js_dir;

fn three_reference(gltf_json: &Value) -> Value {
    let dir = three_js_dir();
    assert!(
        dir.exists(),
        "THREE_JS_DIR does not exist: {}",
        dir.display()
    );
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/gltf_scene_reference.mjs");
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
        "gltf_scene_reference.mjs failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("valid JSON from reference script")
}

/// `object` as `tools/gltf_scene_reference.mjs` prints three's.
fn describe(object: &ObjectRef, gltf: &Gltf) -> Value {
    let o = object.borrow();
    let mut out = json!({
        "type": o.object_type,
        "name": o.name,
        "position": [o.position.x, o.position.y, o.position.z],
        "quaternion": o.quaternion.to_array().to_vec(),
        "scale": [o.scale.x, o.scale.y, o.scale.z],
        "userData": o.user_data,
        "children": object.children().iter().map(|child| describe(child, gltf)).collect::<Vec<_>>(),
    });
    if let Some(light) = o.light() {
        let color = light.light.color;
        let spot = light.kind == LightKind::Spot;
        out["light"] = json!({
            "color": [color.r, color.g, color.b],
            "intensity": light.light.intensity,
            "distance": light.distance,
            "angle": spot.then_some(light.angle),
            "penumbra": spot.then_some(light.penumbra),
            "targetPosition": light.target.as_ref().map(|target| {
                let p = target.borrow().position;
                [p.x, p.y, p.z]
            }),
            "targetIsChild": light.target.as_ref().map(|target| {
                object.children().iter().any(|child| ObjectRef::ptr_eq(child, target))
            }),
        });
    }
    if let Some(camera) = gltf.camera_for_node(object) {
        out["camera"] = describe_camera(camera);
    }
    out
}

fn describe_camera(camera: &GltfCamera) -> Value {
    let perspective = camera.as_perspective();
    let orthographic = camera.as_orthographic();
    json!({
        "name": camera.node().borrow().name,
        "near": camera.near(),
        "far": camera.far(),
        "projection": camera.projection_matrix().to_array().to_vec(),
        "perspective": perspective.map(|c| [c.fov, c.aspect]),
        "orthographic": orthographic.map(|c| [c.left, c.right, c.top, c.bottom]),
    })
}

/// Loads `document` with both loaders and compares every object of the scene.
pub fn assert_matches_three(document: &Value) {
    let gltf = GltfLoader::parse(document.to_string().as_bytes(), PathBuf::from(".")).unwrap();
    let cameras: Vec<Value> = gltf.cameras.iter().map(describe_camera).collect();
    let ours = json!({ "scene": describe(&gltf.scene, &gltf), "cameras": cameras });
    assert_same("", &ours, &three_reference(document));
}

fn assert_same(path: &str, ours: &Value, three: &Value) {
    match (ours, three) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!((a - b).abs() < 1e-12, "{path}: {a}, three has {b}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: {ours}, three has {three}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                assert_same(&format!("{path}[{i}]"), a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert!(a.keys().eq(b.keys()), "{path}: {ours}, three has {three}");
            for (key, a) in a {
                assert_same(&format!("{path}.{key}"), a, &b[key]);
            }
        }
        _ => assert_eq!(ours, three, "{path}"),
    }
}
