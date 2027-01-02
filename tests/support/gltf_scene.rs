//! Compares the scenes [`GltfLoader`] and three's `GLTFLoader` build from one
//! document, the latter through `tools/gltf_scene_reference.mjs`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;

use serde_json::{json, Map, Value};
use three_rs::cameras::RenderCamera;
use three_rs::core::{BufferAttribute, BufferGeometry, Index, ObjectRef};
use three_rs::lights::LightKind;
use three_rs::loaders::{Gltf, GltfCamera, GltfLoader};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::objects::Payload;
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
/// The geometries met so far; its index numbers a geometry.
type Geometries = Vec<Rc<BufferGeometry>>;

fn describe(object: &ObjectRef, gltf: &Gltf, seen: &mut Geometries) -> Value {
    let o = object.borrow();
    let mut out = json!({
        "type": o.object_type,
        "name": o.name,
        "position": [o.position.x, o.position.y, o.position.z],
        "quaternion": o.quaternion.to_array().to_vec(),
        "scale": [o.scale.x, o.scale.y, o.scale.z],
        "userData": o.user_data,
        "children": object.children().iter().map(|child| describe(child, gltf, seen)).collect::<Vec<_>>(),
    });
    if let Some(geometry) = o.geometry() {
        out["geometry"] = describe_geometry(geometry, seen);
    }
    if let Some(material) = o.material() {
        out["material"] = describe_material(material);
    }
    let influences = match &o.payload {
        Payload::Mesh(mesh) => mesh.morph_target_influences.clone(),
        Payload::SkinnedMesh(mesh) => mesh.morph_target_influences.borrow().clone(),
        Payload::InstancedMesh(mesh) => mesh.mesh.morph_target_influences.clone(),
        _ => Vec::new(),
    };
    if !influences.is_empty() {
        out["morphTargetInfluences"] = json!(influences);
    }
    if let Payload::InstancedMesh(mesh) = &o.payload {
        let matrices: Vec<[f64; 16]> = (0..mesh.count)
            .map(|i| mesh.matrix_at(i).to_array())
            .collect();
        let color = mesh.instance_color.as_ref().map(|color| color.array());
        out["instances"] = json!({ "matrices": matrices, "color": color });
    }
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

/// Without the name: a material's is a `&'static str`, so the file's stays on
/// its `GltfMaterial`.
fn describe_material(material: &MeshBasicNodeMaterial) -> Value {
    let color = material.color;
    let lit = material.kind == MaterialKind::Standard;
    json!({
        "kind": format!("{:?}", material.kind),
        "color": [color.r, color.g, color.b],
        "opacity": material.opacity,
        "transparent": material.transparent,
        "side": material.side as u32,
        "alphaTest": material.alpha_test,
        "vertexColors": material.vertex_colors,
        "flatShading": lit.then_some(material.flat_shading),
        "roughness": lit.then_some(material.roughness),
        "metalness": lit.then_some(material.metalness),
        "normalScaleY": lit.then_some(material.normal_scale.y),
        "sizeAttenuation": (material.kind == MaterialKind::Points)
            .then_some(material.size_attenuation),
    })
}

fn describe_geometry(geometry: &Rc<BufferGeometry>, seen: &mut Geometries) -> Value {
    let id = seen
        .iter()
        .position(|other| Rc::ptr_eq(other, geometry))
        .unwrap_or_else(|| {
            seen.push(geometry.clone());
            seen.len() - 1
        });
    let index = match &geometry.index {
        None => Value::Null,
        Some(Index::U16(index)) => json!(index),
        Some(Index::U32(index)) => json!(index),
    };
    let attributes: Map<String, Value> = geometry
        .attributes()
        .map(|(name, attribute)| (name.to_string(), describe_attribute(attribute)))
        .collect();
    let morph_attributes: Map<String, Value> = geometry
        .morph_attributes()
        .map(|(name, list)| {
            let list: Vec<Value> = list.iter().map(describe_attribute).collect();
            (name.to_string(), json!(list))
        })
        .collect();
    json!({ "id": id, "index": index, "attributes": attributes, "morphAttributes": morph_attributes })
}

fn describe_attribute(attribute: &BufferAttribute) -> Value {
    let components = (0..attribute.count())
        .flat_map(|i| (0..attribute.item_size).map(move |j| (i, j)))
        .map(|(i, j)| attribute.get_component(i, j))
        .collect::<Vec<f64>>();
    json!({
        "itemSize": attribute.item_size,
        "instanced": attribute.is_instanced(),
        "components": components,
    })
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
    let tracks: Vec<Vec<&str>> = gltf
        .animations
        .iter()
        .map(|clip| {
            clip.tracks
                .iter()
                .map(|track| track.name.as_str())
                .collect()
        })
        .collect();
    let ours = json!({
        "scene": describe(&gltf.scene, &gltf, &mut Vec::new()),
        "cameras": cameras,
        "tracks": tracks,
    });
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
