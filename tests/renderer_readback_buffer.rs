//! `Renderer.getArrayBufferAsync()` into a fresh array and into a
//! `ReadbackBuffer`.

use three_rs::core::{
    ArrayKind, IndirectStorageBufferAttribute, StorageBufferAttribute, TypedArray,
};
use three_rs::nodes::tsl::{
    float, instance_index, instanced_array, instanced_struct_array_f32, storage, struct_type, uint,
    vec3_join, StructMember,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{ReadbackBuffer, Renderer, RendererParameters};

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
    assert_eq!(renderer.info().memory.readback_buffers, 0);
    assert_eq!(renderer.info().memory.readback_buffers_size, 0);
}

/// Each of the other things a kernel writes: an array of numbers, one of
/// structs, and one nothing has used yet.
#[test]
fn arrays_are_read_back_as_the_gpu_holds_them() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let vectors = instanced_array(2, Type::Vec3);
    let index = instance_index().to(Type::F32);
    let value = vec3_join(vec![index.clone(), index.add(10.0), float(20.0)]);
    let store = vectors.element(instance_index()).assign(value);
    renderer.compute(&ComputeFlow::new(vec![store], 2)).unwrap();
    let bytes = renderer.read_buffer(&vectors, 0, None).unwrap();
    let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
    assert_eq!(floats.len(), 8, "a vec3 takes the room of a vec4");
    assert_eq!(
        (&floats[..3], &floats[4..7]),
        (&[0.0, 10.0, 20.0][..], &[1.0, 11.0, 20.0][..])
    );

    let members = ["a", "b"]
        .map(|name| StructMember::new(name, Type::F32))
        .to_vec();
    let pair = struct_type("Pair", members);
    let pairs = instanced_struct_array_f32(&[1.0, 2.0, 3.0, 4.0], &pair);
    let bytes = renderer.read_buffer(&pairs, 8, None).unwrap();
    let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
    assert_eq!(floats, [3.0, 4.0]);

    let unused = StorageBufferAttribute::new(TypedArray::U32(vec![5, 6]), 1, ArrayKind::U32);
    let bytes = renderer.read_buffer(&unused, 4, None).unwrap();
    assert_eq!(words(&bytes), [6]);
}
