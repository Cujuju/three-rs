use super::*;
use three_rs::core::{ArrayKind, StorageBufferAttribute, TypedArray};
use three_rs::geometries::plane_geometry;
use three_rs::nodes::{tsl::*, ComputeFlow, Type};
use three_rs::{Mesh, MeshBasicNodeMaterial};

#[test]
fn cpu_ranges_reach_each_renderer_and_preserve_compute_writes() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut first = Renderer::new(Default::default()).unwrap();
    let mut second = Renderer::new(Default::default()).unwrap();
    let attribute = StorageBufferAttribute::new(
        TypedArray::F32(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        3,
        ArrayKind::F32,
    );
    // A node view's count does not size the underlying allocation.
    let array = storage(&attribute, Type::Vec3, 1);
    let view = array.to_read_only();
    let increment = |slot| {
        let item = array.element(uint(slot));
        ComputeFlow::new(vec![item.assign(item.add(vec3(1.0, 1.0, 1.0)))], 1)
    };
    let tail = increment(1);
    for renderer in [&mut first, &mut second] {
        renderer.compute(&tail).unwrap();
    }
    // A CPU write after compute must leave the computed tail intact.
    attribute.array_mut()[0] = 7.0;
    attribute.add_update_range(0, 1);
    attribute.set_needs_update();
    attribute.array_mut()[1..3].copy_from_slice(&[8.0, 9.0]);
    attribute.add_update_range(1, 2);
    attribute.set_needs_update();
    let head = increment(0);
    for renderer in [&mut first, &mut second] {
        // CPU upload before compute must be consumed exactly once.
        renderer.compute(&head).unwrap();
        renderer.compute(&head).unwrap();
        let bytes = renderer.read_buffer(&view, 0, None).unwrap();
        assert_eq!(
            bytemuck::cast_slice::<u8, f32>(&bytes),
            &[9.0, 10.0, 11.0, 0.0, 5.0, 6.0, 7.0, 0.0]
        );
        assert!(attribute.update_ranges().is_empty());
        assert!(renderer.dispose_storage_buffer(&view));
        let bytes = renderer.read_buffer(&array, 0, None).unwrap();
        assert_eq!(
            bytemuck::cast_slice::<u8, f32>(&bytes),
            &[7.0, 8.0, 9.0, 0.0, 4.0, 5.0, 6.0, 0.0]
        );
    }
}

#[test]
fn geometry_rebinds_storage_after_either_draw_or_compute_recreates_it() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let mut geometry = plane_geometry(2.0, 2.0, 1, 1);
    let vertices = geometry.position().unwrap().count();
    let colors = StorageBufferAttribute::new(
        TypedArray::F32([1.0, 0.0, 0.0].repeat(vertices)),
        3,
        ArrayKind::F32,
    );
    geometry.set_attribute("color", colors.clone().into());
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let quad = Mesh::new(Rc::new(geometry), material);
    quad.borrow_mut().position.z = 1.0;
    app.scene.add(&quad);
    let array = storage(&colors, Type::Vec3, vertices);
    let paint = ComputeFlow::new(
        vec![array.element(instance_index()).assign(vec3(0.0, 0.0, 1.0))],
        vertices,
    );
    let center = |renderer: &mut Renderer, app: &mut App| draw(renderer, app).rgb(0.0, 0.0);
    assert_eq!(center(&mut renderer, &mut app), [255, 0, 0]);
    assert!(renderer.dispose_storage_buffer(&array));
    colors
        .array_mut()
        .copy_from_slice(&[0.0, 1.0, 0.0].repeat(vertices));
    colors.set_needs_update();
    assert_eq!(center(&mut renderer, &mut app), [0, 255, 0]);
    assert!(renderer.dispose_storage_buffer(&array));
    renderer.compute(&paint).unwrap();
    assert_eq!(center(&mut renderer, &mut app), [0, 0, 255]);
    let geometry = quad.borrow().mesh().unwrap().geometry.clone();
    let color = geometry.get_attribute("color").unwrap();
    color.array_mut()[..3].copy_from_slice(&[1.0, 0.0, 0.0]);
    color.add_update_range(0, 3);
    color.set_needs_update();
    let bytes = renderer.read_buffer(&array, 0, None).unwrap();
    assert_eq!(
        &bytemuck::cast_slice::<u8, f32>(&bytes)[..8],
        &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
    );
}

#[test]
fn atomic_views_keep_the_attribute_identity_and_cpu_revision() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut renderer = Renderer::new(Default::default()).unwrap();
    let attribute = StorageBufferAttribute::new(TypedArray::U32(vec![7]), 1, ArrayKind::U32);
    let plain = storage(&attribute, Type::U32, 1);
    let atomic = plain.to_atomic();
    let increment = ComputeFlow::new(vec![atomic_add(atomic.element(uint(0)), uint(1))], 1);
    renderer.compute(&increment).unwrap();
    assert_eq!(renderer.read_storage_buffer_u32(&plain).unwrap(), [8]);
    *attribute.data_mut() = TypedArray::U32(vec![10]);
    attribute.set_needs_update();
    renderer.compute(&increment).unwrap();
    assert_eq!(renderer.read_storage_buffer_u32(&plain).unwrap(), [11]);
}

#[test]
fn storage_uploads_stop_at_the_resident_allocation_size() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut renderer = Renderer::new(Default::default()).unwrap();
    let attribute = StorageBufferAttribute::new(TypedArray::F32(vec![1.0, 2.0]), 1, ArrayKind::F32);
    let oversized = storage(&attribute, Type::F32, 4);
    assert_eq!(
        renderer.read_storage_buffer(&oversized).unwrap(),
        [1.0, 2.0]
    );
    attribute.array_mut().extend_from_slice(&[3.0, 4.0]);
    attribute.array_mut()[1] = 5.0;
    attribute.add_update_range(1, 3);
    attribute.set_needs_update();
    assert_eq!(
        renderer.read_storage_buffer(&oversized).unwrap(),
        [1.0, 5.0]
    );
    attribute.array_mut()[0] = 6.0;
    attribute.set_needs_update();
    assert_eq!(
        renderer.read_storage_buffer(&oversized).unwrap(),
        [6.0, 5.0]
    );
    assert!(renderer.dispose_storage_buffer(&oversized));
    assert_eq!(
        renderer.read_storage_buffer(&oversized).unwrap(),
        *attribute.array()
    );
}

#[test]
fn readback_preserves_the_packed_layout_of_a_normalized_storage_view() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let mut geometry = plane_geometry(2.0, 2.0, 1, 1);
    let vertices = geometry.position().unwrap().count();
    let colors = StorageBufferAttribute::new(
        TypedArray::U8([255, 0, 0, 255].repeat(vertices)),
        4,
        ArrayKind::U8,
    );
    let mut view: three_rs::core::BufferAttribute = colors.clone().into();
    view.normalized = true;
    geometry.set_attribute("color", view);
    let red = [255, 0, 0, 255].repeat(vertices);
    assert_eq!(renderer.read_buffer(&colors, 0, None).unwrap(), red);
    let array = storage(&colors, Type::Vec4, vertices);
    assert_eq!(renderer.read_buffer(&array, 0, None).unwrap(), red);
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let quad = Mesh::new(Rc::new(geometry), material);
    quad.borrow_mut().position.z = 1.0;
    app.scene.add(&quad);
    assert_eq!(draw(&mut renderer, &mut app).rgb(0.0, 0.0), [255, 0, 0]);
    let green = [0, 255, 0, 255].repeat(vertices);
    *colors.data_mut() = TypedArray::U8(green.clone());
    colors.set_needs_update();
    assert_eq!(renderer.read_buffer(&colors, 0, None).unwrap(), green);
    assert_eq!(draw(&mut renderer, &mut app).rgb(0.0, 0.0), [0, 255, 0]);
}

#[test]
fn initial_upload_keeps_queued_ranges_and_a_late_renderer_catches_up() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut first = Renderer::new(Default::default()).unwrap();
    let mut late = Renderer::new(Default::default()).unwrap();
    let data = StorageBufferAttribute::new(TypedArray::F32(vec![1.0, 2.0, 3.0]), 1, ArrayKind::F32);
    let array = storage(&data, Type::F32, 3);
    let compute = ComputeFlow::new(vec![array.element(uint(2)).assign(float(9.0))], 1);
    first.compute(&compute).unwrap();
    data.array_mut()[0] = 4.0;
    data.add_update_range(0, 1);
    // Initial allocation on a different renderer must leave the queued edit alone.
    late.compute(&compute).unwrap();
    assert_eq!(data.update_ranges().len(), 1);
    data.set_needs_update();
    assert_eq!(first.read_storage_buffer(&array).unwrap(), [4.0, 2.0, 9.0]);

    for (slot, value) in [(0, 5.0), (1, 6.0)] {
        data.array_mut()[slot] = value;
        data.add_update_range(slot, 1);
        data.set_needs_update();
        let _ = first.read_storage_buffer(&array).unwrap();
    }
    assert_eq!(first.read_storage_buffer(&array).unwrap(), [5.0, 6.0, 9.0]);
    // The late renderer missed a consumed batch, so the full CPU array replaces its tail.
    assert_eq!(late.read_storage_buffer(&array).unwrap(), [5.0, 6.0, 3.0]);
}
