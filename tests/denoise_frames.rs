//! `denoise()` and `temporalDenoise()`, over frames. The shaders are gated
//! against the dump of `tools/dump-pages/denoise.html` in
//! `tests/nodes_display_wgsl.rs`; what they do to a frame is checked here.
//!
//! A plane facing the camera, unlit grey with ±30 % of noise per pixel and
//! frame, and a white plane nearer the camera. The canvas shows the red
//! channel of the denoiser's output in red and its alpha in green.
//!
//! * **one frame**, for both presets, with normals and from the depth: the
//!   grey comes out much flatter and keeps its mean, and the depth edge stays
//!   sharp;
//! * **in time**: the alpha of the output is the weight of the current frame,
//!   so with a still camera it is 1, 1/2, … down to `1 / maxFrames`, and 1
//!   again after `reset()` and after a resize; the noise is below that of the
//!   spatial filter alone;
//! * **motion**: with the white plane moving, its leading edge keeps its
//!   history (the lookup follows the velocity) and the grey it uncovers has
//!   none (the lookup finds another surface);
//! * **texture space**: a map with an empty column is flattened on each side
//!   of a surface boundary and not across it, the texels without data are
//!   filled, and the output texture is the same one for every `iterations`.
//!
//! One `#[test]` draws: each `Renderer::new` builds its own device, and cargo
//! runs test functions inside a binary concurrently.

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::nodes::display::{
    denoise, temporal_denoise, DenoiseNode, DenoiseOptions, DenoiseQuality, SampleFn,
};
use three_rs::nodes::tsl::{
    float, floor, hash, normal_view, output_property, screen_coordinate, texture_uv,
    uniform_settable, vec3_join, vec4_join,
};
use three_rs::nodes::velocity::velocity;
use three_rs::nodes::{mrt, Type};
use three_rs::textures::{MinFilter, Texture, TextureFilter};
use three_rs::{
    pass, Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene,
};

const SIZE: u32 = 64;

/// A frame of the canvas: the red channel, and the green one as the linear
/// value it encodes.
struct Frame {
    size: u32,
    red: Vec<f64>,
    alpha: Vec<f64>,
}

impl Frame {
    /// The values of `channel` in columns `x`, rows 4 to 4 from the end.
    fn region(&self, channel: &[f64], x: std::ops::Range<u32>) -> Vec<f64> {
        (4..self.size - 4)
            .flat_map(|y| x.clone().map(move |x| (y, x)))
            .map(|(y, x)| channel[(y * self.size + x) as usize])
            .collect()
    }
}

fn frame(pipeline: &mut RenderPipeline, renderer: &mut Renderer) -> Frame {
    pipeline.render(renderer);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(width, height);
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Frame {
        size: width,
        red: pixels.chunks(4).map(|p| f64::from(p[0])).collect(),
        alpha: pixels.chunks(4).map(|p| linear(p[1])).collect(),
    }
}

/// Red and alpha of the denoiser, side by side.
fn show(node: &DenoiseNode) -> RenderPipeline {
    let out = node.node();
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(vec4_join(vec![out.x(), out.w(), float(0.0), float(1.0)]));
    pipeline
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn variance(v: &[f64]) -> f64 {
    let m = mean(v);
    v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64
}

fn min(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::MAX, f64::min)
}

fn max(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::MIN, f64::max)
}

/// An 8x8 float map, with `DataTexture`'s nearest filters.
fn map(texel: impl Fn(u32, u32) -> [f32; 4]) -> Texture {
    let data: Vec<f32> = (0..64).flat_map(|i| texel(i % 8, i / 8)).collect();
    let map = Texture::data_rgba32float(8, 8, &data);
    map.set_min_filter(MinFilter::Nearest);
    map.set_mag_filter(TextureFilter::Nearest);
    map
}

#[test]
fn denoise_flattens_noise_and_keeps_edges() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    let scene = Scene::new();
    let (seed, seed_value) = uniform_settable(Type::F32, vec![0.0]);
    let sc = screen_coordinate();
    let noise = hash(
        floor(sc.x())
            .add(floor(sc.y()).mul(f64::from(SIZE)))
            .add(seed),
    );
    let grey = float(0.35).add(noise.mul(0.3));
    let mut noisy = MeshBasicNodeMaterial::new();
    noisy.color_node = Some(vec3_join(vec![grey.clone(), grey.clone(), grey]));
    let back = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), noisy);
    scene.add(&back);
    let mut white = MeshBasicNodeMaterial::new();
    white.color = Color::from_hex(0xffffff);
    let front = Mesh::new(Rc::new(plane_geometry(2.0, 4.0, 1, 1)), white);
    front.borrow_mut().position.x = 1.0;
    front.borrow_mut().position.z = 0.8;
    scene.add(&front);

    let camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 2.0;

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene, camera.clone());
    scene_pass.set_mrt(mrt(vec![
        ("output", output_property()),
        ("normal", normal_view()),
        ("velocity", velocity()),
    ]));
    for name in ["output", "depth", "normal", "velocity"] {
        let _ = scene_pass.texture_node(name);
    }

    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(scene_pass.texture_node("output"));
    let raw = frame(&mut pipeline, &mut renderer);

    // The white plane covers the right half; find its first column.
    let edge = (0..SIZE)
        .find(|&x| raw.red[(SIZE / 2 * SIZE + x) as usize] >= 254.0)
        .expect("the white plane is in frame");
    assert!(
        (SIZE / 2 - 3..=SIZE / 2 + 3).contains(&edge),
        "the white plane starts near the middle (column {edge})"
    );
    let raw_grey = raw.region(&raw.red, 4..edge - 8);
    let (raw_variance, raw_mean) = (variance(&raw_grey), mean(&raw_grey));
    assert!(
        raw_variance > 200.0,
        "the raw grey is noisy ({raw_variance:.1})"
    );

    let screen = DenoiseOptions {
        depth: Some(scene_pass.depth_texture()),
        normal: Some(scene_pass.texture_named("normal").into()),
        camera: Some(camera),
        ..Default::default()
    };
    let from_depth = DenoiseOptions {
        normal: None,
        ..screen.clone()
    };
    let quality = DenoiseQuality::Quality;

    // One frame.
    let mut spatial = 0.0;
    for (label, options) in [
        ("fast", screen.clone()),
        ("fast from depth", from_depth.clone()),
        (
            "quality",
            DenoiseOptions {
                quality,
                ..screen.clone()
            },
        ),
        (
            "quality, alpha, from depth",
            DenoiseOptions {
                quality,
                alpha: true,
                ..from_depth
            },
        ),
        (
            "fast, coverage",
            DenoiseOptions {
                coverage: true,
                ..screen.clone()
            },
        ),
    ] {
        let node = denoise(&scene_pass.texture(), options);
        let out = frame(&mut show(&node), &mut renderer);
        let grey = out.region(&out.red, 4..edge - 8);
        let (v, m) = (variance(&grey), mean(&grey));
        println!("{label}: variance {raw_variance:.1} -> {v:.1}, mean {raw_mean:.1} -> {m:.1}");
        if label == "fast" {
            spatial = v;
        }
        assert!(
            v < raw_variance / 4.0,
            "{label}: the grey comes out flatter"
        );
        assert!((m - raw_mean).abs() < 6.0, "{label}: and keeps its mean");
        let white = min(&out.region(&out.red, edge + 1..SIZE - 2));
        assert!(white > 250.0, "{label}: white stays white ({white})");
        let near = mean(&out.region(&out.red, edge - 3..edge - 1));
        assert!(
            (near - m).abs() < 12.0,
            "{label}: the grey at the edge is not pulled to white ({near:.1})"
        );
        let alpha = min(&out.alpha);
        assert!(alpha > 0.99, "{label}: the alpha is 1 ({alpha})");
    }

    // In time.
    let velocity_map = scene_pass.texture_named("velocity");
    let sample_velocity: SampleFn = Rc::new(move |coord| texture_uv(&velocity_map, coord));
    let temporal = DenoiseOptions {
        velocity: Some(sample_velocity),
        ..screen
    };
    let mut next_seed = 0.0;
    let mut draw = |pipeline: &mut RenderPipeline, renderer: &mut Renderer| {
        next_seed += f64::from(SIZE * SIZE);
        seed_value.set(vec![next_seed]);
        frame(pipeline, renderer)
    };
    for (label, options) in [
        ("temporal fast", temporal.clone()),
        (
            "temporal quality",
            DenoiseOptions {
                quality,
                ..temporal.clone()
            },
        ),
    ] {
        let node = temporal_denoise(&scene_pass.texture(), options);
        let mut pipeline = show(&node);
        let mut last = 0.0;
        for n in 1..=12u32 {
            let out = draw(&mut pipeline, &mut renderer);
            let weights = out.region(&out.alpha, 4..edge - 8);
            let white_weights = out.region(&out.alpha, edge + 4..SIZE - 4);
            let expected = 1.0 / f64::from(n.min(8));
            // The anti-lag may shorten the history of a noisy pixel, not of a
            // constant one.
            let (weight, white) = (mean(&weights), max(&white_weights));
            last = variance(&out.region(&out.red, 4..edge - 8));
            println!("{label}: frame {n}: weight {weight:.3} / {white:.3}, variance {last:.2}");
            assert!(
                (white - expected).abs() < 0.01,
                "{label}: the history grows"
            );
            assert!(
                weight > expected - 0.01 && weight < expected + 0.1,
                "{label}: also under noise"
            );
        }
        assert!(
            last < spatial / 2.0,
            "{label}: the history removes more noise ({last:.2} against {spatial:.2})"
        );
        node.reset();
        let out = draw(&mut pipeline, &mut renderer);
        assert!(min(&out.alpha) > 0.99, "{label}: reset() drops the history");
    }

    // With alpha, the passes over the history: the first filter pass reads it
    // directly, or a prepare pass does. The scene's alpha is 1 everywhere.
    for (label, options) in [
        (
            "temporal coverage",
            DenoiseOptions {
                coverage: true,
                ..temporal.clone()
            },
        ),
        (
            "temporal alpha",
            DenoiseOptions {
                quality,
                alpha: true,
                ..temporal.clone()
            },
        ),
    ] {
        let node = temporal_denoise(&scene_pass.texture(), options);
        let mut pipeline = show(&node);
        let mut out = draw(&mut pipeline, &mut renderer);
        for _ in 0..8 {
            out = draw(&mut pipeline, &mut renderer);
        }
        let grey = out.region(&out.red, 4..edge - 8);
        let (v, m) = (variance(&grey), mean(&grey));
        println!("{label}: variance {v:.2}, mean {m:.1}");
        assert!(v < spatial / 2.0, "{label}: the history removes noise");
        assert!((m - raw_mean).abs() < 6.0, "{label}: and keeps the mean");
        assert!(min(&out.alpha) > 0.98, "{label}: the alpha stays 1");
    }

    // Motion: the white plane, narrower, moves left by 4 pixels per frame.
    let node = temporal_denoise(&scene_pass.texture(), temporal.clone());
    let mut pipeline = show(&node);
    let step = 4.0 * 2.0 * 1.2 * 25f64.to_radians().tan() / f64::from(SIZE);
    front.borrow_mut().position.x = 0.2;
    front.borrow_mut().scale.x = 0.25;
    let mut out = draw(&mut pipeline, &mut renderer);
    for _ in 0..3 {
        front.borrow_mut().position.x -= step;
        out = draw(&mut pipeline, &mut renderer);
    }
    let row = (SIZE / 2 * SIZE) as usize;
    let line = &out.red[row..row + SIZE as usize];
    let first = line.iter().position(|&v| v > 250.0).unwrap();
    let end = line.iter().rposition(|&v| v > 250.0).unwrap() + 1;
    println!(
        "motion: white columns {first}..{end}, weights {:.2?}",
        &out.alpha[row..row + SIZE as usize]
    );
    assert!(
        end - first > 12 && end + 5 < SIZE as usize,
        "the plane is in frame"
    );
    for (x, weight) in out.alpha[row..row + SIZE as usize].iter().enumerate() {
        if (first + 1..end - 1).contains(&x) {
            assert!(
                *weight < 0.27,
                "column {x}: the plane keeps its history ({weight:.2})"
            );
        }
        if (end + 1..end + 3).contains(&x) {
            assert!(
                *weight > 0.99,
                "column {x}: the uncovered grey has none ({weight:.2})"
            );
        }
    }

    // A resize restarts the history at the new size.
    renderer.set_size(48.0, 48.0);
    let out = draw(&mut pipeline, &mut renderer);
    assert_eq!(out.size, 48);
    assert!(min(&out.alpha) > 0.99, "a resize drops the history");
    let out = draw(&mut pipeline, &mut renderer);
    let weight = mean(&out.region(&out.alpha, 4..10));
    assert!(
        (weight - 0.5).abs() < 0.05,
        "and it grows again ({weight:.2})"
    );

    // Texture space, on an 8x8 canvas: two flat surfaces, dark in columns 0 to
    // 3 and bright in 4 to 6, each with 5 % of checkerboard; column 7 is empty.
    renderer.set_size(8.0, 8.0);
    let value = |x: u32, y: u32| {
        let base = if x < 4 { 0.2 } else { 0.6 };
        base * (1.0
            + if (x + y).is_multiple_of(2) {
                0.05
            } else {
                -0.05
            })
    };
    let color = map(|x, y| match x {
        7 => [0.0; 4],
        _ => [value(x, y), 0.5, 0.5, 1.0],
    });
    let position = map(|x, y| {
        let id = [1.0, 2.0, 0.0][(x / 4 + x / 7) as usize];
        [x as f32, 0.0, y as f32, id]
    });
    let normal = map(|_, _| [0.0, 1.0, 0.0, 0.0]);
    let variance_map = map(|x, _| [if x < 7 { 1e-3 } else { -1.0 }, 0.0, 0.0, 0.0]);
    let raw = {
        let mut pipeline = RenderPipeline::new();
        pipeline.output_node = Some(three_rs::nodes::tsl::texture(&color));
        frame(&mut pipeline, &mut renderer)
    };
    let columns = |f: &Frame, x: std::ops::Range<u32>| -> Vec<f64> {
        (0..8)
            .flat_map(|y| x.clone().map(move |x| f.red[(y * 8 + x) as usize]))
            .collect()
    };
    for (label, with_variance) in [("relative noise", false), ("variance", true)] {
        let node = denoise(
            &color,
            DenoiseOptions {
                position: Some(position.clone()),
                normal: Some(normal.clone().into()),
                variance: with_variance.then(|| variance_map.clone()),
                coverage: true,
                quality: if with_variance {
                    quality
                } else {
                    DenoiseQuality::Fast
                },
                ..Default::default()
            },
        );
        assert!(node.coverage() && !node.alpha());
        node.set_auto_update(false);
        let output = node.texture().id();
        let mut pipeline = show(&node);
        for iterations in 1..=4 {
            node.set_iterations(iterations);
            node.set_texture_needs_update();
            let out = frame(&mut pipeline, &mut renderer);
            assert!(!node.texture_needs_update(), "it is reset by the update");
            assert_eq!(node.texture().id(), output);
            for (side, x) in [("dark", 0..4), ("bright", 4..7)] {
                let (before, after) = (columns(&raw, x.clone()), columns(&out, x));
                println!(
                    "{label}, {iterations} passes, {side}: variance {:.2} -> {:.2}, mean {:.1} -> {:.1}",
                    variance(&before),
                    variance(&after),
                    mean(&before),
                    mean(&after)
                );
                assert!(
                    variance(&after) < variance(&before) / 4.0,
                    "{label}, {iterations} passes: the {side} side comes out flatter"
                );
                assert!(
                    (mean(&after) - mean(&before)).abs() < 3.0,
                    "{label}, {iterations} passes: nothing crosses to the {side} side"
                );
            }
            // The gutter has the mean of its neighbours, and no coverage.
            let gutter = columns(&out, 7..8);
            assert!(
                min(&gutter) > mean(&columns(&out, 4..7)) - 4.0,
                "{label}, {iterations} passes: the empty column is filled ({gutter:?})"
            );
            for (i, alpha) in out.alpha.iter().enumerate() {
                let expected = if i % 8 < 7 { 1.0 } else { 0.0 };
                assert!(
                    (alpha - expected).abs() < 0.01,
                    "texel {i}: coverage {alpha}"
                );
            }
        }
        // Without auto update, a frame leaves the output alone.
        node.set_iterations(1);
        let before = frame(&mut pipeline, &mut renderer);
        node.relative_noise().set(vec![0.0]);
        let after = frame(&mut pipeline, &mut renderer);
        assert_eq!(before.red, after.red);
    }
}

/// The checks of three's `test/unit` for the node's options, and its errors.
#[test]
fn denoise_checks_its_options() {
    let map = || Texture::data_rgba32float(1, 1, &[0.0; 4]);
    let texture_space = DenoiseOptions {
        position: Some(map()),
        normal: Some(map().into()),
        ..Default::default()
    };
    let node = denoise(
        &map(),
        DenoiseOptions {
            coverage: true,
            ..texture_space.clone()
        },
    );
    assert!(node.coverage());
    assert!(!node.alpha());

    let error = |build: &dyn Fn() -> DenoiseNode| {
        let payload = catch_unwind(AssertUnwindSafe(build))
            .err()
            .expect("the options are refused");
        match payload.downcast::<String>() {
            Ok(message) => *message,
            Err(payload) => (*payload.downcast::<&str>().unwrap()).to_string(),
        }
    };
    let message = error(&|| {
        denoise(
            &map(),
            DenoiseOptions {
                alpha: true,
                ..texture_space.clone()
            },
        )
    });
    assert!(message.contains("neither alpha nor temporal"), "{message}");
    let message = error(&|| temporal_denoise(&map(), texture_space.clone()));
    assert!(message.contains("neither alpha nor temporal"), "{message}");
    let message = error(&|| denoise(&map(), DenoiseOptions::default()));
    assert!(message.contains("needs depth and camera"), "{message}");
    let message = error(&|| {
        temporal_denoise(
            &map(),
            DenoiseOptions {
                depth: Some(three_rs::textures::DepthTexture::new()),
                camera: Some(Rc::new(RefCell::new(PerspectiveCamera::new(
                    50.0, 1.0, 0.1, 10.0,
                )))),
                ..Default::default()
            },
        )
    });
    assert!(message.contains("Temporal needs velocity"), "{message}");
}
