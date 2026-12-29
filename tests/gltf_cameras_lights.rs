//! glTF cameras (`loadCamera`), `KHR_lights_punctual` (`GLTFLightsExtension`),
//! shared node instancing (`_markDefs` / `_getNodeRef`), unknown-extension
//! `userData` handling, unnamed-node animation binding, and morph `weights`
//! tracks on grouped meshes (`collectMorphTargets`, issue #35) — compared live
//! against three.js' own `GLTFLoader` run under node via
//! `tools/gltf_cameras_lights_reference.mjs`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::animation::AnimationMixer;
use three_rs::cameras::RenderCamera;
use three_rs::lights::LightKind;
use three_rs::loaders::{Gltf, GltfCamera, GltfLoader};
use three_rs::math::{Box3, Matrix4, Vector3};
use three_rs::{Error, GltfError, ObjectRef};

const TOLERANCE: f64 = 1e-6;

enum ReferenceInput<'a> {
    Json(&'a [u8]),
    File(&'a Path),
}

fn script() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/gltf_cameras_lights_reference.mjs")
}

fn run_reference(input: ReferenceInput<'_>, animate: Option<&str>) -> Option<Value> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/GLTFLoader.js").is_file() {
        assert!(
            std::env::var_os("CI").is_none(),
            "missing three.js at {}",
            three.display()
        );
        eprintln!("skipped glTF cameras/lights oracle: set THREE_JS_DIR");
        return None;
    }

    let mut cmd = Command::new("node");
    cmd.arg(script()).arg(&three);
    match input {
        ReferenceInput::Json(_) => {
            cmd.arg("-").stdin(Stdio::piped());
        }
        ReferenceInput::File(path) => {
            cmd.arg(path);
        }
    }
    if let Some(times) = animate {
        cmd.arg("--animate").arg(times);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err)
            if err.kind() == std::io::ErrorKind::NotFound && std::env::var_os("CI").is_none() =>
        {
            eprintln!("skipped glTF cameras/lights oracle: install Node");
            return None;
        }
        Err(err) => panic!("cannot run node: {err}"),
    };

    if let ReferenceInput::Json(bytes) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(bytes)
            .expect("write glTF JSON to node stdin");
    }

    let output = child.wait_with_output().expect("wait for node");
    assert!(
        output.status.success(),
        "reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(serde_json::from_slice(&output.stdout).expect("reference JSON"))
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn assert_close(actual: f64, expected: f64, label: &str) {
    let tol = TOLERANCE * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: port {actual} != three {expected} (tol {tol})"
    );
}

fn assert_slice_close(actual: &[f64], expected: &Value, label: &str) {
    let expected: Vec<f64> = expected
        .as_array()
        .unwrap_or_else(|| panic!("{label}: expected array"))
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (&a, &e)) in actual.iter().zip(&expected).enumerate() {
        assert_close(a, e, &format!("{label}[{i}]"));
    }
}

/// Builds a self-contained glTF 2.0 JSON document exercising:
/// - Perspective (explicit and with defaults omitted) & orthographic cameras
/// - Unused camera, shared perspective & shared orthographic cameras
/// - Point, spot (explicit, partial, default) & directional lights (explicit and defaults)
/// - Shared point, spot & directional lights across named and unnamed nodes
/// - Nested TRS and matrix transforms, plus multi-attachment nodes (mesh+light, camera+light)
/// - Non-required unknown extension on root, scene, and node; plus known unported
///   `EXT_mesh_gpu_instancing` (excluded from `gltfExtensions` as in three.js)
/// - Animations moving perspective camera, unnamed camera, orthographic camera parent,
///   point, directional, spot, and one shared spot instance
fn comprehensive_gltf_json() -> Vec<u8> {
    let half_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
    let mut bin = Vec::new();
    let push_f32s = |buf: &mut Vec<u8>, vals: &[f32]| {
        for v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    };
    // 0: times [0.0, 1.0, 2.0] (12 bytes, offset 0)
    push_f32s(&mut bin, &[0.0, 1.0, 2.0]);
    // 1: translation [0,0,0] -> [3,4,-5] -> [3,4,-5] (36 bytes, offset 12)
    push_f32s(&mut bin, &[0.0, 0.0, 0.0, 3.0, 4.0, -5.0, 3.0, 4.0, -5.0]);
    // 2: rotation identity -> 90 deg Y -> 90 deg Y (48 bytes, offset 48)
    push_f32s(
        &mut bin,
        &[
            0.0, 0.0, 0.0, 1.0, //
            0.0, half_sqrt2, 0.0, half_sqrt2, //
            0.0, half_sqrt2, 0.0, half_sqrt2,
        ],
    );
    // 3: triangle positions for the multi-attachment mesh (36 bytes, offset 96)
    push_f32s(&mut bin, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    assert_eq!(bin.len(), 132);

    // 45-degree rotation around X + translation (2, -1, 3), column-major.
    let c45 = std::f64::consts::FRAC_1_SQRT_2;
    let s45 = std::f64::consts::FRAC_1_SQRT_2;
    let rot_x_matrix = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, c45, s45, 0.0, //
        0.0, -s45, c45, 0.0, //
        2.0, -1.0, 3.0, 1.0,
    ];

    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": [
            "KHR_lights_punctual",
            "EXT_example_custom",
            "EXT_mesh_gpu_instancing"
        ],
        "extensionsRequired": [
            "KHR_lights_punctual"
        ],
        "extras": { "rootTag": "scene-pack" },
        "extensions": {
            "EXT_example_custom": { "rootFlag": true },
            "EXT_mesh_gpu_instancing": {},
            "KHR_lights_punctual": {
                "lights": [
                    {
                        "name": "Warm Point",
                        "type": "point",
                        "color": [0.25, 0.5, 0.75],
                        "intensity": 3.5,
                        "range": 12.5,
                        "extras": { "wattage": 60 }
                    },
                    {
                        "type": "point"
                    },
                    {
                        "name": "Key Spot",
                        "type": "spot",
                        "color": [1.0, 0.8, 0.4],
                        "intensity": 0.0,
                        "range": 25.0,
                        "spot": {
                            "innerConeAngle": 0.2,
                            "outerConeAngle": 0.6
                        },
                        "extras": { "rig": "key" }
                    },
                    {
                        "type": "spot"
                    },
                    {
                        "name": "PartialSpotInner",
                        "type": "spot",
                        "spot": { "innerConeAngle": 0.25 }
                    },
                    {
                        "name": "PartialSpotOuter",
                        "type": "spot",
                        "spot": { "outerConeAngle": 0.9 }
                    },
                    {
                        "name": "Sun Dir",
                        "type": "directional",
                        "color": [0.9, 0.95, 1.0],
                        "intensity": 2.25,
                        "extras": { "sun": true }
                    },
                    {
                        "type": "directional"
                    },
                    {
                        "name": "SharedPoint",
                        "type": "point",
                        "color": [0.1, 0.9, 0.2],
                        "intensity": 4.0,
                        "range": 8.0
                    },
                    {
                        "name": "SharedSpot",
                        "type": "spot",
                        "color": [0.8, 0.2, 0.9],
                        "intensity": 5.0,
                        "range": 15.0,
                        "spot": {
                            "innerConeAngle": 0.1,
                            "outerConeAngle": 0.5
                        }
                    },
                    {
                        "type": "directional",
                        "intensity": 1.5
                    }
                ]
            }
        },
        "buffers": [{
            "byteLength": bin.len(),
            "uri": format!("data:application/octet-stream;base64,{}", base64_encode(&bin))
        }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 12 },
            { "buffer": 0, "byteOffset": 12, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 48, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 96, "byteLength": 36 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "SCALAR", "min": [0.0], "max": [2.0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4" },
            { "bufferView": 3, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] }
        ],
        "meshes": [
            {
                "name": "LampBulb",
                "primitives": [{ "attributes": { "POSITION": 3 } }]
            }
        ],
        "cameras": [
            {
                "name": "Main Cam",
                "type": "perspective",
                "perspective": {
                    "aspectRatio": 1.6,
                    "yfov": std::f64::consts::FRAC_PI_4,
                    "znear": 0.1,
                    "zfar": 500.0
                },
                "extras": { "role": "hero" }
            },
            {
                "type": "perspective",
                "perspective": {
                    "yfov": 0.5
                }
            },
            {
                "name": "Ortho Cam",
                "type": "orthographic",
                "orthographic": {
                    "xmag": 4.0,
                    "ymag": 3.0,
                    "znear": 0.0,
                    "zfar": 100.0
                },
                "extras": { "role": "plan" }
            },
            {
                "name": "UnusedCam",
                "type": "perspective",
                "perspective": {
                    "yfov": 1.0,
                    "znear": 0.5
                }
            },
            {
                "name": "SharedPersp",
                "type": "perspective",
                "perspective": {
                    "aspectRatio": 2.0,
                    "yfov": 0.6,
                    "znear": 0.25,
                    "zfar": 250.0
                }
            },
            {
                "name": "SharedOrtho",
                "type": "orthographic",
                "orthographic": {
                    "xmag": 2.5,
                    "ymag": 1.5,
                    "znear": 0.1,
                    "zfar": 50.0
                }
            }
        ],
        "nodes": [
            // 0: Animated perspective camera node
            {
                "name": "AnimPerspNode",
                "camera": 0,
                "translation": [1.0, 2.0, 3.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "extras": { "nodeTag": "persp" },
                "extensions": { "EXT_example_custom": { "nodeLevel": 42 } }
            },
            // 1: Animated unnamed perspective camera with defaults omitted
            {
                "camera": 1,
                "translation": [-2.0, 0.5, 4.0]
            },
            // 2: Animated parent of orthographic camera
            {
                "name": "OrthoParent",
                "translation": [5.0, -3.0, 1.0],
                "scale": [2.0, 2.0, 2.0],
                "children": [3]
            },
            // 3: Orthographic camera nested under node 2
            {
                "name": "OrthoNode",
                "camera": 2,
                "translation": [0.0, 1.0, -2.0],
                "rotation": [0.0, c45, 0.0, c45]
            },
            // 4, 5: Shared perspective camera (one named, one unnamed)
            {
                "name": "SharedPerspA",
                "camera": 4,
                "translation": [10.0, 0.0, 0.0]
            },
            {
                "camera": 4,
                "translation": [-10.0, 0.0, 0.0]
            },
            // 6, 7: Shared orthographic camera (one named, one unnamed)
            {
                "name": "SharedOrthoA",
                "camera": 5,
                "translation": [0.0, 6.0, 0.0]
            },
            {
                "camera": 5,
                "translation": [0.0, -6.0, 0.0]
            },
            // 8: Animated explicit point light (also carries an unknown extension alongside KHR_lights_punctual)
            {
                "name": "PointNode",
                "translation": [2.0, 3.0, 4.0],
                "extensions": {
                    "KHR_lights_punctual": { "light": 0 },
                    "EXT_example_custom": { "alongsideLight": 1 }
                }
            },
            // 9: Default point light (unnamed node, no transform)
            {
                "extensions": { "KHR_lights_punctual": { "light": 1 } }
            },
            // 10: Matrix-transformed parent of animated spot light
            {
                "name": "SpotRig",
                "matrix": rot_x_matrix,
                "children": [11]
            },
            // 11: Animated explicit spot light (intensity 0)
            {
                "name": "KeySpotNode",
                "translation": [0.0, 2.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 2 } }
            },
            // 12: Default spot light (spot object omitted)
            {
                "extensions": { "KHR_lights_punctual": { "light": 3 } }
            },
            // 13, 14: Partial spot lights
            {
                "extensions": { "KHR_lights_punctual": { "light": 4 } }
            },
            {
                "extensions": { "KHR_lights_punctual": { "light": 5 } }
            },
            // 15: Animated directional light
            {
                "name": "SunNode",
                "translation": [0.0, 10.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 6 } }
            },
            // 16: Default directional light (unnamed node, no transform -> position must be 0,0,0)
            {
                "extensions": { "KHR_lights_punctual": { "light": 7 } }
            },
            // 17, 18: Shared point light (named and unnamed)
            {
                "name": "SharedPtA",
                "translation": [1.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 8 } }
            },
            {
                "translation": [-1.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 8 } }
            },
            // 19, 20: Shared spot light (one animated, one static)
            {
                "name": "SharedSpotAnim",
                "translation": [4.0, 5.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 9 } }
            },
            {
                "translation": [-4.0, 5.0, 0.0],
                "rotation": [0.0, c45, 0.0, c45],
                "extensions": { "KHR_lights_punctual": { "light": 9 } }
            },
            // 21, 22: Shared unnamed directional light
            {
                "translation": [0.0, 0.0, 7.0],
                "rotation": [c45, 0.0, 0.0, c45],
                "extensions": { "KHR_lights_punctual": { "light": 10 } }
            },
            {
                "name": "SharedDirB",
                "translation": [0.0, 0.0, -7.0],
                "extensions": { "KHR_lights_punctual": { "light": 10 } }
            },
            // 23: Multi-attachment node (mesh + light)
            {
                "name": "Fixture",
                "mesh": 0,
                "translation": [3.0, 1.0, -2.0],
                "extensions": { "KHR_lights_punctual": { "light": 8 } }
            },
            // 24: Multi-attachment node (camera + light)
            {
                "name": "CamLightRig",
                "camera": 4,
                "translation": [-3.0, 2.0, 5.0],
                "extensions": { "KHR_lights_punctual": { "light": 9 } }
            }
        ],
        "scenes": [{
            "name": "MainScene",
            "extras": { "sceneExtra": 7 },
            "extensions": { "EXT_example_custom": { "sceneFlag": "ok" } },
            "nodes": [0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24]
        }],
        "scene": 0,
        "animations": [{
            "name": "MoveAll",
            "samplers": [
                { "input": 0, "output": 1, "interpolation": "LINEAR" },
                { "input": 0, "output": 2, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 0, "path": "rotation" } },
                { "sampler": 0, "target": { "node": 1, "path": "translation" } },
                { "sampler": 0, "target": { "node": 2, "path": "translation" } },
                { "sampler": 1, "target": { "node": 2, "path": "rotation" } },
                { "sampler": 0, "target": { "node": 8, "path": "translation" } },
                { "sampler": 0, "target": { "node": 11, "path": "translation" } },
                { "sampler": 1, "target": { "node": 11, "path": "rotation" } },
                { "sampler": 0, "target": { "node": 15, "path": "translation" } },
                { "sampler": 1, "target": { "node": 15, "path": "rotation" } },
                { "sampler": 0, "target": { "node": 19, "path": "translation" } },
                { "sampler": 1, "target": { "node": 19, "path": "rotation" } }
            ]
        }]
    });

    serde_json::to_vec(&doc).unwrap()
}

fn assert_camera_matches(cam: &GltfCamera, expected: &Value, label: &str) {
    let node = cam.node().borrow();
    assert_eq!(
        node.object_type,
        expected["type"].as_str().unwrap(),
        "{label} type"
    );
    assert_eq!(
        node.name,
        expected["name"].as_str().unwrap(),
        "{label} name"
    );
    assert_eq!(
        cam.node().parent().is_some(),
        expected["has_parent"].as_bool().unwrap(),
        "{label} has_parent"
    );
    assert_eq!(
        Value::Object(node.user_data.clone()),
        expected["user_data"],
        "{label} user_data"
    );
    assert_slice_close(
        &node.matrix_world.elements,
        &expected["matrix_world"],
        &format!("{label} matrix_world"),
    );
    assert_slice_close(
        &cam.matrix_world().elements,
        &expected["matrix_world"],
        &format!("{label} RenderCamera::matrix_world"),
    );
    assert_slice_close(
        &cam.matrix_world_inverse().elements,
        &expected["matrix_world_inverse"],
        &format!("{label} matrix_world_inverse"),
    );
    assert_slice_close(
        &cam.projection_matrix().elements,
        &expected["projection_matrix_webgpu"],
        &format!("{label} projection_matrix"),
    );
    assert_close(
        cam.near(),
        expected["near"].as_f64().unwrap(),
        &format!("{label} near"),
    );
    assert_close(
        cam.far(),
        expected["far"].as_f64().unwrap(),
        &format!("{label} far"),
    );

    match cam {
        GltfCamera::Perspective(p) => {
            assert!(cam.is_perspective_camera());
            assert!(!cam.is_orthographic_camera());
            assert_close(
                p.fov,
                expected["fov"].as_f64().unwrap(),
                &format!("{label} fov"),
            );
            assert_close(
                p.aspect,
                expected["aspect"].as_f64().unwrap(),
                &format!("{label} aspect"),
            );
            assert_close(
                p.zoom,
                expected["zoom"].as_f64().unwrap(),
                &format!("{label} zoom"),
            );
        }
        GltfCamera::Orthographic(o) => {
            assert!(cam.is_orthographic_camera());
            assert!(!cam.is_perspective_camera());
            assert_close(
                o.left,
                expected["left"].as_f64().unwrap(),
                &format!("{label} left"),
            );
            assert_close(
                o.right,
                expected["right"].as_f64().unwrap(),
                &format!("{label} right"),
            );
            assert_close(
                o.top,
                expected["top"].as_f64().unwrap(),
                &format!("{label} top"),
            );
            assert_close(
                o.bottom,
                expected["bottom"].as_f64().unwrap(),
                &format!("{label} bottom"),
            );
            assert_close(
                o.zoom,
                expected["zoom"].as_f64().unwrap(),
                &format!("{label} zoom"),
            );
        }
    }
}

fn assert_light_matches(node: &ObjectRef, expected: &Value, label: &str) {
    let obj = node.borrow();
    assert!(obj.is_light, "{label} is_light");
    assert_eq!(
        obj.object_type,
        expected["type"].as_str().unwrap(),
        "{label} type"
    );
    assert_eq!(obj.name, expected["name"].as_str().unwrap(), "{label} name");
    assert_eq!(
        Value::Object(obj.user_data.clone()),
        expected["user_data"],
        "{label} user_data"
    );
    assert_eq!(
        obj.children.len(),
        expected["children_count"].as_u64().unwrap() as usize,
        "{label} children_count"
    );
    assert_slice_close(
        &obj.matrix_world.elements,
        &expected["matrix_world"],
        &format!("{label} matrix_world"),
    );

    let light = obj.light().expect("Payload::Light");
    assert_slice_close(
        &[
            light.light.color.r,
            light.light.color.g,
            light.light.color.b,
        ],
        &expected["color"],
        &format!("{label} color"),
    );
    assert_close(
        light.light.intensity,
        expected["intensity"].as_f64().unwrap(),
        &format!("{label} intensity"),
    );

    match light.kind {
        LightKind::Point => {
            assert_eq!(expected["type"], "PointLight");
            assert_close(
                light.distance,
                expected["distance"].as_f64().unwrap(),
                &format!("{label} distance"),
            );
            assert_close(
                light.decay,
                expected["decay"].as_f64().unwrap(),
                &format!("{label} decay"),
            );
        }
        LightKind::Spot => {
            assert_eq!(expected["type"], "SpotLight");
            assert_close(
                light.distance,
                expected["distance"].as_f64().unwrap(),
                &format!("{label} distance"),
            );
            assert_close(
                light.decay,
                expected["decay"].as_f64().unwrap(),
                &format!("{label} decay"),
            );
            assert_close(
                light.angle,
                expected["angle"].as_f64().unwrap(),
                &format!("{label} angle"),
            );
            assert_close(
                light.penumbra,
                expected["penumbra"].as_f64().unwrap(),
                &format!("{label} penumbra"),
            );
        }
        LightKind::Directional => {
            assert_eq!(expected["type"], "DirectionalLight");
        }
        other => panic!("{label}: unexpected light kind {other:?}"),
    }

    if matches!(light.kind, LightKind::Directional | LightKind::Spot) {
        let target = light.target.as_ref().expect("target");
        assert!(
            ObjectRef::ptr_eq(target, &obj.children[0]),
            "{label}: target must be children[0] (even on shared lights)"
        );
        let child0_pos = obj.children[0].borrow().position;
        assert_slice_close(
            &[child0_pos.x, child0_pos.y, child0_pos.z],
            &expected["child0_local_position"],
            &format!("{label} target local position"),
        );

        let mut target_world = Vector3::ZERO;
        target_world.set_from_matrix_position(&target.borrow().matrix_world);
        // `children[0]` in three.js always has the light's `-Z` child world
        // transform. For non-shared lights `light.target === light.children[0]`
        // in three.js as well; for shared lights three.js' `copy()` detaches
        // `target` (leaving `target_is_child0 == false`), whereas three-rs
        // keeps `target` attached as `children[0]` so shared lights aim along
        // their own `-Z`.
        assert_slice_close(
            &[target_world.x, target_world.y, target_world.z],
            &expected["child0_world_position"],
            &format!("{label} target world position vs three child0"),
        );
        if expected["target_is_child0"].as_bool().unwrap() {
            assert_slice_close(
                &[target_world.x, target_world.y, target_world.z],
                &expected["target_world_position"],
                &format!("{label} target world position"),
            );
        }
    }
}

fn assert_scene_snapshot_matches(gltf: &Gltf, root: &ObjectRef, expected: &Value, phase: &str) {
    let mut all_nodes = Vec::new();
    let mut scene_camera_nodes = Vec::new();
    let mut scene_light_nodes = Vec::new();
    let mut morph_nodes = Vec::new();
    root.traverse(&mut |node| {
        all_nodes.push(node.clone());
        let obj = node.borrow();
        if obj.is_camera {
            scene_camera_nodes.push(node.clone());
        }
        if obj.is_light {
            scene_light_nodes.push(node.clone());
        }
        let weights = obj.payload.morph_target_influences();
        if !weights.is_empty() {
            morph_nodes.push((obj.name.clone(), weights));
        }
    });

    let exp_nodes = expected["nodes"].as_array().unwrap();
    assert_eq!(all_nodes.len(), exp_nodes.len(), "{phase}: nodes len");
    for (i, (node, exp)) in all_nodes.iter().zip(exp_nodes).enumerate() {
        let obj = node.borrow();
        assert_eq!(
            obj.object_type,
            exp["type"].as_str().unwrap(),
            "{phase} nodes[{i}] ({}) type",
            obj.name
        );
        assert_eq!(
            obj.name,
            exp["name"].as_str().unwrap(),
            "{phase} nodes[{i}] name"
        );
        assert_eq!(
            obj.is_camera,
            exp["is_camera"].as_bool().unwrap(),
            "{phase} nodes[{i}] is_camera"
        );
        assert_eq!(
            obj.is_light,
            exp["is_light"].as_bool().unwrap(),
            "{phase} nodes[{i}] is_light"
        );
        assert_eq!(
            obj.children.len(),
            exp["children_count"].as_u64().unwrap() as usize,
            "{phase} nodes[{i}] children_count"
        );
        assert_slice_close(
            &[obj.position.x, obj.position.y, obj.position.z],
            &exp["position"],
            &format!("{phase} nodes[{i}] ({}) position", obj.name),
        );
        assert_eq!(
            obj.pivot.is_some(),
            !exp["pivot"].is_null(),
            "{phase} nodes[{i}] ({}) has a pivot",
            obj.name
        );
        if let Some(pivot) = obj.pivot {
            assert_slice_close(
                &[pivot.x, pivot.y, pivot.z],
                &exp["pivot"],
                &format!("{phase} nodes[{i}] ({}) pivot", obj.name),
            );
        }
        if let Some(matrix_world) = exp.get("matrix_world") {
            assert_slice_close(
                &obj.matrix_world.elements,
                matrix_world,
                &format!("{phase} nodes[{i}] ({}) matrix_world", obj.name),
            );
        }
        assert_eq!(
            Value::Object(obj.user_data.clone()),
            exp["user_data"],
            "{phase} nodes[{i}] ({}) user_data",
            obj.name
        );
    }

    let exp_morphs = expected["morph_influences"].as_array().unwrap();
    assert_eq!(
        morph_nodes.len(),
        exp_morphs.len(),
        "{phase}: morph_influences len"
    );
    for (i, ((name, weights), exp)) in morph_nodes.iter().zip(exp_morphs).enumerate() {
        assert_eq!(
            name,
            exp["name"].as_str().unwrap(),
            "{phase} morph_influences[{i}] name"
        );
        assert_slice_close(
            weights,
            &exp["influences"],
            &format!("{phase} morph_influences[{i}] ({name})"),
        );
    }

    let exp_scene_cams = expected["scene_cameras"].as_array().unwrap();
    assert_eq!(
        scene_camera_nodes.len(),
        exp_scene_cams.len(),
        "{phase}: scene_cameras len"
    );
    for (i, (node, exp)) in scene_camera_nodes.iter().zip(exp_scene_cams).enumerate() {
        let cam = gltf
            .camera(node)
            .unwrap_or_else(|| panic!("{phase}: gltf.camera missing for scene_camera[{i}]"));
        assert_camera_matches(cam, exp, &format!("{phase} scene_cameras[{i}]"));
    }

    let exp_scene_lights = expected["scene_lights"].as_array().unwrap();
    assert_eq!(
        scene_light_nodes.len(),
        exp_scene_lights.len(),
        "{phase}: scene_lights len"
    );
    for (i, (node, exp)) in scene_light_nodes.iter().zip(exp_scene_lights).enumerate() {
        assert_light_matches(node, exp, &format!("{phase} scene_lights[{i}]"));
    }

    assert_eq!(
        Value::Object(root.borrow().user_data.clone()),
        expected["scene_user_data"],
        "{phase} scene user_data"
    );
}

fn assert_snapshot_matches(gltf: &mut Gltf, expected: &Value, phase: &str) {
    // 1. `gltf.cameras`
    let exp_cameras = expected["cameras"].as_array().unwrap();
    assert_eq!(
        gltf.cameras.len(),
        exp_cameras.len(),
        "{phase}: gltf.cameras len"
    );
    for (i, exp) in exp_cameras.iter().enumerate() {
        assert_camera_matches(&gltf.cameras[i], exp, &format!("{phase} gltf.cameras[{i}]"));
    }

    // 2. Primary scene (`gltf.scene`) and every scene in `gltf.scenes`.
    assert_scene_snapshot_matches(gltf, &gltf.scene, expected, phase);
    if let Some(exp_scenes) = expected.get("scenes").and_then(Value::as_array) {
        assert_eq!(gltf.scenes.len(), exp_scenes.len(), "{phase}: scenes len");
        for (i, (scene, exp)) in gltf.scenes.iter().zip(exp_scenes).enumerate() {
            assert_scene_snapshot_matches(gltf, scene, exp, &format!("{phase} scenes[{i}]"));
        }
    }

    // 3. Root userData (including unknown extensions)
    assert_eq!(
        Value::Object(gltf.user_data.clone()),
        expected["root_user_data"],
        "{phase} root user_data"
    );
}

#[test]
fn cameras_lights_and_animations_match_three_js_live() {
    let bytes = comprehensive_gltf_json();
    let Some(reference) = run_reference(ReferenceInput::Json(&bytes), Some("0.0,0.5,1.0")) else {
        return;
    };

    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse glTF");

    // Verify initial state against three.js live.
    assert_snapshot_matches(&mut gltf, &reference["initial"], "initial");

    // Known extensions (including `EXT_mesh_gpu_instancing`) must NOT appear
    // in `gltfExtensions`, while unknown non-required extensions MUST.
    assert!(
        gltf.user_data["gltfExtensions"]
            .get("KHR_lights_punctual")
            .is_none(),
        "known extension KHR_lights_punctual must not appear in root gltfExtensions"
    );
    assert!(
        gltf.user_data["gltfExtensions"]
            .get("EXT_mesh_gpu_instancing")
            .is_none(),
        "known three.js extension EXT_mesh_gpu_instancing must not appear in root gltfExtensions"
    );
    assert_eq!(
        gltf.user_data["gltfExtensions"]["EXT_example_custom"]["rootFlag"],
        json!(true)
    );
    assert_eq!(
        gltf.scene.borrow().user_data["gltfExtensions"]["EXT_example_custom"]["sceneFlag"],
        json!("ok")
    );
    let anim_persp_node = gltf.scene.get_object_by_name("AnimPerspNode").unwrap();
    assert_eq!(
        anim_persp_node.borrow().user_data["gltfExtensions"]["EXT_example_custom"]["nodeLevel"],
        json!(42)
    );
    let point_node = gltf.scene.get_object_by_name("PointNode").unwrap();
    assert!(
        point_node.borrow().user_data["gltfExtensions"]
            .get("KHR_lights_punctual")
            .is_none(),
        "known extension KHR_lights_punctual must not appear on node gltfExtensions"
    );
    assert_eq!(
        point_node.borrow().user_data["gltfExtensions"]["EXT_example_custom"]["alongsideLight"],
        json!(1)
    );

    // Multi-attachment nodes became Groups holding their children in order.
    let fixture = gltf.scene.get_object_by_name("Fixture").unwrap();
    assert_eq!(fixture.borrow().object_type, "Group");
    assert_eq!(fixture.borrow().children.len(), 2);
    assert!(fixture.borrow().children[0].borrow().is_mesh());
    assert!(fixture.borrow().children[1].borrow().is_light);

    let cam_light_rig = gltf.scene.get_object_by_name("CamLightRig").unwrap();
    assert_eq!(cam_light_rig.borrow().object_type, "Group");
    assert_eq!(cam_light_rig.borrow().children.len(), 2);
    assert!(cam_light_rig.borrow().children[0].borrow().is_camera);
    assert!(cam_light_rig.borrow().children[1].borrow().is_light);

    // Drive the animation clip and verify cameras (named, unnamed, ortho),
    // lights (point, spot, directional, shared spot instance), and targets
    // move identically to three.js at t = 0.0, 0.5, 1.0.
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    let initial_shared_spot_static = gltf
        .scene
        .get_object_by_name("SharedSpot_instance_1")
        .unwrap();
    let static_spot_world_before = initial_shared_spot_static.borrow().matrix_world;

    let mut prev = 0.0;
    for entry in reference["animated"].as_array().unwrap() {
        let t = entry["time"].as_f64().unwrap();
        mixer.update(t - prev);
        prev = t;

        gltf.scene.update_matrix_world(false);
        for cam in &mut gltf.cameras {
            cam.update_matrix_world();
        }
        let mut cam_nodes = Vec::new();
        gltf.scene.traverse(&mut |n| {
            if n.borrow().is_camera {
                cam_nodes.push(n.clone());
            }
        });
        for node in &cam_nodes {
            if let Some(cam) = gltf.camera_mut(node) {
                cam.update_matrix_world();
            }
        }

        assert_snapshot_matches(&mut gltf, &entry["state"], &format!("t={t}"));
    }

    // Confirm the unnamed camera node stayed unnamed, moved to (3, 4, -5), and
    // did NOT move the scene root.
    assert_eq!(gltf.cameras[1].node().borrow().name, "");
    assert_eq!(gltf.scene.borrow().position, Vector3::ZERO);
    assert_eq!(gltf.scene.borrow().matrix_world, Matrix4::identity());
    let mut unnamed_pos = Vector3::ZERO;
    unnamed_pos.set_from_matrix_position(&gltf.cameras[1].matrix_world());
    assert_close(unnamed_pos.x, 3.0, "animated unnamed camera x");
    assert_close(unnamed_pos.y, 4.0, "animated unnamed camera y");
    assert_close(unnamed_pos.z, -5.0, "animated unnamed camera z");

    // Confirm animating `SharedSpotAnim` moved it and its target without
    // moving `SharedSpot_instance_1`.
    let anim_spot = gltf.scene.get_object_by_name("SharedSpotAnim").unwrap();
    let mut anim_spot_pos = Vector3::ZERO;
    anim_spot_pos.set_from_matrix_position(&anim_spot.borrow().matrix_world);
    assert_close(anim_spot_pos.x, 3.0, "animated shared spot x");
    assert_close(anim_spot_pos.y, 4.0, "animated shared spot y");
    assert_close(anim_spot_pos.z, -5.0, "animated shared spot z");

    let anim_spot_target = anim_spot.borrow().light().unwrap().target.clone().unwrap();
    let mut anim_target_pos = Vector3::ZERO;
    anim_target_pos.set_from_matrix_position(&anim_spot_target.borrow().matrix_world);
    assert_close(anim_target_pos.x, 2.0, "animated shared spot target x");
    assert_close(anim_target_pos.y, 4.0, "animated shared spot target y");
    assert_close(anim_target_pos.z, -5.0, "animated shared spot target z");

    assert_eq!(
        initial_shared_spot_static.borrow().matrix_world,
        static_spot_world_before,
        "unanimated shared spot instance must stay put"
    );
}

/// Regression check for issue #48: calling `fit()` on a loaded
/// `GltfCamera::Orthographic` mutates its scene-graph node directly, so a
/// subsequent `update_matrix_world()` keeps the fitted pose instead of
/// resetting it.
#[test]
fn loaded_orthographic_camera_fit_survives_update_matrix_world() {
    let bytes = comprehensive_gltf_json();
    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse glTF");

    let box_ = Box3::new(Vector3::new(-2.0, -1.0, -3.0), Vector3::new(4.0, 5.0, 2.0));
    let ortho = gltf.cameras[2].as_orthographic_mut().unwrap();
    ortho.fit(&box_, 0.1);
    let fitted_pos = ortho.node.borrow().position;
    let fitted_world = ortho.matrix_world();

    gltf.scene.update_matrix_world(true);
    gltf.cameras[2].update_matrix_world();

    assert_eq!(gltf.cameras[2].node().borrow().position, fitted_pos);
    assert_eq!(gltf.cameras[2].matrix_world(), fitted_world);
}

/// Morph `weights` animations on:
/// 1. A node holding both a morph mesh and a punctual light (wrapped in a `Group`)
/// 2. A node holding a multi-primitive morph mesh (issue #35)
///
/// Both must emit per-mesh morph tracks (`collectMorphTargets`) and animate
/// identically to three.js.
#[test]
fn morph_weights_animate_on_grouped_and_multi_primitive_meshes() {
    let mut bin = Vec::new();
    let push_f32s = |buf: &mut Vec<u8>, vals: &[f32]| {
        for v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    };
    // 0: triangle positions (36 bytes, offset 0)
    push_f32s(&mut bin, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    // 1: morph target delta (36 bytes, offset 36)
    push_f32s(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    // 2: times [0.0, 1.0, 2.0] (12 bytes, offset 72)
    push_f32s(&mut bin, &[0.0, 1.0, 2.0]);
    // 3: weights [0.0, 0.75, 0.75] (12 bytes, offset 84)
    push_f32s(&mut bin, &[0.0, 0.75, 0.75]);

    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [{ "name": "MorphLamp", "type": "point", "intensity": 2.0 }]
            }
        },
        "buffers": [{
            "byteLength": bin.len(),
            "uri": format!("data:application/octet-stream;base64,{}", base64_encode(&bin))
        }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 72, "byteLength": 12 },
            { "buffer": 0, "byteOffset": 84, "byteLength": 12 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 1], "max": [0, 0, 1] },
            { "bufferView": 2, "componentType": 5126, "count": 3, "type": "SCALAR", "min": [0.0], "max": [2.0] },
            { "bufferView": 3, "componentType": 5126, "count": 3, "type": "SCALAR" }
        ],
        "meshes": [
            {
                "name": "LitMorphMesh",
                "weights": [0.0],
                "primitives": [{
                    "attributes": { "POSITION": 0 },
                    "targets": [{ "POSITION": 1 }]
                }]
            },
            {
                "name": "MultiPrimMorph",
                "weights": [0.0],
                "primitives": [
                    { "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }] },
                    { "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }] }
                ]
            }
        ],
        "nodes": [
            // 0: mesh + light (wrapped in Group)
            {
                "name": "MeshWithLight",
                "mesh": 0,
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            },
            // 1: multi-primitive morph mesh (wrapped in Group, issue #35)
            {
                "name": "SplitMesh",
                "mesh": 1
            }
        ],
        "scenes": [{ "nodes": [0, 1] }],
        "scene": 0,
        "animations": [{
            "name": "MorphAll",
            "samplers": [{ "input": 2, "output": 3, "interpolation": "LINEAR" }],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "weights" } },
                { "sampler": 0, "target": { "node": 1, "path": "weights" } }
            ]
        }]
    });
    let bytes = serde_json::to_vec(&doc).unwrap();
    let Some(reference) = run_reference(ReferenceInput::Json(&bytes), Some("0.0,0.5,1.0")) else {
        return;
    };

    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse morph glTF");
    assert_eq!(gltf.primitives.len(), 3);
    assert_eq!(gltf.animations[0].tracks.len(), 3);
    assert_snapshot_matches(&mut gltf, &reference["initial"], "morph-initial");

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    let mut prev = 0.0;
    for entry in reference["animated"].as_array().unwrap() {
        let t = entry["time"].as_f64().unwrap();
        mixer.update(t - prev);
        prev = t;
        assert_snapshot_matches(&mut gltf, &entry["state"], &format!("morph t={t}"));
    }
}

/// Shared binary payload for the morph-weights and name-uniqueness tests:
/// - bv 0 / acc 0: triangle POSITION (3x VEC3)
/// - bv 1 / acc 1: morph target POSITION delta (3x VEC3)
/// - bv 2 / acc 2: keyframe times [0.0, 1.0, 2.0]
/// - bv 3 / acc 3: weights A [0.0, 0.75, 0.75]
/// - bv 4 / acc 4: weights B [0.0, 0.2, 0.2]
/// - bv 5 / acc 5: translation A [[0,0,0], [5,0,0], [5,0,0]]
/// - bv 6 / acc 6: translation B [[0,0,0], [0,3,0], [0,3,0]]
fn morph_and_name_test_buffers() -> (Value, Value, Value) {
    let mut bin = Vec::new();
    let push_f32s = |buf: &mut Vec<u8>, vals: &[f32]| {
        for v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    };
    push_f32s(&mut bin, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    push_f32s(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    push_f32s(&mut bin, &[0.0, 1.0, 2.0]);
    push_f32s(&mut bin, &[0.0, 0.75, 0.75]);
    push_f32s(&mut bin, &[0.0, 0.2, 0.2]);
    push_f32s(&mut bin, &[0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 5.0, 0.0, 0.0]);
    push_f32s(&mut bin, &[0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 3.0, 0.0]);

    let buffers = json!([{
        "byteLength": bin.len(),
        "uri": format!("data:application/octet-stream;base64,{}", base64_encode(&bin))
    }]);
    let buffer_views = json!([
        { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
        { "buffer": 0, "byteOffset": 36, "byteLength": 36 },
        { "buffer": 0, "byteOffset": 72, "byteLength": 12 },
        { "buffer": 0, "byteOffset": 84, "byteLength": 12 },
        { "buffer": 0, "byteOffset": 96, "byteLength": 12 },
        { "buffer": 0, "byteOffset": 108, "byteLength": 36 },
        { "buffer": 0, "byteOffset": 144, "byteLength": 36 }
    ]);
    let accessors = json!([
        { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] },
        { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 1], "max": [0, 0, 1] },
        { "bufferView": 2, "componentType": 5126, "count": 3, "type": "SCALAR", "min": [0.0], "max": [2.0] },
        { "bufferView": 3, "componentType": 5126, "count": 3, "type": "SCALAR" },
        { "bufferView": 4, "componentType": 5126, "count": 3, "type": "SCALAR" },
        { "bufferView": 5, "componentType": 5126, "count": 3, "type": "VEC3" },
        { "bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC3" }
    ]);
    (buffers, buffer_views, accessors)
}

fn assert_animated_gltf_matches_three_js(doc: &Value, times: &str, label: &str) {
    let bytes = serde_json::to_vec(doc).unwrap();
    let Some(reference) = run_reference(ReferenceInput::Json(&bytes), Some(times)) else {
        return;
    };
    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse glTF");
    assert_snapshot_matches(
        &mut gltf,
        &reference["initial"],
        &format!("{label} initial"),
    );

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    let mut prev = 0.0;
    for entry in reference["animated"].as_array().unwrap() {
        let t = entry["time"].as_f64().unwrap();
        mixer.update(t - prev);
        prev = t;
        gltf.scene.update_matrix_world(true);
        assert_snapshot_matches(&mut gltf, &entry["state"], &format!("{label} t={t}"));
    }
}

/// Two unnamed nodes, each with a multi-primitive morph mesh and different
/// animated weights: parts must get unique names (`mesh_0`, `mesh_0_1`,
/// `mesh_1`, `mesh_1_1`) so the two channels do not collide.
#[test]
fn unnamed_nodes_with_multi_primitive_morph_meshes_keep_distinct_weights() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let prim = json!({ "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }] });
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            { "weights": [0.0], "primitives": [prim, prim] },
            { "weights": [0.0], "primitives": [prim, prim] }
        ],
        "nodes": [{ "mesh": 0 }, { "mesh": 1 }],
        "scenes": [{ "nodes": [0, 1] }],
        "scene": 0,
        "animations": [{
            "samplers": [
                { "input": 2, "output": 3, "interpolation": "LINEAR" },
                { "input": 2, "output": 4, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "weights" } },
                { "sampler": 1, "target": { "node": 1, "path": "weights" } }
            ]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "unnamed-multi-prim");
}

/// Two named nodes that each hold a multi-primitive morph mesh and a punctual
/// light: the outer node wraps a mesh Group and the light, so three.js'
/// direct-children `collectMorphTargets` leaves the grandchild primitive
/// weights at 0 while giving every mesh part a unique name.
#[test]
fn named_nodes_with_multi_primitive_mesh_and_light_match_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let prim = json!({ "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }] });
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [{ "name": "Lamp", "type": "point" }]
            }
        },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            { "name": "Multi", "weights": [0.0], "primitives": [prim, prim] },
            { "name": "Multi", "weights": [0.0], "primitives": [prim, prim] }
        ],
        "nodes": [
            { "name": "FixtureA", "mesh": 0, "extensions": { "KHR_lights_punctual": { "light": 0 } } },
            { "name": "FixtureB", "mesh": 1, "extensions": { "KHR_lights_punctual": { "light": 0 } } }
        ],
        "scenes": [{ "nodes": [0, 1] }],
        "scene": 0,
        "animations": [{
            "samplers": [
                { "input": 2, "output": 3, "interpolation": "LINEAR" },
                { "input": 2, "output": 4, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "weights" } },
                { "sampler": 1, "target": { "node": 1, "path": "weights" } }
            ]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "named-multi-prim-with-light");
}

/// A parent and a child node that both carry multi-primitive morph meshes:
/// animating only the parent must not drive the child's primitives, and
/// animating both must drive each independently.
#[test]
fn parent_and_child_multi_primitive_morph_meshes_match_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let prim = json!({ "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }] });
    let doc_parent_only = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            { "name": "ParentMesh", "weights": [0.0], "primitives": [prim, prim] },
            { "name": "ChildMesh", "weights": [0.0], "primitives": [prim, prim] }
        ],
        "nodes": [
            { "name": "Parent", "mesh": 0, "children": [1] },
            { "name": "Child", "mesh": 1 }
        ],
        "scenes": [{ "nodes": [0] }],
        "scene": 0,
        "animations": [{
            "samplers": [{ "input": 2, "output": 3, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 0, "path": "weights" } }]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc_parent_only, "0.0,1.0", "parent-only-morph");

    let doc_both = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            { "name": "ParentMesh", "weights": [0.0], "primitives": [prim, prim] },
            { "name": "ChildMesh", "weights": [0.0], "primitives": [prim, prim] }
        ],
        "nodes": [
            { "name": "Parent", "mesh": 0, "children": [1] },
            { "name": "Child", "mesh": 1 }
        ],
        "scenes": [{ "nodes": [0] }],
        "scene": 0,
        "animations": [{
            "samplers": [
                { "input": 2, "output": 3, "interpolation": "LINEAR" },
                { "input": 2, "output": 4, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "weights" } },
                { "sampler": 1, "target": { "node": 1, "path": "weights" } }
            ]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc_both, "0.0,1.0", "parent-and-child-morph");

    // With one primitive each, the parent is a `Mesh`, not a `Group`.
    let mut doc_single = doc_parent_only;
    doc_single["meshes"][0]["primitives"] = json!([prim]);
    doc_single["meshes"][1]["primitives"] = json!([prim]);
    assert_animated_gltf_matches_three_js(&doc_single, "0.0,1.0", "single-primitive-parent-morph");
}

/// Joints that carry a camera and a light stay bones with those as children,
/// and the skin reserves its joints' names before the scene's next root does.
#[test]
fn joints_with_a_camera_and_a_light_match_three_js() {
    let (buffers, buffer_views, mut accessors) = morph_and_name_test_buffers();
    // An accessor without a buffer view is all zeros.
    let zeros = accessors.as_array().unwrap().len();
    accessors.as_array_mut().unwrap().extend([
        json!({ "componentType": 5121, "count": 3, "type": "VEC4" }),
        json!({ "componentType": 5126, "count": 3, "type": "VEC4" }),
    ]);
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": { "KHR_lights_punctual": { "lights": [{ "name": "Dup", "type": "spot" }] } },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "cameras": [{ "name": "Dup", "type": "perspective", "perspective": { "yfov": 0.5, "znear": 0.1 } }],
        "meshes": [{ "primitives": [{ "attributes": {
            "POSITION": 0, "JOINTS_0": zeros, "WEIGHTS_0": zeros + 1
        } }] }],
        "skins": [{ "joints": [2, 3] }],
        "nodes": [
            { "name": "Body", "mesh": 0, "skin": 0 },
            { "name": "Dup" },
            { "name": "Dup", "camera": 0, "children": [3] },
            { "name": "Dup", "translation": [1.0, 0.0, 0.0],
              "extensions": { "KHR_lights_punctual": { "light": 0 } } }
        ],
        "scenes": [{ "nodes": [0, 1, 2] }],
        "scene": 0,
        "animations": [{
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 3, "path": "translation" } }]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "joints-with-attachments");
}

/// An animated node outside the scene reserves its name before an unreferenced
/// camera does. A node that nothing refers to, which three.js never loads,
/// takes no name from either.
#[test]
fn nodes_outside_the_scene_reserve_names_like_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "cameras": [{ "name": "Dup", "type": "perspective", "perspective": { "yfov": 0.5, "znear": 0.1 } }],
        "nodes": [{ "name": "Dup" }, { "name": "Dup" }, { "name": "Dup" }],
        "scenes": [{ "nodes": [2] }],
        "scene": 0,
        "animations": [{
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "nodes-outside-the-scene");

    let gltf = GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
    let names: Vec<String> = gltf
        .nodes
        .iter()
        .map(|node| node.borrow().name.clone())
        .collect();
    assert_eq!(names, ["Dup_3", "Dup_1", "Dup"]);
    assert_eq!(gltf.cameras[0].node().borrow().name, "Dup_2");
}

/// A camera of an unknown type, or without a required parameter, is skipped
/// and its node stays a plain one.
#[test]
fn cameras_that_cannot_be_built_are_skipped() {
    for camera in [
        json!({ "type": "fisheye", "fisheye": {} }),
        json!({ "type": "perspective", "perspective": { "znear": 0.1 } }),
        json!({ "type": "orthographic", "orthographic": { "ymag": 1.0, "znear": 0.0, "zfar": 1.0 } }),
    ] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "cameras": [camera],
            "nodes": [{ "name": "Holder", "camera": 0 }],
            "scenes": [{ "nodes": [0] }]
        });
        let bytes = serde_json::to_vec(&doc).unwrap();
        let gltf = GltfLoader::parse(&bytes, Default::default()).unwrap();
        assert!(gltf.cameras.is_empty(), "{camera}");
        let node = gltf.nodes[0].borrow();
        assert_eq!(
            (node.object_type, node.name.as_str()),
            ("Object3D", "Holder")
        );
    }
}

/// Two nodes with the same name get distinct unique names (`Dup`, `Dup_1`) and
/// animate independently.
#[test]
fn duplicate_node_names_match_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "nodes": [
            { "name": "Dup" },
            { "name": "Dup" }
        ],
        // Node 1 is listed before node 0 in the scene, so three.js reserves
        // `Dup` for node 1 and `Dup_1` for node 0.
        "scenes": [{ "nodes": [1, 0] }],
        "scene": 0,
        "animations": [{
            "samplers": [
                { "input": 2, "output": 5, "interpolation": "LINEAR" },
                { "input": 2, "output": 6, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 1, "path": "translation" } }
            ]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "duplicate-node-names");
}

/// A scene and a node with the same name (`Lamp`): `loadScene` reserves `Lamp`
/// first so the node becomes `Lamp_1`, and animating the node moves `Lamp_1`
/// without moving the scene root.
#[test]
fn scene_and_node_with_same_name_match_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "nodes": [{ "name": "Lamp" }],
        "scenes": [{ "name": "Lamp", "nodes": [0] }],
        "scene": 0,
        "animations": [{
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 0, "path": "translation" } }]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "scene-and-node-same-name");
}

/// An unreferenced camera with missing parameters warns and is skipped rather
/// than rejecting the whole asset, matching three.js `GLTFParser.loadCamera`.
#[test]
fn unreferenced_camera_missing_parameters_loads_like_three_js() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "cameras": [
            { "type": "perspective" },
            { "name": "GoodCam", "type": "perspective", "perspective": { "yfov": 0.5, "znear": 0.1 } }
        ],
        "nodes": [{ "camera": 1 }],
        "scenes": [{ "nodes": [0] }],
        "scene": 0
    });
    let bytes = serde_json::to_vec(&doc).unwrap();
    let Some(reference) = run_reference(ReferenceInput::Json(&bytes), None) else {
        return;
    };

    let mut gltf = GltfLoader::parse(&bytes, Default::default())
        .expect("asset with missing-params unreferenced camera must load");
    assert_eq!(gltf.cameras.len(), 1);
    assert_snapshot_matches(&mut gltf, &reference["initial"], "missing-camera-params");
}

#[test]
fn iridescent_dish_camera_matches_three_js() {
    let path =
        three_rs::testing::three_js_dir().join("examples/models/gltf/IridescentDishWithOlives.glb");
    let Some(reference) = run_reference(ReferenceInput::File(&path), None) else {
        return;
    };

    let mut gltf = GltfLoader::load(&path).expect("IridescentDishWithOlives.glb");
    assert_eq!(gltf.cameras.len(), 1);
    assert_snapshot_matches(&mut gltf, &reference["initial"], "IridescentDishWithOlives");
}

#[test]
fn render_camera_view_offset_works_for_both_gltf_camera_kinds() {
    let bytes = comprehensive_gltf_json();
    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse glTF");

    for i in [0, 2] {
        let cam: &mut dyn RenderCamera = &mut gltf.cameras[i];
        let before = cam.projection_matrix();
        cam.set_view_offset(800.0, 500.0, 100.0, 50.0, 400.0, 250.0);
        assert_ne!(cam.projection_matrix(), before);
        cam.clear_view_offset();
        assert!(cam.node().is_some());
        assert!(cam.matrix_world_auto_update());
    }
}

#[test]
fn malformed_cameras_and_lights_return_errors() {
    let parse_err = |doc: Value| {
        GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default())
            .err()
            .expect("expected parse error")
    };

    let bad_light_type = json!({
        "asset": { "version": "2.0" },
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [{ "type": "area" }]
            }
        },
        "nodes": [{ "extensions": { "KHR_lights_punctual": { "light": 0 } } }],
        "scenes": [{ "nodes": [0] }]
    });
    match parse_err(bad_light_type) {
        Error::Gltf(GltfError::UnsupportedLightType(ty)) => assert_eq!(ty, "area"),
        other => panic!("expected UnsupportedLightType, got {other:?}"),
    }

    let missing_light = json!({
        "asset": { "version": "2.0" },
        "nodes": [{ "extensions": { "KHR_lights_punctual": { "light": 3 } } }],
        "scenes": [{ "nodes": [0] }]
    });
    match parse_err(missing_light) {
        Error::Gltf(GltfError::MissingIndex {
            kind: "light",
            index: 3,
        }) => {}
        other => panic!("expected MissingIndex light 3, got {other:?}"),
    }

    let missing_camera_index = json!({
        "asset": { "version": "2.0" },
        "nodes": [{ "camera": 2 }],
        "scenes": [{ "nodes": [0] }]
    });
    match parse_err(missing_camera_index) {
        Error::Gltf(GltfError::MissingIndex {
            kind: "camera",
            index: 2,
        }) => {}
        other => panic!("expected MissingIndex camera 2, got {other:?}"),
    }

    for bad_camera in [json!(-1), json!("x")] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "camera": bad_camera }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "camera", .. }) => {}
            other => panic!("expected MissingIndex camera, got {other:?}"),
        }
    }

    for bad_light in [json!(-1), json!("x")] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "extensions": { "KHR_lights_punctual": { "light": bad_light } } }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "light", .. }) => {}
            other => panic!("expected MissingIndex light, got {other:?}"),
        }
    }
}

/// Issue #49: out-of-range or invalid node-tree indices (`children`,
/// `scenes[*].nodes`, `mesh`, `skin`, `skins[*].joints`, `camera`, and
/// animation `target.node`) return `Err(Error::Gltf(GltfError::MissingIndex))`
/// instead of panicking or silently dropping malformed entries.
#[test]
fn out_of_range_node_tree_indices_return_errors() {
    let parse_err = |doc: Value| {
        GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default())
            .err()
            .expect("expected parse error")
    };

    // Out-of-range child index on a scene node and on an unreferenced node.
    for doc in [
        json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "children": [1] }],
            "scenes": [{ "nodes": [0] }]
        }),
        json!({
            "asset": { "version": "2.0" },
            "nodes": [{}, { "children": [5] }],
            "scenes": [{ "nodes": [0] }]
        }),
    ] {
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "node", .. }) => {}
            other => panic!("expected MissingIndex node for bad children, got {other:?}"),
        }
    }

    for bad_child in [json!(-1), json!("x")] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "children": [bad_child] }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "node", .. }) => {}
            other => panic!("expected MissingIndex node for invalid child, got {other:?}"),
        }
    }

    // Out-of-range or invalid scene `nodes` index.
    for bad_root in [json!(3), json!(-1), json!("x")] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [{}],
            "scenes": [{ "nodes": [bad_root] }]
        });
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "node", .. }) => {}
            other => panic!("expected MissingIndex node for scene.nodes, got {other:?}"),
        }
    }

    // Out-of-range or invalid node `mesh` index.
    for bad_mesh in [json!(2), json!(-1), json!("x")] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "mesh": bad_mesh }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "mesh", .. }) => {}
            other => panic!("expected MissingIndex mesh, got {other:?}"),
        }
    }

    // Out-of-range or invalid node `skin` index (both with and without a mesh).
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    for bad_skin in [json!(2), json!(-1), json!("x")] {
        let doc_with_mesh = json!({
            "asset": { "version": "2.0" },
            "buffers": buffers,
            "bufferViews": buffer_views,
            "accessors": accessors,
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
            "nodes": [{ "mesh": 0, "skin": bad_skin }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc_with_mesh) {
            Error::Gltf(GltfError::MissingIndex { kind: "skin", .. }) => {}
            other => panic!("expected MissingIndex skin (with mesh), got {other:?}"),
        }

        let doc_without_mesh = json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "skin": bad_skin }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc_without_mesh) {
            Error::Gltf(GltfError::MissingIndex { kind: "skin", .. }) => {}
            other => panic!("expected MissingIndex skin (without mesh), got {other:?}"),
        }
    }

    // Out-of-range or invalid `skins[*].joints` index.
    for bad_joint in [json!(4), json!(-1), json!("x")] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [{}],
            "skins": [{ "joints": [bad_joint] }],
            "scenes": [{ "nodes": [0] }]
        });
        match parse_err(doc) {
            Error::Gltf(GltfError::MissingIndex { kind: "node", .. }) => {}
            other => panic!("expected MissingIndex node for skin.joints, got {other:?}"),
        }
    }

    // Out-of-range animation channel `target.node`.
    let bad_anim_node = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "nodes": [{}],
        "scenes": [{ "nodes": [0] }],
        "animations": [{
            "samplers": [{ "input": 2, "output": 5 }],
            "channels": [{ "sampler": 0, "target": { "node": 9, "path": "translation" } }]
        }]
    });
    match parse_err(bad_anim_node) {
        Error::Gltf(GltfError::MissingIndex {
            kind: "node",
            index: 9,
        }) => {}
        other => panic!("expected MissingIndex node 9 for animation target, got {other:?}"),
    }

    // Cycles in `children` (self-cycle, 2-cycle, and unreferenced cycle) must
    // return `CyclicNodeHierarchy`, never stack-overflow.
    for cyclic in [
        json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "children": [0] }],
            "scenes": [{ "nodes": [0] }]
        }),
        json!({
            "asset": { "version": "2.0" },
            "nodes": [{ "children": [1] }, { "children": [0] }],
            "scenes": [{ "nodes": [0] }]
        }),
        json!({
            "asset": { "version": "2.0" },
            "nodes": [{}, { "children": [2] }, { "children": [1] }],
            "scenes": [{ "nodes": [0] }]
        }),
    ] {
        match parse_err(cyclic) {
            Error::Gltf(GltfError::CyclicNodeHierarchy { .. }) => {}
            other => panic!("expected CyclicNodeHierarchy, got {other:?}"),
        }
    }
}

/// Issue #60 (case 1): nodes shared by multiple scenes are cloned into later
/// scenes via `SkeletonUtils.clone` semantics rather than stolen from the
/// first scene, preserving meshes, morphs, cameras, lights, and skinned-mesh
/// skeletons independently in every scene.
#[test]
fn shared_scene_nodes_are_cloned_like_three_js() {
    let (buffers, buffer_views, mut accessors) = morph_and_name_test_buffers();
    let zeros = accessors.as_array().unwrap().len();
    accessors.as_array_mut().unwrap().extend([
        json!({ "componentType": 5121, "count": 3, "type": "VEC4" }),
        json!({ "componentType": 5126, "count": 3, "type": "VEC4" }),
    ]);

    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [{ "name": "SharedSceneSpot", "type": "spot", "intensity": 2.0 }]
            }
        },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "cameras": [{
            "name": "SharedSceneCam",
            "type": "perspective",
            "perspective": { "yfov": 0.6, "znear": 0.1, "zfar": 100.0 }
        }],
        "meshes": [
            {
                "name": "MorphBox",
                "weights": [0.25],
                "primitives": [{ "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }] }]
            },
            {
                "name": "Rigged",
                "primitives": [{
                    "attributes": { "POSITION": 0, "JOINTS_0": zeros, "WEIGHTS_0": zeros + 1 }
                }]
            }
        ],
        "skins": [{ "joints": [4] }],
        "nodes": [
            // 0: shared root holding a morph child (1), camera (2), spot light (3), and rigged subtree (5)
            { "name": "SharedRoot", "translation": [1.0, 2.0, 3.0], "children": [1, 2, 3, 5] },
            // 1: morph mesh child
            { "name": "MorphChild", "mesh": 0, "translation": [0.0, 1.0, 0.0] },
            // 2: camera child
            { "name": "CamChild", "camera": 0, "translation": [0.0, 0.0, 5.0] },
            // 3: spot light child
            {
                "name": "SpotChild",
                "translation": [2.0, 0.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            },
            // 4: joint bone under RigRoot
            { "name": "JointBone", "translation": [0.0, 2.0, 0.0] },
            // 5: container for rigged mesh (6) and its bone (4)
            { "name": "RigRoot", "children": [4, 6] },
            // 6: skinned mesh
            { "name": "RigMesh", "mesh": 1, "skin": 0 }
        ],
        "scenes": [
            { "name": "SceneA", "nodes": [0] },
            { "name": "SceneB", "nodes": [0] },
            { "name": "SceneC", "nodes": [0] }
        ],
        "scene": 0,
        "animations": [{
            "name": "AnimShared",
            "samplers": [
                { "input": 2, "output": 3, "interpolation": "LINEAR" },
                { "input": 2, "output": 5, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 1, "path": "weights" } },
                { "sampler": 1, "target": { "node": 4, "path": "translation" } }
            ]
        }]
    });

    let bytes = serde_json::to_vec(&doc).unwrap();
    let Some(reference) = run_reference(ReferenceInput::Json(&bytes), None) else {
        return;
    };

    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse shared scenes");
    assert_eq!(gltf.scenes.len(), 3);
    assert_snapshot_matches(&mut gltf, &reference["initial"], "shared-scenes-initial");

    // Distinct ObjectRef instances between SceneA and SceneB, and SceneB's
    // cloned SkinnedMesh binds to SceneB's cloned bone (not SceneA's).
    let root_a = gltf.scenes[0].get_object_by_name("SharedRoot").unwrap();
    let root_b = gltf.scenes[1].get_object_by_name("SharedRoot").unwrap();
    assert!(!ObjectRef::ptr_eq(&root_a, &root_b));

    let bone_a = gltf.scenes[0].get_object_by_name("JointBone").unwrap();
    let bone_b = gltf.scenes[1].get_object_by_name("JointBone").unwrap();
    let rig_b = gltf.scenes[1].get_object_by_name("RigMesh").unwrap();
    let skel_b_bone = rig_b
        .borrow()
        .skinned_mesh()
        .unwrap()
        .skeleton
        .as_ref()
        .unwrap()
        .borrow()
        .bones[0]
        .clone();
    assert!(ObjectRef::ptr_eq(&skel_b_bone, &bone_b));
    assert!(!ObjectRef::ptr_eq(&skel_b_bone, &bone_a));

    // Animating SceneB independently drives SceneB's morph and bone without
    // mutating SceneA.
    let mut mixer_b = AnimationMixer::new(Box::new(gltf.scene_resolver_for(&gltf.scenes[1])));
    let action_b = mixer_b.clip_action(&gltf.animations[0], None, None);
    mixer_b.play(action_b);
    mixer_b.update(1.0);

    let morph_a = gltf.scenes[0].get_object_by_name("MorphChild").unwrap();
    let morph_b = gltf.scenes[1].get_object_by_name("MorphChild").unwrap();
    assert_close(
        morph_a.borrow().payload.morph_target_influences()[0],
        0.25,
        "SceneA morph untouched",
    );
    assert_close(
        morph_b.borrow().payload.morph_target_influences()[0],
        0.75,
        "SceneB morph animated",
    );
    assert_close(bone_a.borrow().position.x, 0.0, "SceneA bone untouched");
    assert_close(bone_b.borrow().position.x, 5.0, "SceneB bone animated");

    // Also verify when `scene: 1` selects the cloned scene as `gltf.scene`.
    let mut doc_scene1 = doc;
    doc_scene1["scene"] = json!(1);
    assert_animated_gltf_matches_three_js(&doc_scene1, "0.0,1.0", "shared-scene-1-primary");
}

/// Unreferenced nodes (never loaded by three.js) must not adopt a scene root
/// as a child and force it to be cloned; `gltf.scene` keeps the original
/// `gltf.nodes[i]` / `gltf.primitives[i].node`.
#[test]
fn unreferenced_parent_does_not_clone_scene_root() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "nodes": [
            { "name": "UnusedParent", "children": [1] },
            { "name": "SceneRoot", "mesh": 0 }
        ],
        "scenes": [{ "nodes": [1] }],
        "scene": 0
    });
    let bytes = serde_json::to_vec(&doc).unwrap();
    let gltf = GltfLoader::parse(&bytes, Default::default()).unwrap();
    assert_eq!(gltf.scene.children().len(), 1);
    assert!(ObjectRef::ptr_eq(&gltf.scene.children()[0], &gltf.nodes[1]));
    assert!(ObjectRef::ptr_eq(
        &gltf.scene.children()[0],
        &gltf.primitives[0].node
    ));
}

/// Sibling `[mesh, armature]` roots shared by two scenes (valid glTF): each
/// scene binds its `SkinnedMesh` to its own cloned bone (documented divergence
/// from three.js' per-root `SkeletonUtils.clone`, `docs/nodes.md` §8).
#[test]
fn shared_scene_sibling_skinned_mesh_and_armature_rebind_per_scene() {
    let (buffers, buffer_views, mut accessors) = morph_and_name_test_buffers();
    let zeros = accessors.as_array().unwrap().len();
    accessors.as_array_mut().unwrap().extend([
        json!({ "componentType": 5121, "count": 3, "type": "VEC4" }),
        json!({ "componentType": 5126, "count": 3, "type": "VEC4" }),
    ]);

    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [{
            "name": "SiblingSkin",
            "primitives": [{
                "attributes": { "POSITION": 0, "JOINTS_0": zeros, "WEIGHTS_0": zeros + 1 }
            }]
        }],
        "skins": [{ "joints": [1] }],
        "nodes": [
            { "name": "SkinMesh", "mesh": 0, "skin": 0 },
            { "name": "SiblingBone", "translation": [0.0, 1.0, 0.0] }
        ],
        "scenes": [
            { "name": "S0", "nodes": [0, 1] },
            { "name": "S1", "nodes": [0, 1] }
        ],
        "scene": 0,
        "animations": [{
            "name": "MoveBone",
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }]
        }]
    });

    let gltf = GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
    let bone0 = gltf.scenes[0].get_object_by_name("SiblingBone").unwrap();
    let bone1 = gltf.scenes[1].get_object_by_name("SiblingBone").unwrap();
    let mesh0 = gltf.scenes[0].get_object_by_name("SkinMesh").unwrap();
    let mesh1 = gltf.scenes[1].get_object_by_name("SkinMesh").unwrap();
    assert!(!ObjectRef::ptr_eq(&bone0, &bone1));
    assert!(!ObjectRef::ptr_eq(&mesh0, &mesh1));

    let skel0_bone = mesh0
        .borrow()
        .skinned_mesh()
        .unwrap()
        .skeleton
        .as_ref()
        .unwrap()
        .borrow()
        .bones[0]
        .clone();
    let skel1_bone = mesh1
        .borrow()
        .skinned_mesh()
        .unwrap()
        .skeleton
        .as_ref()
        .unwrap()
        .borrow()
        .bones[0]
        .clone();
    assert!(ObjectRef::ptr_eq(&skel0_bone, &bone0));
    assert!(ObjectRef::ptr_eq(&skel1_bone, &bone1));

    // Animating S1 moves S1's bone and updates S1's skeleton without touching S0.
    let mut mixer1 = AnimationMixer::new(Box::new(gltf.scene_resolver_for(&gltf.scenes[1])));
    let action1 = mixer1.clip_action(&gltf.animations[0], None, None);
    mixer1.play(action1);
    mixer1.update(1.0);
    assert_close(bone0.borrow().position.x, 0.0, "S0 bone untouched");
    assert_close(bone1.borrow().position.x, 5.0, "S1 bone animated");
}

/// Issue #60 (case 2): `nodes[i].weights` sets or overrides `meshes[i].weights`
/// on both single-primitive and multi-primitive morph meshes, including partial
/// overrides and multiple nodes referencing the same mesh.
#[test]
fn node_weights_override_mesh_weights_like_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let prim_two_targets = json!({
        "attributes": { "POSITION": 0 },
        "targets": [{ "POSITION": 1 }, { "POSITION": 1 }]
    });
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            {
                "name": "WithMeshWeights",
                "weights": [0.1, 0.2],
                "primitives": [prim_two_targets]
            },
            {
                "name": "NoMeshWeights",
                "primitives": [prim_two_targets]
            },
            {
                "name": "MultiPrim",
                "weights": [0.1, 0.2],
                "primitives": [prim_two_targets, prim_two_targets]
            }
        ],
        "nodes": [
            // Full override of mesh weights
            { "name": "FullOverride", "mesh": 0, "weights": [0.7, 0.8] },
            // Partial override keeps second mesh weight
            { "name": "PartialOverride", "mesh": 0, "weights": [0.9] },
            // No node weights keeps mesh weights
            { "name": "DefaultMeshWeights", "mesh": 0 },
            // Node weights when mesh has no weights
            { "name": "OnlyNodeWeights", "mesh": 1, "weights": [0.3, 0.6] },
            // Multi-primitive mesh overridden by node weights
            { "name": "MultiOverride", "mesh": 2, "weights": [0.4, 0.5] }
        ],
        "scenes": [{ "nodes": [0, 1, 2, 3, 4] }],
        "scene": 0
    });

    let bytes = serde_json::to_vec(&doc).unwrap();
    let Some(reference) = run_reference(ReferenceInput::Json(&bytes), None) else {
        return;
    };

    let mut gltf = GltfLoader::parse(&bytes, Default::default()).expect("parse node weights");
    assert_snapshot_matches(&mut gltf, &reference["initial"], "node-weights");
}

/// Issue #60 (case 3): a skin joint that also carries a mesh (single-primitive,
/// multi-primitive, or skinned) keeps its `Bone` type and attaches the mesh as
/// a child, matching three.js `_loadNodeShallow`.
#[test]
fn skin_joints_with_meshes_stay_bones_like_three_js() {
    let (buffers, buffer_views, mut accessors) = morph_and_name_test_buffers();
    let zeros = accessors.as_array().unwrap().len();
    accessors.as_array_mut().unwrap().extend([
        json!({ "componentType": 5121, "count": 3, "type": "VEC4" }),
        json!({ "componentType": 5126, "count": 3, "type": "VEC4" }),
    ]);

    let single_prim = json!({ "attributes": { "POSITION": 0 } });
    let skinned_prim = json!({
        "attributes": { "POSITION": 0, "JOINTS_0": zeros, "WEIGHTS_0": zeros + 1 }
    });
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            { "name": "HeadBone", "primitives": [single_prim] },
            { "name": "JointMulti", "primitives": [single_prim, single_prim] },
            { "name": "SkinBody", "primitives": [skinned_prim] },
            { "name": "HandSkinBody", "primitives": [skinned_prim] }
        ],
        "skins": [{ "joints": [1, 2, 3] }],
        "nodes": [
            { "name": "Body", "mesh": 2, "skin": 0 },
            // Joint 1: single-primitive mesh (same name as bone) + child node
            { "name": "HeadBone", "mesh": 0, "translation": [0.0, 1.0, 0.0], "children": [2] },
            // Joint 2: multi-primitive mesh
            { "name": "ArmBone", "mesh": 1, "translation": [1.0, 0.0, 0.0], "children": [3] },
            // Joint 3: joint carrying a skinned mesh of its own
            { "name": "HandBone", "mesh": 3, "skin": 0, "translation": [0.0, 0.5, 0.0] }
        ],
        "scenes": [{ "nodes": [0, 1] }],
        "scene": 0,
        "animations": [{
            "name": "MoveHeadBone",
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }]
        }]
    });

    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "joints-with-meshes");

    // Verify the skeleton bones themselves kept `Bone` type.
    let gltf = GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
    for bone in &gltf.skins[0].borrow().bones {
        assert_eq!(bone.borrow().object_type, "Bone");
        assert!(three_rs::objects::is_bone(&bone.borrow()));
    }
}

/// Issue #60 (case 4): `U+FEFF` (BOM / ZWNBSP) in glTF names is replaced with
/// `_` by `PropertyBinding.sanitizeNodeName`, while `userData.name` keeps the
/// original unsanitized string.
#[test]
fn ufeff_in_node_names_sanitizes_like_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [{
            "name": "\u{feff}Mesh\u{feff}Part",
            "primitives": [{ "attributes": { "POSITION": 0 } }]
        }],
        "nodes": [
            { "name": "\u{feff}Root\u{feff}Node", "children": [1] },
            { "name": "Child\u{feff}One", "mesh": 0 }
        ],
        "scenes": [{ "name": "\u{feff}Main\u{feff}Scene", "nodes": [0] }],
        "scene": 0,
        "animations": [{
            "name": "MoveBom",
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 0, "path": "translation" } }]
        }]
    });

    assert_animated_gltf_matches_three_js(&doc, "0.0,1.0", "ufeff-node-names");
}

/// `extras.pivot` on the containers `GLTFExporter` writes (#98): a rotated and
/// scaled one, one nested as another's first child, one with a second child,
/// one with no children, a zero pivot, and a tree cloned into a second scene.
#[test]
fn node_extras_pivot_matches_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let sqrt = std::f64::consts::FRAC_1_SQRT_2;
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [{ "name": "Part", "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "nodes": [
            // The parent has the lower index, so index order would be wrong.
            {
                "name": "Outer",
                "translation": [3.0, 2.0, 1.0],
                "rotation": [0.0, sqrt, 0.0, sqrt],
                "scale": [2.0, 1.0, 0.5],
                "extras": { "pivot": [1.0, -2.0, 3.0], "keep": "me" },
                "children": [1, 3]
            },
            {
                "name": "Inner",
                "translation": [-1.0, 2.0, -3.0],
                "rotation": [sqrt, 0.0, 0.0, sqrt],
                "extras": { "pivot": [0.5, 0.25, -4.0] },
                "children": [2]
            },
            { "name": "InnerMesh", "mesh": 0, "translation": [-0.5, -0.25, 4.0] },
            { "name": "SecondChild", "mesh": 0, "translation": [7.0, 8.0, 9.0] },
            { "name": "Leaf", "mesh": 0, "translation": [1.0, 1.0, 1.0], "extras": { "pivot": [1, 2, 3] } },
            {
                "name": "ZeroPivot",
                "translation": [4.0, 5.0, 6.0],
                "extras": { "pivot": [0, 0, 0] },
                "children": [6]
            },
            { "name": "ZeroPivotChild", "translation": [1.0, 0.0, 0.0] }
        ],
        "scenes": [{ "nodes": [0, 4, 5] }, { "nodes": [0] }],
        "scene": 0,
        "animations": [{
            "samplers": [{ "input": 2, "output": 5, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }]
        }]
    });
    assert_animated_gltf_matches_three_js(&doc, "0.0,0.5,1.0", "extras-pivot");

    let gltf = GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
    let outer = gltf.nodes[0].borrow();
    assert_eq!(outer.pivot, Some(Vector3::new(1.0, -2.0, 3.0)));
    assert_eq!(outer.position, Vector3::new(2.0, 4.0, -2.0));
    let clone = &gltf.scenes[1].children()[0];
    assert!(!ObjectRef::ptr_eq(clone, &gltf.nodes[0]));
    assert_eq!(clone.borrow().pivot, outer.pivot);
}

/// Shared geometry has independent pivots. A node can override its mesh's
/// pivot, and a leaf keeps the extra. Generated primitives precede glTF children.
#[test]
fn shared_mesh_pivots_match_three_js() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let primitive = json!({ "attributes": { "POSITION": 0 } });
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "meshes": [
            { "extras": { "pivot": [1, 2, 3], "keep": true }, "primitives": [primitive] },
            { "primitives": [primitive, primitive] }
        ],
        "nodes": [
            { "name": "Inherited", "mesh": 0, "translation": [5, 6, 7], "scale": [2, 1, 1], "children": [2] },
            { "name": "Overridden", "mesh": 0, "extras": { "pivot": [0, 4, 0, 9] }, "children": [3] },
            { "name": "Leaf", "mesh": 0, "translation": [-1, -2, -3] },
            { "name": "Pair", "mesh": 1, "extras": { "pivot": [0, 0, 5] }, "children": [4] },
            { "name": "DeclaredChild", "translation": [0, 0, -5] }
        ],
        "scenes": [{ "nodes": [0, 1] }]
    });
    let bytes = serde_json::to_vec(&doc).unwrap();
    let mut gltf = GltfLoader::parse(&bytes, Default::default()).unwrap();
    if let Some(reference) = run_reference(ReferenceInput::Json(&bytes), None) {
        assert_snapshot_matches(&mut gltf, &reference["initial"], "shared pivots");
    }
    let geometry = |i: usize| &gltf.primitive(&gltf.nodes[i]).unwrap().geometry;
    assert!(Rc::ptr_eq(geometry(0), geometry(1)) && Rc::ptr_eq(geometry(0), geometry(2)));
    let inherited = gltf.nodes[0].borrow();
    assert_eq!(inherited.pivot, Some(Vector3::new(1.0, 2.0, 3.0)));
    assert_eq!(inherited.position, Vector3::new(4.0, 4.0, 4.0));
    assert!(!inherited.user_data.contains_key("pivot"));
    assert_eq!(inherited.user_data["keep"], true);
    assert_eq!(
        gltf.nodes[1].borrow().pivot,
        Some(Vector3::new(0.0, 4.0, 0.0))
    );
    let leaf = gltf.nodes[2].borrow();
    assert_eq!(leaf.pivot, None);
    assert_eq!(leaf.user_data["pivot"], json!([1, 2, 3]));
    assert_eq!(leaf.position, Vector3::ZERO);
    assert_eq!(gltf.nodes[3].borrow().position, Vector3::ZERO);
    assert_eq!(gltf.nodes[4].borrow().position, Vector3::ZERO);
}

/// A non-array `children` must not turn a numeric object key into a self-reference.
#[test]
fn extras_pivot_requires_a_child_in_the_node_tree() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "nodes": [{ "extras": { "pivot": [1, 2, 3] }, "children": { "0": 0 } }],
        "scenes": [{ "nodes": [0] }]
    });
    let gltf = GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
    let node = gltf.nodes[0].borrow();
    assert_eq!(node.pivot, None);
    assert_eq!(node.user_data["pivot"], json!([1, 2, 3]));
}

/// `extras` is application data. Invalid pivot values stay in `user_data`.
#[test]
fn extras_pivot_that_is_not_a_vector_is_left_alone() {
    for pivot in [
        json!(null),
        json!("center"),
        json!([1.0, 2.0]),
        json!([1.0, "2", 3.0]),
        json!({ "x": 1.0, "y": 2.0, "z": 3.0 }),
    ] {
        let doc = json!({
            "asset": { "version": "2.0" },
            "nodes": [
                { "translation": [1.0, 2.0, 3.0], "extras": { "pivot": pivot }, "children": [1] },
                { "translation": [4.0, 5.0, 6.0] }
            ],
            "scenes": [{ "nodes": [0] }]
        });
        let gltf =
            GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
        let node = gltf.nodes[0].borrow();
        assert_eq!(node.pivot, None, "{pivot}");
        assert_eq!(node.user_data["pivot"], pivot);
        assert_eq!(node.position, Vector3::new(1.0, 2.0, 3.0), "{pivot}");
        let child = gltf.nodes[1].borrow();
        assert_eq!(child.position, Vector3::new(4.0, 5.0, 6.0), "{pivot}");
    }
}

/// Outside the scene, animation targets still run `loadNode`. Skin joints
/// only run `_loadNodeShallow`, and unreferenced trees never load.
#[test]
fn extras_pivot_only_applies_to_fully_loaded_nodes() {
    let (buffers, buffer_views, accessors) = morph_and_name_test_buffers();
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": buffers,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "skins": [{ "joints": [1] }],
        "nodes": [
            { "name": "Body", "skin": 0, "translation": [4.0, 5.0, 6.0] },
            { "name": "Joint", "translation": [1.0, 2.0, 3.0], "extras": { "pivot": [1, 1, 1] }, "children": [3] },
            { "name": "Unused", "translation": [1.0, 2.0, 3.0], "extras": { "pivot": [1, 1, 1] }, "children": [0] },
            { "name": "JointChild", "translation": [-1.0, -1.0, -1.0] },
            { "name": "UnusedTree", "translation": [1.0, 2.0, 3.0], "extras": { "pivot": [1, 1, 1] }, "children": [5] },
            { "name": "UnusedChild", "translation": [-1.0, -1.0, -1.0] },
            { "name": "Animated", "translation": [1, 2, 3], "extras": { "pivot": [1, 1, 1] }, "children": [7] },
            { "name": "AnimatedChild", "translation": [-1, -1, -1] }
        ],
        "animations": [{
            "samplers": [{ "input": 2, "output": 5 }],
            "channels": [{ "sampler": 0, "target": { "node": 6, "path": "translation" } }]
        }],
        "scenes": [{ "nodes": [0] }]
    });
    let gltf = GltfLoader::parse(&serde_json::to_vec(&doc).unwrap(), Default::default()).unwrap();
    assert_eq!(gltf.nodes[0].borrow().position, Vector3::new(4.0, 5.0, 6.0));
    for index in [1, 2, 4] {
        let node = gltf.nodes[index].borrow();
        assert_eq!(node.pivot, None, "{}", node.name);
        assert_eq!(node.user_data["pivot"], json!([1, 1, 1]));
        assert_eq!(node.position, Vector3::new(1.0, 2.0, 3.0), "{}", node.name);
    }
    for index in [3, 5] {
        let child = gltf.nodes[index].borrow();
        assert_eq!(child.position, Vector3::new(-1.0, -1.0, -1.0));
    }
    let animated = gltf.nodes[6].borrow();
    assert_eq!(animated.pivot, Some(Vector3::new(1.0, 1.0, 1.0)));
    assert_eq!(animated.position, Vector3::new(0.0, 1.0, 2.0));
    assert_eq!(gltf.nodes[7].borrow().position, Vector3::ZERO);
}
