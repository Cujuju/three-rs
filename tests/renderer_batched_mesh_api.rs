//! GPU readback for `BatchedMesh` edits made between frames, per-instance alpha
//! and wireframe draws (issue #87). Creates a `Renderer`, so it is listed in
//! `tests/gpu_only`.

use std::sync::{Mutex, MutexGuard};

use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Color, ColorSpace, Matrix4, Vector4};
use three_rs::objects::{BatchedMesh, Scene};
use three_rs::{OrthographicCamera, Renderer, RendererParameters};

static GPU: Mutex<()> = Mutex::new(());

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLACK: [u8; 3] = [0, 0, 0];

/// A 64x64 canvas where world units are pixels, y up.
struct Frame {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
    _gpu: MutexGuard<'static, ()>,
}

impl Frame {
    fn new(batch: &ObjectRef) -> Self {
        let gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut params = RendererParameters::default();
        params.antialias = false;
        let mut renderer = Renderer::new(params).expect("a wgpu adapter and device");
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(64.0, 64.0);
        renderer.set_output_color_space(ColorSpace::LinearSrgb);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        // The tests move instances after the first cull.
        batch.borrow_mut().frustum_culled = false;
        scene.add(batch);
        let camera = OrthographicCamera::new(0.0, 64.0, 64.0, 0.0, 0.1, 100.0);
        camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
        Self {
            renderer,
            scene,
            camera,
            _gpu: gpu,
        }
    }

    /// Renders, then reads the pixels at `points` (world x, y).
    fn draw<const N: usize>(&mut self, points: [(usize, usize); N]) -> [[u8; 3]; N] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (w, h, pixels) = self.renderer.read_canvas_pixels().unwrap();
        points.map(|(x, y)| {
            let at = ((h as usize - 1 - y) * w as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }
}

/// A `size`-sided quad with its lower left corner at `(x, y)`.
fn quad(x: f64, y: f64, size: f64) -> BufferGeometry {
    let mut g = plane_geometry(size, size, 1, 1);
    g.translate(x + size * 0.5, y + size * 0.5, 0.0);
    g
}

fn translation(x: f64, y: f64) -> Matrix4 {
    let mut m = Matrix4::identity();
    m.make_translation(x, y, 0.0);
    m
}

fn with<R>(mesh: &ObjectRef, f: impl FnOnce(&mut BatchedMesh) -> R) -> R {
    f(mesh.borrow_mut().payload.batched_mesh_mut().unwrap())
}

/// Every edit three.js allows after the first render: the renderer already
/// holds the geometry and the textures, so each one has to reach the GPU.
#[test]
fn edits_between_frames_are_drawn() {
    let mesh = BatchedMesh::new(2, 8, 12, MeshBasicNodeMaterial::new());
    let mut frame = Frame::new(&mesh);
    let (left, right) = ((8, 8), (40, 8));
    assert_eq!(frame.draw([left, right]), [BLACK, BLACK], "nothing added");

    let (first, second) = with(&mesh, |b| {
        let first = b.add_geometry(&quad(0.0, 0.0, 16.0));
        let id = b.add_instance(first);
        b.set_color_at(id, &Color::from_hex(0xff0000));
        (first, id)
    });
    assert_eq!(frame.draw([left, right]), [RED, BLACK], "first geometry");

    // A second geometry in the uploaded buffers.
    let right_quad = with(&mesh, |b| {
        let g = b.add_geometry(&quad(32.0, 0.0, 16.0));
        let id = b.add_instance(g);
        b.set_color_at(id, &Color::from_hex(0x00ff00));
        g
    });
    assert_eq!(frame.draw([left, right]), [RED, GREEN], "second geometry");

    with(&mesh, |b| {
        b.set_visible_at(second, false);
    });
    assert_eq!(frame.draw([left, right]), [BLACK, GREEN], "hidden");

    // `optimize()` moves the right quad to the front of the buffers.
    with(&mesh, |b| {
        b.delete_geometry(first).optimize();
    });
    assert_eq!(frame.draw([left, right]), [BLACK, GREEN], "optimized");
    assert_eq!(frame.renderer.info().render.calls, 1);

    // Growing replaces the geometry and all three textures.
    with(&mesh, |b| {
        b.set_geometry_size(16, 24);
        b.set_instance_count(40);
        let id = b.add_instance(right_quad);
        b.set_color_at(id, &Color::from_hex(0xff0000));
        b.set_matrix_at(id, &translation(-32.0, 0.0));
    });
    assert_eq!(frame.draw([left, right]), [RED, GREEN], "resized");
    // The caches drop what the resize replaced.
    frame.draw([left]);
    assert_eq!(frame.renderer.info().memory.geometries, 1);

    // A clone draws from its own data.
    let copy = ObjectRef::new(mesh.borrow().clone());
    with(&copy, |b| {
        for id in 0..2 {
            let mut m = b.matrix_at(id);
            m.premultiply(&translation(0.0, 32.0));
            b.set_matrix_at(id, &m);
        }
    });
    frame.scene.add(&copy);
    assert_eq!(
        frame.draw([left, right, (8, 40), (40, 40)]),
        [RED, GREEN, RED, GREEN],
        "clone"
    );
}

/// `setColorAt( id, new Vector4( … ) )`: the alpha blends per instance.
#[test]
fn per_instance_alpha_blends() {
    let mut material = MeshBasicNodeMaterial::new();
    material.transparent = true;
    let mesh = BatchedMesh::new(2, 4, 6, material);
    with(&mesh, |b| {
        let g = b.add_geometry(&quad(0.0, 0.0, 16.0));
        for (x, alpha) in [(0.0, 0.25), (32.0, 1.0)] {
            let id = b.add_instance(g);
            b.set_matrix_at(id, &translation(x, 0.0));
            b.set_color_alpha_at(id, &Vector4::new(1.0, 0.0, 0.0, alpha));
        }
    });
    let mut frame = Frame::new(&mesh);
    let [quarter, opaque] = frame.draw([(8, 8), (40, 8)]);
    assert!(
        quarter[0].abs_diff(64) <= 1 && quarter[1..] == [0, 0],
        "{quarter:?}"
    );
    assert_eq!(opaque, RED);
}

/// A wireframe batch draws each instance's own edges as lines, whether the
/// batch's material or the scene's override asks for it.
#[test]
fn wireframe_draws_each_instances_edges() {
    for (indexed, overridden) in [(true, false), (false, false), (true, true)] {
        let mut wire = MeshBasicNodeMaterial::new();
        wire.color = Color::from_hex(0xff0000);
        wire.wireframe = true;
        let material = if overridden {
            MeshBasicNodeMaterial::new()
        } else {
            wire.clone()
        };
        let mesh = BatchedMesh::new(2, 24, 24, material);
        with(&mesh, |b| {
            // Unindexed quads draw nothing here; only the second is used.
            for (x, size) in [(0.0, 8.0), (20.5, 32.0)] {
                let g = quad(x, 20.5, size);
                b.add_geometry(&if indexed { g } else { g.to_non_indexed() });
            }
            b.add_instance(1);
        });
        let mut frame = Frame::new(&mesh);
        if overridden {
            frame.scene.override_material = Some(wire);
        }
        let what = format!("indexed {indexed}, overridden {overridden}");
        // Left edge, inside a triangle, and where the unused quad would be.
        let [edge, inside, unused] = frame.draw([(20, 36), (28, 44), (0, 24)]);
        assert_eq!(edge, RED, "{what}");
        assert_eq!(inside, BLACK, "{what}");
        assert_eq!(unused, BLACK, "{what}");
        // Two triangles, three edges each.
        let render = &frame.renderer.info().render;
        assert_eq!((render.calls, render.lines), (1, 6), "{what}");
    }
}

#[test]
fn deleting_the_last_instance_clears_the_draw_list() {
    let mesh = BatchedMesh::new(1, 4, 6, MeshBasicNodeMaterial::new());
    let id = with(&mesh, |b| {
        let geometry = b.add_geometry(&quad(0.0, 0.0, 16.0));
        b.add_instance(geometry)
    });
    let mut frame = Frame::new(&mesh);
    frame.draw([(8, 8)]);
    with(&mesh, |b| {
        assert_eq!(b.multi_draw_count(), 1);
        b.delete_instance(id);
    });
    assert_eq!(frame.draw([(8, 8)]), [BLACK]);
    with(&mesh, |b| assert!(b.sub_draws().is_empty()));
}
