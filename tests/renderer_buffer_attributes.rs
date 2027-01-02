//! What `bufferAttribute()` and its forms upload, read back from the canvas
//! after a change between two frames. `tests/nodes_buffer_attributes.rs` checks
//! the shaders and the vertex buffer layouts.
//!
//! Every colour channel here is 0 or 1, so the output transfer function leaves
//! it alone.

use std::rc::Rc;

use three_rs::core::{BufferAttribute, InterleavedBuffer};
use three_rs::geometries::plane_geometry;
use three_rs::nodes::tsl::*;
use three_rs::nodes::NodeRef;
use three_rs::{
    Color, InstancedMesh, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const WIDTH: usize = 64;
const HEIGHT: usize = 32;
const HALF: f64 = WIDTH as f64 / 2.0;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// A canvas whose left and right halves a test draws and reads apart.
struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
}

impl Stage {
    fn new() -> Self {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(WIDTH as f64, HEIGHT as f64);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        let camera = OrthographicCamera::new(0.0, WIDTH as f64, HEIGHT as f64, 0.0, -1.0, 1.0);
        Self {
            renderer,
            scene,
            camera,
        }
    }

    /// The colours at the middle of the left and right halves.
    fn draw(&mut self) -> [[u8; 3]; 2] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (width, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        [WIDTH / 4, 3 * WIDTH / 4].map(|x| {
            let at = (HEIGHT / 2 * width as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }
}

fn material(color: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![color, float(1.0)]));
    material
}

/// A mesh over the left (0) or right (1) half.
fn half(side: usize, material: MeshBasicNodeMaterial) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(HALF, HEIGHT as f64, 1, 1)), material);
    mesh.borrow_mut()
        .position
        .set(HALF * (side as f64 + 0.5), HEIGHT as f64 / 2.0, 0.0);
    mesh
}

/// One mesh over both halves: 1 x 1 segments, so four vertices.
fn whole(material: MeshBasicNodeMaterial) -> ObjectRef {
    let mesh = Mesh::new(
        Rc::new(plane_geometry(WIDTH as f64, HEIGHT as f64, 1, 1)),
        material,
    );
    mesh.borrow_mut()
        .position
        .set(HALF, HEIGHT as f64 / 2.0, 0.0);
    mesh
}

/// Without a version bump only the dynamic one uploads again.
#[test]
fn a_static_array_waits_for_its_version() {
    let mut stage = Stage::new();
    let fixed = Rc::new(BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    let dynamic = Rc::new(BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    stage
        .scene
        .add(&half(0, material(buffer_attribute(&fixed))));
    stage
        .scene
        .add(&half(1, material(dynamic_buffer_attribute(&dynamic))));
    assert_eq!(stage.draw(), [RED, RED]);

    let green = [0.0f32, 1.0, 0.0].repeat(4);
    fixed.array_mut().copy_from_slice(&green);
    dynamic.array_mut().copy_from_slice(&green);
    assert_eq!(stage.draw(), [RED, GREEN]);
    fixed.set_needs_update();
    assert_eq!(stage.draw(), [GREEN, GREEN]);
}

#[test]
fn two_views_read_one_interleaved_buffer() {
    let mut stage = Stage::new();
    // Per vertex: red and green, one unused element, blue.
    let data = Rc::new(InterleavedBuffer::new([1.0f32, 0.0, 9.0, 0.0].repeat(4), 4));
    let view = |item_size, offset| {
        buffer_attribute(&Rc::new(BufferAttribute::interleaved(
            data.clone(),
            item_size,
            offset,
            false,
        )))
    };
    stage
        .scene
        .add(&whole(material(vec3_join(vec![view(2, 0), view(1, 3)]))));
    assert_eq!(stage.draw(), [RED, RED]);
    data.array_mut()
        .copy_from_slice(&[0.0, 0.0, 9.0, 1.0].repeat(4));
    data.set_needs_update();
    assert_eq!(stage.draw(), [BLUE, BLUE]);
}

#[test]
fn an_instanced_array_steps_per_instance() {
    let mut stage = Stage::new();
    let colors = Rc::new(BufferAttribute::new(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3));
    let mesh = InstancedMesh::new(
        Rc::new(plane_geometry(HALF, HEIGHT as f64, 1, 1)),
        material(instanced_dynamic_buffer_attribute(&colors)),
        2,
    );
    for i in 0..2 {
        let mut matrix = three_rs::math::Matrix4::default();
        matrix.make_translation(HALF * (i as f64 + 0.5), HEIGHT as f64 / 2.0, 0.0);
        mesh.borrow_mut().set_matrix_at(i, &matrix);
    }
    stage.scene.add(&mesh);
    assert_eq!(stage.draw(), [RED, GREEN]);
    colors.array_mut()[..3].copy_from_slice(&[0.0, 0.0, 1.0]);
    assert_eq!(stage.draw(), [BLUE, GREEN]);
}

/// A dynamic array drawn twice in one render is written once, and its update
/// ranges are all that is written.
#[test]
fn a_dynamic_array_is_written_once_a_render() {
    let mut stage = Stage::new();
    let colors = Rc::new(BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    for side in 0..2 {
        let node = dynamic_buffer_attribute(&colors);
        stage.scene.add(&half(side, material(node)));
    }
    assert_eq!(stage.draw(), [RED, RED]);
    assert_eq!(stage.draw(), [RED, RED]);
    assert_eq!(stage.renderer.info().build.buffers_written, 1);

    // Red off everywhere, blue on everywhere, but only the blue is named.
    colors
        .array_mut()
        .copy_from_slice(&[0.0, 0.0, 1.0].repeat(4));
    for vertex in 0..4 {
        colors.add_update_range(vertex * 3 + 2, 1);
    }
    assert_eq!(stage.draw(), [[255, 0, 255]; 2]);
}
