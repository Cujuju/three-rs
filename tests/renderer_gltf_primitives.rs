//! glTF primitive modes and `EXT_mesh_gpu_instancing`, drawn: a triangle
//! strip instanced twice, a line loop and a point, by the pixels they cover.
//! `tests/gltf_meshes.rs` compares the loaded scenes with three.js.

use serde_json::json;
use three_rs::animation::AnimationMixer;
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
        let count = match kind {
            "SCALAR" => length,
            "VEC3" => length / 3,
            _ => unreachable!(),
        };
        accessors.push(json!({
            "bufferView": i, "componentType": 5126, "type": kind, "count": count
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

    let (scene, mut camera, mut renderer) = stage(&gltf.scene);
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();

    let near = probes(&pixels);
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

fn stage(root: &three_rs::ObjectRef) -> (Scene, PerspectiveCamera, Renderer) {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(root);
    let mut camera = PerspectiveCamera::new(FOV_DEGREES, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, CAMERA_Z);
    camera.look_at(&Vector3::ZERO);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    (scene, camera, renderer)
}

fn probes(pixels: &[u8]) -> impl Fn(f64, f64) -> [u8; 3] + '_ {
    // The brightest of each channel within `REACH` of a point at z = 0.
    let half = SIZE as f64 / 2.0;
    let per_unit = half / (CAMERA_Z * (FOV_DEGREES / 2.0).to_radians().tan());
    move |x, y| {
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
    }
}

#[test]
fn animated_morph_moves_points_and_lines() {
    // Each mode draws the same vertical pair in a separate row.
    const START_X: f32 = -2.;
    const DELTA_X: f32 = 4.;
    const HEIGHT: f32 = 0.5;
    let modes = [0, 1, 2, 3];
    let rows = [-3.0, -1.0, 1.0, 3.0];
    let meshes = modes.map(|mode| {
        json!({ "primitives": [{
            "mode": mode, "attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 1 }]
        }] })
    });
    let nodes: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(mesh, y)| {
            json!({
                "mesh": mesh, "translation": [0, y, 0]
            })
        })
        .collect();
    let channels: Vec<_> = (0..nodes.len())
        .map(|node| {
            json!({
                "sampler": 0, "target": { "node": node, "path": "weights" }
            })
        })
        .collect();
    let gltf = GltfLoader::parse(
        &glb(
            &[
                START_X, 0., 0., START_X, HEIGHT, 0., DELTA_X, 0., 0., DELTA_X, 0., 0., 0.,
                2., // key times
                0., 1., // weights
            ],
            &[(6, "VEC3"), (6, "VEC3"), (2, "SCALAR"), (2, "SCALAR")],
            json!({
                "scene": 0, "scenes": [{ "nodes": [0,1,2,3] }],
                "meshes": meshes, "nodes": nodes,
                "animations": [{ "samplers": [{ "input": 2, "output": 3 }], "channels": channels }]
            }),
        ),
        Default::default(),
    )
    .unwrap();
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    let (scene, mut camera, mut renderer) = stage(&gltf.scene);
    // At one second the weight is 0.5. The previous location must go dark.
    let start = f64::from(START_X);
    let halfway = start + f64::from(DELTA_X) / 2.;
    for (dt, lit, dark) in [(0., start, halfway), (1., halfway, start)] {
        mixer.update(dt);
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        let near = probes(&pixels);
        for (mode, row) in modes.into_iter().zip(rows) {
            let y = if mode == 0 {
                row
            } else {
                row + f64::from(HEIGHT) / 2.
            };
            assert_eq!(near(lit, y), [255; 3], "mode {mode} at x={lit}");
            assert_eq!(near(dark, y), [0; 3], "mode {mode} at x={dark}");
        }
    }
}

#[test]
fn absolute_morph_weights_belong_to_the_drawable() {
    use std::rc::Rc;
    use three_rs::core::{BufferAttribute, BufferGeometry};
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::{Line, Points};

    let pair = |x| BufferAttribute::new(vec![x, -1., 0., x, 1., 0.], 3);
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", pair(-2.));
    geometry.set_morph_attribute("position", vec![pair(2.)]);
    let geometry = Rc::new(geometry);
    let points = Points::new(geometry.clone(), MeshBasicNodeMaterial::points());
    let line = Line::new(
        geometry,
        MeshBasicNodeMaterial::line(Color::from_hex(0xffffff)),
    );
    points
        .borrow()
        .payload
        .points()
        .unwrap()
        .morph_target_influences
        .borrow_mut()[0] = 0.5;
    line.borrow()
        .line()
        .unwrap()
        .morph_target_influences
        .borrow_mut()[0] = 1.;
    let (scene, mut camera, mut renderer) = stage(&points);
    scene.add(&line);
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    let near = probes(&pixels);
    // A relative blend would put the points at -1 and the line at 0.
    assert_eq!(near(0., 1.), [255; 3]);
    assert_eq!(near(2., 0.), [255; 3]);
    assert_eq!(near(-1., 1.), [0; 3]);
    assert_eq!(near(0., 0.), [0; 3]);
}
