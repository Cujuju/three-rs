//! `updateRanges`: a marked attribute uploads only the elements it names.
//!
//! Each test changes an array both inside and outside the range it adds, and
//! reads from the frame which of the two reached the GPU. The left half of the
//! canvas is what the range covers and the right half what it does not.

use std::rc::Rc;

use three_rs::core::{
    ArrayKind, BufferAttribute, BufferGeometry, InterleavedBuffer, StorageBufferAttribute,
    TypedArray,
};
use three_rs::geometries::plane_geometry;
use three_rs::math::Matrix4;
use three_rs::{
    Color, InstancedMesh, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const W: u32 = 32;
const H: u32 = 16;
const HALF: f32 = W as f32 / 2.0;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

/// Vertices 0 to 3 are the left half and 4 to 7 the right.
fn two_quads() -> BufferGeometry {
    let quad = |x: f32| {
        let (r, h) = (x + HALF, H as f32);
        [[x, 0.0, 0.0], [r, 0.0, 0.0], [r, h, 0.0], [x, h, 0.0]]
    };
    let positions = [quad(0.0), quad(HALF)].concat().concat();
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_index(&[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    geometry
}

/// `left` for four vertices and then `right` for four.
fn colours<T: Copy>(left: &[T], right: &[T]) -> Vec<T> {
    [left.repeat(4), right.repeat(4)].concat()
}

fn coloured(color: BufferAttribute) -> Rc<BufferGeometry> {
    let mut geometry = two_quads();
    geometry.set_attribute("color", color);
    Rc::new(geometry)
}

fn mesh(geometry: &Rc<BufferGeometry>) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    Mesh::new(geometry.clone(), material)
}

fn scene(objects: &[&ObjectRef]) -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    for object in objects {
        scene.add(object);
    }
    scene
}

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W.into(), H.into());
    renderer
}

/// The colours in the middle of the left and the right half.
fn halves(renderer: &mut Renderer, scene: &Scene) -> [[u8; 3]; 2] {
    let mut camera = OrthographicCamera::new(0.0, W.into(), H.into(), 0.0, -1.0, 1.0);
    renderer.render(scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (W, H));
    [W / 4, 3 * W / 4].map(|x| {
        let at = ((H / 2 * W + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    })
}

#[test]
fn a_vertex_attribute_uploads_its_ranges() {
    let geometry = coloured(BufferAttribute::new(
        colours(&[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]),
        3,
    ));
    let color = geometry.get_attribute("color").unwrap();
    // The first upload is of everything, whatever is queued.
    color.add_update_range(0, 3);
    let (mut renderer, scene) = (renderer(), scene(&[&mesh(&geometry)]));
    assert_eq!(halves(&mut renderer, &scene), [RED, GREEN]);
    assert!(color.update_ranges().is_empty());

    // Two updates before one render: both of their ranges go.
    *color.array_mut() = colours(&[0.0, 0.0, 1.0], &[1.0, 1.0, 1.0]);
    color.add_update_range(0, 6);
    color.set_needs_update();
    color.add_update_range(6, 6);
    color.set_needs_update();
    assert_eq!(halves(&mut renderer, &scene), [BLUE, GREEN]);
    assert!(color.update_ranges().is_empty(), "the upload clears them");
    assert_eq!(renderer.info().build.buffers_written, 1);

    color.set_needs_update();
    assert_eq!(halves(&mut renderer, &scene), [BLUE, WHITE], "no ranges");

    // A longer array needs a new buffer, and that is filled whole.
    *color.array_mut() = colours(&[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]);
    color.array_mut().extend([0.0; 3]);
    color.add_update_range(0, 3);
    color.set_needs_update();
    assert_eq!(halves(&mut renderer, &scene), [RED, GREEN]);
}

/// Three bytes an item, which the GPU has in four, and sixteen bits an
/// element, which it has in thirty-two: a range is of the array's elements.
#[test]
fn padded_and_widened_items_land_in_their_place() {
    let bytes = |left, right| TypedArray::U8(colours(left, right));
    let words = |left, right| TypedArray::U16(colours(left, right));
    let cases = [
        (
            BufferAttribute::from_typed(bytes(&RED, &GREEN), 3, true),
            bytes(&BLUE, &WHITE),
        ),
        (
            BufferAttribute::from_typed(words(&[1, 0, 0], &[0, 1, 0]), 3, false),
            words(&[0, 0, 1], &[1, 1, 1]),
        ),
    ];
    for (color, next) in cases {
        let kind = color.kind();
        let geometry = coloured(color);
        let color = geometry.get_attribute("color").unwrap();
        let (mut renderer, scene) = (renderer(), scene(&[&mesh(&geometry)]));
        assert_eq!(halves(&mut renderer, &scene), [RED, GREEN], "{kind:?}");

        *color.data_mut() = next;
        color.add_update_range(0, 12);
        color.set_needs_update();
        assert_eq!(halves(&mut renderer, &scene), [BLUE, GREEN], "{kind:?}");
    }
}

#[test]
fn a_storage_attribute_uploads_its_ranges() {
    let words = |left, right| TypedArray::U32(colours(left, right));
    let contents = words(&[1, 0, 0], &[0, 1, 0]);
    let storage = StorageBufferAttribute::new(contents, 3, ArrayKind::U32);
    let geometry = coloured(storage.into());
    let (mut renderer, scene) = (renderer(), scene(&[&mesh(&geometry)]));
    assert_eq!(halves(&mut renderer, &scene), [RED, GREEN]);

    let color = geometry.get_attribute("color").unwrap();
    *color.data_mut() = words(&[0, 0, 1], &[1, 1, 1]);
    color.add_update_range(0, 12);
    color.set_needs_update();
    assert_eq!(halves(&mut renderer, &scene), [BLUE, GREEN]);
    assert!(color.update_ranges().is_empty());
}

/// Few matrices are a uniform buffer and many are a vertex buffer.
#[test]
fn an_instanced_mesh_uploads_its_ranges() {
    for count in [4, 2000] {
        let at = |x: f64| {
            let mut matrix = Matrix4::default();
            matrix.make_translation(x, f64::from(H) / 2.0, 0.0);
            matrix
        };
        let (left, right) = (at(f64::from(W) * 0.25), at(f64::from(W) * 0.75));
        let away = at(-1000.0);
        let plane = Rc::new(plane_geometry(8.0, 8.0, 1, 1));
        let object = InstancedMesh::new(plane, MeshBasicNodeMaterial::new(), count);
        let edit = |change: &dyn Fn(&mut InstancedMesh)| {
            change(object.borrow_mut().payload.instanced_mesh_mut().unwrap());
        };
        edit(&|mesh| {
            for i in 0..count {
                mesh.set_matrix_at(i, &away);
            }
            mesh.set_matrix_at(0, &left);
            mesh.set_matrix_at(1, &right);
            mesh.set_color_at(0, &Color::new(1.0, 0.0, 0.0));
            mesh.set_color_at(1, &Color::new(0.0, 1.0, 0.0));
        });
        let (mut renderer, scene) = (renderer(), scene(&[&object]));
        assert_eq!(halves(&mut renderer, &scene), [RED, GREEN], "{count}");

        edit(&|mesh| {
            mesh.set_color_at(0, &Color::new(0.0, 0.0, 1.0));
            mesh.set_color_at(1, &Color::new(1.0, 1.0, 1.0));
            mesh.instance_color.as_mut().unwrap().add_update_range(0, 3);
        });
        assert_eq!(halves(&mut renderer, &scene), [BLUE, GREEN], "{count}");

        edit(&|mesh| {
            mesh.set_matrix_at(0, &away);
            mesh.set_matrix_at(1, &away);
            mesh.instance_matrix.add_update_range(0, 16);
        });
        assert_eq!(halves(&mut renderer, &scene), [BLACK, GREEN], "{count}");
        edit(&|mesh| {
            assert!(mesh.instance_matrix.update_ranges().is_empty());
            mesh.instance_matrix.set_needs_update();
        });
        assert_eq!(halves(&mut renderer, &scene), [BLACK, BLACK], "{count}");
    }
}

/// Two geometries over one interleaved buffer, and two renderers over one
/// geometry: whichever uploads first takes the ranges, and no other is left
/// with what they held missing.
#[test]
fn a_buffer_that_missed_the_ranges_is_written_whole() {
    let data = InterleavedBuffer::new(colours(&[1.0, 0.0, 0.0], &[1.0, 0.0, 0.0]), 3);
    let data = Rc::new(data);
    let half = |start: usize| {
        let view = BufferAttribute::interleaved(data.clone(), 3, 0, false);
        let mut geometry = two_quads();
        geometry.set_attribute("color", view);
        geometry.set_draw_range(start, 6);
        mesh(&Rc::new(geometry))
    };
    // The right half draws first, while the ranges are still there to take.
    let (right, left) = (half(6), half(0));
    let scene = scene(&[&right, &left]);
    let (mut first, mut second) = (renderer(), renderer());
    for renderer in [&mut first, &mut second] {
        assert_eq!(halves(renderer, &scene), [RED, RED]);
    }

    // The right half is hidden while its vertices change...
    right.borrow_mut().visible = false;
    *data.array_mut() = colours(&[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]);
    data.add_update_range(12, 12);
    data.set_needs_update();
    assert_eq!(halves(&mut first, &scene), [RED, BLACK]);
    // ...and shown after a later change that names only the left's.
    right.borrow_mut().visible = true;
    *data.array_mut() = colours(&[0.0, 0.0, 1.0], &[0.0, 1.0, 0.0]);
    data.add_update_range(0, 12);
    data.set_needs_update();
    assert_eq!(halves(&mut first, &scene), [BLUE, GREEN]);
    assert_eq!(halves(&mut second, &scene), [BLUE, GREEN]);
}
