//! What `uniform_array()` and `uniform_array_settable()` upload, read back
//! through a kernel. `tests/nodes_arrays.rs` checks the shaders.
//!
//! Builds a `Renderer`, so it needs a GPU adapter.

use three_rs::nodes::tsl::{
    instance_index, instanced_array, uniform_array, uniform_array_settable, vec3, UniformArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{Renderer, RendererParameters};

fn renderer() -> Renderer {
    Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device")
}

/// Runs `value( element )` for each of `array`'s `count` elements.
fn read(
    renderer: &mut Renderer,
    array: &UniformArray,
    count: usize,
    value: impl Fn(NodeRef) -> NodeRef,
) -> Vec<f32> {
    let value = value(array.element_node(instance_index()));
    let out = instanced_array(count, value.ty());
    let kernel = ComputeFlow::new(vec![out.element(instance_index()).assign(value)], count);
    renderer.compute(&kernel).unwrap();
    renderer.read_storage_buffer(&out).unwrap()
}

#[test]
fn each_element_type_arrives_as_written() {
    let mut renderer = renderer();
    // Above 2^24 a float buffer would round it.
    let big = f64::from(u32::MAX);
    let unsigned = uniform_array(Type::U32, vec![1.0, big]);
    let is_big = |v: NodeRef| v.equal(three_rs::nodes::tsl::uint(u32::MAX)).to(Type::F32);
    assert_eq!(read(&mut renderer, &unsigned, 2, is_big), [0.0, 1.0]);

    let signed = uniform_array(Type::I32, vec![-7.0, 2.0, -3.0]);
    let float = |v: NodeRef| v.to(Type::F32);
    assert_eq!(read(&mut renderer, &signed, 3, float), [-7.0, 2.0, -3.0]);

    let pairs = uniform_array(Type::Vec2, vec![1.0, 2.0, 3.0, 4.0]);
    let sum = |v: NodeRef| v.x().add(v.y().mul(10.0));
    assert_eq!(read(&mut renderer, &pairs, 2, sum), [21.0, 43.0]);

    // Columns 1 2 3, 4 5 6, 7 8 9, then the same times ten.
    let columns: Vec<f64> = (1..=9).map(f64::from).collect();
    let tens = columns.iter().map(|v| v * 10.0);
    let matrices = uniform_array(
        Type::Mat3,
        columns.iter().copied().chain(tens).collect::<Vec<_>>(),
    );
    let last_row = |m: NodeRef| m.mul(vec3(1.0, 10.0, 100.0)).z();
    assert_eq!(read(&mut renderer, &matrices, 2, last_row), [963.0, 9630.0]);
}

#[test]
fn a_settable_array_is_read_at_every_use() {
    let mut renderer = renderer();
    let float = |v: NodeRef| v.to(Type::F32);
    let (array, cell) = uniform_array_settable(Type::I32, vec![1.0, -2.0]);
    assert_eq!(read(&mut renderer, &array, 2, float), [1.0, -2.0]);
    cell.set(vec![-3.0, 4.0]);
    assert_eq!(read(&mut renderer, &array, 2, float), [-3.0, 4.0]);
    // The shader's length stays: one too few is zero, one too many unread.
    cell.set(vec![5.0]);
    assert_eq!(read(&mut renderer, &array, 2, float), [5.0, 0.0]);
    cell.set(vec![6.0, 7.0, 8.0]);
    assert_eq!(read(&mut renderer, &array, 2, float), [6.0, 7.0]);
}
