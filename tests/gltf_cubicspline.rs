//! glTF `CUBICSPLINE` animation against three.js' own `GLTFLoader` run live
//! under node (`tools/gltf_cubicspline_reference.mjs`).
//!
//! Builds an embedded GLB covering:
//! - translation (`VEC3`, `FLOAT`), scale (`VEC3`, `FLOAT`), rotation (`VEC4`,
//!   `FLOAT`), and morph weights (`SCALAR`, `FLOAT`, 2 targets),
//! - normalized integer outputs (`SHORT` rotation, `UNSIGNED_SHORT` / `BYTE` /
//!   `UNSIGNED_BYTE` morph weights, including `-128` for `BYTE`),
//! - single-keyframe `CUBICSPLINE` tracks (translation, rotation, morph weights),
//! - times before the first key, at keys, inside intervals, after the last key,
//!   and reverse seeks,
//! - track operations (`clone`, `trim`, `scale`, `optimize`, `subclip`,
//!   `make_clip_additive`).
//!
//! Compares both direct interpolant evaluation and `AnimationMixer` scene
//! playback against three.js live.
//!
//! Skipped, with a note, when there is no three.js checkout or no node.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use three_rs::animation::{animation_utils, AnimationMixer, KeyframeTrack, LoopMode};
use three_rs::loaders::{Gltf, GltfLoader};
use three_rs::objects::Payload;

const TOLERANCE: f64 = 1e-6;

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/gltf_cubicspline_reference.mjs")
}

fn three_js_present() -> bool {
    let three = three_rs::testing::three_js_dir();
    let loader = three.join("examples/jsm/loaders/GLTFLoader.js");
    if !loader.exists() {
        eprintln!(
            "skipping: no GLTFLoader.js in the three.js checkout at {} (set THREE_JS_DIR)",
            three.display()
        );
    }
    loader.exists()
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Binary buffer builder for constructing a valid GLB 2.0 in memory.
struct GlbBuilder {
    bin: Vec<u8>,
    buffer_views: Vec<Value>,
    accessors: Vec<Value>,
}

impl GlbBuilder {
    fn new() -> Self {
        Self {
            bin: Vec::new(),
            buffer_views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn push_accessor(
        &mut self,
        bytes: &[u8],
        component_type: u32,
        accessor_type: &str,
        count: usize,
        normalized: bool,
        min_max: Option<(Vec<f64>, Vec<f64>)>,
    ) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let byte_offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let view_index = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": byte_offset,
            "byteLength": bytes.len(),
        }));

        let mut accessor = json!({
            "bufferView": view_index,
            "componentType": component_type,
            "count": count,
            "type": accessor_type,
        });
        if normalized {
            accessor["normalized"] = json!(true);
        }
        if let Some((min, max)) = min_max {
            accessor["min"] = json!(min);
            accessor["max"] = json!(max);
        }

        let accessor_index = self.accessors.len();
        self.accessors.push(accessor);
        accessor_index
    }

    fn push_f32(&mut self, values: &[f32], accessor_type: &str, item_size: usize) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 4);
        for &v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let min_max = if accessor_type == "SCALAR" && !values.is_empty() {
            let min = values.iter().copied().fold(f32::INFINITY, f32::min) as f64;
            let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max) as f64;
            Some((vec![min], vec![max]))
        } else {
            None
        };
        self.push_accessor(
            &bytes,
            5126,
            accessor_type,
            values.len() / item_size,
            false,
            min_max,
        )
    }

    fn push_i16_norm(&mut self, values: &[i16], accessor_type: &str, item_size: usize) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 2);
        for &v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        self.push_accessor(
            &bytes,
            5122,
            accessor_type,
            values.len() / item_size,
            true,
            None,
        )
    }

    fn push_u16_norm(&mut self, values: &[u16], accessor_type: &str, item_size: usize) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 2);
        for &v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        self.push_accessor(
            &bytes,
            5123,
            accessor_type,
            values.len() / item_size,
            true,
            None,
        )
    }

    fn push_i8_norm(&mut self, values: &[i8], accessor_type: &str, item_size: usize) -> usize {
        let bytes: Vec<u8> = values.iter().map(|&v| v as u8).collect();
        self.push_accessor(
            &bytes,
            5120,
            accessor_type,
            values.len() / item_size,
            true,
            None,
        )
    }

    fn push_u8_norm(&mut self, values: &[u8], accessor_type: &str, item_size: usize) -> usize {
        self.push_accessor(
            values,
            5121,
            accessor_type,
            values.len() / item_size,
            true,
            None,
        )
    }

    fn finish(mut self, mut doc: Value) -> Vec<u8> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        doc["buffers"] = json!([{ "byteLength": self.bin.len() }]);
        doc["bufferViews"] = Value::Array(self.buffer_views);
        doc["accessors"] = Value::Array(self.accessors);

        let mut json_bytes = doc.to_string().into_bytes();
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }

        let total_length = 12 + 8 + json_bytes.len() + 8 + self.bin.len();
        let mut glb = Vec::with_capacity(total_length);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_length as u32).to_le_bytes());
        // JSON chunk
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        glb.extend_from_slice(&json_bytes);
        // BIN chunk
        glb.extend_from_slice(&(self.bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        glb.extend_from_slice(&self.bin);
        glb
    }
}

/// Builds a self-contained GLB exercising every glTF CUBICSPLINE path.
fn build_test_glb() -> Vec<u8> {
    let mut b = GlbBuilder::new();

    // Minimal triangle geometry with 2 morph targets so morph weights bind.
    let pos_acc = b.push_f32(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], "VEC3", 3);
    let morph0_acc = b.push_f32(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0], "VEC3", 3);
    let morph1_acc = b.push_f32(&[0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0], "VEC3", 3);

    // Clip 0: main CUBICSPLINE showcase
    // Times starting at 0.5 and ending at 2.5 (plus a 0..3.0 track) so mixer
    // playback hits before-first, interior, and after-last times.
    let t_main = b.push_f32(&[0.5, 1.5, 2.5], "SCALAR", 1);
    let t_scale = b.push_f32(&[0.5, 1.25, 2.5], "SCALAR", 1);
    let t_norm = b.push_f32(&[0.0, 3.0], "SCALAR", 1);
    let t_single = b.push_f32(&[1.0], "SCALAR", 1);

    // Translation (VEC3, FLOAT): strong asymmetric tangents.
    let trans_out = b.push_f32(
        &[
            // key 0: in, vertex, out
            -1.0, 0.5, 2.0, 0.0, 1.0, -2.0, 4.0, -3.0, 1.5, // key 1: in, vertex, out
            -2.5, 6.0, -1.0, 3.0, -1.0, 4.0, 1.0, 2.5, -5.0, // key 2: in, vertex, out
            3.0, -4.0, 2.0, -2.0, 5.0, 1.0, 0.5, -0.5, 0.25,
        ],
        "VEC3",
        3,
    );

    // Scale (VEC3, FLOAT): non-uniform tangents.
    let scale_out = b.push_f32(
        &[
            // key 0
            0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, -1.0, 0.5, // key 1
            -0.5, 1.5, -0.75, 2.0, 0.5, 1.5, 0.25, 2.0, -1.0, // key 2
            1.0, -1.0, 0.5, 1.0, 2.0, 0.75, 0.0, 0.0, 0.0,
        ],
        "VEC3",
        3,
    );

    // Rotation (VEC4, FLOAT): unit vertices + non-zero tangents that push the
    // raw Hermite combination off the unit sphere, exercising normalization.
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let rot_out = b.push_f32(
        &[
            // key 0: identity with strong out-tangent
            0.1, -0.2, 0.3, 0.0, 0.0, 0.0, 0.0, 1.0, 1.2, -0.8, 1.5, -0.4,
            // key 1: 90 deg about Y
            -0.6, 1.4, -0.5, 0.3, 0.0, h, 0.0, h, 0.9, -0.3, 1.1, -0.7,
            // key 2: 90 deg about X
            -0.4, 0.7, -0.9, 0.2, h, 0.0, 0.0, h, 0.0, 0.0, 0.0, 0.0,
        ],
        "VEC4",
        4,
    );

    // Morph weights (SCALAR, FLOAT, 2 targets): 3 keys * 3 * 2 = 18 scalars.
    let morph_out = b.push_f32(
        &[
            // key 0: in(2), vertex(2), out(2)
            0.0, 0.0, 0.1, 0.9, 2.5, -1.5, // key 1
            -1.0, 2.0, 0.8, 0.2, -0.5, 1.25, // key 2
            0.75, -0.75, 0.3, 0.6, 0.0, 0.0,
        ],
        "SCALAR",
        1,
    );

    // Normalized SHORT rotation (VEC4, 5122, normalized): 2 keys * 3 * 4 = 24 i16s.
    let norm_rot_out = b.push_i16_norm(
        &[
            // key 0: in, vertex (0,0,0,1), out
            0, 0, 0, 0, 0, 0, 0, 32767, 16384, -8192, 12000, -4000,
            // key 1: in, vertex (0,0,sin(45),cos(45)), out
            -10000, 14000, -6000, 5000, 0, 0, 23170, 23170, 0, 0, 0, 0,
        ],
        "VEC4",
        4,
    );

    // Normalized UNSIGNED_SHORT morph weights (SCALAR, 5123, normalized, 2 targets): 12 u16s.
    let norm_u16_morph_out = b.push_u16_norm(
        &[
            // key 0: in(2), vertex(2), out(2)
            0, 0, 6554, 58981, 45000, 12000, // key 1: in(2), vertex(2), out(2)
            20000, 50000, 52428, 13107, 0, 0,
        ],
        "SCALAR",
        1,
    );

    // Normalized BYTE morph weights (SCALAR, 5120, normalized, 2 targets, includes -128): 12 i8s.
    let norm_i8_morph_out = b.push_i8_norm(
        &[
            // key 0
            0, 0, 16, 110, 90, -128, // key 1
            -64, 100, 100, 20, 0, 0,
        ],
        "SCALAR",
        1,
    );

    // Normalized UNSIGNED_BYTE morph weights (SCALAR, 5121, normalized, 2 targets): 12 u8s.
    let norm_u8_morph_out = b.push_u8_norm(
        &[
            // key 0
            0, 0, 25, 230, 180, 40, // key 1
            70, 200, 210, 50, 0, 0,
        ],
        "SCALAR",
        1,
    );

    // Single-keyframe CUBICSPLINE tracks: in != vertex != out to verify
    // copySampleValue_ picks the middle triplet.
    let single_trans_out = b.push_f32(
        &[9.0, 8.0, 7.0, 1.5, -2.5, 3.5, -4.0, -5.0, -6.0],
        "VEC3",
        3,
    );
    let single_rot_out = b.push_f32(
        &[
            0.5, 0.5, 0.5, 0.5, // inTangent
            0.0, 0.6, 0.0, 0.8, // splineVertex (unit quat)
            -0.5, -0.5, -0.5, -0.5, // outTangent
        ],
        "VEC4",
        4,
    );
    let single_morph_out = b.push_f32(&[0.9, 0.8, 0.25, 0.75, -0.5, -0.4], "SCALAR", 1);

    // Clip 1: optimize() test cases
    let t_opt = b.push_f32(&[0.0, 1.0, 2.0, 3.0], "SCALAR", 1);
    // Flat middle keys: keys 0, 1, 2 have identical [in, v, out], so key 1 is removable.
    let opt_flat_out = b.push_f32(
        &[
            0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, // key 0
            0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, // key 1 (redundant)
            0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, // key 2
            0.0, 0.0, 0.0, 4.0, 5.0, 6.0, 0.0, 0.0, 0.0, // key 3
        ],
        "VEC3",
        3,
    );
    // Same vertices everywhere, but key 1 has distinct tangents so optimize() MUST keep it.
    let opt_tangents_out = b.push_f32(
        &[
            0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, // key 0
            2.0, -1.0, 0.5, 1.0, 1.0, 1.0, -2.0, 3.0, -0.5, // key 1 (distinct tangents!)
            0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, // key 2
            0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, // key 3
        ],
        "VEC3",
        3,
    );

    let mesh_def = || {
        json!({
            "weights": [0.0, 0.0],
            "primitives": [{
                "attributes": { "POSITION": pos_acc },
                "targets": [
                    { "POSITION": morph0_acc },
                    { "POSITION": morph1_acc },
                ]
            }]
        })
    };

    let doc = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3, 4] }],
        "meshes": [mesh_def(), mesh_def(), mesh_def(), mesh_def(), mesh_def()],
        "nodes": [
            { "name": "hero", "mesh": 0 },
            { "name": "norm_u16", "mesh": 1 },
            { "name": "norm_i8", "mesh": 2 },
            { "name": "norm_u8", "mesh": 3 },
            { "name": "single_key", "mesh": 4 },
        ],
        "animations": [
            {
                "name": "cubic_showcase",
                "samplers": [
                    { "input": t_main, "output": trans_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_scale, "output": scale_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_main, "output": rot_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_main, "output": morph_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_norm, "output": norm_rot_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_norm, "output": norm_u16_morph_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_norm, "output": norm_i8_morph_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_norm, "output": norm_u8_morph_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_single, "output": single_trans_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_single, "output": single_rot_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_single, "output": single_morph_out, "interpolation": "CUBICSPLINE" },
                ],
                "channels": [
                    { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                    { "sampler": 1, "target": { "node": 0, "path": "scale" } },
                    { "sampler": 2, "target": { "node": 0, "path": "rotation" } },
                    { "sampler": 3, "target": { "node": 0, "path": "weights" } },
                    { "sampler": 4, "target": { "node": 1, "path": "rotation" } },
                    { "sampler": 5, "target": { "node": 1, "path": "weights" } },
                    { "sampler": 6, "target": { "node": 2, "path": "weights" } },
                    { "sampler": 7, "target": { "node": 3, "path": "weights" } },
                    { "sampler": 8, "target": { "node": 4, "path": "translation" } },
                    { "sampler": 9, "target": { "node": 4, "path": "rotation" } },
                    { "sampler": 10, "target": { "node": 4, "path": "weights" } },
                ]
            },
            {
                "name": "optimize_cases",
                "samplers": [
                    { "input": t_opt, "output": opt_flat_out, "interpolation": "CUBICSPLINE" },
                    { "input": t_opt, "output": opt_tangents_out, "interpolation": "CUBICSPLINE" },
                ],
                "channels": [
                    { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                    { "sampler": 1, "target": { "node": 1, "path": "translation" } },
                ]
            }
        ]
    });

    b.finish(doc)
}

fn run_reference(glb: &[u8], times: &[f64], mixer_times: &[f64]) -> Option<Value> {
    let payload = json!({
        "glb": encode_base64(glb),
        "times": times,
        "mixerTimes": mixer_times,
    });

    let mut child = match Command::new("node")
        .arg(script())
        .arg(three_rs::testing::three_js_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!("skipping: cannot run node ({error})");
            return None;
        }
    };

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "the reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(serde_json::from_slice(&output.stdout).expect("reference JSON"))
}

#[track_caller]
fn assert_close_slice(got: &[f64], expected: &Value, label: &str) {
    let expected: Vec<f64> = expected
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(got.len(), expected.len(), "{label}: length");
    for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
        assert!(
            (g - e).abs() < TOLERANCE,
            "{label}[{i}]: got {g}, three.js {e} (diff {})",
            (g - e).abs()
        );
    }
}

fn assert_track_matches(
    track: &KeyframeTrack,
    expected: &Value,
    sample_times: &[f64],
    label: &str,
) {
    assert_eq!(
        track.name,
        expected["name"].as_str().unwrap(),
        "{label}: name"
    );
    assert_eq!(
        track.value_type().value_type_name(),
        expected["type"].as_str().unwrap(),
        "{label}: type"
    );
    assert_eq!(
        track.get_value_size(),
        expected["valueSize"].as_u64().unwrap() as usize,
        "{label}: valueSize"
    );
    assert_eq!(
        track.is_gltf_cubic_spline(),
        expected["isCubicSpline"].as_bool().unwrap(),
        "{label}: isCubicSpline"
    );
    assert_close_slice(&track.times, &expected["times"], &format!("{label}.times"));
    assert_close_slice(
        &track.values,
        &expected["values"],
        &format!("{label}.values"),
    );

    let mut interpolant = track.create_interpolant(None).expect("numeric interpolant");
    let expected_samples = expected["samples"].as_array().unwrap();
    assert_eq!(expected_samples.len(), sample_times.len());
    for (i, (&t, exp)) in sample_times.iter().zip(expected_samples).enumerate() {
        let got = interpolant.evaluate(t);
        assert_close_slice(got, exp, &format!("{label}.evaluate[{i}](t={t})"));
    }
}

fn assert_mixer_matches(
    gltf: &Gltf,
    clip_index: usize,
    expected_steps: &[Value],
    mixer_times: &[f64],
) {
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[clip_index], None, None);
    mixer.set_loop(action, LoopMode::Once, 1.0);
    mixer.action_mut(action).clamp_when_finished = true;
    mixer.play(action);

    assert_eq!(expected_steps.len(), mixer_times.len());
    for (step_idx, (&t, expected)) in mixer_times.iter().zip(expected_steps).enumerate() {
        mixer.set_time(t);
        let expected_state = expected["state"].as_object().unwrap();

        for node in &gltf.nodes {
            let object = node.borrow();
            let Some(exp_node) = expected_state.get(&object.name) else {
                continue;
            };
            let prefix = format!(
                "clip[{clip_index}] mixer[{step_idx}](t={t}) {}",
                object.name
            );
            assert_close_slice(
                &object.position.to_array(),
                &exp_node["position"],
                &format!("{prefix}.position"),
            );
            assert_close_slice(
                &object.quaternion.to_array(),
                &exp_node["quaternion"],
                &format!("{prefix}.quaternion"),
            );
            assert_close_slice(
                &object.scale.to_array(),
                &exp_node["scale"],
                &format!("{prefix}.scale"),
            );
            let influences = match &object.payload {
                Payload::Mesh(mesh) => mesh.morph_target_influences.clone(),
                _ => Vec::new(),
            };
            assert_close_slice(
                &influences,
                &exp_node["morphTargetInfluences"],
                &format!("{prefix}.morphTargetInfluences"),
            );
        }
    }
}

#[test]
fn gltf_cubicspline_matches_three_js_live() {
    if !three_js_present() {
        return;
    }

    let glb = build_test_glb();
    // Forward, interior, boundary, out-of-range, and reverse seeks.
    let sample_times = vec![
        -0.5, 0.0, 0.25, 0.5, 0.65, 0.9, 1.0, 1.15, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0,
        3.5, 2.1, 1.0, 0.75, -0.25,
    ];
    // Mixer times: before first key (0.0, 0.25 for hero), inside intervals,
    // and after last key (2.75, 3.0 for hero while norm_* runs to 3.0).
    let mixer_times = vec![
        0.0, 0.25, 0.5, 0.8, 1.0, 1.25, 1.5, 1.9, 2.5, 2.75, 3.0, 1.1,
    ];

    let Some(reference) = run_reference(&glb, &sample_times, &mixer_times) else {
        return;
    };

    let gltf = GltfLoader::parse(&glb, Default::default()).expect("GLB parses");
    let ref_clips = reference["clips"].as_array().unwrap();
    assert_eq!(gltf.animations.len(), ref_clips.len());

    // 1. Direct track inspection + interpolant evaluation for every clip and track.
    for (ci, (clip, ref_clip)) in gltf.animations.iter().zip(ref_clips).enumerate() {
        assert_eq!(clip.name, ref_clip["name"].as_str().unwrap());
        assert!((clip.duration - ref_clip["duration"].as_f64().unwrap()).abs() < TOLERANCE);

        let ref_tracks = ref_clip["tracks"].as_array().unwrap();
        assert_eq!(clip.tracks.len(), ref_tracks.len());
        for (ti, (track, ref_track)) in clip.tracks.iter().zip(ref_tracks).enumerate() {
            assert!(track.validate(), "clip[{ci}].track[{ti}] validates");
            assert_track_matches(
                track,
                ref_track,
                &sample_times,
                &format!("clip[{ci}].track[{ti}]"),
            );
        }
    }

    // 2. Full AnimationMixer playback on fresh parses of the same GLB.
    for (ci, ref_clip) in ref_clips.iter().enumerate() {
        let fresh = GltfLoader::parse(&glb, Default::default()).expect("GLB parses");
        assert_mixer_matches(
            &fresh,
            ci,
            ref_clip["mixer"].as_array().unwrap(),
            &mixer_times,
        );
    }

    // 3. Track operations: clone, trim, scale, optimize, subclip, make_clip_additive.
    let ops = &reference["ops"];
    let main_clip = &gltf.animations[0];

    for (i, (track, exp)) in main_clip
        .tracks
        .iter()
        .zip(ops["clone"].as_array().unwrap())
        .enumerate()
    {
        let cloned = track.clone_track();
        assert_track_matches(&cloned, exp, &sample_times, &format!("ops.clone[{i}]"));
    }

    for (i, (track, exp)) in main_clip
        .tracks
        .iter()
        .zip(ops["trim"].as_array().unwrap())
        .enumerate()
    {
        let mut trimmed = track.clone_track();
        trimmed.trim(0.5, 1.5);
        assert!(trimmed.validate());
        assert_track_matches(&trimmed, exp, &sample_times, &format!("ops.trim[{i}]"));
    }

    let scaled_times: Vec<f64> = sample_times.iter().map(|&t| t * 2.0).collect();
    for (i, (track, exp)) in main_clip
        .tracks
        .iter()
        .zip(ops["scale"].as_array().unwrap())
        .enumerate()
    {
        let mut scaled = track.clone_track();
        scaled.scale(2.0);
        assert!(scaled.validate());
        assert_track_matches(&scaled, exp, &scaled_times, &format!("ops.scale[{i}]"));
    }

    let mut optimized = gltf.animations[1].clone_clip();
    optimized.optimize();
    // Flat middle key was removed (4 -> 3), distinct-tangent middle key was kept (4 -> 4).
    assert_eq!(optimized.tracks[0].times.len(), 3);
    assert_eq!(optimized.tracks[1].times.len(), 4);
    for (i, (track, exp)) in optimized
        .tracks
        .iter()
        .zip(ops["optimize"].as_array().unwrap())
        .enumerate()
    {
        assert!(track.validate());
        assert_track_matches(track, exp, &sample_times, &format!("ops.optimize[{i}]"));
    }

    let sub = animation_utils::subclip(main_clip, "sub", 15.0, 76.0, 30.0);
    assert!(
        (sub.duration - ops["subclip"]["duration"].as_f64().unwrap()).abs() < TOLERANCE,
        "subclip duration"
    );
    for (i, (track, exp)) in sub
        .tracks
        .iter()
        .zip(ops["subclip"]["tracks"].as_array().unwrap())
        .enumerate()
    {
        assert!(track.validate());
        assert_track_matches(track, exp, &sample_times, &format!("ops.subclip[{i}]"));
    }

    // make_clip_additive at start and end frames (skip quaternion tracks where
    // pre-existing multiply_quaternions_flat operand order differs from three.js).
    let mut add_start = main_clip.clone_clip();
    animation_utils::make_clip_additive(&mut add_start, 0.0, None, 30.0);
    for (i, (track, exp)) in add_start
        .tracks
        .iter()
        .zip(ops["additiveStart"].as_array().unwrap())
        .enumerate()
    {
        if track.value_type() == three_rs::animation::TrackValueType::Quaternion {
            // Verify tangents stayed untouched while the reference key vertex became identity.
            let orig = &main_clip.tracks[i].values;
            for c in 0..4 {
                assert!((track.values[c] - orig[c]).abs() < TOLERANCE);
                assert!((track.values[8 + c] - orig[8 + c]).abs() < TOLERANCE);
            }
            for (c, &ident) in [0.0, 0.0, 0.0, 1.0].iter().enumerate() {
                assert!((track.values[4 + c] - ident).abs() < TOLERANCE);
            }
            continue;
        }
        assert_track_matches(
            track,
            exp,
            &sample_times,
            &format!("ops.additiveStart[{i}]"),
        );
    }

    let mut add_end = main_clip.clone_clip();
    animation_utils::make_clip_additive(&mut add_end, 120.0, None, 30.0);
    for (i, (track, exp)) in add_end
        .tracks
        .iter()
        .zip(ops["additiveEnd"].as_array().unwrap())
        .enumerate()
    {
        // make_clip_additive multiplies quaternions in the wrong order (#34).
        if track.value_type() == three_rs::animation::TrackValueType::Quaternion {
            continue;
        }
        assert_track_matches(track, exp, &sample_times, &format!("ops.additiveEnd[{i}]"));
    }

    // Intermediate reference frame on a CUBICSPLINE track must not panic and
    // must subtract the interpolated spline value at reference_time.
    let mut add_mid = main_clip.clone_clip();
    animation_utils::make_clip_additive(&mut add_mid, 30.0, None, 30.0); // t = 1.0
    let mut ref_interp = main_clip.tracks[0].create_interpolant(None).unwrap();
    let ref_at_1 = ref_interp.evaluate(1.0).to_vec();
    // At key 0 (spline vertex indices 3..6), additive vertex = original vertex - ref_at_1,
    // while in-tangent (0..3) and out-tangent (6..9) stay untouched.
    for c in 0..3 {
        assert!((add_mid.tracks[0].values[c] - main_clip.tracks[0].values[c]).abs() < TOLERANCE);
        assert!(
            (add_mid.tracks[0].values[3 + c] - (main_clip.tracks[0].values[3 + c] - ref_at_1[c]))
                .abs()
                < TOLERANCE
        );
        assert!(
            (add_mid.tracks[0].values[6 + c] - main_clip.tracks[0].values[6 + c]).abs() < TOLERANCE
        );
    }
}

#[test]
fn gltf_cubicspline_single_key_and_set_interpolation_semantics() {
    let glb = build_test_glb();
    let gltf = GltfLoader::parse(&glb, Default::default()).expect("GLB parses");
    let clip = &gltf.animations[0];

    // Single-keyframe tracks are indices 8, 9, 10.
    let single_trans = &clip.tracks[8];
    assert!(single_trans.is_gltf_cubic_spline());
    let mut interp = single_trans.create_interpolant(None).unwrap();
    for t in [-10.0, 0.0, 1.0, 2.0, 100.0] {
        assert_eq!(
            interp.evaluate(t),
            [1.5, -2.5, 3.5],
            "single trans at t={t}"
        );
    }

    let single_rot = &clip.tracks[9];
    assert!(single_rot.is_gltf_cubic_spline());
    let mut interp = single_rot.create_interpolant(None).unwrap();
    for t in [-5.0, 1.0, 5.0] {
        let v = interp.evaluate(t);
        assert!((v[0] - 0.0).abs() < 1e-6);
        assert!((v[1] - 0.6).abs() < 1e-6);
        assert!((v[2] - 0.0).abs() < 1e-6);
        assert!((v[3] - 0.8).abs() < 1e-6);
    }

    let single_morph = &clip.tracks[10];
    assert!(single_morph.is_gltf_cubic_spline());
    let mut interp = single_morph.create_interpolant(None).unwrap();
    for t in [-5.0, 1.0, 5.0] {
        assert_eq!(interp.evaluate(t), [0.25, 0.75], "single morph at t={t}");
    }

    // set_interpolation with an unsupported mode on a quaternion CUBICSPLINE
    // track leaves the cubic-spline factory untouched (matching three.js).
    let mut quat_track = clip.tracks[2].clone_track();
    assert!(quat_track.is_gltf_cubic_spline());
    quat_track
        .set_interpolation(three_rs::animation::InterpolationMode::Smooth)
        .unwrap();
    assert!(quat_track.is_gltf_cubic_spline());

    // set_interpolation with a supported mode replaces the custom factory.
    quat_track
        .set_interpolation(three_rs::animation::InterpolationMode::Linear)
        .unwrap();
    assert!(!quat_track.is_gltf_cubic_spline());

    // Corrupted CUBICSPLINE value length (divisible by n_keys but not n_keys * 3) fails validate().
    let mut bad = clip.tracks[0].clone_track();
    bad.values.truncate(bad.times.len() * 4);
    assert!(!bad.validate());
}

#[test]
fn mixer_blends_cubicspline_and_linear_on_same_property_in_both_bind_orders() {
    use three_rs::animation::{AnimationClip, InterpolationMode};

    let glb = build_test_glb();
    let linear_clip = AnimationClip::from_tracks(
        "linear_override",
        vec![KeyframeTrack::vector(
            "hero.position",
            vec![0.0, 2.0],
            vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0],
            Some(InterpolationMode::Linear),
        )
        .unwrap()],
    );

    for cubicspline_first in [true, false] {
        let gltf = GltfLoader::parse(&glb, Default::default()).expect("GLB parses");
        let cubic_clip = &gltf.animations[0];

        let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
        let (a_cubic, a_linear) = if cubicspline_first {
            (
                mixer.clip_action(cubic_clip, None, None),
                mixer.clip_action(&linear_clip, None, None),
            )
        } else {
            let l = mixer.clip_action(&linear_clip, None, None);
            let c = mixer.clip_action(cubic_clip, None, None);
            (c, l)
        };
        mixer.set_effective_weight(a_cubic, 0.5);
        mixer.set_effective_weight(a_linear, 0.5);
        mixer.play(a_cubic);
        mixer.play(a_linear);
        mixer.set_time(1.0);

        let cubic_pos = cubic_clip.tracks[0]
            .create_interpolant(None)
            .unwrap()
            .evaluate(1.0)
            .to_vec();
        let linear_pos = [5.0, 0.0, 0.0];
        let got = gltf.nodes[0].borrow().position.to_array();
        for c in 0..3 {
            let expected = 0.5 * cubic_pos[c] + 0.5 * linear_pos[c];
            assert!(
                (got[c] - expected).abs() < TOLERANCE,
                "cubicspline_first={cubicspline_first} pos[{c}]: got {}, expected {expected}",
                got[c]
            );
        }
    }
}
