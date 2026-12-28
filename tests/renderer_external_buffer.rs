//! Caller-owned external GPU vertex buffers (issue #3).
//!
//! Split into focused tests serialized through one lock so GPU access stays
//! single-threaded while each failure reports independently.

use std::cell::RefCell;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::sync::{LazyLock, Mutex, MutexGuard};

use three_rs::addons::buffer_geometry_utils::{
    compute_mikktspace_tangents, merge_attributes, merge_geometries, merge_vertices,
    to_creased_normals, to_triangles_draw_mode, DrawMode,
};
use three_rs::addons::lines::{LineSegments2, LineSegmentsGeometry};
use three_rs::addons::modifiers::TessellateModifier;
use three_rs::core::{
    ArrayKind, BoundingSphere, BufferAttribute, BufferGeometry, InterleavedBuffer, ObjectRef,
    StorageBufferAttribute,
};
use three_rs::math::{Box3, CoordinateSystem, Frustum, Matrix4, Ray, Sphere, Vector2, Vector3};
use three_rs::nodes::tsl::{attribute, float, object_radius, vec3_join};
use three_rs::nodes::Type;
use three_rs::objects::{BatchedMesh, Bone, InstancedMesh, Skeleton, SkinnedMesh};
use three_rs::{
    Color, DirectionalLight, Error, Line, Line2NodeMaterial, LineBasicNodeMaterial, Mesh,
    MeshBasicNodeMaterial, MeshLambertNodeMaterial, OrthographicCamera, Payload, Points,
    PointsNodeMaterial, Raycaster, Renderer, RendererParameters, Scene,
};

const W: u32 = 64;
const H: u32 = 64;

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];
const WHITE: [u8; 3] = [255, 255, 255];

static GPU_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

fn lock_gpu() -> MutexGuard<'static, ()> {
    GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn new_renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

fn new_device() -> wgpu::Device {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: three_rs::BACKENDS,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(three_rs::BACKENDS));
    let adapter = adapters
        .iter()
        .find(|a| a.get_info().device_type == wgpu::DeviceType::IntegratedGpu)
        .or_else(|| adapters.first())
        .expect("no wgpu adapter")
        .clone();
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("external buffer test device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .expect("no wgpu device")
    .0
}

fn pixel_camera() -> OrthographicCamera {
    OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, -1.0, 1.0)
}

fn rgb(pixels: &[u8], column: u32, row: u32) -> [u8; 3] {
    let at = ((row * W + column) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[track_caller]
fn assert_rgb(pixels: &[u8], column: u32, row: u32, expected: [u8; 3], what: &str) {
    assert_eq!(
        rgb(pixels, column, row),
        expected,
        "{what}: pixel ({column}, {row})"
    );
}

fn render_pixels(
    renderer: &mut Renderer,
    scene: &Scene,
    camera: &mut OrthographicCamera,
) -> Vec<u8> {
    renderer.render(scene, camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (W, H));
    pixels
}

fn vertex_color_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    material.vertex_colors = true;
    material
}

fn make_buffer(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("external test buffer"),
        size,
        usage,
        mapped_at_creation: false,
    })
}

fn make_filled_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let buffer = make_buffer(
        device,
        bytes.len() as u64,
        usage | wgpu::BufferUsages::COPY_DST,
    );
    queue.write_buffer(&buffer, 0, bytes);
    buffer
}

/// Caller-run compute pass that writes 6 vertices covering `[0, 32] x [0, 64]`
/// directly into `target` (`STORAGE | VERTEX`), with no CPU copy.
fn fill_left_half_quad_via_compute(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Buffer,
) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("external vertex generator"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
@group(0) @binding(0) var<storage, read_write> positions: array<f32>;

@compute @workgroup_size(1)
fn main() {
    var verts = array<f32, 18>(
        0.0,  0.0, 0.0,
        32.0, 0.0, 0.0,
        32.0, 64.0, 0.0,
        0.0,  0.0, 0.0,
        32.0, 64.0, 0.0,
        0.0,  64.0, 0.0
    );
    for (var i: u32 = 0u; i < 18u; i = i + 1u) {
        positions[i] = verts[i];
    }
}
"#
            .into(),
        ),
    });

    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("external vertex generator layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("external vertex generator pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("external vertex generator pipeline"),
        layout: Some(&pipeline_layout),
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("external vertex generator bind group"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: target.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("external vertex generator encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("external vertex generator pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    queue.submit(Some(encoder.finish()));
}

#[test]
fn plain_compute_written_and_normalized_u8_color() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    // Establish the steady output-pass baseline (first frame uploads the output quad).
    let mut empty_scene = Scene::new();
    empty_scene.set_background(Color::from_hex(0x000000));
    renderer.render(&empty_scene, &mut camera);
    renderer.render(&empty_scene, &mut camera);
    let baseline = renderer.info().build.buffers_written;
    assert_eq!(baseline, 0);

    // Oversized capacity buffer (128 > 72 bytes) written by caller's compute pass.
    let pos_gpu = make_buffer(
        &device,
        128,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX,
    );
    fill_left_half_quad_via_compute(&device, &queue, &pos_gpu);

    // Normalized Uint8 external color buffer (Unorm8x4, no widening).
    let red_u8: Vec<u8> = [255u8, 0, 0, 255].repeat(6);
    let color_gpu = make_filled_buffer(&device, &queue, &red_u8, wgpu::BufferUsages::VERTEX);

    let pos_attr = BufferAttribute::external(pos_gpu, ArrayKind::F32, 3, 6, false).unwrap();
    let color_attr = BufferAttribute::external(color_gpu, ArrayKind::U8, 4, 6, true).unwrap();
    assert!(pos_attr.is_external());
    assert_eq!(pos_attr.count(), 6);
    assert_eq!(pos_attr.kind(), ArrayKind::F32);

    let mut geom = BufferGeometry::new();
    geom.set_attribute("position", pos_attr);
    geom.set_attribute("color", color_attr);
    let geom = Rc::new(geom);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(renderer.info().build.buffers_written, baseline);
    assert_rgb(
        &pixels,
        16,
        32,
        RED,
        "compute-filled plain external left half",
    );
    assert_rgb(&pixels, 48, 32, BLACK, "right half uncovered");

    // set_needs_update and add_update_range do not upload on external buffers.
    geom.position().unwrap().add_update_range(0, 6);
    geom.position().unwrap().set_needs_update();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(renderer.info().build.buffers_written, baseline);
    assert_rgb(&pixels, 16, 32, RED, "after set_needs_update on external");
}

#[test]
fn plain_in_place_replacement_and_failed_replacement_atomicity() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    let left_quad: [f32; 18] = [
        0.0, 0.0, 0.0, 32.0, 0.0, 0.0, 32.0, 64.0, 0.0, //
        0.0, 0.0, 0.0, 32.0, 64.0, 0.0, 0.0, 64.0, 0.0,
    ];
    let pos_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&left_quad),
        wgpu::BufferUsages::VERTEX,
    );
    let red_gpu = make_filled_buffer(
        &device,
        &queue,
        &[255u8, 0, 0, 255].repeat(6),
        wgpu::BufferUsages::VERTEX,
    );

    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::external(pos_gpu, ArrayKind::F32, 3, 6, false).unwrap(),
    );
    geom.set_attribute(
        "color",
        BufferAttribute::external(red_gpu, ArrayKind::U8, 4, 6, true).unwrap(),
    );
    let geom = Rc::new(geom);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 16, 32, RED, "initial left half");

    // Failed replacement leaves previous buffer and count intact.
    let tiny = make_buffer(&device, 8, wgpu::BufferUsages::VERTEX);
    assert!(matches!(
        geom.position().unwrap().set_external_buffer(tiny, 3),
        Err(Error::ExternalBuffer { .. })
    ));
    assert_eq!(geom.position().unwrap().count(), 6);
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels,
        16,
        32,
        RED,
        "failed replacement keeps previous buffer",
    );

    // Valid replacement updates buffer and vertex_count immediately.
    let right_tri: [f32; 9] = [32.0, 0.0, 0.0, 64.0, 0.0, 0.0, 64.0, 64.0, 0.0];
    let right_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&right_tri),
        wgpu::BufferUsages::VERTEX,
    );
    let green_gpu = make_filled_buffer(
        &device,
        &queue,
        &[0u8, 255, 0, 255].repeat(3),
        wgpu::BufferUsages::VERTEX,
    );
    geom.position()
        .unwrap()
        .set_external_buffer(right_gpu, 3)
        .unwrap();
    geom.get_attribute("color")
        .unwrap()
        .set_external_buffer(green_gpu, 3)
        .unwrap();
    assert_eq!(geom.position().unwrap().count(), 3);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 16, 32, BLACK, "old left half cleared");
    assert_rgb(&pixels, 56, 48, GREEN, "new right triangle");
}

#[test]
fn interleaved_external_and_replacement_via_buffer_and_view() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    let interleaved_v1: [f32; 18] = [
        0.0, 0.0, 0.0, 0.0, 0.0, 1.0, //
        64.0, 0.0, 0.0, 0.0, 0.0, 1.0, //
        0.0, 64.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let ib_gpu1 = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&interleaved_v1),
        wgpu::BufferUsages::VERTEX,
    );
    let ib = Rc::new(InterleavedBuffer::external(ib_gpu1, ArrayKind::F32, 6, 3).unwrap());
    assert!(ib.is_external());
    assert_eq!(ib.kind(), ArrayKind::F32);
    assert_eq!(ib.stride(), 6);
    assert_eq!(ib.count(), 3);

    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::interleaved(ib.clone(), 3, 0, false),
    );
    geom.set_attribute(
        "color",
        BufferAttribute::interleaved(ib.clone(), 3, 3, false),
    );
    let geom = Rc::new(geom);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 8, 56, BLUE, "interleaved external triangle");
    assert_rgb(&pixels, 56, 8, BLACK, "top-right uncovered");

    // Replace via the shared InterleavedBuffer (count 3 -> 6).
    let interleaved_v2: [f32; 36] = [
        0.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
        64.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
        64.0, 64.0, 0.0, 1.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
        64.0, 64.0, 0.0, 1.0, 1.0, 0.0, //
        0.0, 64.0, 0.0, 1.0, 1.0, 0.0,
    ];
    let ib_gpu2 = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&interleaved_v2),
        wgpu::BufferUsages::VERTEX,
    );
    ib.set_external_buffer(ib_gpu2, 6).unwrap();
    assert_eq!(geom.position().unwrap().count(), 6);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 8, 56, YELLOW, "replaced full quad (bottom-left)");
    assert_rgb(&pixels, 56, 8, YELLOW, "replaced full quad (top-right)");

    // Replace via an interleaved BufferAttribute view (delegates to shared buffer).
    let ib_gpu3 = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&interleaved_v1),
        wgpu::BufferUsages::VERTEX,
    );
    geom.position()
        .unwrap()
        .set_external_buffer(ib_gpu3, 3)
        .unwrap();
    assert_eq!(ib.count(), 3);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 8, 56, BLUE, "replaced via view");
    assert_rgb(&pixels, 56, 8, BLACK, "top-right uncovered again");
}

#[test]
fn instanced_external_attribute_and_instanced_interleaved_draw() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    // Plain external_instanced attribute.
    let offsets: [f32; 6] = [0.0, 0.0, 0.0, 32.0, 0.0, 0.0];
    let inst_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&offsets),
        wgpu::BufferUsages::VERTEX,
    );
    let inst_attr =
        BufferAttribute::external_instanced(inst_gpu, ArrayKind::F32, 3, 2, false).unwrap();
    assert!(inst_attr.is_instanced());

    // Instanced interleaved buffer carrying per-instance RGB color alongside an
    // unused padding float (stride 4 f32s = 16 bytes, 2 instances: red & blue).
    let inst_colors: [f32; 8] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let inst_ib_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&inst_colors),
        wgpu::BufferUsages::VERTEX,
    );
    let inst_ib = Rc::new(
        InterleavedBuffer::external_instanced(inst_ib_gpu, ArrayKind::F32, 4, 2, 1).unwrap(),
    );
    assert!(inst_ib.is_instanced());
    assert!(inst_ib.is_external());

    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 0.0, 16.0, 0.0, 0.0, 16.0, 64.0, 0.0, //
                0.0, 0.0, 0.0, 16.0, 64.0, 0.0, 0.0, 64.0, 0.0,
            ],
            3,
        ),
    );
    geom.set_attribute("instanceOffset", inst_attr);
    geom.set_attribute("color", BufferAttribute::interleaved(inst_ib, 3, 0, false));
    geom.instance_count = Some(2);

    let mut mat = vertex_color_material();
    mat.position_node =
        Some(attribute("position", Type::Vec3).add(attribute("instanceOffset", Type::Vec3)));

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(Rc::new(geom), mat));

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels,
        8,
        32,
        RED,
        "instance 0 from external instanced + interleaved color",
    );
    assert_rgb(&pixels, 24, 32, BLACK, "gap between instances");
    assert_rgb(
        &pixels,
        40,
        32,
        BLUE,
        "instance 1 from external instanced + interleaved color",
    );
}

#[test]
fn indexed_and_wireframe_draw_with_external_positions() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    let quad_verts: [f32; 12] = [
        4.0, 4.0, 0.0, //
        60.0, 4.0, 0.0, //
        60.0, 60.0, 0.0, //
        4.0, 60.0, 0.0,
    ];
    let pos_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&quad_verts),
        wgpu::BufferUsages::VERTEX,
    );

    // Indexed draw with external positions.
    let mut indexed_geom = BufferGeometry::new();
    indexed_geom.set_attribute(
        "position",
        BufferAttribute::external(pos_gpu.clone(), ArrayKind::F32, 3, 4, false).unwrap(),
    );
    indexed_geom.set_index(&[0, 1, 2, 0, 2, 3]);

    let mut solid_mat = MeshBasicNodeMaterial::new();
    solid_mat.color = Color::from_hex(0x00ff00);
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(Rc::new(indexed_geom.clone()), solid_mat));

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 32, 32, GREEN, "indexed external quad interior");
    assert_rgb(&pixels, 1, 1, BLACK, "indexed external quad exterior");

    // Wireframe draw over the same external-position geometry (diagonal + border lit, off-edge interior dark).
    let mut wire_mat = MeshBasicNodeMaterial::new();
    wire_mat.color = Color::from_hex(0xffffff);
    wire_mat.wireframe = true;
    let mut wire_scene = Scene::new();
    wire_scene.set_background(Color::from_hex(0x000000));
    wire_scene.add(&Mesh::new(Rc::new(indexed_geom), wire_mat));

    let pixels = render_pixels(&mut renderer, &wire_scene, &mut camera);
    // The indexed diagonal connects (4, 4) to (60, 60), passing through the
    // center of the 64x64 frame, while (16, 16) is well inside the upper-left
    // triangle away from all edges.
    let px = pixels.as_slice();
    let center_lit = (30..=34)
        .flat_map(|r| (30..=34).map(move |c| rgb(px, c, r)))
        .any(|p| p == WHITE);
    assert!(
        center_lit,
        "wireframe diagonal across external quad must draw"
    );
    assert_rgb(&pixels, 16, 16, BLACK, "wireframe interior away from edges");
}

#[test]
fn shadow_caster_with_external_positions() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    renderer.shadow_map_enabled = true;
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = OrthographicCamera::new(-10.0, 10.0, 10.0, -10.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 20.0);
    camera.look_at(&Vector3::ZERO);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 2.0);
    {
        let mut node = light.borrow_mut();
        node.position.set(0.0, 0.0, 15.0);
        node.cast_shadow = true;
        let shadow = node.payload.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size = Vector2::new(256.0, 256.0);
        let three_rs::ShadowCamera::Orthographic(cam) = &mut shadow.camera else {
            unreachable!();
        };
        cam.left = -10.0;
        cam.right = 10.0;
        cam.top = 10.0;
        cam.bottom = -10.0;
        cam.near = 1.0;
        cam.far = 30.0;
        cam.update_projection_matrix();
    }
    scene.add(&light);

    // Receiver plane at z = 0 spanning [-10, 10] x [-10, 10].
    let mut recv_geom = BufferGeometry::new();
    recv_geom.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                -10.0, -10.0, 0.0, 10.0, -10.0, 0.0, 10.0, 10.0, 0.0, //
                -10.0, -10.0, 0.0, 10.0, 10.0, 0.0, -10.0, 10.0, 0.0,
            ],
            3,
        ),
    );
    recv_geom.set_attribute("normal", BufferAttribute::new([0.0, 0.0, 1.0].repeat(6), 3));
    let recv_mat = MeshLambertNodeMaterial::lambert(Color::from_hex(0xffffff));
    let receiver = Mesh::new(Rc::new(recv_geom), recv_mat);
    receiver.borrow_mut().receive_shadow = true;
    scene.add(&receiver);

    // Shadow-casting external quad at z = 5 covering left half [-10, 0] x [-10, 10].
    let caster_verts: [f32; 18] = [
        -10.0, -10.0, 5.0, 0.0, -10.0, 5.0, 0.0, 10.0, 5.0, //
        -10.0, -10.0, 5.0, 0.0, 10.0, 5.0, -10.0, 10.0, 5.0,
    ];
    let caster_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&caster_verts),
        wgpu::BufferUsages::VERTEX,
    );
    let mut caster_geom = BufferGeometry::new();
    caster_geom.set_attribute(
        "position",
        BufferAttribute::external(caster_gpu, ArrayKind::F32, 3, 6, false).unwrap(),
    );
    // Invisible to camera via color_write = false so we directly read the
    // shadow cast onto the receiver behind it. Double-sided so the planar quad
    // is not back-face culled in the shadow pass.
    let mut caster_mat = MeshBasicNodeMaterial::new();
    caster_mat.side = three_rs::materials::Side::Double;
    caster_mat.color_write = false;
    caster_mat.depth_write = false;
    let caster = Mesh::new(Rc::new(caster_geom), caster_mat);
    caster.borrow_mut().cast_shadow = true;
    scene.add(&caster);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    let shadowed = rgb(&pixels, 16, 32);
    let lit = rgb(&pixels, 48, 32);
    assert!(
        lit[0] > 180 && shadowed[0] < 30,
        "external caster must cast shadow onto receiver: shadowed={shadowed:?}, lit={lit:?}"
    );
}

#[test]
fn cpu_morph_target_on_external_base_position() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    // External base quad on the left half [0, 32] x [0, 64].
    let base: [f32; 18] = [
        0.0, 0.0, 0.0, 32.0, 0.0, 0.0, 32.0, 64.0, 0.0, //
        0.0, 0.0, 0.0, 32.0, 64.0, 0.0, 0.0, 64.0, 0.0,
    ];
    let base_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&base),
        wgpu::BufferUsages::VERTEX,
    );
    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::external(base_gpu, ArrayKind::F32, 3, 6, false).unwrap(),
    );
    // Relative CPU morph target shifting every vertex +32 in X (to right half).
    geom.morph_targets_relative = true;
    geom.set_morph_attribute(
        "position",
        vec![BufferAttribute::new([32.0, 0.0, 0.0].repeat(6), 3)],
    );

    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0x00ff00);
    let mesh = Mesh::new(Rc::new(geom), mat);
    mesh.borrow_mut()
        .payload
        .mesh_mut()
        .unwrap()
        .morph_target_influences = vec![1.0];

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&mesh);

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels,
        16,
        32,
        BLACK,
        "base left half moved away by CPU morph",
    );
    assert_rgb(
        &pixels,
        48,
        32,
        GREEN,
        "external base shifted to right half by CPU morph",
    );
}

#[test]
#[should_panic(expected = "morph targets")]
fn external_morph_target_panics_naming_morph_targets() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let mut camera = pixel_camera();

    // CPU position + external position morph target must not be silently
    // culled; render() must panic naming morph targets.
    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
    );
    let ext_morph = make_buffer(&device, 36, wgpu::BufferUsages::VERTEX);
    geom.set_morph_attribute(
        "position",
        vec![BufferAttribute::external(ext_morph, ArrayKind::F32, 3, 3, false).unwrap()],
    );

    let scene = Scene::new();
    let mesh = Mesh::new(Rc::new(geom), MeshBasicNodeMaterial::new());
    scene.add(&mesh);
    renderer.render(&scene, &mut camera);
}

#[test]
fn culling_with_and_without_explicit_bounding_sphere() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    let tri: [f32; 9] = [0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0];
    let gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&tri),
        wgpu::BufferUsages::VERTEX,
    );
    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::external(gpu, ArrayKind::F32, 3, 3, false).unwrap(),
    );
    assert_eq!(geom.compute_bounding_box(), None);
    assert_eq!(geom.compute_bounding_sphere(), None);

    // Default frustum_culled = true with bounding_sphere = None draws conservatively.
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0xff0000);
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let mesh = Mesh::new(Rc::new(geom.clone()), mat.clone());
    assert!(mesh.borrow().frustum_culled);
    scene.add(&mesh);
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels,
        8,
        56,
        RED,
        "external geometry without bounds draws",
    );

    // Explicit off-screen bounding_sphere culls the mesh.
    geom.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(500.0, 500.0, 0.0),
        radius: 1.0,
    });
    assert_eq!(geom.compute_bounding_sphere(), geom.bounding_sphere);
    assert_eq!(geom.compute_bounding_box(), None);

    let mut culled_scene = Scene::new();
    culled_scene.set_background(Color::from_hex(0x000000));
    culled_scene.add(&Mesh::new(Rc::new(geom), mat));
    let pixels = render_pixels(&mut renderer, &culled_scene, &mut camera);
    assert_rgb(
        &pixels,
        8,
        56,
        BLACK,
        "off-screen bounding_sphere culls external mesh",
    );
}

#[test]
fn raycasting_and_box3_expand_by_object_cpu_queries() {
    let _guard = lock_gpu();
    let device = new_device();
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(16.0, 16.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };

    // External position + explicit enclosing bounding_sphere -> 0 hits on Mesh, Line, Points.
    let pos_gpu = make_buffer(&device, 36, wgpu::BufferUsages::VERTEX);
    let mut ext_geom = BufferGeometry::new();
    ext_geom.set_attribute(
        "position",
        BufferAttribute::external(pos_gpu, ArrayKind::F32, 3, 3, false).unwrap(),
    );
    ext_geom.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(16.0, 16.0, 0.0),
        radius: 64.0,
    });
    let ext_geom = Rc::new(ext_geom);

    let ext_mesh = Mesh::new(ext_geom.clone(), MeshBasicNodeMaterial::new());
    ext_mesh.update_matrix_world(true);
    assert!(raycaster.intersect_object(&ext_mesh, false).is_empty());

    let ext_line = Line::new(ext_geom.clone(), LineBasicNodeMaterial::new());
    ext_line.update_matrix_world(true);
    assert!(raycaster.intersect_object(&ext_line, false).is_empty());

    let ext_points = Points::new(ext_geom, PointsNodeMaterial::new());
    ext_points.update_matrix_world(true);
    assert!(raycaster.intersect_object(&ext_points, false).is_empty());

    // Hybrid: CPU position + external uv & normal -> hits triangle, uv/normal are None.
    let mut hybrid_geom = BufferGeometry::new();
    hybrid_geom.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
    );
    hybrid_geom.set_attribute(
        "uv",
        BufferAttribute::external(
            make_buffer(&device, 24, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            2,
            3,
            false,
        )
        .unwrap(),
    );
    hybrid_geom.set_attribute(
        "normal",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );
    let hybrid_mesh = Mesh::new(Rc::new(hybrid_geom), MeshBasicNodeMaterial::new());
    hybrid_mesh.update_matrix_world(true);
    let hits = raycaster.intersect_object(&hybrid_mesh, false);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].uv, None);
    assert_eq!(hits[0].normal, None);
}

#[test]
fn box3_expand_by_object_precise_with_external_position() {
    let _guard = lock_gpu();
    let device = new_device();
    let mut ext_geom = BufferGeometry::new();
    ext_geom.set_attribute(
        "position",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );
    let ext_mesh = Mesh::new(Rc::new(ext_geom), MeshBasicNodeMaterial::new());
    ext_mesh.update_matrix_world(true);

    let mut box3 = Box3::default();
    box3.expand_by_object(&ext_mesh, true);
    assert!(box3.is_empty());
}

#[test]
fn skinned_mesh_external_skin_attributes_bounds_and_raycast() {
    let _guard = lock_gpu();
    let device = new_device();
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(16.0, 16.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };

    // SkinnedMesh with external skinIndex or skinWeight leaves skinned bounds
    // unset and returns 0 raycast hits (never bind-pose hits).
    for external_name in ["skinIndex", "skinWeight"] {
        let mut skin_geom = BufferGeometry::new();
        skin_geom.set_attribute(
            "position",
            BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
        );
        let skin_index = if external_name == "skinIndex" {
            BufferAttribute::external(
                make_buffer(&device, 48, wgpu::BufferUsages::VERTEX),
                ArrayKind::U32,
                4,
                3,
                false,
            )
            .unwrap()
        } else {
            BufferAttribute::uint32(vec![0; 12], 4, false)
        };
        let skin_weight = if external_name == "skinWeight" {
            BufferAttribute::external(
                make_buffer(&device, 48, wgpu::BufferUsages::VERTEX),
                ArrayKind::F32,
                4,
                3,
                false,
            )
            .unwrap()
        } else {
            BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(3), 4)
        };
        skin_geom.set_attribute("skinIndex", skin_index);
        skin_geom.set_attribute("skinWeight", skin_weight);

        let bone = Bone::new();
        bone.borrow_mut().position.set(1000.0, 0.0, 0.0);
        bone.update_matrix_world(true);
        let skeleton = Rc::new(RefCell::new(Skeleton::new(
            vec![bone],
            Some(vec![Matrix4::identity()]),
        )));
        let skinned = SkinnedMesh::new(Rc::new(skin_geom), MeshBasicNodeMaterial::new());
        SkinnedMesh::bind(&skinned, skeleton, None);
        skinned.update_matrix_world(true);
        {
            let mut node = skinned.borrow_mut();
            let sm = node.payload.skinned_mesh_mut().unwrap();
            sm.compute_bounding_box();
            sm.compute_bounding_sphere();
            assert!(sm.bounding_box.is_none());
            assert!(sm.bounding_sphere.is_none());
        }
        assert!(
            raycaster.intersect_object(&skinned, false).is_empty(),
            "SkinnedMesh with external {external_name} must return 0 hits"
        );
    }
}

#[test]
fn line_segments2_raycast_with_external_instance_start() {
    let _guard = lock_gpu();
    let device = new_device();
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(16.0, 16.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };

    // LineSegments2 raycast with external instanceStart returns 0 hits without panicking.
    let mut ls_geom = LineSegmentsGeometry::new();
    ls_geom.set_positions([0.0, 0.0, 0.0, 64.0, 64.0, 0.0]);
    let mut line2_mat = Line2NodeMaterial::new();
    line2_mat.color = Color::from_hex(0xffffff);
    line2_mat.linewidth = 4.0;
    line2_mat.world_units = true;
    let line2 = LineSegments2::new(&ls_geom, line2_mat);
    {
        let mut node = line2.borrow_mut();
        let mesh = node.payload.mesh_mut().unwrap();
        let ext_ib = Rc::new(
            InterleavedBuffer::external_instanced(
                make_buffer(&device, 24, wgpu::BufferUsages::VERTEX),
                ArrayKind::F32,
                6,
                1,
                1,
            )
            .unwrap(),
        );
        let geom = Rc::make_mut(&mut mesh.geometry);
        geom.set_attribute(
            "instanceStart",
            BufferAttribute::interleaved(ext_ib.clone(), 3, 0, false),
        );
        geom.set_attribute(
            "instanceEnd",
            BufferAttribute::interleaved(ext_ib, 3, 3, false),
        );
    }
    line2.update_matrix_world(true);
    assert!(raycaster.intersect_object(&line2, false).is_empty());
}

#[test]
fn merge_geometries_attributes_and_vertices_reject_external() {
    let _guard = lock_gpu();
    let device = new_device();
    let ext = || {
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap()
    };

    // merge_attributes rejects external attributes.
    let ext_a = ext();
    let ext_b = ext();
    assert!(matches!(
        merge_attributes(&[&ext_a, &ext_b]),
        Err(Error::MergeGeometry { .. })
    ));

    // merge_geometries rejects external vertex attribute.
    let mut g1 = BufferGeometry::new();
    g1.set_attribute("position", ext());
    let mut g2 = BufferGeometry::new();
    g2.set_attribute("position", ext());
    assert!(matches!(
        merge_geometries(&[&g1, &g2], false),
        Err(Error::MergeGeometry { .. })
    ));

    // merge_geometries rejects external index.
    let mut g_idx = BufferGeometry::new();
    g_idx.set_attribute("position", BufferAttribute::new(vec![0.0; 9], 3));
    g_idx.set_index_attribute(
        BufferAttribute::external(
            make_buffer(&device, 12, wgpu::BufferUsages::VERTEX),
            ArrayKind::U32,
            1,
            3,
            false,
        )
        .unwrap(),
    );
    assert!(matches!(
        merge_geometries(&[&g_idx], false),
        Err(Error::MergeGeometry { .. })
    ));

    // merge_geometries rejects external morph attribute.
    let mut g_morph = BufferGeometry::new();
    g_morph.set_attribute("position", BufferAttribute::new(vec![0.0; 9], 3));
    g_morph.set_morph_attribute("position", vec![ext()]);
    assert!(matches!(
        merge_geometries(&[&g_morph], false),
        Err(Error::MergeGeometry { .. })
    ));

    to_triangles_draw_mode(&mut g_idx, DrawMode::TriangleStrip);
    assert!(g_idx.index.as_ref().unwrap().is_external());
    g1.set_index(&[0, 1, 2]);
    g_morph.set_index(&[0, 1, 2]);
    for geometry in [&mut g1, &mut g_idx, &mut g_morph] {
        assert!(matches!(
            compute_mikktspace_tangents(geometry, true),
            Err(Error::InvalidGeometry { .. })
        ));
        assert!(matches!(
            to_creased_normals(geometry, 1.0),
            Err(Error::InvalidGeometry { .. })
        ));
        assert!(matches!(
            TessellateModifier::default().modify(geometry),
            Err(Error::InvalidGeometry { .. })
        ));
    }

    // merge_vertices rejects external attribute, index, and morph attribute.
    assert!(matches!(
        merge_vertices(&g1, 1e-4),
        Err(Error::MergeGeometry { .. })
    ));
    assert!(matches!(
        merge_vertices(&g_idx, 1e-4),
        Err(Error::MergeGeometry { .. })
    ));
    assert!(matches!(
        merge_vertices(&g_morph, 1e-4),
        Err(Error::MergeGeometry { .. })
    ));
}

#[test]
fn cpu_mutators_panic_on_external_while_set_from_points_replaces() {
    let _guard = lock_gpu();
    let device = new_device();
    let ext_geom = || {
        let mut g = BufferGeometry::new();
        g.set_attribute(
            "position",
            BufferAttribute::external(
                make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
                ArrayKind::F32,
                3,
                3,
                false,
            )
            .unwrap(),
        );
        g.set_attribute(
            "normal",
            BufferAttribute::external(
                make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
                ArrayKind::F32,
                3,
                3,
                false,
            )
            .unwrap(),
        );
        g
    };

    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut g = ext_geom();
        g.translate(1.0, 0.0, 0.0);
    }))
    .is_err());

    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut g = ext_geom();
        g.compute_vertex_normals();
    }))
    .is_err());

    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut g = ext_geom();
        g.normalize_normals();
    }))
    .is_err());

    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        let line = Line::new(Rc::new(ext_geom()), LineBasicNodeMaterial::new());
        Line::compute_line_distances(&line);
    }))
    .is_err());

    // set_from_points replaces an external position with a CPU attribute.
    let mut g = ext_geom();
    g.set_from_points(&[Vector3::new(1.0, 2.0, 3.0)]);
    assert!(!g.position().unwrap().is_external());
    assert_eq!(
        g.position().unwrap().get_vector3(0),
        Vector3::new(1.0, 2.0, 3.0)
    );
}

#[test]
fn validation_errors_and_clone_semantics() {
    let _guard = lock_gpu();
    let device = new_device();

    // Missing VERTEX usage.
    let no_vertex = make_buffer(&device, 64, wgpu::BufferUsages::STORAGE);
    assert!(matches!(
        BufferAttribute::external(no_vertex.clone(), ArrayKind::F32, 3, 1, false),
        Err(Error::ExternalBuffer { .. })
    ));
    assert!(matches!(
        InterleavedBuffer::external(no_vertex, ArrayKind::F32, 4, 1),
        Err(Error::ExternalBuffer { .. })
    ));

    // Zero-size buffer rejected.
    let zero_buf = make_buffer(&device, 0, wgpu::BufferUsages::VERTEX);
    assert!(matches!(
        BufferAttribute::external(zero_buf.clone(), ArrayKind::F32, 3, 0, false),
        Err(Error::ExternalBuffer { .. })
    ));
    assert!(matches!(
        InterleavedBuffer::external(zero_buf, ArrayKind::F32, 4, 0),
        Err(Error::ExternalBuffer { .. })
    ));

    // Too small — including padded last item (U8 x 3 needs 4 bytes/vertex -> 12 for 3).
    let small_u8 = make_buffer(&device, 11, wgpu::BufferUsages::VERTEX);
    assert!(matches!(
        BufferAttribute::external(small_u8, ArrayKind::U8, 3, 3, true),
        Err(Error::ExternalBuffer { .. })
    ));
    let small_ib = make_buffer(&device, 20, wgpu::BufferUsages::VERTEX);
    assert!(matches!(
        InterleavedBuffer::external(small_ib, ArrayKind::F32, 6, 1),
        Err(Error::ExternalBuffer { .. })
    ));

    // Invalid format / stride / stride > 2048 / overflow.
    let valid_buf = make_buffer(&device, 64, wgpu::BufferUsages::VERTEX);
    assert!(BufferAttribute::external(valid_buf.clone(), ArrayKind::F32, 1, 1, true).is_ok());
    for (kind, item_size, count, norm) in [
        (ArrayKind::F32, 0, 1, false),
        (ArrayKind::F32, 5, 1, false),
        (ArrayKind::U8Clamped, 4, 1, true),
        (ArrayKind::F16, 1, 1, false),
        (ArrayKind::F32, 3, 1, true),
        (ArrayKind::U32, 1, 1, true),
        (ArrayKind::I32, 1, 1, true),
        (ArrayKind::F32, 3, usize::MAX, false),
    ] {
        assert!(matches!(
            BufferAttribute::external(valid_buf.clone(), kind, item_size, count, norm),
            Err(Error::ExternalBuffer { .. })
        ));
    }
    let big_buf = make_buffer(&device, 4096, wgpu::BufferUsages::VERTEX);
    for (kind, stride) in [
        (ArrayKind::F32, 0),
        (ArrayKind::U8, 3),
        (ArrayKind::U8Clamped, 4),
        (ArrayKind::F32, 513), // 2052 > 2048
    ] {
        assert!(matches!(
            InterleavedBuffer::external(big_buf.clone(), kind, stride, 1),
            Err(Error::ExternalBuffer { .. })
        ));
    }
    // Stride exactly 2048 bytes (512 f32s) is allowed.
    assert!(InterleavedBuffer::external(big_buf, ArrayKind::F32, 512, 1).is_ok());

    // set_external_buffer on non-external buffers returns Err(ExternalBuffer).
    let cpu_attr = BufferAttribute::new(vec![0.0; 9], 3);
    assert!(matches!(
        cpu_attr.set_external_buffer(valid_buf.clone(), 3),
        Err(Error::ExternalBuffer { .. })
    ));
    let cpu_ib = Rc::new(InterleavedBuffer::new(vec![0.0f32; 12], 6));
    assert!(matches!(
        cpu_ib.set_external_buffer(valid_buf.clone(), 2),
        Err(Error::ExternalBuffer { .. })
    ));
    let cpu_view = BufferAttribute::interleaved(cpu_ib, 3, 0, false);
    assert!(matches!(
        cpu_view.set_external_buffer(valid_buf.clone(), 2),
        Err(Error::ExternalBuffer { .. })
    ));
    let storage_attr: BufferAttribute =
        StorageBufferAttribute::new(3usize, 3, ArrayKind::F32).into();
    assert!(matches!(
        storage_attr.set_external_buffer(valid_buf.clone(), 3),
        Err(Error::ExternalBuffer { .. })
    ));

    // Clone semantics: cloned plain external BufferAttribute does NOT share later
    // replacements; cloned interleaved view DOES share its Rc<InterleavedBuffer>;
    // cloning a whole BufferGeometry (including via Rc::make_mut) does NOT share
    // later replacements for either plain or interleaved external attributes.
    let plain_a =
        BufferAttribute::external(valid_buf.clone(), ArrayKind::F32, 3, 2, false).unwrap();
    let plain_b = plain_a.clone();
    plain_a.set_external_buffer(valid_buf.clone(), 4).unwrap();
    assert_eq!(plain_a.count(), 4);
    assert_eq!(plain_b.count(), 2);

    let ext_ib =
        Rc::new(InterleavedBuffer::external(valid_buf.clone(), ArrayKind::F32, 4, 2).unwrap());
    let view_a = BufferAttribute::interleaved(ext_ib.clone(), 3, 0, false);
    let view_b = view_a.clone();
    view_a.set_external_buffer(valid_buf.clone(), 3).unwrap();
    assert_eq!(view_a.count(), 3);
    assert_eq!(view_b.count(), 3);

    let mut geom_orig = BufferGeometry::new();
    geom_orig.set_attribute("position", plain_a);
    geom_orig.set_attribute("uv", view_a);
    let geom_rc = Rc::new(geom_orig);
    let mut geom_rc2 = geom_rc.clone();
    let geom_cloned = Rc::make_mut(&mut geom_rc2);
    geom_rc
        .position()
        .unwrap()
        .set_external_buffer(valid_buf.clone(), 1)
        .unwrap();
    geom_rc
        .uv()
        .unwrap()
        .set_external_buffer(valid_buf, 1)
        .unwrap();
    assert_eq!(geom_rc.position().unwrap().count(), 1);
    assert_eq!(geom_cloned.position().unwrap().count(), 4);
    assert_eq!(geom_rc.uv().unwrap().count(), 1);
    assert_eq!(geom_cloned.uv().unwrap().count(), 3);
}

#[test]
fn add_update_range_is_ignored_on_external_buffers() {
    let _guard = lock_gpu();
    let device = new_device();
    let valid_buf = make_buffer(&device, 64, wgpu::BufferUsages::VERTEX);

    let plain = BufferAttribute::external(valid_buf.clone(), ArrayKind::F32, 3, 2, false).unwrap();
    plain.add_update_range(0, 3);
    assert!(plain.update_ranges().is_empty());

    let ext_ib = Rc::new(InterleavedBuffer::external(valid_buf, ArrayKind::F32, 4, 2).unwrap());
    ext_ib.add_update_range(0, 4);
    assert!(ext_ib.update_ranges().is_empty());

    let view = BufferAttribute::interleaved(ext_ib, 3, 0, false);
    view.add_update_range(0, 3);
    assert!(view.update_ranges().is_empty());
}

#[test]
fn frustum_intersects_object_with_external_shape() {
    let _guard = lock_gpu();
    let device = new_device();
    let mut camera = pixel_camera();
    camera.update_projection_matrix();
    camera.node.update_matrix_world(true);
    let mut proj_screen = Matrix4::identity();
    proj_screen.multiply_matrices(&camera.projection_matrix, &camera.matrix_world_inverse);
    let mut frustum = Frustum::default();
    frustum.set_from_projection_matrix(&proj_screen, CoordinateSystem::WebGpu, false);

    // External position with no explicit bounding_sphere is treated as visible.
    let mut ext_geom = BufferGeometry::new();
    ext_geom.set_attribute(
        "position",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );
    let mesh = Mesh::new(Rc::new(ext_geom.clone()), MeshBasicNodeMaterial::new());
    mesh.borrow_mut().position.set(500.0, 500.0, 0.0);
    mesh.update_matrix_world(true);
    assert!(frustum.intersects_object(&mesh));

    // Explicit off-screen bounding_sphere still culls.
    ext_geom.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(500.0, 500.0, 0.0),
        radius: 1.0,
    });
    let culled_mesh = Mesh::new(Rc::new(ext_geom), MeshBasicNodeMaterial::new());
    culled_mesh.update_matrix_world(true);
    assert!(!frustum.intersects_object(&culled_mesh));

    // Empty geometry with no position attribute stays outside (false).
    let empty_mesh = Mesh::new(Rc::new(BufferGeometry::new()), MeshBasicNodeMaterial::new());
    empty_mesh.update_matrix_world(true);
    assert!(!frustum.intersects_object(&empty_mesh));
}

#[test]
fn skinned_mesh_external_skin_not_culled_by_bind_pose() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    // Bind-pose quad sits outside the [0, 64] frustum at x in [-110, -90];
    // bone 0 translates it +132 in X into [22, 42] x [16, 48].
    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                -110.0, 16.0, 0.0, -90.0, 16.0, 0.0, -90.0, 48.0, 0.0, -110.0, 16.0, 0.0, -90.0,
                48.0, 0.0, -110.0, 48.0, 0.0,
            ],
            3,
        ),
    );
    geom.set_attribute("normal", BufferAttribute::new([0.0, 0.0, 1.0].repeat(6), 3));
    let skin_idx_gpu = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&[0u32; 24]),
        wgpu::BufferUsages::VERTEX,
    );
    geom.set_attribute(
        "skinIndex",
        BufferAttribute::external(skin_idx_gpu, ArrayKind::U32, 4, 6, false).unwrap(),
    );
    geom.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(6), 4),
    );
    assert_eq!(geom.compute_bounding_sphere(), None);

    let bone = Bone::new();
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0x00ff00);
    let skinned = SkinnedMesh::new(Rc::new(geom), mat);
    assert!(skinned.borrow().frustum_culled);
    skinned.add(&bone);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone.clone()], None)));
    SkinnedMesh::bind(&skinned, skeleton, None);
    bone.borrow_mut().position.set(132.0, 0.0, 0.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&skinned);
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels,
        32,
        32,
        GREEN,
        "skinned mesh with external skinIndex must not be culled by bind pose",
    );
}

#[test]
fn wide_line_external_instance_start_not_culled_by_base_quad() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    // Camera looks at x in [80, 144], y in [0, 64] so the base quad at [-1..1]
    // is completely outside the frustum.
    let mut camera = OrthographicCamera::new(80.0, 144.0, H as f64, 0.0, -1.0, 1.0);

    let ls_geom = LineSegmentsGeometry::new();
    let mut line2_mat = Line2NodeMaterial::line2(Color::from_hex(0xff0000));
    line2_mat.linewidth = 12.0;
    line2_mat.world_units = true;
    let line2 = LineSegments2::new(&ls_geom, line2_mat);
    assert!(line2.borrow().frustum_culled);
    {
        let mut node = line2.borrow_mut();
        let mesh = node.payload.mesh_mut().unwrap();
        let seg: [f32; 6] = [96.0, 32.0, 0.0, 128.0, 32.0, 0.0];
        let seg_gpu = make_filled_buffer(
            &device,
            &queue,
            bytemuck::cast_slice(&seg),
            wgpu::BufferUsages::VERTEX,
        );
        let ext_ib = Rc::new(
            InterleavedBuffer::external_instanced(seg_gpu, ArrayKind::F32, 6, 1, 1).unwrap(),
        );
        let geom = Rc::make_mut(&mut mesh.geometry);
        geom.bounding_sphere = None;
        geom.set_attribute(
            "instanceStart",
            BufferAttribute::interleaved(ext_ib.clone(), 3, 0, false),
        );
        geom.set_attribute(
            "instanceEnd",
            BufferAttribute::interleaved(ext_ib, 3, 3, false),
        );
        geom.instance_count = Some(1);
        assert_eq!(geom.compute_bounding_sphere(), None);
    }

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&line2);
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels,
        32,
        32,
        RED,
        "wide line with external instanceStart must not be culled by base quad",
    );
}

#[test]
fn center_panics_on_external_position() {
    let _guard = lock_gpu();
    let device = new_device();
    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );
    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        geom.center();
    }))
    .is_err());
}

#[test]
fn raycasts_return_no_hits_for_external_index_and_instance_end() {
    let _guard = lock_gpu();
    let device = new_device();
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(16.0, 16.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };

    // CPU position + explicit enclosing bounding_sphere + external index -> 0 hits
    // without panicking across Mesh, SkinnedMesh, InstancedMesh, Line, Points.
    let mut idx_geom = BufferGeometry::new();
    idx_geom.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
    );
    idx_geom.set_index_attribute(
        BufferAttribute::external(
            make_buffer(&device, 12, wgpu::BufferUsages::VERTEX),
            ArrayKind::U32,
            1,
            3,
            false,
        )
        .unwrap(),
    );
    idx_geom.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(16.0, 16.0, 0.0),
        radius: 64.0,
    });
    let idx_geom = Rc::new(idx_geom);

    let mesh = Mesh::new(idx_geom.clone(), MeshBasicNodeMaterial::new());
    mesh.update_matrix_world(true);
    assert!(raycaster.intersect_object(&mesh, false).is_empty());

    let instanced = InstancedMesh::new(idx_geom.clone(), MeshBasicNodeMaterial::new(), 1);
    instanced.update_matrix_world(true);
    assert!(raycaster.intersect_object(&instanced, false).is_empty());

    let skinned = SkinnedMesh::new(idx_geom.clone(), MeshBasicNodeMaterial::new());
    {
        let mut node = skinned.borrow_mut();
        node.payload.skinned_mesh_mut().unwrap().bounding_sphere =
            Some(Sphere::new(Vector3::new(16.0, 16.0, 0.0), 64.0));
    }
    skinned.update_matrix_world(true);
    assert!(raycaster.intersect_object(&skinned, false).is_empty());

    let mut line_rc = raycaster.clone();
    line_rc.params.line.threshold = 32.0;
    let line = Line::new(idx_geom.clone(), LineBasicNodeMaterial::new());
    line.update_matrix_world(true);
    assert!(line_rc.intersect_object(&line, false).is_empty());

    let mut pts_rc = raycaster.clone();
    pts_rc.params.points.threshold = 32.0;
    let points = Points::new(idx_geom, PointsNodeMaterial::new());
    points.update_matrix_world(true);
    assert!(pts_rc.intersect_object(&points, false).is_empty());

    // LineSegments2 with CPU instanceStart and ONLY instanceEnd external -> 0 hits.
    let mut ls_geom = LineSegmentsGeometry::new();
    ls_geom.set_positions([0.0, 0.0, 0.0, 64.0, 64.0, 0.0]);
    let mut line2_mat = Line2NodeMaterial::new();
    line2_mat.linewidth = 8.0;
    line2_mat.world_units = true;
    let line2 = LineSegments2::new(&ls_geom, line2_mat);
    {
        let mut node = line2.borrow_mut();
        let mesh = node.payload.mesh_mut().unwrap();
        let geom = Rc::make_mut(&mut mesh.geometry);
        geom.set_attribute(
            "instanceEnd",
            BufferAttribute::external_instanced(
                make_buffer(&device, 12, wgpu::BufferUsages::VERTEX),
                ArrayKind::F32,
                3,
                1,
                false,
            )
            .unwrap(),
        );
    }
    line2.update_matrix_world(true);
    assert!(raycaster.intersect_object(&line2, false).is_empty());
}

#[test]
fn batched_mesh_with_external_position_bounds_raycast_and_render() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    let mut quad = BufferGeometry::new();
    quad.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 0.0, 16.0, 0.0, 0.0, 16.0, 16.0, 0.0, 0.0, 16.0, 0.0,
            ],
            3,
        ),
    );
    quad.set_attribute("normal", BufferAttribute::new([0.0, 0.0, 1.0].repeat(4), 3));
    quad.set_index(&[0, 1, 2, 0, 2, 3]);
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0x0000ff);
    let batched_node = BatchedMesh::new(4, 4, 6, mat);
    {
        let mut node = batched_node.borrow_mut();
        let batched = node.payload.batched_mesh_mut().unwrap();
        let gid = batched.add_geometry(&quad);
        batched.add_instance(gid);

        // Replace batch geometry's position with an external GPU buffer covering
        // the right half [32, 64] x [0, 64].
        let ext_verts: [f32; 12] = [
            32.0, 0.0, 0.0, 64.0, 0.0, 0.0, 64.0, 64.0, 0.0, 32.0, 64.0, 0.0,
        ];
        let ext_gpu = make_filled_buffer(
            &device,
            &queue,
            bytemuck::cast_slice(&ext_verts),
            wgpu::BufferUsages::VERTEX,
        );
        Rc::make_mut(&mut batched.mesh.geometry).set_attribute(
            "position",
            BufferAttribute::external(ext_gpu, ArrayKind::F32, 3, 4, false).unwrap(),
        );
        assert_eq!(batched.bounding_box_at(gid), None);
        assert_eq!(batched.bounding_sphere_at(gid), None);
    }

    batched_node.update_matrix_world(true);
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(48.0, 32.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };
    assert!(raycaster.intersect_object(&batched_node, false).is_empty());

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&batched_node);

    // Render with sort_objects = true (default) and per_object_frustum_culled = true.
    let pixels_sorted = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels_sorted,
        48,
        32,
        BLUE,
        "BatchedMesh with external position renders with sort_objects = true",
    );
    // A batch with no sub-draws falls back to one full draw, which looks the same.
    let sub_draws = |node: &ObjectRef| {
        let node = node.borrow();
        node.payload.batched_mesh().unwrap().multi_draw_count()
    };
    assert_eq!(sub_draws(&batched_node), 1);

    // Render with sort_objects = false.
    {
        let mut node = batched_node.borrow_mut();
        node.payload.batched_mesh_mut().unwrap().sort_objects = false;
    }
    let pixels_unsorted = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(
        &pixels_unsorted,
        48,
        32,
        BLUE,
        "BatchedMesh with external position renders with sort_objects = false",
    );
    assert_eq!(sub_draws(&batched_node), 1);
}

#[test]
fn check_first_then_change_mutators_leave_state_intact() {
    let _guard = lock_gpu();
    let device = new_device();

    // apply_matrix4: CPU position + external normal must panic without moving position.
    let mut g_mat = BufferGeometry::new();
    g_mat.set_attribute(
        "position",
        BufferAttribute::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0], 3),
    );
    g_mat.set_attribute(
        "normal",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );
    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        g_mat.translate(10.0, 20.0, 30.0);
    }))
    .is_err());
    assert_eq!(
        g_mat.position().unwrap().get_vector3(0),
        Vector3::new(1.0, 2.0, 3.0)
    );

    // compute_vertex_normals: external position + no normal leaves normal unset.
    let mut g_norm = BufferGeometry::new();
    g_norm.set_attribute(
        "position",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );
    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        g_norm.compute_vertex_normals();
    }))
    .is_err());
    assert!(g_norm.normal().is_none());

    // compute_vertex_normals: CPU position + existing CPU normal + external index
    // must not zero the existing normal before panicking.
    let mut g_norm_idx = BufferGeometry::new();
    g_norm_idx.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3),
    );
    g_norm_idx.set_attribute("normal", BufferAttribute::new([0.0, 0.0, 1.0].repeat(3), 3));
    g_norm_idx.set_index_attribute(
        BufferAttribute::external(
            make_buffer(&device, 12, wgpu::BufferUsages::VERTEX),
            ArrayKind::U32,
            1,
            3,
            false,
        )
        .unwrap(),
    );
    assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
        g_norm_idx.compute_vertex_normals();
    }))
    .is_err());
    assert_eq!(
        g_norm_idx.normal().unwrap().get_vector3(0),
        Vector3::new(0.0, 0.0, 1.0)
    );

    // BatchedMesh::add_geometry: external geometry must not consume a geometry id.
    let mut cpu_tri = BufferGeometry::new();
    cpu_tri.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3),
    );
    let mut ext_tri = BufferGeometry::new();
    ext_tri.set_attribute(
        "position",
        BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap(),
    );

    let batch_node = BatchedMesh::new(4, 12, 0, MeshBasicNodeMaterial::new());
    {
        let mut node = batch_node.borrow_mut();
        let batch = node.payload.batched_mesh_mut().unwrap();
        // First (uninitialized) add panics without initializing the batch or
        // consuming id 0.
        assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
            batch.add_geometry(&ext_tri);
        }))
        .is_err());
        assert_eq!(batch.mesh.geometry.attributes().count(), 0);
        assert_eq!(batch.add_geometry(&cpu_tri), 0);
        // Second (initialized) add panics without consuming id 1.
        assert!(std::panic::catch_unwind(AssertUnwindSafe(|| {
            batch.add_geometry(&ext_tri);
        }))
        .is_err());
        assert_eq!(batch.add_geometry(&cpu_tri), 1);
    }
}

#[test]
fn skinned_mesh_raycast_with_explicit_bounding_sphere_and_external_skin() {
    let _guard = lock_gpu();
    let device = new_device();
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(16.0, 16.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };

    let mut skin_geom = BufferGeometry::new();
    skin_geom.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
    );
    skin_geom.set_attribute(
        "skinIndex",
        BufferAttribute::external(
            make_buffer(&device, 48, wgpu::BufferUsages::VERTEX),
            ArrayKind::U32,
            4,
            3,
            false,
        )
        .unwrap(),
    );
    skin_geom.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(3), 4),
    );

    let bone = Bone::new();
    bone.update_matrix_world(true);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(
        vec![bone],
        Some(vec![Matrix4::identity()]),
    )));
    let skinned = SkinnedMesh::new(Rc::new(skin_geom), MeshBasicNodeMaterial::new());
    SkinnedMesh::bind(&skinned, skeleton, None);
    {
        let mut node = skinned.borrow_mut();
        node.payload.skinned_mesh_mut().unwrap().bounding_sphere =
            Some(Sphere::new(Vector3::new(16.0, 16.0, 0.0), 64.0));
    }
    skinned.update_matrix_world(true);
    assert!(raycaster.intersect_object(&skinned, false).is_empty());
}

#[test]
fn mesh_raycast_with_explicit_bounding_sphere_and_external_morph_target() {
    let _guard = lock_gpu();
    let device = new_device();
    let raycaster = Raycaster {
        ray: Ray::new(Vector3::new(16.0, 16.0, 10.0), Vector3::new(0.0, 0.0, -1.0)),
        ..Default::default()
    };

    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
    );
    geom.set_morph_attribute(
        "position",
        vec![BufferAttribute::external(
            make_buffer(&device, 36, wgpu::BufferUsages::VERTEX),
            ArrayKind::F32,
            3,
            3,
            false,
        )
        .unwrap()],
    );
    geom.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(16.0, 16.0, 0.0),
        radius: 64.0,
    });

    let mesh = Mesh::new(Rc::new(geom), MeshBasicNodeMaterial::new());
    mesh.borrow_mut()
        .mesh_mut()
        .unwrap()
        .morph_target_influences = vec![1.0];
    mesh.update_matrix_world(true);
    assert!(raycaster.intersect_object(&mesh, false).is_empty());
}

#[test]
fn wireframe_external_position_count_change_resets_wireframe_index() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let queue = renderer.queue().clone();
    let mut camera = pixel_camera();

    // Start with 1 triangle (3 vertices) on the left half.
    let tri1: [f32; 9] = [4.0, 4.0, 0.0, 28.0, 4.0, 0.0, 4.0, 60.0, 0.0];
    let buf1 = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&tri1),
        wgpu::BufferUsages::VERTEX,
    );
    let pos_attr = BufferAttribute::external(buf1, ArrayKind::F32, 3, 3, false).unwrap();
    let mut geom = BufferGeometry::new();
    geom.set_attribute("position", pos_attr);
    let geom = Rc::new(geom);

    let mut mat = MeshBasicNodeMaterial::new();
    mat.color = Color::from_hex(0xffffff);
    mat.wireframe = true;
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), mat));

    let pixels1 = render_pixels(&mut renderer, &scene, &mut camera);
    // Right half is empty initially.
    assert!((36..60).all(|x| rgb(&pixels1, x, 32) == BLACK));

    // Replace with 2 triangles (6 vertices) whose second triangle spans the right half.
    let two_tris: [f32; 18] = [
        4.0, 4.0, 0.0, 28.0, 4.0, 0.0, 4.0, 60.0, 0.0, // tri 0 (left)
        36.0, 4.0, 0.0, 60.0, 4.0, 0.0, 36.0, 60.0,
        0.0, // tri 1 (right, hypotenuse through x~48, y~32)
    ];
    let buf2 = make_filled_buffer(
        &device,
        &queue,
        bytemuck::cast_slice(&two_tris),
        wgpu::BufferUsages::VERTEX,
    );
    geom.position()
        .unwrap()
        .set_external_buffer(buf2, 6)
        .unwrap();

    let pixels2 = render_pixels(&mut renderer, &scene, &mut camera);
    let right_edge_hit = (36..60).any(|x| rgb(&pixels2, x, 32) == WHITE);
    assert!(
        right_edge_hit,
        "wireframe index must rebuild when external vertex count grows from 3 to 6"
    );
}

#[test]
#[should_panic(expected = "geometry.index")]
fn external_index_panics_at_render_naming_index() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let device = renderer.device().clone();
    let mut camera = pixel_camera();

    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 0.0, 64.0, 0.0], 3),
    );
    geom.set_index_attribute(
        BufferAttribute::external(
            make_buffer(&device, 12, wgpu::BufferUsages::VERTEX),
            ArrayKind::U32,
            1,
            3,
            false,
        )
        .unwrap(),
    );
    // Explicit bounding sphere so render() reaches upload_geometry rather than culling.
    geom.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(16.0, 16.0, 0.0),
        radius: 64.0,
    });

    let scene = Scene::new();
    scene.add(&Mesh::new(Rc::new(geom), MeshBasicNodeMaterial::new()));
    renderer.render(&scene, &mut camera);
}

/// Two triangles over `[x, x + 32] x [16, 48]`.
fn quad_at(x: f32) -> Vec<f32> {
    let r = x + 32.0;
    vec![
        x, 16.0, 0.0, r, 16.0, 0.0, r, 48.0, 0.0, x, 16.0, 0.0, r, 48.0, 0.0, x, 48.0, 0.0,
    ]
}

/// `quad_at( 16.0 )`, in view, as an external `position`.
fn external_quad_in_view(renderer: &Renderer) -> BufferAttribute {
    let gpu = make_filled_buffer(
        renderer.device(),
        renderer.queue(),
        bytemuck::cast_slice(&quad_at(16.0)),
        wgpu::BufferUsages::VERTEX,
    );
    BufferAttribute::external(gpu, ArrayKind::F32, 3, 6, false).unwrap()
}

#[test]
fn recomputing_after_a_swap_to_external_clears_the_instanced_sphere() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let mut camera = pixel_camera();

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(quad_at(-500.0), 3));
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);
    let node = InstancedMesh::new(Rc::new(geometry), material, 1);
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&node);

    // Off screen; the renderer caches the sphere of the CPU positions.
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 32, 32, BLACK, "off-screen CPU positions");

    {
        let mut node = node.borrow_mut();
        let Payload::InstancedMesh(instanced) = &mut node.payload else {
            unreachable!()
        };
        assert!(instanced.bounding_sphere.is_some());
        Rc::make_mut(&mut instanced.mesh.geometry)
            .set_attribute("position", external_quad_in_view(&renderer));
        instanced.compute_bounding_sphere();
        assert!(instanced.bounding_sphere.is_none());
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 32, 32, GREEN, "external positions in view");
}

#[test]
fn recomputing_after_a_swap_to_external_clears_the_skinned_bounds() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let mut camera = pixel_camera();

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(quad_at(-500.0), 3));
    geometry.set_attribute("skinIndex", BufferAttribute::new(vec![0.0; 24], 4));
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(6), 4),
    );
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);
    let node = SkinnedMesh::new(Rc::new(geometry), material);
    let bone = Bone::new();
    node.add(&bone);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone], None)));
    SkinnedMesh::bind(&node, skeleton, None);
    {
        let mut node = node.borrow_mut();
        let skinned = node.payload.skinned_mesh_mut().unwrap();
        skinned.compute_bounding_box();
        skinned.compute_bounding_sphere();
        assert!(skinned.bounding_box.is_some() && skinned.bounding_sphere.is_some());
        Rc::make_mut(&mut skinned.mesh.geometry)
            .set_attribute("position", external_quad_in_view(&renderer));
        skinned.compute_bounding_box();
        skinned.compute_bounding_sphere();
        assert!(skinned.bounding_box.is_none() && skinned.bounding_sphere.is_none());
    }

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&node);
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_rgb(&pixels, 32, 32, GREEN, "external positions in view");
}

#[test]
fn object_radius_of_external_positions_needs_a_bounding_sphere() {
    let _guard = lock_gpu();
    let mut renderer = new_renderer();
    let mut camera = pixel_camera();

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", external_quad_in_view(&renderer));
    let draw = |geometry: BufferGeometry, renderer: &mut Renderer, camera: &mut _| {
        let node = Mesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new());
        let radius = object_radius(&node);
        // White where the radius is the 24 set below, black for 0.
        node.borrow_mut()
            .payload
            .mesh_mut()
            .unwrap()
            .material
            .as_mut()
            .unwrap()
            .color_node = Some(vec3_join(vec![radius.div(float(24.0))]));
        let scene = Scene::new();
        scene.add(&node);
        render_pixels(renderer, &scene, camera)
    };

    let mut bounded = geometry.clone();
    bounded.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(32.0, 32.0, 0.0),
        radius: 24.0,
    });
    let pixels = draw(bounded, &mut renderer, &mut camera);
    assert_rgb(&pixels, 32, 32, WHITE, "explicit bounding_sphere");

    let panic = std::panic::catch_unwind(AssertUnwindSafe(|| {
        draw(geometry, &mut renderer, &mut camera);
    }))
    .unwrap_err();
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap();
    assert!(message.contains("geometry.bounding_sphere"), "{message}");
}
