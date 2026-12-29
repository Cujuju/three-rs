//! glTF meshes as scene objects: shared meshes (`_getNodeRef`, issue #66),
//! compared live against three.js' own `GLTFLoader` run under node by
//! `tools/gltf_meshes_reference.mjs`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;

use serde_json::{json, Map, Value};
use three_rs::animation::AnimationMixer;
use three_rs::core::BufferAttribute;
use three_rs::loaders::{Gltf, GltfLoader};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial, Side};
use three_rs::math::ColorSpace;
use three_rs::objects::Payload;
use three_rs::textures::Texture;
use three_rs::{BufferGeometry, ObjectRef};

const TOLERANCE: f64 = 1e-6;
const FLOAT: u32 = 5126;
const UNSIGNED_BYTE: u32 = 5121;
const UNSIGNED_SHORT: u32 = 5123;

/// A GLB under construction: accessors appended to one BIN chunk.
#[derive(Clone, Default)]
struct Asset {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Asset {
    fn accessor(&mut self, bytes: &[u8], component: u32, kind: &str, count: usize) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()
        }));
        self.bin.extend_from_slice(bytes);
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1,
            "componentType": component, "type": kind, "count": count
        }));
        self.accessors.len() - 1
    }

    fn floats(&mut self, values: &[f32], kind: &str, item_size: usize) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.accessor(&bytes, FLOAT, kind, values.len() / item_size)
    }

    /// POSITION, which glTF requires a `min` and `max` on.
    fn positions(&mut self, values: &[f32]) -> usize {
        let accessor = self.floats(values, "VEC3", 3);
        let bound = |pick: fn(f32, f32) -> f32| -> Vec<f32> {
            (0..3)
                .map(|c| {
                    let axis = values.iter().skip(c).step_by(3).copied();
                    axis.reduce(pick).unwrap()
                })
                .collect()
        };
        self.accessors[accessor]["min"] = json!(bound(f32::min));
        self.accessors[accessor]["max"] = json!(bound(f32::max));
        accessor
    }

    fn indices(&mut self, values: &[u16]) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.accessor(&bytes, UNSIGNED_SHORT, "SCALAR", values.len())
    }

    fn glb(self, mut document: Value) -> Vec<u8> {
        document["asset"] = json!({ "version": "2.0" });
        document["buffers"] = json!([{ "byteLength": self.bin.len() }]);
        document["bufferViews"] = json!(self.views);
        document["accessors"] = json!(self.accessors);

        let mut text = serde_json::to_vec(&document).unwrap();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let mut bin = self.bin;
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }

        let mut out = b"glTF".to_vec();
        let length = 12 + 8 + text.len() + 8 + bin.len();
        for word in [2, length as u32, text.len() as u32] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }
}

/// Run the pinned loader, or skip outside CI without three.js or node.
fn run_reference(glb: &[u8]) -> Option<std::process::Output> {
    let ci = std::env::var_os("CI").is_some();
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/GLTFLoader.js").is_file() {
        assert!(!ci, "missing three.js at {}", three.display());
        eprintln!("skipped glTF meshes oracle: set THREE_JS_DIR");
        return None;
    }

    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/gltf_meshes_reference.mjs");
    let child = Command::new("node")
        .arg(script)
        .arg(&three)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !ci => {
            eprintln!("skipped glTF meshes oracle: install Node");
            return None;
        }
        Err(error) => panic!("cannot run node: {error}"),
    };
    child.stdin.take().unwrap().write_all(glb).unwrap();
    Some(child.wait_with_output().unwrap())
}

fn reference(glb: &[u8]) -> Option<Value> {
    let output = run_reference(glb)?;
    assert!(
        output.status.success(),
        "reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(serde_json::from_slice(&output.stdout).unwrap())
}

/// Numbers objects as first met, as the reference script does.
#[derive(Default)]
struct Dump {
    geometries: Vec<usize>,
    textures: Vec<usize>,
}

fn id_of(ids: &mut Vec<usize>, id: usize) -> usize {
    ids.iter().position(|&seen| seen == id).unwrap_or_else(|| {
        ids.push(id);
        ids.len() - 1
    })
}

fn attribute(a: &BufferAttribute) -> Value {
    let array: Vec<f64> = (0..a.count())
        .flat_map(|i| (0..a.item_size).map(move |c| a.get_component(i, c)))
        .collect();
    json!({ "item_size": a.item_size, "instanced": a.is_instanced(), "array": array })
}

impl Dump {
    fn geometry(&mut self, g: &Rc<BufferGeometry>) -> Value {
        let attributes: Map<String, Value> = g
            .attributes()
            .map(|(name, a)| (name.to_string(), attribute(a)))
            .collect();
        let morph: Map<String, Value> = g
            .morph_attributes()
            .map(|(name, list)| (name.to_string(), list.iter().map(attribute).collect()))
            .collect();
        let index = g.index.as_ref().map(|index| {
            (0..index.count())
                .map(|i| index.get_x(i))
                .collect::<Vec<_>>()
        });
        json!({
            "id": id_of(&mut self.geometries, g.id()),
            "attributes": attributes,
            "index": index,
            "morph": morph,
            "morph_relative": g.morph_targets_relative,
        })
    }

    fn texture(&mut self, t: Option<&Texture>) -> Value {
        let Some(t) = t else {
            return Value::Null;
        };
        let id = id_of(&mut self.textures, t.id());
        let t = t.borrow();
        json!({
            "id": id,
            "wrap": [format!("{:?}", t.wrap_s), format!("{:?}", t.wrap_t)],
            "mag": format!("{:?}", t.mag_filter),
            "min": format!("{:?}", t.min_filter),
            "mipmaps": t.generate_mipmaps,
            "channel": t.channel,
            "repeat": [t.repeat.x, t.repeat.y],
            "srgb": t.color_space == ColorSpace::Srgb,
        })
    }

    fn material(&mut self, m: &MeshBasicNodeMaterial, line: bool) -> Value {
        let mut out = json!({
            "type": match m.kind {
                MaterialKind::Basic if line => "LineBasicMaterial",
                MaterialKind::Basic => "MeshBasicMaterial",
                MaterialKind::Points => "PointsMaterial",
                MaterialKind::Physical => "MeshPhysicalMaterial",
                _ => "MeshStandardMaterial",
            },
            "color": [m.color.r, m.color.g, m.color.b],
            "opacity": m.opacity,
            "transparent": m.transparent,
            "alpha_test": m.alpha_test,
            "depth_write": m.depth_write,
            "double_sided": m.side == Side::Double,
            "vertex_colors": m.vertex_colors,
            "map": self.texture(m.map.as_ref()),
        });
        if m.kind == MaterialKind::Points {
            out["size_attenuation"] = json!(m.size_attenuation);
        }
        if matches!(m.kind, MaterialKind::Standard | MaterialKind::Physical) {
            out["flat_shading"] = json!(m.flat_shading);
            out["metalness"] = json!(m.metalness);
            out["roughness"] = json!(m.roughness);
            out["normal_scale"] = json!([m.normal_scale.x, m.normal_scale.y]);
            out["bump_scale"] = json!(m.bump_scale);
            out["bump_map"] = self.texture(m.bump_map.as_ref());
        }
        if m.kind == MaterialKind::Physical {
            out["dispersion"] = json!(m.dispersion);
            out["sheen_color_map"] = self.texture(m.sheen_color_map.as_ref());
            out["sheen_roughness_map"] = self.texture(m.sheen_roughness_map.as_ref());
            out["specular_intensity_map"] = self.texture(m.specular_intensity_map.as_ref());
            out["diffuse_roughness_map"] = self.texture(m.diffuse_roughness_map.as_ref());
            out["iridescence_map"] = self.texture(m.iridescence_map.as_ref());
            out["iridescence_thickness_map"] = self.texture(m.iridescence_thickness_map.as_ref());
        }
        out
    }

    fn node(&mut self, gltf: &Gltf, node: &ObjectRef) -> Value {
        let o = node.borrow();
        let mut out = json!({
            "name": o.name,
            // three.js leaves an `InstancedMesh`'s `type` at "Mesh".
            "type": match o.object_type {
                "InstancedMesh" => "Mesh",
                other => other,
            },
            "user_data": o.user_data,
            "position": [o.position.x, o.position.y, o.position.z],
        });
        if let Some(geometry) = o.payload.geometry() {
            out["geometry"] = self.geometry(geometry);
            let material = o.payload.material().expect("a glTF material");
            out["material"] = self.material(material, o.payload.is_line());
        }
        if let Some(primitive) = gltf.primitive(node) {
            let influences = primitive.morph_target_influences.borrow().clone();
            assert_eq!(o.payload.morph_target_influences(), influences);
            let names = match &o.payload {
                Payload::SkinnedMesh(skin) => &skin.morph_target_dictionary,
                Payload::Points(points) => &points.morph_target_dictionary,
                Payload::Line(line) => &line.morph_target_dictionary,
                _ => &o.payload.mesh().unwrap().morph_target_dictionary,
            };
            assert_eq!(names, &primitive.morph_target_dictionary);
            let dictionary: BTreeMap<_, _> =
                primitive.morph_target_dictionary.iter().cloned().collect();
            out["influences"] = json!(influences);
            out["dictionary"] = json!(dictionary);
        }
        match &o.payload {
            Payload::SkinnedMesh(skin) => {
                out["bones"] = json!(skin.skeleton.as_ref().map(|skeleton| {
                    let bones = &skeleton.borrow().bones;
                    bones
                        .iter()
                        .map(|bone| bone.borrow().name.clone())
                        .collect::<Vec<_>>()
                }));
            }
            Payload::InstancedMesh(mesh) => {
                out["instances"] = json!({
                    "count": mesh.count,
                    "matrices": mesh.instance_matrix.array(),
                    "color": mesh.instance_color.as_ref().map(|c| c.array().to_vec()),
                });
            }
            _ => {}
        }
        drop(o);
        out["children"] = node
            .children()
            .iter()
            .map(|child| self.node(gltf, child))
            .collect();
        out
    }
}

fn assert_same(port: &Value, three: &Value, at: &str) {
    match (port, three) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!(
                (a - b).abs() <= TOLERANCE * b.abs().max(1.0),
                "{at}: port {a} != three {b}"
            );
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{at}: length, port {port} three {three}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                assert_same(a, b, &format!("{at}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let keys = |map: &Map<String, Value>| {
                let mut keys: Vec<_> = map.keys().cloned().collect();
                keys.sort();
                keys
            };
            assert_eq!(keys(a), keys(b), "{at}: keys");
            for (key, a) in a {
                assert_same(a, &b[key], &format!("{at}.{key}"));
            }
        }
        _ => assert_eq!(port, three, "{at}"),
    }
}

/// Loads `glb` and checks its whole scene against three.js'.
fn load_like_three(glb: &[u8]) -> Gltf {
    let gltf = GltfLoader::parse(glb, Default::default()).expect("the port loads it");
    if let Some(three) = reference(glb) {
        let scene = Dump::default().node(&gltf, &gltf.scene);
        assert_same(&scene, &three["scene"], "scene");
        let tracks = gltf.animations.iter().flat_map(|clip| &clip.tracks);
        let tracks: Vec<_> = tracks.map(|track| track.name.as_str()).collect();
        assert_same(&json!(tracks), &three["tracks"], "tracks");
    }
    gltf
}

const TRIANGLE: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
const UP: [f32; 9] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0];

/// One mesh on a named, an unnamed and a light-carrying node, a two-primitive
/// mesh on two nodes, and a mesh only one node names.
#[test]
fn nodes_naming_one_mesh_are_clones_that_share_its_geometry() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let normal = asset.floats(&UP, "VEC3", 3);
    let wide = asset.positions(&TRIANGLE.map(|v| v * 2.0));
    let index = asset.indices(&[0, 1, 2]);
    let primitive = |position: usize| {
        json!({
            "attributes": { "POSITION": position, "NORMAL": normal },
            "indices": index, "material": 0
        })
    };
    let glb = asset.glb(json!({
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3, 4, 5] }],
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": { "KHR_lights_punctual": { "lights": [{ "type": "point" }] } },
        "materials": [{ "pbrMetallicRoughness": { "baseColorFactor": [0.5, 0.25, 1.0, 1.0] } }],
        "meshes": [
            { "name": "Shared", "primitives": [primitive(position)] },
            { "name": "Pair", "primitives": [primitive(position), primitive(wide)] },
            { "name": "Alone", "primitives": [primitive(wide)] }
        ],
        "nodes": [
            { "name": "Named", "mesh": 0, "translation": [1.0, 0.0, 0.0] },
            { "mesh": 0, "translation": [2.0, 0.0, 0.0] },
            { "mesh": 0, "extensions": { "KHR_lights_punctual": { "light": 0 } } },
            { "mesh": 1 },
            { "name": "SecondPair", "mesh": 1 },
            { "mesh": 2 }
        ]
    }));

    let gltf = load_like_three(&glb);
    let names: Vec<String> = gltf.nodes.iter().map(|n| n.borrow().name.clone()).collect();
    assert_eq!(
        names,
        [
            "Named",
            "Shared_instance_1",
            "",
            "_instance_0",
            "SecondPair",
            "Alone"
        ]
    );
    let geometry = |i: usize| &gltf.primitives[i].geometry;
    assert!(Rc::ptr_eq(geometry(0), geometry(1)) && Rc::ptr_eq(geometry(0), geometry(2)));
    assert!(Rc::ptr_eq(geometry(3), geometry(5)) && Rc::ptr_eq(geometry(4), geometry(6)));

    // The nodes are separate objects: hiding one leaves the other drawn.
    gltf.nodes[0].borrow_mut().visible = false;
    assert!(gltf.nodes[1].borrow().visible);
}

/// `createNodeMesh`: `nodeDef.weights` change one clone, not the shared mesh.
#[test]
fn clones_of_a_morphed_mesh_keep_their_own_weights() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let normal = asset.floats(&UP, "VEC3", 3);
    let deltas = [asset.positions(&UP), asset.positions(&TRIANGLE)];
    let glb = asset.glb(json!({
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2] }],
        "materials": [{}],
        "meshes": [{
            "name": "Face",
            "weights": [0.25, 0.5],
            "primitives": [{
                "attributes": { "POSITION": position, "NORMAL": normal },
                "targets": [{ "POSITION": deltas[0] }, { "POSITION": deltas[1] }],
                "material": 0
            }]
        }],
        "nodes": [
            { "mesh": 0 },
            { "mesh": 0, "weights": [1.0, 0.0] },
            { "mesh": 0 }
        ]
    }));

    let gltf = load_like_three(&glb);
    let weights: Vec<Vec<f64>> = gltf
        .nodes
        .iter()
        .map(|node| node.borrow().payload.morph_target_influences())
        .collect();
    assert_eq!(weights, [[0.25, 0.5], [1.0, 0.0], [0.25, 0.5]]);
    assert!(!Rc::ptr_eq(
        &gltf.primitives[0].morph_target_influences,
        &gltf.primitives[2].morph_target_influences
    ));
}

/// Two characters from one skinned mesh, each bound to its own skeleton.
fn skinned_pair(with_weights: bool, plain_third: bool) -> Vec<u8> {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let normal = asset.floats(&UP, "VEC3", 3);
    let joints = asset.accessor(&[0; 12], UNSIGNED_BYTE, "VEC4", 3);
    // Unnormalized on purpose: `normalizeSkinWeights()` halves them.
    let weights = asset.floats(&[2.0, 0.0, 0.0, 0.0].repeat(3), "VEC4", 4);
    let mut attributes = json!({ "POSITION": position, "NORMAL": normal, "JOINTS_0": joints });
    if with_weights {
        attributes["WEIGHTS_0"] = json!(weights);
    }
    let mut nodes = vec![
        json!({ "mesh": 0, "skin": 0 }),
        json!({ "mesh": 0, "skin": 1 }),
        json!({ "name": "BoneA" }),
        json!({ "name": "BoneB" }),
    ];
    if plain_third {
        nodes.push(json!({ "mesh": 0 }));
    }
    let roots: Vec<usize> = (0..nodes.len()).collect();
    asset.glb(json!({
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "materials": [{}],
        "meshes": [{
            "name": "Body",
            "primitives": [{ "attributes": attributes, "material": 0 }]
        }],
        "skins": [{ "joints": [2] }, { "joints": [3] }],
        "nodes": nodes
    }))
}

#[test]
fn clones_of_a_skinned_mesh_bind_to_their_own_skeletons() {
    let gltf = load_like_three(&skinned_pair(true, false));
    assert_eq!(gltf.skinned_meshes.len(), 2);
    let geometry = |i: usize| {
        let node = gltf.skinned_meshes[i].borrow();
        node.payload.geometry().unwrap().clone()
    };
    assert!(Rc::ptr_eq(&geometry(0), &geometry(1)));
    assert!(Rc::ptr_eq(&geometry(0), &gltf.primitives[0].geometry));
}

/// "Missing skinIndex or skinWeight attributes. Skinning disabled."
#[test]
fn a_skin_without_weights_is_a_plain_mesh() {
    let gltf = load_like_three(&skinned_pair(false, false));
    assert!(gltf.skinned_meshes.is_empty());
    assert_eq!(gltf.primitives[0].skin, None);
}

/// The documented divergence: three.js makes this a `SkinnedMesh` with no
/// skeleton, which it cannot draw.
#[test]
fn a_node_without_a_skin_draws_a_skinned_mesh_as_a_plain_one() {
    let gltf = GltfLoader::parse(&skinned_pair(true, true), Default::default()).unwrap();
    let plain = gltf.nodes[4].borrow();
    assert!(matches!(plain.payload, Payload::Mesh(_)));
    assert_eq!(plain.name, "Body_instance_2");
    assert!(Rc::ptr_eq(
        plain.payload.geometry().unwrap(),
        &gltf.primitives[0].geometry
    ));
}

const QUAD: [f32; 12] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0];

/// A scene of one node per mesh in `document`.
fn one_node_per_mesh(document: &mut Value) {
    let count = document["meshes"].as_array().unwrap().len();
    let nodes: Vec<Value> = (0..count).map(|mesh| json!({ "mesh": mesh })).collect();
    document["scene"] = json!(0);
    document["scenes"] = json!([{ "nodes": (0..count).collect::<Vec<_>>() }]);
    document["nodes"] = json!(nodes);
}

/// `loadMesh`'s class per `primitive.mode`, `assignFinalMaterial`'s material
/// per class, and strips and fans as triangles, indexed or not.
#[test]
fn every_primitive_mode_becomes_its_three_js_object() {
    let mut asset = Asset::default();
    let position = asset.positions(&QUAD);
    let normal = asset.floats(&UP[..3].repeat(4), "VEC3", 3);
    let color = asset.floats(&[0.5; 12], "VEC3", 3);
    let index = asset.indices(&[3, 2, 1, 0]);

    let mut meshes = Vec::new();
    for mode in [0, 1, 3, 4, 5, 6] {
        for material in [Some(0), Some(1), None] {
            let mut primitive = json!({
                "attributes": { "POSITION": position, "NORMAL": normal },
                "mode": mode
            });
            match material {
                Some(material) => primitive["material"] = json!(material),
                // No normals, vertex colours and an index.
                None => {
                    primitive["attributes"] = json!({ "POSITION": position, "COLOR_0": color });
                    primitive["indices"] = json!(index);
                }
            }
            // A triangle list needs whole triangles; the rest take four.
            if mode == 4 {
                primitive.as_object_mut().unwrap().remove("indices");
            }
            meshes.push(json!({ "name": format!("mode{mode}"), "primitives": [primitive] }));
        }
    }
    let mut document = json!({
        "extensionsUsed": ["KHR_materials_unlit"],
        "materials": [
            {
                "pbrMetallicRoughness": { "baseColorFactor": [0.5, 0.25, 1.0, 0.5] },
                "alphaMode": "BLEND", "doubleSided": true
            },
            { "alphaMode": "MASK", "alphaCutoff": 0.25, "extensions": { "KHR_materials_unlit": {} } }
        ],
        "meshes": meshes
    });
    one_node_per_mesh(&mut document);
    load_like_three(&asset.glb(document));
}

/// `WebGPURenderer` has no `LineLoop`: the port's is a `Line` back to its start.
#[test]
fn a_line_loop_is_a_closed_line() {
    let mut asset = Asset::default();
    let position = asset.positions(&QUAD);
    let index = asset.indices(&[2, 0, 1]);
    let loop_of = |indices: Option<usize>| {
        let mut primitive = json!({ "attributes": { "POSITION": position }, "mode": 2 });
        if let Some(indices) = indices {
            primitive["indices"] = json!(indices);
        }
        json!({ "primitives": [primitive] })
    };
    let mut document = json!({ "meshes": [loop_of(None), loop_of(Some(index))] });
    one_node_per_mesh(&mut document);

    let gltf = GltfLoader::parse(&asset.glb(document), Default::default()).unwrap();
    let indices = |i: usize| -> Vec<usize> {
        let node = gltf.nodes[i].borrow();
        assert!(node.payload.is_line() && !node.payload.is_line_segments());
        let index = node.payload.geometry().unwrap().index.clone().unwrap();
        (0..index.count())
            .map(|i| index.get_component(i, 0) as usize)
            .collect()
    };
    assert_eq!(indices(0), [0, 1, 2, 3, 0]);
    assert_eq!(indices(1), [2, 0, 1, 2]);
}

/// "Primitive mode unsupported"
#[test]
fn an_unknown_primitive_mode_is_an_error() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let mut document = json!({
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": position }, "mode": 7 }] }]
    });
    one_node_per_mesh(&mut document);
    let error = GltfLoader::parse(&asset.glb(document), Default::default())
        .err()
        .expect("mode 7 is refused");
    assert!(error.to_string().contains("primitive mode unsupported: 7"));
}

/// `EXT_mesh_gpu_instancing`: transforms, colours and custom attributes on
/// one mesh and on both of a pair, with the plain mesh left alone.
#[test]
fn gpu_instancing_makes_instanced_meshes() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let normal = asset.floats(&UP, "VEC3", 3);
    let delta = asset.positions(&UP);
    let translation = asset.floats(&[0.0, 0.0, 0.0, 5.0, 0.0, 0.0], "VEC3", 3);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let rotation = asset.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, half, half], "VEC4", 4);
    let scale = asset.floats(&[1.0, 1.0, 1.0, 2.0, 3.0, 4.0], "VEC3", 3);
    let color = asset.floats(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0], "VEC3", 3);
    let id = asset.floats(&[7.0, 8.0], "SCALAR", 1);
    let rgba = asset.floats(&[1.0, 0.5, 0.0, 0.1, 0.0, 1.0, 0.5, 0.2], "VEC4", 4);
    let plain = json!({ "attributes": { "POSITION": position, "NORMAL": normal }, "material": 0 });
    let mut morphed = plain.clone();
    morphed["targets"] = json!([{ "POSITION": delta }]);
    let instancing =
        |attributes: Value| json!({ "EXT_mesh_gpu_instancing": { "attributes": attributes } });
    let document = json!({
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2] }],
        "extensionsUsed": ["EXT_mesh_gpu_instancing"],
        "extensionsRequired": ["EXT_mesh_gpu_instancing"],
        "materials": [{}],
        "meshes": [
            { "name": "One", "weights": [0.5], "extras": { "kept": 1 }, "primitives": [morphed] },
            { "name": "Two", "primitives": [plain, plain] }
        ],
        "nodes": [
            { "mesh": 0, "extensions": instancing(json!({
                "TRANSLATION": translation, "ROTATION": rotation, "SCALE": scale,
                "_COLOR_0": color, "_ID": id
            })) },
            { "name": "Pair", "mesh": 1, "extensions": instancing(json!({ "SCALE": scale })) },
            { "mesh": 0 }
        ]
    });
    let gltf = load_like_three(&asset.clone().glb(document.clone()));

    // The bounds span the instances, so the second is not culled with the first.
    let node = gltf.nodes[0].borrow();
    let Payload::InstancedMesh(mesh) = &node.payload else {
        panic!("not instanced: {:?}", node.payload);
    };
    let sphere = mesh.bounding_sphere.expect("bounds over the instances");
    assert!(sphere.center.x + sphere.radius > 5.0);

    // The documented divergence: RGBA colours are read four at a time.
    let mut document = document;
    document["nodes"][0]["extensions"] = instancing(json!({ "_COLOR_0": rgba }));
    let gltf = GltfLoader::parse(&asset.glb(document), Default::default()).unwrap();
    let node = gltf.nodes[0].borrow();
    let Payload::InstancedMesh(mesh) = &node.payload else {
        panic!("not instanced: {:?}", node.payload);
    };
    let colors = mesh.instance_color.as_ref().unwrap();
    assert_eq!(colors.array(), [1.0, 0.5, 0.0, 0.0, 1.0, 0.5]);
}

/// `extras` and unknown extensions of a mesh, its primitives and its node.
#[test]
fn mesh_extras_and_unknown_extensions_reach_user_data() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let primitive = json!({
        "attributes": { "POSITION": position }, "extensions": { "ACME_primitive": { "p": 1 } }
    });
    let mesh = |primitives: Vec<&Value>| {
        json!({
            "extras": { "from": "mesh", "mesh": true },
            "extensions": { "ACME_mesh": { "m": 2 } },
            "primitives": primitives
        })
    };
    load_like_three(&asset.glb(json!({
        "scene": 0,
        "scenes": [{ "nodes": [0, 1] }],
        "meshes": [mesh(vec![&primitive]), mesh(vec![&primitive, &primitive])],
        "nodes": [
            {
                "name": "Node", "mesh": 0, "extras": { "from": "node" },
                "extensions": { "ACME_node": { "n": 3 } }
            },
            { "mesh": 1 }
        ]
    })));
}

/// Morph colours, normalized deltas at the signed minimum, `targetNames` of
/// the wrong length, and weights on nodes, meshes and tracks of every class.
#[test]
fn morph_targets_match_three_js() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let color = asset.floats(&[0.5; 9], "VEC3", 3);
    let low = [i8::MIN as u8, 127, 0, 0];
    let normals = asset.accessor(&low.repeat(3), 5120, "VEC3", 3);
    asset.accessors[normals]["normalized"] = json!(true);
    asset.views[normals]["byteStride"] = json!(4);
    let targets = json!([
        { "POSITION": position, "COLOR_0": color, "NORMAL": normals },
        { "POSITION": position, "COLOR_0": color, "NORMAL": normals }
    ]);
    let time = asset.floats(&[0.0, 1.0], "SCALAR", 1);
    let output = asset.floats(&[0.0, 0.0, 1.0, 1.0], "SCALAR", 1);
    let mesh = |names: Value, mode: usize| {
        json!({
            "extras": { "targetNames": names },
            "weights": [0.25, 0.75],
            "primitives": [{
                "mode": mode,
                "attributes": { "POSITION": position, "NORMAL": normals, "COLOR_0": color },
                "targets": targets
            }]
        })
    };
    let mut document = json!({
        "meshes": [
            mesh(json!(["a", "b"]), 4),
            mesh(json!(["a"]), 4),
            mesh(json!([]), 0),
            mesh(json!(["a", "b"]), 3)
        ]
    });
    one_node_per_mesh(&mut document);
    for i in 0..4 {
        document["nodes"][i]["name"] = json!(format!("Node{i}"));
        document["nodes"][i]["weights"] = json!([1.0, 0.0]);
    }
    let channel =
        |node: usize| json!({ "sampler": 0, "target": { "node": node, "path": "weights" } });
    document["animations"] = json!([{
        "samplers": [{ "input": time, "output": output }],
        "channels": (0..4).map(channel).collect::<Vec<_>>()
    }]);
    let gltf = load_like_three(&asset.glb(document));
    let names = &gltf.primitives[1].morph_target_dictionary;
    assert_eq!(names[..], [("0".to_string(), 0), ("1".to_string(), 1)]);
    assert_eq!(gltf.animations[0].tracks.len(), 4);
}

/// The clones of a mesh with several primitives repeat the primitives' names,
/// and a `weights` channel moves only the node it targets, in either scene.
#[test]
fn a_weights_track_animates_only_its_own_clone() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let time = asset.floats(&[0.0, 1.0], "SCALAR", 1);
    let output = asset.floats(&[0.75, 0.75], "SCALAR", 1);
    let primitive = |mode: usize| {
        json!({
            "mode": mode,
            "attributes": { "POSITION": position },
            "targets": [{ "POSITION": position }]
        })
    };
    const MODES: [usize; 5] = [4, 0, 1, 2, 3];
    let glb = asset.glb(json!({
        "scene": 0,
        "scenes": [{ "nodes": [0, 1] }, { "nodes": [1] }, { "nodes": [0, 1] }],
        "meshes": [{ "name": "Face", "primitives": MODES.map(primitive) }],
        "nodes": [{ "mesh": 0 }, { "mesh": 0 }],
        "animations": [{
            "samplers": [{ "input": time, "output": output }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "weights" } }]
        }]
    }));

    let gltf = GltfLoader::parse(&glb, Default::default()).unwrap();
    let weights = |scene: usize| -> Vec<f64> {
        let children = gltf.scenes[scene].children();
        let primitives = children.iter().flat_map(|node| node.children().to_vec());
        primitives
            .map(|node| gltf.primitive(&node).unwrap())
            .map(|primitive| {
                let weights = primitive.morph_target_influences.borrow();
                let node = primitive.node.borrow();
                if node.is_points() || node.is_line() {
                    assert_eq!(node.payload.morph_target_influences(), *weights);
                }
                weights[0]
            })
            .collect()
    };
    let still = [0.0; MODES.len()];
    let moved = [0.75; MODES.len()];
    let before = [
        [still, still].concat(),
        still.to_vec(),
        [still, still].concat(),
    ];
    let after = [
        [still, moved].concat(),
        moved.to_vec(),
        [still, moved].concat(),
    ];
    for scene in 0..3 {
        assert_eq!(weights(scene), before[scene], "scene {scene} before");
        let resolver = gltf.scene_resolver_for(&gltf.scenes[scene]);
        let mut mixer = AnimationMixer::new(Box::new(resolver));
        let action = mixer.clip_action(&gltf.animations[0], None, None);
        mixer.play(action);
        mixer.update(0.0);
        for other in 0..3 {
            let expected = if other <= scene { &after } else { &before };
            assert_eq!(
                weights(other),
                expected[other],
                "scene {other} after {scene}"
            );
        }
    }
}

/// A 1x1 PNG.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// `loadTextureImage`: every filter and wrapping, which textures share an
/// object, an image that does not decode, and `EXT_materials_bump`.
#[test]
fn textures_and_bump_maps_match_three_js() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let png = asset.accessor(&PNG, UNSIGNED_BYTE, "SCALAR", PNG.len());
    let broken = asset.accessor(b"not an image", UNSIGNED_BYTE, "SCALAR", 12);

    let filters = [9728, 9729, 9984, 9985, 9986, 9987];
    let wraps = [33071, 33648, 10497];
    let mut samplers: Vec<Value> = (0..filters.len())
        .map(|i| {
            json!({
                "minFilter": filters[i], "magFilter": filters[i % 2],
                "wrapS": wraps[i % 3], "wrapT": wraps[(i + 1) % 3]
            })
        })
        .collect();
    samplers.push(json!({}));
    let mut textures: Vec<Value> = (0..samplers.len())
        .map(|sampler| json!({ "source": 0, "sampler": sampler }))
        .collect();
    // The same image and sampler again, the default sampler, a failed image.
    textures.push(json!({ "source": 0, "sampler": 0 }));
    textures.push(json!({ "source": 0 }));
    textures.push(json!({ "source": 1 }));

    let material = |i: usize| {
        json!({
            "pbrMetallicRoughness": { "baseColorTexture": { "index": i, "extensions": {
                "KHR_texture_transform": { "scale": [2.0, 3.0] }
            } } },
            "extensions": { "EXT_materials_bump": { "bumpTexture": { "index": i } } }
        })
    };
    let mut materials: Vec<Value> = (0..textures.len()).map(material).collect();
    materials[1]["extensions"]["EXT_materials_bump"]["bumpFactor"] = json!(0.25);
    // One image as sRGB colour, then as linear data through another sampler.
    samplers.push(json!({ "minFilter": 9728, "wrapS": 33071 }));
    textures.push(json!({ "source": 0, "sampler": samplers.len() - 1 }));
    materials[0]["extensions"]["EXT_materials_bump"]["bumpTexture"]["index"] =
        json!(textures.len() - 1);
    let meshes: Vec<Value> = (0..materials.len())
        .map(|material| {
            json!({ "primitives": [{ "attributes": { "POSITION": position }, "material": material }] })
        })
        .collect();

    for used in [
        json!(["EXT_materials_bump"]),
        json!(["EXT_materials_bump", "KHR_texture_transform"]),
    ] {
        let mut document = json!({
            "extensionsUsed": used,
            "images": [
                { "bufferView": png, "mimeType": "image/png" },
                { "bufferView": broken, "mimeType": "image/png", "extras": { "fails": true } }
            ],
            "samplers": samplers, "textures": textures, "materials": materials, "meshes": meshes
        });
        one_node_per_mesh(&mut document);
        load_like_three(&asset.clone().glb(document));
    }
}

#[test]
fn physical_extensions_dispersion_matches_three_js() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let materials = [
        json!({ "extensions": {
            "KHR_materials_dispersion": { "dispersion": 0.65 },
            "KHR_materials_transmission": { "transmissionFactor": 1.0 }
        } }),
        json!({ "extensions": { "KHR_materials_dispersion": {} } }),
        json!({}),
    ];
    let meshes: Vec<_> = (0..materials.len())
        .map(|material| {
            json!({
                "primitives": [{ "attributes": { "POSITION": position }, "material": material }]
            })
        })
        .collect();
    let mut document = json!({
        "extensionsUsed": ["KHR_materials_dispersion", "KHR_materials_transmission"],
        "extensionsRequired": ["KHR_materials_dispersion"],
        "materials": materials, "meshes": meshes
    });
    one_node_per_mesh(&mut document);
    let gltf = load_like_three(&asset.glb(document));
    assert_eq!(gltf.materials[0].dispersion, Some(0.65));
    assert_eq!(gltf.materials[1].dispersion, Some(0.0));
    assert_eq!(gltf.materials[2].dispersion, None);
}

#[test]
fn physical_extensions_maps_match_three_js() {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let png = asset.accessor(&PNG, UNSIGNED_BYTE, "SCALAR", PNG.len());
    let uv = asset.floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0], "VEC2", 2);
    // Distinct channels and transforms expose swapped maps on the same source image.
    let mut document = json!({
        "extensionsUsed": ["KHR_materials_sheen", "KHR_materials_specular",
            "KHR_materials_iridescence", "KHR_materials_diffuse_roughness", "KHR_texture_transform"],
        "images": [{ "bufferView": png, "mimeType": "image/png" }],
        "textures": [{ "source": 0 }],
        "materials": [{ "extensions": {
            "KHR_materials_sheen": {
                "sheenColorFactor": [0.2, 0.4, 0.6], "sheenRoughnessFactor": 0.7,
                "sheenColorTexture": { "index": 0, "texCoord": 1 },
                "sheenRoughnessTexture": { "index": 0 }
            },
            "KHR_materials_specular": { "specularTexture": { "index": 0, "texCoord": 2 } },
            "KHR_materials_diffuse_roughness": {
                "diffuseRoughnessFactor": 0.4,
                "diffuseRoughnessTexture": { "index": 0, "extensions": {
                    "KHR_texture_transform": { "texCoord": 3, "scale": [2.0, 3.0] }
                } }
            },
            "KHR_materials_iridescence": {
                "iridescenceFactor": 0.5,
                "iridescenceTexture": { "index": 0, "texCoord": 1 },
                "iridescenceThicknessTexture": { "index": 0, "extensions": {
                    "KHR_texture_transform": { "scale": [0.5, 0.5] }
                } }
            }
        } }],
        "meshes": [{ "primitives": [{ "attributes": {
            "POSITION": position, "TEXCOORD_0": uv, "TEXCOORD_1": uv,
            "TEXCOORD_2": uv, "TEXCOORD_3": uv
        }, "material": 0 }] }]
    });
    one_node_per_mesh(&mut document);
    let gltf = load_like_three(&asset.clone().glb(document.clone()));
    let node = gltf.nodes[0].borrow();
    let material = node.payload.material().unwrap();
    assert_physical_bindings(material);

    // The loader must report an unsupported texture coordinate set before drawing.
    document["materials"][0]["extensions"]["KHR_materials_specular"]["specularTexture"]
        ["texCoord"] = json!(4);
    assert!(matches!(
        GltfLoader::parse(&asset.glb(document), Default::default()),
        Err(three_rs::Error::Gltf(
            three_rs::GltfError::UnsupportedTexCoord(4)
        ))
    ));
}

fn assert_physical_bindings(material: &MeshBasicNodeMaterial) {
    use three_rs::lights::LightKind;
    use three_rs::materials::phong::LightDesc;
    use three_rs::materials::{setup, SetupContext};
    use three_rs::nodes::node::TextureSource;
    use three_rs::nodes::{BindingDesc, NodeBuilder};

    let context = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: None,
        }],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(material, &context, None));
    for name in ["uv", "uv1", "uv2", "uv3"] {
        assert!(program.attributes.iter().any(|a| a.name == name), "{name}");
    }
    let bound = |map: &Option<Texture>| {
        let id = map.as_ref().unwrap().id();
        program.groups.iter().flatten().any(|binding| {
            matches!(binding, BindingDesc::Texture { source: TextureSource::Texture2D(texture), .. } if texture.id() == id)
        })
    };
    assert!(bound(&material.sheen_color_map));
    assert!(bound(&material.sheen_roughness_map));
    assert!(bound(&material.specular_intensity_map));
    assert!(bound(&material.diffuse_roughness_map));
    assert!(bound(&material.iridescence_thickness_map));
    assert!(!bound(&material.iridescence_map));
}

fn shared_physical_asset(extensions: Value) -> Vec<u8> {
    let mut asset = Asset::default();
    let position = asset.positions(&TRIANGLE);
    let png = asset.accessor(&PNG, UNSIGNED_BYTE, "SCALAR", PNG.len());
    let mut used: Vec<_> = extensions.as_object().unwrap().keys().cloned().collect();
    used.push("KHR_texture_transform".into());
    let mut document = json!({
        "extensionsUsed": used,
        "images": [{ "bufferView": png, "mimeType": "image/png" }],
        "textures": [{ "source": 0 }],
        "materials": [{ "extensions": extensions }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": position }, "material": 0 }] }]
    });
    one_node_per_mesh(&mut document);
    asset.glb(document)
}

#[test]
fn shared_physical_texture_color_space_matches_three_js() {
    let plain = json!({"index": 0});
    let uv1 = json!({"index": 0, "texCoord": 1});
    let transformed = json!({"index": 0, "extensions": {
        "KHR_texture_transform": {"scale": [2.0, 1.0]}
    }});
    let no_op = json!({"index": 0, "extensions": {"KHR_texture_transform": {"texCoord": 0}}});
    for (color, data) in [
        (&plain, &uv1),
        (&plain, &no_op),
        (&plain, &transformed),
        (&plain, &plain),
        (&uv1, &plain),
        (&transformed, &uv1),
    ] {
        load_like_three(&shared_physical_asset(json!({
            "KHR_materials_sheen": {"sheenColorTexture": color, "sheenRoughnessTexture": data},
            "KHR_materials_diffuse_roughness": {"diffuseRoughnessTexture": data},
            "KHR_materials_specular": {"specularTexture": data},
            "KHR_materials_iridescence": {"iridescenceTexture": data}
        })));
    }
    load_like_three(&shared_physical_asset(json!({
        "KHR_materials_diffuse_roughness": {}, "KHR_materials_sheen": {}
    })));
}

#[test]
fn malformed_physical_texture_references_are_rejected() {
    for reference in [
        json!({"index": 1}),
        json!({"index": u64::from(u32::MAX) + 1}),
        json!({"index": -1}),
        json!({"index": 0.5}),
        json!({}),
        Value::Null,
    ] {
        let glb = shared_physical_asset(json!({
            "KHR_materials_diffuse_roughness": {"diffuseRoughnessTexture": reference}
        }));
        if let Some(output) = run_reference(&glb) {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success()
                    && stderr.contains("TypeError")
                    && stderr.contains("GLTFLoader.js"),
                "{reference}: {stderr}"
            );
        }
        assert!(
            matches!(
                GltfLoader::parse(&glb, Default::default()),
                Err(three_rs::Error::Gltf(
                    three_rs::GltfError::MissingIndex {
                        kind: "texture",
                        ..
                    } | three_rs::GltfError::InvalidTextureReference("index")
                ))
            ),
            "{reference}"
        );
    }
}

#[test]
fn texture_coordinates_never_wrap_to_uv_zero() {
    let beyond_wasm_usize = u64::from(u32::MAX) + 1;
    for reference in [
        json!({"index": 0, "texCoord": beyond_wasm_usize}),
        json!({"index": 0, "extensions": {
            "KHR_texture_transform": {"texCoord": beyond_wasm_usize}
        }}),
    ] {
        let glb = shared_physical_asset(json!({
            "KHR_materials_specular": {"specularTexture": reference}
        }));
        assert!(matches!(
            GltfLoader::parse(&glb, Default::default()),
            Err(three_rs::Error::Gltf(
                three_rs::GltfError::UnsupportedTexCoord(_)
                    | three_rs::GltfError::InvalidTextureReference("texCoord")
            ))
        ));
    }
}
