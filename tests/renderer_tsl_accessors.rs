//! `buffer()`, `instance()`, `instancedMesh()`, the camera, view-frame and
//! batch accessors and the compute ids on a real device. The WGSL is gated by
//! `tests/nodes_tsl_accessors.rs`; this checks what reaches the buffers.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::cameras::RenderCamera;
use three_rs::core::{ArrayKind, ObjectRef, StorageBufferAttribute};
use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Matrix4, Vector4};
use three_rs::nodes::tsl::*;
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::objects::{BatchedMesh, InstancedBufferAttribute, InstancedMesh};
use three_rs::{
    ArrayCamera, Color, Mesh, OrthographicCamera, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Vector3,
};

const SIZE: u32 = 64;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];
const CYAN: [u8; 3] = [0, 255, 255];
const WHITE: [u8; 3] = [255; 3];

#[test]
fn accessors_reach_the_device() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    buffer_follows_its_array(&mut renderer);
    buffer_binds_in_a_kernel(&mut renderer);
    instance_draws_what_an_instanced_mesh_draws(&mut renderer);
    view_frames_follow_the_uvs(&mut renderer);
    batch_indirect_index_is_the_instance(&mut renderer);
    camera_accessors_tell_views_apart(&mut renderer);
    compute_ids_count_the_grid(&mut renderer);
    storage_barrier_orders_a_workgroup(&mut renderer);
}

fn draw(renderer: &mut Renderer, objects: &[&ObjectRef], camera: &mut dyn RenderCamera) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    for object in objects {
        object.borrow_mut().frustum_culled = false;
        scene.add(object);
    }
    renderer.render(&scene, camera);
    renderer.read_canvas_pixels().unwrap().2
}

/// The `[ -1, 1 ]` square, `y` up.
fn square() -> OrthographicCamera {
    let camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera
}

/// The pixel at `x`, `y` in `[ 0, 1 )` from the top left.
fn at(pixels: &[u8], x: f64, y: f64) -> [u8; 3] {
    let texel = |v: f64| (v * SIZE as f64) as usize;
    let i = (texel(y) * SIZE as usize + texel(x)) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn shaded(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node);
    material
}

fn full_quad(node: NodeRef) -> ObjectRef {
    Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), shaded(node))
}

/// The centre of each of four columns.
fn columns(pixels: &[u8]) -> [[u8; 3]; 4] {
    [0.125, 0.375, 0.625, 0.875].map(|x| at(pixels, x, 0.5))
}

fn buffer_follows_its_array(renderer: &mut Renderer) {
    #[rustfmt::skip]
    let palette = buffer(vec![
        1.0f32, 0.0, 0.0, 1.0,
        0.0, 1.0, 0.0, 1.0,
        0.0, 0.0, 1.0, 1.0,
        1.0, 1.0, 1.0, 1.0,
    ], Type::Vec4, 4);
    let mesh = full_quad(palette.element(uv().x().mul(4.0).to(Type::I32)));
    let mut show = || columns(&draw(renderer, &[&mesh], &mut square()));
    assert_eq!(show(), [RED, GREEN, BLUE, WHITE]);

    palette.update(|array| array.set(1, 1.0));
    assert_eq!(show(), [YELLOW, GREEN, BLUE, WHITE], "a whole upload");

    // Columns 0 and 1 change; only column 1's floats are in the range.
    palette.add_update_range(4, 4);
    palette.update(|array| {
        array.set(1, 0.0);
        array.set(6, 1.0);
    });
    assert_eq!(show(), [YELLOW, CYAN, BLUE, WHITE], "a ranged upload");

    palette.add_update_range(4, 4);
    palette.clear_update_ranges();
    palette.update(|_| {});
    assert_eq!(show(), [RED, CYAN, BLUE, WHITE], "ranges cleared");
}

fn buffer_binds_in_a_kernel(renderer: &mut Renderer) {
    // Only the two declared vectors may be bound, even with spare capacity.
    let limit = wgpu::Limits::default().max_uniform_buffer_binding_size as usize;
    let mut words = vec![3u32, 0, 0, 0, 5, 0, 0, 0];
    words.resize(limit / std::mem::size_of::<u32>() + 1, 0);
    let table = buffer(words, Type::UVec4, 2);
    let out = instanced_array(2, Type::U32);
    let flow = ComputeFlow::new(
        vec![out
            .element(instance_index())
            .assign(table.element(instance_index()).x())],
        2,
    );
    renderer.compute(&flow).unwrap();
    assert_eq!(renderer.read_storage_buffer_u32(&out).unwrap(), [3, 5]);
    table.update(|array| array.set(4, 7.0));
    renderer.compute(&flow).unwrap();
    assert_eq!(renderer.read_storage_buffer_u32(&out).unwrap(), [3, 7]);
}

/// Four tilted quads, one a quadrant, moved `shift` along x.
fn placements(shift: f64) -> Vec<Matrix4> {
    [(-0.5, 0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)]
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let mut tilt = Matrix4::identity();
            tilt.make_rotation_x(0.2 + 0.2 * i as f64);
            let mut scale = Matrix4::identity();
            scale.make_scale(1.0, 1.0 + 0.2 * i as f64, 1.0);
            let mut matrix = Matrix4::identity();
            matrix.make_translation(x + shift, y, 0.0);
            matrix.multiply(&tilt);
            matrix.multiply(&scale);
            matrix
        })
        .collect()
}

/// `count` instances' matrices: [`placements`], and the rest collapsed.
fn matrix_array(placements: &[Matrix4], count: usize) -> Vec<f32> {
    let mut array = vec![0.0; count * 16];
    for (out, matrix) in array.chunks_mut(16).zip(placements) {
        for (o, &e) in out.iter_mut().zip(&matrix.elements) {
            *o = e as f32;
        }
    }
    array
}

fn color_array(count: usize) -> Vec<f32> {
    let mut array = vec![1.0; count * 3];
    #[rustfmt::skip]
    array[..12].copy_from_slice(&[
        1.0, 0.0, 0.0,
        0.0, 1.0, 0.0,
        0.0, 0.0, 1.0,
        1.0, 1.0, 1.0,
    ]);
    array
}

fn instance_draws_what_an_instanced_mesh_draws(renderer: &mut Renderer) {
    const FEW: usize = 4;
    /// 64-byte matrices past `maxUniformBufferBindingSize`.
    const MANY: usize = 1100;
    let geometry = || Rc::new(plane_geometry(0.6, 0.6, 1, 1));
    // The normal's length and tilt both show.
    let tint = || abs(normal_view());

    let reference = |renderer: &mut Renderer, shift: f64| {
        let mesh = InstancedMesh::new(geometry(), shaded(tint()), FEW);
        {
            let mut object = mesh.borrow_mut();
            let instanced = object.payload.instanced_mesh_mut().unwrap();
            let colors = color_array(FEW);
            for (i, matrix) in placements(shift).iter().enumerate() {
                instanced.set_matrix_at(i, matrix);
                let [r, g, b] = [0, 1, 2].map(|c| colors[i * 3 + c] as f64);
                instanced.set_color_at(i, &Color::new(r, g, b));
            }
        }
        let pixels = draw(renderer, &[&mesh], &mut square());
        (mesh, pixels)
    };
    let (source, still) = reference(renderer, 0.0);
    let (_, moved) = reference(renderer, 0.1);
    assert_ne!(still, moved);
    assert_ne!(at(&still, 0.75, 0.75), [0; 3], "the reference draws");

    let plain = |instances: NodeRef, count: usize| {
        let color = varying_property("vInstanceColor", Type::Vec3, false);
        let mut material = shaded(tint().mul(color));
        material.position_node = Some(block(vec![instances], position_local()));
        let mesh = Mesh::new(geometry(), material);
        mesh.borrow_mut().mesh_mut().unwrap().count = Some(count);
        mesh
    };

    for count in [FEW, MANY] {
        let attribute = |array, item_size| {
            Rc::new(RefCell::new(InstancedBufferAttribute::new(
                array, item_size,
            )))
        };
        let matrices = attribute(matrix_array(&placements(0.0), count), 16);
        let colors = attribute(color_array(count), 3);
        let mesh = plain(instance(matrices.clone(), Some(colors.into())), count);
        let pixels = draw(renderer, &[&mesh], &mut square());
        assert!(pixels == still, "instance() of {count}");
        matrices
            .borrow_mut()
            .array_mut()
            .copy_from_slice(&matrix_array(&placements(0.1), count));
        let pixels = draw(renderer, &[&mesh], &mut square());
        assert!(pixels == moved, "instance() of {count}, rewritten");

        if count == FEW {
            // The shader still declares FEW matrices after replacing the handle's contents.
            *matrices.borrow_mut() =
                InstancedBufferAttribute::new(matrix_array(&placements(0.0), MANY), 16);
            let pixels = draw(renderer, &[&mesh], &mut square());
            assert!(
                pixels == still,
                "larger replacement retains the uniform layout"
            );
        }
    }

    let storage = |array: Vec<f32>, item_size| {
        StorageBufferAttribute::new_instanced(array, item_size, ArrayKind::F32)
    };
    let mesh = plain(
        instance(
            storage(matrix_array(&placements(0.0), FEW), 16),
            Some(storage(color_array(FEW), 3).into()),
        ),
        FEW,
    );
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert!(pixels == still, "instance() of storage attributes");

    let mesh = plain(instanced_mesh(&source), FEW);
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert!(pixels == still, "instancedMesh()");
    for (i, matrix) in placements(0.1).iter().enumerate() {
        let mut object = source.borrow_mut();
        object
            .payload
            .instanced_mesh_mut()
            .unwrap()
            .set_matrix_at(i, matrix);
    }
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert!(pixels == moved, "instancedMesh() after setMatrixAt()");
}

/// On a plane `u` runs along its x and `v` along its y, whichever way it is
/// turned: the frame is the screen's, not the attribute's.
fn view_frames_follow_the_uvs(renderer: &mut Renderer) {
    let (t, b) = (tangent_view_frame(), bitangent_view_frame());
    let upright = join(Type::Vec3, vec![t.x(), b.y(), abs(t.y())]);
    let turned = join(Type::Vec3, vec![t.y(), b.x().mul(-1.0), abs(t.x())]);
    for (color, turn) in [(upright, 0.0), (turned, std::f64::consts::FRAC_PI_2)] {
        let mesh = full_quad(color);
        mesh.borrow_mut().set_rotation(0.0, 0.0, turn);
        let pixels = draw(renderer, &[&mesh], &mut square());
        assert_eq!(at(&pixels, 0.5, 0.5), YELLOW, "turned by {turn}");
    }
}

/// Instance 0 is the farther one, so the front-to-back sort draws it second
/// and a draw index would swap the colours.
fn batch_indirect_index_is_the_instance(renderer: &mut Renderer) {
    let index = batch_indirect_index().to(Type::F32);
    let color = join(
        Type::Vec3,
        vec![index.clone(), float(1.0).sub(index), float(0.0)],
    );
    let mesh = BatchedMesh::new(2, 16, 24, shaded(color));
    {
        let mut object = mesh.borrow_mut();
        let batch = object.payload.batched_mesh_mut().unwrap();
        let quad = batch.add_geometry(&plane_geometry(0.8, 0.8, 1, 1));
        for (x, z) in [(-0.5, -1.0), (0.5, 1.0)] {
            let instance = batch.add_instance(quad);
            let mut matrix = Matrix4::identity();
            matrix.make_translation(x, 0.0, z);
            batch.set_matrix_at(instance, &matrix);
        }
    }
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert_eq!(at(&pixels, 0.25, 0.5), GREEN, "instance 0");
    assert_eq!(at(&pixels, 0.75, 0.5), RED, "instance 1");
}

fn camera_accessors_tell_views_apart(renderer: &mut Renderer) {
    let half = SIZE as f64 / 2.0;
    let viewport = camera_viewport();
    let color = join(
        Type::Vec3,
        vec![
            camera_index().to(Type::F32),
            viewport.x().div(half),
            viewport.z().div(half).sub(viewport.w().div(half * 2.0)),
        ],
    );
    let mesh = Mesh::new(Rc::new(plane_geometry(50.0, 50.0, 1, 1)), shaded(color));

    // Two views side by side: `( 0, 0, half, SIZE )`, `( half, 0, half, SIZE )`.
    let views = [0.0, half].map(|x| {
        let mut camera = PerspectiveCamera::new(50.0, 0.5, 0.1, 100.0);
        camera.viewport = Some(Vector4::new(x, 0.0, half, SIZE as f64));
        camera.node.borrow_mut().position.z = 5.0;
        camera.look_at(&Vector3::ZERO);
        camera.update_matrix_world();
        camera
    });
    let mut array = ArrayCamera::new(views.to_vec());
    array.node.borrow_mut().position.z = 5.0;
    let pixels = draw(renderer, &[&mesh], &mut array);
    assert_eq!(at(&pixels, 0.25, 0.5), [0, 0, 0], "view 0");
    assert_eq!(at(&pixels, 0.75, 0.5), YELLOW, "view 1");

    // An ordinary camera is view 0, over the whole drawing buffer.
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert_eq!(at(&pixels, 0.5, 0.5), BLUE);
}

fn compute_ids_count_the_grid(renderer: &mut Renderer) {
    const COUNT: u32 = 256;
    const GROUP: [u32; 2] = [8, 4];
    /// Packs `x` and `y` into one word.
    const ROW: u32 = 1000;
    let packed = |id: NodeRef| id.y().mul(uint(ROW)).add(id.x());
    let global = instanced_array(COUNT as usize, Type::U32);
    let local = instanced_array(COUNT as usize, Type::U32);
    let mut flow = ComputeFlow::new(
        vec![
            global.element(instance_index()).assign(packed(global_id())),
            local.element(instance_index()).assign(packed(local_id())),
        ],
        COUNT as usize,
    );
    flow.workgroup_size = [GROUP[0], GROUP[1], 1];
    renderer.compute(&flow).unwrap();

    let width = COUNT / GROUP[1];
    let expected = |cell: fn(u32, u32) -> (u32, u32)| -> Vec<u32> {
        (0..COUNT)
            .map(|i| cell(i % width, i / width))
            .map(|(x, y)| y * ROW + x)
            .collect()
    };
    assert_eq!(
        renderer.read_storage_buffer_u32(&global).unwrap(),
        expected(|x, y| (x, y)),
        "globalId"
    );
    assert_eq!(
        renderer.read_storage_buffer_u32(&local).unwrap(),
        expected(|x, y| (x % GROUP[0], y % GROUP[1])),
        "localId"
    );
}

/// Each invocation reads what its neighbour stored before the barrier.
fn storage_barrier_orders_a_workgroup(renderer: &mut Renderer) {
    const COUNT: usize = 128;
    let stored = instanced_array(COUNT, Type::U32);
    let read = instanced_array(COUNT, Type::U32);
    let index = instance_index();
    let flow = ComputeFlow::new(
        vec![
            stored.element(index.clone()).assign(index.mul(uint(3))),
            storage_barrier(),
            read.element(index.clone())
                .assign(stored.element(index.bit_xor(uint(1)))),
        ],
        COUNT,
    );
    renderer.compute(&flow).unwrap();
    let expected: Vec<u32> = (0..COUNT as u32).map(|i| (i ^ 1) * 3).collect();
    assert_eq!(renderer.read_storage_buffer_u32(&read).unwrap(), expected);
}
