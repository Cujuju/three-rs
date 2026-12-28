//! `Renderer.getArrayBufferAsync()` into a fresh array and into a
//! `ReadbackBuffer`, and the `StorageInstancedBufferAttribute` a kernel writes
//! and a draw steps through once per instance.

use std::rc::Rc;

use three_rs::core::{ArrayKind, IndirectStorageBufferAttribute, StorageBufferAttribute};
use three_rs::nodes::tsl::{
    float, instance_index, position_local, storage, uint, vec3_join, vec4_join,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, OrthographicCamera, ReadbackBuffer, RenderTarget,
    Renderer, RendererParameters, Scene,
};

const COUNT: usize = 16;

/// A kernel writing `index * factor` into every element of `attribute`.
fn multiples(attribute: &StorageBufferAttribute, factor: u32) -> ComputeFlow {
    let array = storage(attribute, Type::U32, COUNT);
    let value = instance_index().mul(uint(factor));
    ComputeFlow::new(vec![array.element(instance_index()).assign(value)], COUNT)
}

fn words(bytes: &[u8]) -> Vec<u32> {
    bytemuck::pod_collect_to_vec(bytes)
}

fn expected(range: std::ops::Range<u32>, factor: u32) -> Vec<u32> {
    range.map(|i| i * factor).collect()
}

#[test]
fn storage_bytes_are_read_back_through_either_target() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let attribute = StorageBufferAttribute::new(COUNT, 1, ArrayKind::U32);
    renderer.compute(&multiples(&attribute, 3)).unwrap();

    // No target: a fresh array, whole or a byte range of it.
    let all = renderer.read_buffer(&attribute, 0, None).unwrap();
    assert_eq!(words(&all), expected(0..16, 3));
    let tail = renderer.read_buffer(&attribute, 48, None).unwrap();
    assert_eq!(words(&tail), expected(12..16, 3));
    let part = pollster::block_on(renderer.read_buffer_async(&attribute, 8, Some(12))).unwrap();
    assert_eq!(words(&part), expected(2..5, 3));

    let mut target = ReadbackBuffer::new(32);
    target.name = "counts".into();
    assert!(target.buffer().is_none());
    assert_eq!(renderer.info().memory.readback_buffers, 0);
    renderer
        .read_buffer_into(&attribute, &mut target, 16, Some(32))
        .unwrap();
    assert_eq!(words(&target.buffer().unwrap()), expected(4..12, 3));
    assert_eq!(renderer.info().memory.readback_buffers, 1);
    assert_eq!(renderer.info().memory.readback_buffers_size, 32);

    // Mapped: refused, and what it holds stays.
    renderer.compute(&multiples(&attribute, 5)).unwrap();
    let error = renderer
        .read_buffer_into(&attribute, &mut target, 0, Some(8))
        .unwrap_err();
    assert!(
        error.to_string().contains("must be released before"),
        "{error}"
    );
    assert_eq!(words(&target.buffer().unwrap()), expected(4..12, 3));

    // Released: reused, for a shorter read too, and still one buffer.
    target.release();
    assert!(target.buffer().is_none());
    pollster::block_on(renderer.read_buffer_into_async(&attribute, &mut target, 0, Some(8)))
        .unwrap();
    assert_eq!(words(&target.buffer().unwrap()), expected(0..2, 5));
    assert_eq!(renderer.info().memory.readback_buffers, 1);
    target.release();

    // Bad ranges fail without taking the target.
    for (offset, count) in [(0, None), (2, Some(4)), (0, Some(6)), (60, Some(8))] {
        assert!(renderer
            .read_buffer_into(&attribute, &mut target, offset, count)
            .is_err());
    }

    // A second renderer has its own device and so its own staging buffer.
    let mut other = Renderer::new(RendererParameters::default()).unwrap();
    let indirect = IndirectStorageBufferAttribute::new(vec![7, 8, 9], 3);
    other
        .read_buffer_into(&indirect, &mut target, 0, None)
        .unwrap();
    assert_eq!(words(&target.buffer().unwrap()), [7, 8, 9]);

    target.dispose();
    renderer.read_buffer(&attribute, 0, None).unwrap();
    let camera = &mut OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    renderer.render(&Scene::new(), camera);
    assert_eq!(renderer.info().memory.readback_buffers, 0);
    assert_eq!(renderer.info().memory.readback_buffers_size, 0);
}

/// Three quads side by side, one instance each, coloured by a buffer a kernel
/// wrote: per-instance stepping gives three flat colours, where per-vertex
/// stepping would give one blend repeated.
#[test]
fn a_storage_instanced_attribute_steps_once_per_instance() {
    const INSTANCES: usize = 3;
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let colors = StorageBufferAttribute::new_instanced(INSTANCES, 4, ArrayKind::F32);
    assert!(colors.is_instanced());

    let index = instance_index();
    let channel = |i: u32| index.clone().equal(uint(i)).select(float(1.0), float(0.0));
    let color = vec4_join(vec![channel(0), channel(1), channel(2), float(1.0)]);
    let array = storage(&colors, Type::Vec4, INSTANCES);
    let store = array.element(instance_index()).assign(color);
    renderer
        .compute(&ComputeFlow::new(vec![store], INSTANCES))
        .unwrap();

    let mut geometry = plane_geometry(1.0, 1.0, 1, 1);
    geometry.set_attribute("color", colors.clone().into());
    geometry.instance_count = Some(INSTANCES);
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let x = instance_index().to(Type::F32).sub(1.0);
    material.position_node = Some(position_local().add(vec3_join(vec![x, float(0.0), float(0.0)])));
    let mesh = Mesh::new(Rc::new(geometry), material);
    mesh.borrow_mut().frustum_culled = false;
    let scene = Scene::new();
    scene.add(&mesh);

    let mut camera = OrthographicCamera::new(-1.5, 1.5, 0.5, -0.5, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();
    let target = RenderTarget::new(12, 4);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&scene, &mut camera);
    renderer.set_render_target(None);
    let (width, _, pixels) = renderer.read_target_pixels(&target).unwrap();
    for x in 0..width as usize {
        let at = (2 * width as usize + x) * 4;
        let mut want = [0, 0, 0];
        want[x / 4] = 255;
        assert_eq!(pixels[at..at + 3], want, "column {x}");
    }
}
