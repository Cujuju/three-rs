//! glTF primitive modes and `EXT_mesh_gpu_instancing`, drawn: a triangle
//! strip instanced twice, a line loop and a point, by the pixels they cover.
//! `tests/gltf_meshes.rs` compares the loaded scenes with three.js.

use serde_json::json;
use three_rs::loaders::GltfLoader;
use three_rs::{Color, PerspectiveCamera, Renderer, RendererParameters, Scene, Vector3};

const SIZE: usize = 400;
const CAMERA_Z: f64 = 10.0;
const FOV_DEGREES: f64 = 60.0;
/// How far from its ideal pixel a line or point may rasterize.
const REACH: isize = 1;

/// `floats` as a GLB whose accessors are consecutive runs of them, each
/// `(components, type)` long.
fn glb(floats: &[f32], runs: &[(usize, &str)], mut document: serde_json::Value) -> Vec<u8> {
    let mut at = 0;
    let (mut views, mut accessors) = (Vec::new(), Vec::new());
    for (i, &(length, kind)) in runs.iter().enumerate() {
        views.push(json!({ "buffer": 0, "byteOffset": at * 4, "byteLength": length * 4 }));
        accessors.push(json!({
            "bufferView": i, "componentType": 5126, "type": kind, "count": length / 3
        }));
        at += length;
    }
    assert_eq!(at, floats.len());
    document["asset"] = json!({ "version": "2.0" });
    document["buffers"] = json!([{ "byteLength": at * 4 }]);
    document["bufferViews"] = json!(views);
    document["accessors"] = json!(accessors);

    let mut text = serde_json::to_vec(&document).unwrap();
    text.resize(text.len().next_multiple_of(4), b' ');
    let bin: Vec<u8> = floats.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut out = b"glTF".to_vec();
    for word in [2, 12 + 8 + text.len() + 8 + bin.len(), text.len()] {
        out.extend((word as u32).to_le_bytes());
    }
    out.extend(b"JSON");
    out.extend(&text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&bin);
    out
}

#[test]
fn modes_and_instances_draw_where_they_should() {
    #[rustfmt::skip]
    let floats = [
        // A unit quad as a strip.
        -0.5, -0.5, 0.0, 0.5, -0.5, 0.0, -0.5, 0.5, 0.0, 0.5, 0.5, 0.0,
        // A square loop, whose last edge only the closing segment draws.
        -1.0, 2.0, 0.0, 1.0, 2.0, 0.0, 1.0, 4.0, 0.0, -1.0, 4.0, 0.0,
        // A point.
        0.0, -3.0, 0.0,
        // Instance translations and colours.
        -3.0, 0.0, 0.0, 3.0, 0.0, 0.0,
        1.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    let runs = [
        (12, "VEC3"),
        (12, "VEC3"),
        (3, "VEC3"),
        (6, "VEC3"),
        (6, "VEC3"),
    ];
    let mesh = |position: usize, mode: usize| {
        json!({ "primitives": [{
            "attributes": { "POSITION": position }, "mode": mode, "material": 0
        }] })
    };
    let gltf = GltfLoader::parse(
        &glb(
            &floats,
            &runs,
            json!({
                "scene": 0,
                "scenes": [{ "nodes": [0, 1, 2] }],
                "extensionsUsed": ["KHR_materials_unlit", "EXT_mesh_gpu_instancing"],
                "materials": [{ "extensions": { "KHR_materials_unlit": {} } }],
                "meshes": [mesh(0, 5), mesh(1, 2), mesh(2, 0)],
                "nodes": [
                    { "mesh": 0, "extensions": { "EXT_mesh_gpu_instancing": {
                        "attributes": { "TRANSLATION": 3, "_COLOR_0": 4 }
                    } } },
                    { "mesh": 1 },
                    { "mesh": 2 }
                ]
            }),
        ),
        Default::default(),
    )
    .unwrap();

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&gltf.scene);
    let mut camera = PerspectiveCamera::new(FOV_DEGREES, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, CAMERA_Z);
    camera.look_at(&Vector3::ZERO);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();

    // The brightest of each channel within `REACH` of a point at z = 0.
    let half = SIZE as f64 / 2.0;
    let per_unit = half / (CAMERA_Z * (FOV_DEGREES / 2.0).to_radians().tan());
    let near = |x: f64, y: f64| -> [u8; 3] {
        let (px, py) = (
            (half + x * per_unit) as isize,
            (half - y * per_unit) as isize,
        );
        let mut out = [0; 3];
        for dy in -REACH..=REACH {
            for dx in -REACH..=REACH {
                let at = ((py + dy) as usize * SIZE + (px + dx) as usize) * 4;
                for (c, value) in out.iter_mut().enumerate() {
                    *value = pixels[at + c].max(*value);
                }
            }
        }
        out
    };
    let lit = |[r, g, b]: [u8; 3]| [r > 128, g > 128, b > 128];

    // Both triangles of the strip, in each instance's place and colour.
    for corner in [-0.3, 0.3] {
        assert_eq!(lit(near(-3.0 + corner, corner)), [true, false, false]);
        assert_eq!(lit(near(3.0 + corner, corner)), [false, true, false]);
    }
    // The loop's four edges, the closing one on the left, and its inside.
    for (x, y) in [(0.0, 2.0), (1.0, 3.0), (0.0, 4.0), (-1.0, 3.0)] {
        assert_eq!(lit(near(x, y)), [true; 3], "loop edge at {x}, {y}");
    }
    assert_eq!(near(0.0, 3.0), [0; 3]);
    // The point, and nothing where the uninstanced quad would be.
    assert_eq!(lit(near(0.0, -3.0)), [true; 3]);
    assert_eq!(near(0.0, 0.0), [0; 3]);
}
