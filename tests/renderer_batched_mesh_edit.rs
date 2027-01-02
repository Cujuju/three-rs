//! A `BatchedMesh` edited between frames draws what a batch built in its final
//! state does: geometries deleted, replaced, compacted and added, and both of
//! its sizes changed, after the renderer has uploaded the first version.

use three_rs::core::BufferGeometry;
use three_rs::geometries::{box_geometry, cylinder_geometry, sphere_geometry};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::Vector4;
use three_rs::objects::BatchedMesh;
use three_rs::{Color, Matrix4, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene};

const SIZE: f64 = 256.0;
const VERTICES: usize = 400;
const INDICES: usize = 1200;

fn at(x: f64, y: f64) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix.make_translation(x, y, 0.0);
    matrix
}

fn cube() -> BufferGeometry {
    box_geometry(1.0, 1.0, 1.0, 1, 1, 1)
}

fn ball() -> BufferGeometry {
    sphere_geometry(0.6, 12, 8)
}

fn material() -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial {
        transparent: true,
        ..MeshBasicNodeMaterial::new()
    }
}

fn batch(instances: usize, vertices: usize, indices: usize) -> ObjectRef {
    let mesh = BatchedMesh::new(instances, vertices, indices, material());
    mesh.borrow_mut().frustum_culled = false;
    mesh
}

fn edit(mesh: &ObjectRef, f: impl FnOnce(&mut BatchedMesh)) {
    f(mesh.borrow_mut().payload.batched_mesh_mut().unwrap());
}

fn place(batch: &mut BatchedMesh, geometry: usize, x: f64, y: f64, color: Vector4) -> usize {
    let id = batch.add_instance(geometry);
    batch.set_matrix_at(id, &at(x, y));
    batch.set_color_alpha_at(id, &color);
    id
}

struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: PerspectiveCamera,
}

impl Stage {
    fn new(mesh: &ObjectRef) -> Self {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(SIZE, SIZE);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x204060));
        scene.add(mesh);
        let camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
        camera.node.borrow_mut().position.set(0.0, 0.0, 8.0);
        Self {
            renderer,
            scene,
            camera,
        }
    }

    fn frame(&mut self) -> Vec<u8> {
        self.renderer.render(&self.scene, &mut self.camera);
        self.renderer.read_canvas_pixels().unwrap().2
    }
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 1))
        .count()
}

const RED: Vector4 = Vector4::new(1.0, 0.0, 0.0, 1.0);
const GREEN: Vector4 = Vector4::new(0.0, 1.0, 0.0, 0.5);
const WHITE: Vector4 = Vector4::new(1.0, 1.0, 1.0, 0.25);

#[test]
fn a_batch_edited_after_a_frame_draws_its_new_state() {
    let mesh = batch(3, VERTICES, INDICES);
    let mut stage = Stage::new(&mesh);
    edit(&mesh, |b| {
        let (c, s) = (b.add_geometry(&cube()), b.add_geometry(&ball()));
        place(b, c, -2.0, 0.0, RED);
        place(b, s, 0.0, 0.0, GREEN);
    });
    let first = stage.frame();

    // The ball moves to the front of both buffers.
    edit(&mesh, |b| {
        b.delete_geometry(0);
        b.optimize();
    });
    let ball_only = batch(3, VERTICES, INDICES);
    edit(&ball_only, |b| {
        let s = b.add_geometry(&ball());
        place(b, s, 0.0, 0.0, GREEN);
    });
    let edited = stage.frame();
    assert!(differing(&first, &edited) > 500, "the cube is still drawn");
    assert_eq!(
        differing(&edited, &Stage::new(&ball_only).frame()),
        0,
        "after delete_geometry and optimize"
    );

    // A cylinder takes the freed ids, and a cube the ball's place.
    edit(&mesh, |b| {
        let c = b.add_geometry(&cylinder_geometry(1.0, 1.0, 1.0, 32));
        assert_eq!(c, 0);
        place(b, c, 2.0, 0.5, WHITE);
        b.set_geometry_at(1, &cube());
    });
    let fresh = batch(3, VERTICES, INDICES);
    edit(&fresh, |b| {
        let (c, d) = (
            b.add_geometry(&cube()),
            b.add_geometry(&cylinder_geometry(1.0, 1.0, 1.0, 32)),
        );
        place(b, c, 0.0, 0.0, GREEN);
        place(b, d, 2.0, 0.5, WHITE);
    });
    let expected = Stage::new(&fresh).frame();
    assert_eq!(
        differing(&stage.frame(), &expected),
        0,
        "after add_geometry and set_geometry_at"
    );

    // Larger textures and buffers hold the same batch.
    edit(&mesh, |b| {
        b.set_instance_count(40);
        b.set_geometry_size(VERTICES * 2, INDICES * 2);
    });
    assert_eq!(
        differing(&stage.frame(), &expected),
        0,
        "after set_instance_count and set_geometry_size"
    );

    // And there is room in them.
    edit(&mesh, |b| {
        let s = b.add_geometry(&ball());
        for i in 0..20 {
            place(b, s, -3.0 + 0.3 * i as f64, -2.0, RED);
        }
    });
    edit(&fresh, |b| {
        b.set_instance_count(40);
        b.set_geometry_size(VERTICES * 2, INDICES * 2);
        let s = b.add_geometry(&ball());
        for i in 0..20 {
            place(b, s, -3.0 + 0.3 * i as f64, -2.0, RED);
        }
    });
    let grown = stage.frame();
    assert!(differing(&grown, &expected) > 500);
    assert_eq!(differing(&grown, &Stage::new(&fresh).frame()), 0);
}
