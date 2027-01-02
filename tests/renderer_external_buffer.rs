//! `BufferAttribute::external` and `InterleavedBuffer::external`: a vertex
//! buffer the caller made, bound as it is.
//!
//! The elements are only on the GPU, so each test reads from the frame what
//! was drawn, and what the CPU side says of a geometry it cannot read.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use three_rs::core::{
    ArrayKind, BoundingSphere, BufferAttribute, BufferGeometry, InterleavedBuffer, Raycaster,
};
use three_rs::math::{Box3, Frustum, Matrix4, Vector3};
use three_rs::{
    Color, Line, LineBasicNodeMaterial, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    Points, PointsNodeMaterial, Renderer, RendererParameters, Scene,
};

const W: u32 = 32;
const H: u32 = 16;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

/// The two triangles of a quad from `x`, half the canvas wide.
fn quad(x: f32) -> Vec<f32> {
    let (right, top) = (x + W as f32 / 2.0, H as f32);
    let corner = |x: f32, y: f32| [x, y, 0.0];
    let (a, b, c, d) = (
        corner(x, 0.0),
        corner(right, 0.0),
        corner(right, top),
        corner(x, top),
    );
    [a, b, c, a, c, d].concat()
}

const LEFT: f32 = 0.0;
const RIGHT: f32 = W as f32 / 2.0;

fn gpu(renderer: &Renderer, contents: &[u8]) -> wgpu::Buffer {
    let buffer = renderer.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("caller's"),
        size: contents.len() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    renderer.queue().write_buffer(&buffer, 0, contents);
    buffer
}

fn floats(renderer: &Renderer, contents: &[f32]) -> wgpu::Buffer {
    gpu(renderer, bytemuck::cast_slice(contents))
}

/// An external `position` of the vertices in `contents`.
fn positions(renderer: &Renderer, contents: &[f32]) -> BufferAttribute {
    let buffer = floats(renderer, contents);
    BufferAttribute::external(buffer, ArrayKind::F32, 3, contents.len() / 3, false, false)
}

fn with_position(position: BufferAttribute) -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", position);
    geometry
}

fn mesh(geometry: &Rc<BufferGeometry>, vertex_colors: bool) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = vertex_colors;
    Mesh::new(geometry.clone(), material)
}

fn scene(object: &ObjectRef) -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(object);
    scene
}

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W.into(), H.into());
    // The renderer's own buffers are made here, so a test counts only its own.
    halves(&mut renderer, &Scene::new());
    renderer
}

/// The colours in the middle of the left and the right half.
fn halves(renderer: &mut Renderer, scene: &Scene) -> [[u8; 3]; 2] {
    let mut camera = OrthographicCamera::new(0.0, W.into(), H.into(), 0.0, -1.0, 1.0);
    renderer.render(scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    [W / 4, 3 * W / 4].map(|x| {
        let at = ((H / 2 * W + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    })
}

/// What `f` panics with.
fn panic_message<T>(f: impl FnOnce() -> T) -> String {
    let payload = catch_unwind(AssertUnwindSafe(f)).err().expect("a panic");
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => payload.downcast::<&str>().unwrap().to_string(),
    }
}

#[test]
fn a_callers_buffer_is_drawn_written_and_swapped() {
    let mut renderer = renderer();
    let buffer = floats(&renderer, &quad(LEFT));
    let position = BufferAttribute::external(buffer.clone(), ArrayKind::F32, 3, 6, false, false);
    assert!(position.is_external());
    assert_eq!((position.count(), position.kind()), (6, ArrayKind::F32));
    let geometry = Rc::new(with_position(position));
    let scene = scene(&mesh(&geometry, false));
    assert_eq!(halves(&mut renderer, &scene), [WHITE, BLACK]);
    assert_eq!(renderer.info().build.buffers_written, 0, "nothing uploaded");

    // What the caller writes is drawn, unannounced.
    let contents = quad(RIGHT);
    renderer
        .queue()
        .write_buffer(&buffer, 0, bytemuck::cast_slice(&contents));
    assert_eq!(halves(&mut renderer, &scene), [BLACK, WHITE]);

    // A longer buffer: every vertex of it is drawn.
    let position = geometry.get_attribute("position").unwrap();
    let both = floats(&renderer, &[quad(LEFT), quad(RIGHT)].concat());
    position.set_external(both.clone(), 12);
    assert_eq!(halves(&mut renderer, &scene), [WHITE, WHITE]);
    // ...and then only as many as are asked for.
    position.set_external(both, 6);
    assert_eq!(halves(&mut renderer, &scene), [WHITE, BLACK]);
    assert_eq!(renderer.info().build.buffers_written, 0);
}

/// Two views of one interleaved buffer, the one that is not `position` first:
/// a new count reaches the draw whichever view the swap is seen through.
#[test]
fn interleaved_views_share_a_callers_buffer() {
    let mut renderer = renderer();
    let vertices = |x: f32, color: [f32; 3]| -> Vec<f32> {
        let positions = quad(x);
        let positions = positions.chunks(3);
        positions.flat_map(|p| [p, &color].concat()).collect()
    };
    let red = vertices(LEFT, [1.0, 0.0, 0.0]);
    let green = vertices(RIGHT, [0.0, 1.0, 0.0]);
    let first = floats(&renderer, &red);
    let data = InterleavedBuffer::external(first, ArrayKind::F32, 6, 6, false);
    let data = Rc::new(data);
    let view = |offset| BufferAttribute::interleaved(data.clone(), 3, offset, false);
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("color", view(3));
    geometry.set_attribute("position", view(0));
    let scene = scene(&mesh(&Rc::new(geometry), true));
    assert_eq!(halves(&mut renderer, &scene), [RED, BLACK]);

    data.set_external(floats(&renderer, &[red, green].concat()), 12);
    assert_eq!(halves(&mut renderer, &scene), [RED, GREEN]);
}

/// Three normalized bytes an item, in strides of four, once per instance,
/// beside an attribute that is uploaded.
#[test]
fn an_instanced_attribute_beside_an_uploaded_one() {
    let mut renderer = renderer();
    let colors = gpu(&renderer, &[0, 0, 255, 0, 255, 0, 0, 0]);
    let color = BufferAttribute::external(colors, ArrayKind::U8, 3, 2, true, true);
    let mut geometry = with_position(BufferAttribute::new(quad(LEFT), 3));
    geometry.set_attribute("color", color);
    geometry.instance_count = Some(1);
    let geometry = Rc::new(geometry);
    let object = mesh(&geometry, true);
    let scene = scene(&object);
    assert_eq!(halves(&mut renderer, &scene), [BLUE, BLACK]);
    assert_eq!(renderer.info().build.buffers_written, 1, "the positions");

    // Where the vertices are is known, so they are hit; the colours are not
    // what a raycast reads, but a `uv` is, and is then left out.
    let mut geometry = (*geometry).clone();
    let uv = floats(&renderer, &[0.0; 12]);
    let uv = BufferAttribute::external(uv, ArrayKind::F32, 2, 6, false, false);
    geometry.set_attribute("uv", uv);
    let object = mesh(&Rc::new(geometry), false);
    object.borrow_mut().update_matrix_world(None);
    let down = Vector3::new(0.0, 0.0, -1.0);
    let raycaster = Raycaster::new(Vector3::new(8.0, 9.0, 5.0), down, 0.0, f64::INFINITY);
    let hits = raycaster.intersect_object(&object, false);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].uv.is_none());
}

#[test]
fn a_clone_draws_the_same_buffer_until_one_is_swapped() {
    let mut renderer = renderer();
    let geometry = with_position(positions(&renderer, &quad(LEFT)));
    let attribute = geometry.get_attribute("position").unwrap().clone();
    assert!(attribute.is_external());
    let cloned = Rc::new(geometry.clone());
    let (geometry, lone) = (Rc::new(geometry), Rc::new(with_position(attribute)));

    let position = geometry.get_attribute("position").unwrap();
    position.set_external(floats(&renderer, &quad(RIGHT)), 6);
    for (geometry, expected) in [
        (geometry.clone(), [BLACK, WHITE]),
        (cloned, [WHITE, BLACK]),
        (lone, [WHITE, BLACK]),
    ] {
        let scene = scene(&mesh(&geometry, false));
        assert_eq!(halves(&mut renderer, &scene), expected);
    }
}

/// No bounds, so never culled and never hit — until the caller says where the
/// vertices are, and then only culled.
#[test]
fn what_cannot_be_read_has_no_bounds() {
    let mut renderer = renderer();
    let mut geometry = with_position(positions(&renderer, &quad(LEFT)));
    assert!(geometry.compute_bounding_box().is_none());
    assert!(geometry.compute_bounding_sphere().is_none());

    let down = Vector3::new(0.0, 0.0, -1.0);
    let raycaster = Raycaster::new(Vector3::new(8.0, 9.0, 5.0), down, 0.0, f64::INFINITY);
    let frustum = Frustum::default();
    let far_off = BoundingSphere {
        center: Vector3::new(1000.0, 0.0, 0.0),
        radius: 1.0,
    };
    let here = BoundingSphere {
        center: Vector3::new(8.0, 8.0, 0.0),
        radius: 12.0,
    };
    for (sphere, drawn) in [(None, WHITE), (Some(here), WHITE), (Some(far_off), BLACK)] {
        geometry.bounding_sphere = sphere;
        let geometry = Rc::new(geometry.clone());
        let object = mesh(&geometry, false);
        let scene = scene(&object);
        assert_eq!(halves(&mut renderer, &scene), [drawn, BLACK], "{sphere:?}");

        let others = [
            Line::new(geometry.clone(), LineBasicNodeMaterial::new()),
            Points::new(geometry.clone(), PointsNodeMaterial::new()),
        ];
        for object in others.iter().chain([&object]) {
            object.borrow_mut().update_matrix_world(None);
            assert!(raycaster.intersect_object(object, true).is_empty());
            if sphere.is_none() {
                assert!(frustum.intersects_object(object));
            }
            for precise in [false, true] {
                let mut box3 = Box3::default();
                box3.make_empty();
                box3.expand_by_object(object, precise);
                assert!(box3.is_empty());
            }
        }
    }
}

#[test]
fn reading_or_writing_the_elements_says_why_not() {
    let renderer = renderer();
    let mut position = positions(&renderer, &quad(LEFT));
    let why = "an external buffer's elements are only on the GPU";
    for message in [
        panic_message(|| position.get_x(0)),
        panic_message(|| position.data().len()),
        panic_message(|| position.array_mut().len()),
        panic_message(|| position.set_xyz(0, 0.0, 0.0, 0.0)),
        panic_message(|| position.apply_matrix4(&Matrix4::default())),
    ] {
        assert!(message.contains(why), "{message}");
    }
    let mut geometry = with_position(position);
    let message = panic_message(|| geometry.compute_vertex_normals());
    assert!(message.contains(why), "{message}");
}

#[test]
fn a_buffer_that_does_not_fit_is_refused() {
    let renderer = renderer();
    let attribute =
        |buffer, count| BufferAttribute::external(buffer, ArrayKind::F32, 3, count, false, false);
    let twelve = || floats(&renderer, &[0.0; 12]);
    let storage = renderer.device().create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 48,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let position = attribute(twelve(), 4);
    let cases = [
        (panic_message(|| attribute(twelve(), 5)), "do not fit"),
        (
            panic_message(|| attribute(twelve(), usize::MAX)),
            "do not fit",
        ),
        (panic_message(|| attribute(storage, 4)), "with VERTEX"),
        (
            panic_message(|| position.set_external(twelve(), 5)),
            "do not fit",
        ),
        (
            panic_message(|| InterleavedBuffer::external(twelve(), ArrayKind::U8, 6, 1, false)),
            "multiple of 4 bytes",
        ),
        (
            panic_message(|| BufferAttribute::external(twelve(), ArrayKind::U8, 1, 1, true, false)),
            "format not supported",
        ),
        (
            panic_message(|| BufferAttribute::new(vec![], 3).set_external(twelve(), 4)),
            "is for an external attribute",
        ),
    ];
    for (message, expected) in cases {
        assert!(message.contains(expected), "{message}");
    }
    assert_eq!(position.count(), 4, "a refused swap changes nothing");
}

/// `buffer_attribute()` binds the caller's buffer too.
#[test]
fn a_node_reads_a_callers_buffer() {
    use three_rs::nodes::tsl::{buffer_attribute, float, vec4_join};
    let mut renderer = renderer();
    let colors = |color: [f32; 3]| color.repeat(6);
    let buffer = floats(&renderer, &colors([1.0, 0.0, 0.0]));
    let color = BufferAttribute::external(buffer, ArrayKind::F32, 3, 6, false, false);
    let color = Rc::new(color);
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![buffer_attribute(&color), float(1.0)]));
    let geometry = with_position(BufferAttribute::new(quad(LEFT), 3));
    let scene = scene(&Mesh::new(Rc::new(geometry), material));
    assert_eq!(halves(&mut renderer, &scene), [RED, BLACK]);
    color.set_external(floats(&renderer, &colors([0.0, 1.0, 0.0])), 6);
    assert_eq!(halves(&mut renderer, &scene), [GREEN, BLACK]);
}
