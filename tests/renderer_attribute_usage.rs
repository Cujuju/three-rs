//! `BufferAttribute.usage` and `InstancedBufferGeometry.instanceCount` in the
//! renderer. `Attributes.update()` writes a `DynamicDrawUsage` buffer again
//! whether or not its version moved, and `Geometries.updateAttribute()` does
//! so once per render call, however many draws share it.

use std::rc::Rc;

use three_rs::core::{
    ArrayKind, BufferAttribute, BufferGeometry, InterleavedBuffer, StorageBufferAttribute,
    TypedArray, Usage,
};
use three_rs::nodes::tsl::{attribute, position_local};
use three_rs::nodes::Type;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters, Scene,
};

const W: usize = 96;
const H: usize = 32;
const HALF: f32 = (W / 2) as f32;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLACK: [u8; 3] = [0, 0, 0];

struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
}

impl Stage {
    fn new() -> Self {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(W as f64, H as f64);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        let camera = OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, -1.0, 1.0);
        Self {
            renderer,
            scene,
            camera,
        }
    }

    /// The colours in the middle of the left and right halves.
    fn halves(&mut self) -> [[u8; 3]; 2] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (_, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        [W / 4, 3 * W / 4].map(|column| {
            let at = (H / 2 * W + column) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }

    fn written(&self) -> usize {
        self.renderer.info().build.buffers_written as usize
    }
}

/// A quad over the left half.
fn quad() -> BufferGeometry {
    let (w, h) = (HALF, H as f32);
    let mut geometry = BufferGeometry::new();
    let corners = vec![0.0, 0.0, 0.0, w, 0.0, 0.0, w, h, 0.0, 0.0, h, 0.0];
    geometry.set_attribute("position", BufferAttribute::new(corners, 3));
    geometry.set_index(&[0, 1, 2, 0, 2, 3]);
    geometry
}

fn vertex_colors() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    material
}

fn paint(array: &mut TypedArray, color: [f32; 3]) {
    for vertex in 0..4 {
        for (channel, value) in color.into_iter().enumerate() {
            array.set(vertex * 3 + channel, f64::from(value));
        }
    }
}

/// Returns how many buffers the first frame wrote.
fn check_attribute(usage: Usage, expected: [u8; 3], writes: usize) -> usize {
    let mut color = BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3);
    color.usage = usage;
    let mut geometry = quad();
    geometry.set_attribute("color", color);
    let geometry = Rc::new(geometry);

    let mut stage = Stage::new();
    // Two draws of the one buffer.
    for x in [0.0, f64::from(HALF)] {
        let mesh = Mesh::new(geometry.clone(), vertex_colors());
        mesh.borrow_mut().position.x = x;
        stage.scene.add(&mesh);
    }
    assert_eq!(stage.halves(), [RED; 2]);
    let first = stage.written();

    let color = geometry.get_attribute("color").unwrap();
    paint(&mut color.data_mut(), [0.0, 1.0, 0.0]);
    assert_eq!(stage.halves(), [expected; 2], "{usage:?}");
    assert_eq!(stage.written(), writes, "{usage:?}");

    // A moved version still writes once, and a queued range only itself.
    paint(&mut color.data_mut(), [0.0, 0.0, 1.0]);
    color.add_update_range(0, 6);
    color.set_needs_update();
    stage.halves();
    assert_eq!(stage.written(), 1, "{usage:?}");
    first
}

fn check_storage(usage: Usage, expected: [u8; 3]) {
    let store = StorageBufferAttribute::new(
        TypedArray::F32([1.0, 0.0, 0.0].repeat(4)),
        3,
        ArrayKind::F32,
    );
    let mut color: BufferAttribute = store.into();
    color.usage = usage;
    let mut geometry = quad();
    geometry.set_attribute("color", color);
    let geometry = Rc::new(geometry);
    let mut stage = Stage::new();
    stage
        .scene
        .add(&Mesh::new(geometry.clone(), vertex_colors()));
    assert_eq!(stage.halves(), [RED, BLACK]);

    let color = geometry.get_attribute("color").unwrap();
    paint(&mut color.data_mut(), [0.0, 1.0, 0.0]);
    assert_eq!(stage.halves(), [expected, BLACK], "{usage:?}");
}

fn check_interleaved(usage: Usage, expected: [u8; 3]) {
    let mut data = InterleavedBuffer::new([1.0f32, 0.0, 0.0].repeat(4), 3);
    data.usage = usage;
    let data = Rc::new(data);
    let mut geometry = quad();
    geometry.set_attribute(
        "color",
        BufferAttribute::interleaved(data.clone(), 3, 0, false),
    );
    let mut stage = Stage::new();
    stage
        .scene
        .add(&Mesh::new(Rc::new(geometry), vertex_colors()));
    assert_eq!(stage.halves(), [RED, BLACK]);

    paint(&mut data.data_mut(), [0.0, 1.0, 0.0]);
    assert_eq!(stage.halves(), [expected, BLACK], "{usage:?}");
}

fn check_index(usage: Usage, expected: [u8; 3]) {
    let mut geometry = quad();
    geometry.set_attribute("color", BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    geometry.index.as_mut().unwrap().usage = usage;
    let geometry = Rc::new(geometry);
    let mut stage = Stage::new();
    stage
        .scene
        .add(&Mesh::new(geometry.clone(), vertex_colors()));
    assert_eq!(stage.halves(), [RED, BLACK]);

    // Every corner the same: nothing is left to draw.
    let index = geometry.index.as_ref().unwrap();
    for i in 0..6 {
        index.data_mut().set(i, 0.0);
    }
    assert_eq!(stage.halves(), [expected, BLACK], "{usage:?}");
}

fn check_instances(instance_count: usize, mesh_per_attribute: usize, expected: [[u8; 3]; 2]) {
    let mut geometry = quad();
    geometry.set_attribute(
        "offset",
        BufferAttribute::interleaved(
            Rc::new(InterleavedBuffer::new_instanced(
                vec![0.0, 0.0, 0.0, HALF, 0.0, 0.0],
                3,
                mesh_per_attribute,
            )),
            3,
            0,
            false,
        ),
    );
    geometry.set_attribute(
        "tint",
        BufferAttribute::new_instanced(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3),
    );
    geometry.instance_count = Some(instance_count);

    let mut material = MeshBasicNodeMaterial::new();
    material.position_node = Some(position_local().add(attribute("offset", Type::Vec3)));
    material.color_node = Some(attribute("tint", Type::Vec3));
    let mut stage = Stage::new();
    stage.scene.add(&Mesh::new(Rc::new(geometry), material));
    assert_eq!(stage.halves(), expected, "{instance_count}");
}

#[test]
fn usage_and_instance_count() {
    let first = check_attribute(Usage::StaticDraw, RED, 0);
    assert_eq!(check_attribute(Usage::StreamDraw, RED, 0), first);
    assert_eq!(check_attribute(Usage::DynamicDraw, GREEN, 1), first);
    check_interleaved(Usage::StaticDraw, RED);
    check_interleaved(Usage::DynamicDraw, GREEN);
    check_index(Usage::StaticDraw, RED);
    check_index(Usage::DynamicDraw, BLACK);
    check_storage(Usage::StaticDraw, RED);
    check_storage(Usage::DynamicDraw, GREEN);
    check_instances(1, 1, [RED, BLACK]);
    check_instances(BufferGeometry::ALL_INSTANCES, 1, [RED, GREEN]);
    // Two records are two instances: WebGPU has no divisor.
    check_instances(BufferGeometry::ALL_INSTANCES, 2, [RED, GREEN]);
}
