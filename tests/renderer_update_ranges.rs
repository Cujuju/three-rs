//! Partial CPU-to-GPU buffer uploads via `updateRanges` / `addUpdateRange()` /
//! `clearUpdateRanges()` across every upload path (issue #1):
//!
//! - plain `Float32` vertex attributes;
//! - packed/padded (`Uint8` normalized `item_size = 3 -> unorm8x4`) and
//!   widened (`Uint16` non-normalized -> `uint32x4`) vertex attributes;
//! - indexed geometry (`Uint16` widened to `Uint32` and `Uint32` direct,
//!   including odd triangle offsets);
//! - `InstancedMesh` `instance_matrix` (both uniform and vertex-buffer
//!   branches) and `instance_color`;
//! - geometry-level instanced attributes (`BufferAttribute::new_instanced`);
//! - `InterleavedBuffer` shared across multiple views and across multiple
//!   geometries (including sub-4-byte `Uint8` interleaved data);
//! - `StorageBufferAttribute` refreshed via `set_needs_update()` + readback;
//! - edge cases: first upload with pre-queued ranges, resized array, two
//!   version bumps between renders, and two renderers sharing one attribute.
//!
//! Every partial-upload test mutates CPU data both INSIDE and OUTSIDE the
//! queued range, proves only the inside range reaches the GPU and ranges are
//! cleared after upload, and proves omitting ranges uploads everything.

use std::rc::Rc;

use three_rs::core::{
    ArrayKind, BufferAttribute, BufferGeometry, InterleavedBuffer, StorageBufferAttribute,
    TypedArray,
};
use three_rs::geometries::plane_geometry;
use three_rs::math::Matrix4;
use three_rs::nodes::tsl::{attribute, storage};
use three_rs::nodes::Type;
use three_rs::{
    Color, InstancedMesh, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const W: usize = 96;
const H: usize = 32;
const HALF: f32 = (W / 2) as f32;

fn rgb(pixels: &[u8], col: usize, row: usize) -> [u8; 3] {
    let at = (row * W + col) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn left_px(pixels: &[u8]) -> [u8; 3] {
    rgb(pixels, W / 4, H / 2)
}

fn right_px(pixels: &[u8]) -> [u8; 3] {
    rgb(pixels, 3 * W / 4, H / 2)
}

fn new_renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

fn ortho_camera() -> OrthographicCamera {
    OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, -1.0, 1.0)
}

fn vertex_color_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    material.vertex_colors = true;
    material
}

/// Two side-by-side quads (vertices 0..4 left, 4..8 right) in one geometry.
fn two_quads_positions() -> Vec<f32> {
    let h = H as f32;
    vec![
        // Left quad: vertices 0..4
        0.0, 0.0, 0.0, //
        HALF, 0.0, 0.0, //
        HALF, h, 0.0, //
        0.0, h, 0.0, //
        // Right quad: vertices 4..8
        HALF, 0.0, 0.0, //
        W as f32, 0.0, 0.0, //
        W as f32, h, 0.0, //
        HALF, h, 0.0,
    ]
}

fn two_quads_indices() -> Vec<u32> {
    vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]
}

fn render_pixels(
    renderer: &mut Renderer,
    scene: &Scene,
    camera: &mut OrthographicCamera,
) -> Vec<u8> {
    renderer.render(scene, camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w as usize, h as usize), (W, H));
    pixels
}

fn check_vertex_f32_and_two_bumps_and_resize() {
    let mut geom = BufferGeometry::new();
    geom.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
    // Initial: left red, right green.
    let mut colors = Vec::with_capacity(8 * 3);
    for _ in 0..4 {
        colors.extend_from_slice(&[1.0, 0.0, 0.0]);
    }
    for _ in 0..4 {
        colors.extend_from_slice(&[0.0, 1.0, 0.0]);
    }
    let color_attr = BufferAttribute::new(colors, 3);
    // Queue a range BEFORE first render: first upload MUST still be whole.
    color_attr.add_update_range(0, 12);
    geom.set_attribute("color", color_attr);
    geom.set_index(&two_quads_indices());
    let geom = Rc::new(geom);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0], "first upload draws left");
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "first upload ignores pre-queued range and uploads whole buffer"
    );
    let color = geom.get_attribute("color").unwrap();
    assert!(
        color.update_ranges().is_empty(),
        "first upload clears pre-queued ranges"
    );

    // Mutate BOTH left (to blue) and right (to white) on CPU, but queue range
    // ONLY for left (elements 0..12).
    {
        let mut arr = color.array_mut();
        for v in 0..4 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[0.0, 0.0, 1.0]);
        }
        for v in 4..8 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[1.0, 1.0, 1.0]);
        }
    }
    color.add_update_range(0, 12);
    color.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [0, 0, 255], "in-range left uploaded");
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "out-of-range right NOT uploaded"
    );
    assert!(
        color.update_ranges().is_empty(),
        "ranges cleared after upload"
    );
    assert_eq!(renderer.info().build.buffers_written, 1);

    // Two version bumps between renders: bump 1 updates left (to yellow),
    // bump 2 updates right's first half? Let's test 3 quads in a separate
    // check, or two bumps touching left's two halves (vertices 0..2 and 2..4)
    // while keeping right (4..8) untouched at green!
    {
        let mut arr = color.array_mut();
        for v in 0..2 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[1.0, 1.0, 0.0]);
        }
    }
    color.add_update_range(0, 6);
    color.set_needs_update();
    {
        let mut arr = color.array_mut();
        for v in 2..4 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[1.0, 1.0, 0.0]);
        }
        // Also mutate right to cyan on CPU without queueing a range for it.
        for v in 4..8 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[0.0, 1.0, 1.0]);
        }
    }
    color.add_update_range(6, 6);
    color.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        left_px(&pixels),
        [255, 255, 0],
        "both ranges across two version bumps uploaded"
    );
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "out-of-range right stayed untouched across two version bumps"
    );
    assert!(color.update_ranges().is_empty());

    // Omitting ranges uploads everything (right now becomes cyan).
    color.set_needs_update();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 255, 0]);
    assert_eq!(
        right_px(&pixels),
        [0, 255, 255],
        "empty update_ranges uploads whole buffer"
    );

    // Resized array with a small queued range reallocates and uploads whole.
    let mut geom2 = BufferGeometry::new();
    let h = H as f32;
    // Start with only the left quad (4 vertices).
    geom2.set_attribute(
        "position",
        BufferAttribute::new(
            vec![0.0, 0.0, 0.0, HALF, 0.0, 0.0, HALF, h, 0.0, 0.0, h, 0.0],
            3,
        ),
    );
    geom2.set_attribute("color", BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    geom2.set_index(&[0, 1, 2, 0, 2, 3]);
    let geom2 = Rc::new(geom2);
    let mut scene2 = Scene::new();
    scene2.set_background(Color::from_hex(0x000000));
    scene2.add(&Mesh::new(geom2.clone(), vertex_color_material()));

    let pixels = render_pixels(&mut renderer, &scene2, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(right_px(&pixels), [0, 0, 0]);

    // Grow position, color, and index to include the right quad, but queue
    // only a tiny range on each: resize MUST upload the whole buffer!
    {
        let pos = geom2.position().unwrap();
        pos.array_mut().extend_from_slice(&[
            HALF, 0.0, 0.0, //
            W as f32, 0.0, 0.0, //
            W as f32, h, 0.0, //
            HALF, h, 0.0,
        ]);
        pos.add_update_range(0, 3);
        pos.set_needs_update();

        let col = geom2.get_attribute("color").unwrap();
        col.array_mut()
            .extend_from_slice(&[0.0, 1.0, 0.0].repeat(4));
        col.add_update_range(0, 3);
        col.set_needs_update();

        let idx = geom2.get_index().unwrap();
        if let TypedArray::U16(v) = &mut *idx.data_mut() {
            v.extend_from_slice(&[4, 5, 6, 4, 6, 7]);
        }
        idx.add_update_range(0, 3);
        idx.set_needs_update();
    }
    let pixels = render_pixels(&mut renderer, &scene2, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "resized buffers upload whole even when a small range was queued"
    );
    assert!(geom2.position().unwrap().update_ranges().is_empty());
    assert!(geom2
        .get_attribute("color")
        .unwrap()
        .update_ranges()
        .is_empty());
    assert!(geom2.get_index().unwrap().update_ranges().is_empty());
}

fn check_packed_and_widened_attributes() {
    // 1. Normalized Uint8 item_size = 3 (padded to unorm8x4 on GPU).
    let mut geom = BufferGeometry::new();
    geom.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
    let mut u8_colors = [255u8, 0, 0].repeat(4);
    u8_colors.extend_from_slice(&[0, 255, 0].repeat(4));
    geom.set_attribute("color", BufferAttribute::uint8(u8_colors, 3, true));
    geom.set_index(&two_quads_indices());
    let geom = Rc::new(geom);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(right_px(&pixels), [0, 255, 0]);

    let color = geom.get_attribute("color").unwrap();
    if let TypedArray::U8(v) = &mut *color.data_mut() {
        for i in 0..4 {
            v[i * 3..i * 3 + 3].copy_from_slice(&[0, 0, 255]);
        }
        for i in 4..8 {
            v[i * 3..i * 3 + 3].copy_from_slice(&[255, 255, 255]);
        }
    }
    // Elements 0..12 = left quad's 4 vertices (3 u8 components each -> 16 padded GPU bytes).
    color.add_update_range(0, 12);
    color.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [0, 0, 255], "padded u8 left updated");
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "padded u8 right outside range untouched"
    );
    assert!(color.update_ranges().is_empty());

    // Empty ranges uploads right quad too.
    color.set_needs_update();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(right_px(&pixels), [255, 255, 255]);

    // 2. Non-normalized Uint16 item_size = 4 (widened to uint32x4 on GPU).
    let mut geom2 = BufferGeometry::new();
    geom2.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
    let mut u16_colors = [1u16, 0, 0, 1].repeat(4);
    u16_colors.extend_from_slice(&[0, 1, 0, 1].repeat(4));
    geom2.set_attribute("color", BufferAttribute::uint16(u16_colors, 4, false));
    geom2.set_index(&two_quads_indices());
    let geom2 = Rc::new(geom2);

    let mut scene2 = Scene::new();
    scene2.set_background(Color::from_hex(0x000000));
    scene2.add(&Mesh::new(geom2.clone(), vertex_color_material()));

    let pixels = render_pixels(&mut renderer, &scene2, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(right_px(&pixels), [0, 255, 0]);

    let color2 = geom2.get_attribute("color").unwrap();
    if let TypedArray::U16(v) = &mut *color2.data_mut() {
        for i in 0..4 {
            v[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 1, 1]);
        }
        for i in 4..8 {
            v[i * 4..i * 4 + 4].copy_from_slice(&[1, 1, 1, 1]);
        }
    }
    color2.add_update_range(0, 16);
    color2.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene2, &mut camera);
    assert_eq!(left_px(&pixels), [0, 0, 255], "widened u16 left updated");
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "widened u16 right outside range untouched"
    );
    assert!(color2.update_ranges().is_empty());
}

fn check_index_u16_and_u32() {
    for use_u32 in [false, true] {
        let mut geom = BufferGeometry::new();
        geom.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
        let mut colors = [1.0f32, 0.0, 0.0].repeat(4);
        colors.extend_from_slice(&[0.0, 1.0, 0.0].repeat(4));
        geom.set_attribute("color", BufferAttribute::new(colors, 3));
        if use_u32 {
            geom.set_index_attribute(BufferAttribute::uint32(two_quads_indices(), 1, false));
        } else {
            geom.set_index(&two_quads_indices());
            assert_eq!(geom.get_index().unwrap().kind(), ArrayKind::U16);
        }
        let geom = Rc::new(geom);

        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

        let mut camera = ortho_camera();
        let mut renderer = new_renderer();
        let pixels = render_pixels(&mut renderer, &scene, &mut camera);
        assert_eq!(left_px(&pixels), [255, 0, 0]);
        assert_eq!(right_px(&pixels), [0, 255, 0]);

        // Collapse BOTH quads to degenerate [0, 0, 0] on CPU, but queue update
        // range ONLY for the left quad's indices (0..6). Also test an odd
        // triangle boundary by collapsing triangle 1 (indices 3..6) first!
        let idx = geom.get_index().unwrap();
        match &mut *idx.data_mut() {
            TypedArray::U16(v) => {
                // Degenerate left quad (0..6) AND degenerate right quad (6..12).
                v.fill(0);
            }
            TypedArray::U32(v) => {
                v.fill(0);
            }
            other => panic!("unexpected index kind {other:?}"),
        }
        // Queue ONLY indices 0..3 and 3..6 (testing odd start=3 on U16!).
        idx.add_update_range(0, 3);
        idx.add_update_range(3, 3);
        idx.set_needs_update();

        let pixels = render_pixels(&mut renderer, &scene, &mut camera);
        assert_eq!(
            left_px(&pixels),
            [0, 0, 0],
            "use_u32={use_u32}: in-range left indices updated to degenerate"
        );
        assert_eq!(
            right_px(&pixels),
            [0, 255, 0],
            "use_u32={use_u32}: out-of-range right indices NOT uploaded"
        );
        assert!(idx.update_ranges().is_empty());

        // Now omit ranges -> whole index buffer uploads, collapsing right too.
        idx.set_needs_update();
        let pixels = render_pixels(&mut renderer, &scene, &mut camera);
        assert_eq!(
            right_px(&pixels),
            [0, 0, 0],
            "use_u32={use_u32}: empty update_ranges uploads whole index buffer"
        );
    }
}

fn check_instanced_mesh(count: usize) {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(1.0, 1.0, 1.0);
    let mesh = InstancedMesh::new(Rc::new(plane_geometry(20.0, 20.0, 1, 1)), material, count);

    // Put instances 0 and 1 at left and right; park the rest off-screen.
    let mut offscreen = Matrix4::default();
    offscreen.make_translation(-500.0, -500.0, 0.0);
    let mut left_pos = Matrix4::default();
    left_pos.make_translation(W as f64 / 4.0, H as f64 / 2.0, 0.0);
    let mut right_pos = Matrix4::default();
    right_pos.make_translation(3.0 * W as f64 / 4.0, H as f64 / 2.0, 0.0);
    {
        let mut obj = mesh.borrow_mut();
        for i in 0..count {
            obj.set_matrix_at(i, &offscreen);
        }
        obj.set_matrix_at(0, &left_pos);
        obj.set_matrix_at(1, &right_pos);
        obj.set_color_at(0, &Color::new(1.0, 0.0, 0.0));
        obj.set_color_at(1, &Color::new(0.0, 1.0, 0.0));
    }
    scene.add(&mesh);

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0], "count={count}: initial left");
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "count={count}: initial right"
    );

    // Recolor BOTH instance 0 (to blue) and instance 1 (to white), queue
    // range ONLY for instance 0 (elements 0..3).
    {
        let mut obj = mesh.borrow_mut();
        obj.set_color_at(0, &Color::new(0.0, 0.0, 1.0));
        obj.set_color_at(1, &Color::new(1.0, 1.0, 1.0));
        obj.instance_color().unwrap().add_update_range(0, 3);
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        left_px(&pixels),
        [0, 0, 255],
        "count={count}: in-range instance_color 0 uploaded"
    );
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "count={count}: out-of-range instance_color 1 NOT uploaded"
    );
    assert!(mesh
        .borrow()
        .instance_color()
        .unwrap()
        .update_ranges()
        .is_empty());
    assert_eq!(renderer.info().build.buffers_written, 1);
    assert_eq!(renderer.info().build.buffers_created, 0);

    // Move BOTH instance 0 and instance 1 off-screen on CPU, queue range ONLY
    // for instance 0's matrix (elements 0..16).
    {
        let mut obj = mesh.borrow_mut();
        obj.set_matrix_at(0, &offscreen);
        obj.set_matrix_at(1, &offscreen);
        obj.instance_matrix().unwrap().add_update_range(0, 16);
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        left_px(&pixels),
        [0, 0, 0],
        "count={count}: in-range instance_matrix 0 moved off-screen"
    );
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "count={count}: out-of-range instance_matrix 1 stayed visible"
    );
    assert!(mesh
        .borrow()
        .instance_matrix()
        .unwrap()
        .update_ranges()
        .is_empty());
    assert_eq!(renderer.info().build.buffers_written, 1);
    assert_eq!(renderer.info().build.buffers_created, 0);

    // Omitting ranges uploads everything: instance 1 now moves off-screen too.
    mesh.borrow_mut()
        .payload
        .instanced_mesh_mut()
        .unwrap()
        .instance_matrix
        .set_needs_update();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        right_px(&pixels),
        [0, 0, 0],
        "count={count}: empty update_ranges uploads whole instance_matrix"
    );
}

fn check_geometry_instanced_attribute() {
    let mut geom = BufferGeometry::new();
    let h = H as f32;
    geom.set_attribute(
        "position",
        BufferAttribute::new(
            vec![0.0, 0.0, 0.0, HALF, 0.0, 0.0, HALF, h, 0.0, 0.0, h, 0.0],
            3,
        ),
    );
    geom.set_index(&[0, 1, 2, 0, 2, 3]);
    geom.set_attribute(
        "instOffset",
        BufferAttribute::new_instanced(vec![0.0, 0.0, 0.0, HALF, 0.0, 0.0], 3),
    );
    geom.set_attribute(
        "instColor",
        BufferAttribute::new_instanced(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3),
    );
    geom.instance_count = Some(2);
    let geom = Rc::new(geom);

    let mut material = MeshBasicNodeMaterial::new();
    material.position_node =
        Some(three_rs::nodes::tsl::position_local().add(attribute("instOffset", Type::Vec3)));
    material.color_node = Some(attribute("instColor", Type::Vec3));

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), material));

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(right_px(&pixels), [0, 255, 0]);

    let col = geom.get_attribute("instColor").unwrap();
    col.array_mut()
        .copy_from_slice(&[0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    col.add_update_range(0, 3);
    col.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        left_px(&pixels),
        [0, 0, 255],
        "geometry instanced attribute instance 0 updated"
    );
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "geometry instanced attribute instance 1 outside range untouched"
    );
    assert!(col.update_ranges().is_empty());
}

fn check_shared_interleaved_buffer_across_geometries() {
    // One Uint8 interleaved buffer (stride 4: RGBA) shared by TWO geometries!
    // Vertices 0..4 hold left quad's color, vertices 4..8 hold right quad's color.
    // Geometry A uses vertices 0..4 on the left; Geometry B uses vertices 4..8 on the right
    // (through an offset view into the SAME shared InterleavedBuffer).
    let mut bytes = [255u8, 0, 0, 255].repeat(4);
    bytes.extend_from_slice(&[0u8, 255, 0, 255].repeat(4));
    let shared = Rc::new(InterleavedBuffer::new(bytes, 4));

    let h = H as f32;
    let mut geom_a = BufferGeometry::new();
    geom_a.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 0.0, HALF, 0.0, 0.0, HALF, h, 0.0, 0.0, h, 0.0, //
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            ],
            3,
        ),
    );
    geom_a.set_attribute(
        "color",
        BufferAttribute::interleaved(shared.clone(), 4, 0, true),
    );
    geom_a.set_index(&[0, 1, 2, 0, 2, 3]);

    let mut geom_b = BufferGeometry::new();
    geom_b.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, //
                HALF, 0.0, 0.0, W as f32, 0.0, 0.0, W as f32, h, 0.0, HALF, h, 0.0,
            ],
            3,
        ),
    );
    geom_b.set_attribute(
        "color",
        BufferAttribute::interleaved(shared.clone(), 4, 0, true),
    );
    geom_b.set_index(&[4, 5, 6, 4, 6, 7]);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(Rc::new(geom_a), vertex_color_material()));
    scene.add(&Mesh::new(Rc::new(geom_b), vertex_color_material()));

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(right_px(&pixels), [0, 255, 0]);

    // Mutate BOTH left (0..16 bytes) and right (16..32 bytes) in the shared
    // InterleavedBuffer, queue range ONLY for left (0..16 elements).
    if let TypedArray::U8(v) = &mut *shared.data_mut() {
        for i in 0..4 {
            v[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 255, 255]);
        }
        for i in 4..8 {
            v[i * 4..i * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    shared.add_update_range(0, 16);
    shared.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        left_px(&pixels),
        [0, 0, 255],
        "shared interleaved left updated"
    );
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "shared interleaved right outside range untouched across second geometry"
    );
    assert!(shared.update_ranges().is_empty());
    assert_eq!(
        renderer.info().build.buffers_written,
        1,
        "shared interleaved buffer is written once across both geometries"
    );

    // Empty ranges updates the right half too, still in one write.
    shared.set_needs_update();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(right_px(&pixels), [255, 255, 255]);
    assert_eq!(renderer.info().build.buffers_written, 1);
}

fn check_storage_attribute_and_two_renderers() {
    // 1. StorageBufferAttribute with vec3 -> vec4 padding and GPU readback.
    let mut initial = [1u16, 0, 0].repeat(4);
    initial.extend_from_slice(&[0u16, 1, 0].repeat(4));
    let store = StorageBufferAttribute::new(TypedArray::U16(initial), 3, ArrayKind::U16);

    let mut geom = BufferGeometry::new();
    geom.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
    geom.set_attribute("color", store.clone().into());
    geom.set_index(&two_quads_indices());
    let geom = Rc::new(geom);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), vertex_color_material()));

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0]);
    assert_eq!(right_px(&pixels), [0, 255, 0]);

    let col = geom.get_attribute("color").unwrap();
    let mut updated = [0u16, 0, 1].repeat(4);
    updated.extend_from_slice(&[1u16, 1, 1].repeat(4));
    *col.data_mut() = TypedArray::U16(updated);
    col.add_update_range(0, 12); // vertices 0..4 only
    col.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [0, 0, 255], "storage left updated");
    assert_eq!(
        right_px(&pixels),
        [0, 255, 0],
        "storage right outside range untouched"
    );
    assert!(col.update_ranges().is_empty());

    let words = renderer
        .read_storage_buffer_u32(&storage(&store, Type::UVec3, 8))
        .unwrap();
    let mut expected = [0u32, 0, 1, 0].repeat(4);
    expected.extend_from_slice(&[0u32, 1, 0, 0].repeat(4));
    assert_eq!(
        words, expected,
        "GPU storage readback proves bytes outside the range were not overwritten"
    );

    // 2. Two renderers sharing one attribute: renderer 1 clears ranges on
    // partial upload; renderer 2 falls back to full upload instead of going stale.
    let mut geom_shared = BufferGeometry::new();
    geom_shared.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
    let mut cols = [1.0f32, 0.0, 0.0].repeat(4);
    cols.extend_from_slice(&[0.0, 1.0, 0.0].repeat(4));
    geom_shared.set_attribute("color", BufferAttribute::new(cols, 3));
    geom_shared.set_index(&two_quads_indices());
    let geom_shared = Rc::new(geom_shared);

    let mut scene_shared = Scene::new();
    scene_shared.set_background(Color::from_hex(0x000000));
    scene_shared.add(&Mesh::new(geom_shared.clone(), vertex_color_material()));

    let mut r1 = new_renderer();
    let mut r2 = new_renderer();
    let _ = render_pixels(&mut r1, &scene_shared, &mut camera);
    let _ = render_pixels(&mut r2, &scene_shared, &mut camera);

    let col = geom_shared.get_attribute("color").unwrap();
    {
        let mut arr = col.array_mut();
        for v in 0..4 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[0.0, 0.0, 1.0]);
        }
        for v in 4..8 {
            arr[v * 3..v * 3 + 3].copy_from_slice(&[1.0, 1.0, 1.0]);
        }
    }
    col.add_update_range(0, 12);
    col.set_needs_update();

    let p1 = render_pixels(&mut r1, &scene_shared, &mut camera);
    assert_eq!(left_px(&p1), [0, 0, 255]);
    assert_eq!(right_px(&p1), [0, 255, 0], "r1 uploaded only the range");
    assert!(col.update_ranges().is_empty());

    let p2 = render_pixels(&mut r2, &scene_shared, &mut camera);
    assert_eq!(left_px(&p2), [0, 0, 255]);
    assert_eq!(
        right_px(&p2),
        [255, 255, 255],
        "r2 fell back to full upload after r1 cleared ranges"
    );
}

fn check_wireframe_rebuilds_after_index_change() {
    let mut geom = BufferGeometry::new();
    geom.set_attribute("position", BufferAttribute::new(two_quads_positions(), 3));
    // Start drawing only the left quad.
    geom.set_index(&[0, 1, 2, 0, 2, 3]);
    let geom = Rc::new(geom);

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    material.wireframe = true;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&Mesh::new(geom.clone(), material));

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();

    let bright_in = |pixels: &[u8], col_start: usize, col_end: usize| -> usize {
        let mut count = 0;
        for row in 0..H {
            for col in col_start..col_end {
                if rgb(pixels, col, row)[0] > 16 {
                    count += 1;
                }
            }
        }
        count
    };

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert!(
        bright_in(&pixels, 0, W / 2 - 2) > 0,
        "wireframe initially draws left quad"
    );
    assert_eq!(
        bright_in(&pixels, W / 2 + 2, W),
        0,
        "wireframe initially draws nothing on right"
    );

    // Move the index in place to the right quad and bump version.
    let idx = geom.get_index().unwrap();
    if let TypedArray::U16(v) = &mut *idx.data_mut() {
        v.copy_from_slice(&[4, 5, 6, 4, 6, 7]);
    }
    idx.add_update_range(0, 6);
    idx.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(
        bright_in(&pixels, 0, W / 2 - 2),
        0,
        "wireframe index rebuilt: left quad no longer drawn"
    );
    assert!(
        bright_in(&pixels, W / 2 + 2, W) > 0,
        "wireframe index rebuilt: right quad is now drawn"
    );
    assert!(idx.update_ranges().is_empty());
}

fn check_index_replace_and_remove() {
    let h = H as f32;
    // Two non-indexed triangles: vertices 0..3 cover the left half (red),
    // vertices 3..6 cover the right half (green).
    let mut geom = BufferGeometry::new();
    geom.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                0.0,
                0.0,
                0.0, //
                HALF,
                0.0,
                0.0, //
                0.0,
                h * 2.0,
                0.0, //
                HALF,
                0.0,
                0.0, //
                W as f32,
                0.0,
                0.0, //
                HALF,
                h * 2.0,
                0.0,
            ],
            3,
        ),
    );
    geom.set_attribute(
        "color",
        BufferAttribute::new(
            vec![
                1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0,
            ],
            3,
        ),
    );
    geom.set_index(&[0, 1, 2]);

    let mesh = Mesh::new(Rc::new(geom), vertex_color_material());
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&mesh);

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0], "initial index draws left");
    assert_eq!(right_px(&pixels), [0, 0, 0], "initial index skips right");
    let cache_len = renderer.geometry_cache_len();

    // Replace index on the mesh via a cloned geometry (since the renderer holds
    // a Weak<BufferGeometry>, Rc::get_mut is unavailable on an uploaded geometry;
    // cloning mints a fresh id and sweeps the old entry on the next render).
    {
        let mut obj = mesh.borrow_mut();
        let mesh_data = obj.mesh_mut().unwrap();
        let mut next = (*mesh_data.geometry).clone();
        next.set_index(&[0, 1, 2, 3, 4, 5]);
        mesh_data.geometry = Rc::new(next);
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0], "replaced index draws left");
    assert_eq!(right_px(&pixels), [0, 255, 0], "replaced index draws right");
    assert_eq!(
        renderer.geometry_cache_len(),
        cache_len,
        "old indexed geometry was evicted"
    );

    // Shrink the index in place via interior mutability (hits refresh_geometry
    // resize/reallocate path) so only the right triangle stays indexed.
    {
        let obj = mesh.borrow();
        let idx = obj.geometry().unwrap().get_index().unwrap();
        if let TypedArray::U16(v) = &mut *idx.data_mut() {
            v.copy_from_slice(&[3, 4, 5, 0, 0, 0]);
            v.truncate(3);
        }
        idx.add_update_range(0, 1);
        idx.set_needs_update();
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [0, 0, 0], "shrunk index skips left");
    assert_eq!(right_px(&pixels), [0, 255, 0], "shrunk index draws right");

    // Remove index on the mesh: geometry now draws non-indexed (both triangles).
    {
        let mut obj = mesh.borrow_mut();
        let mesh_data = obj.mesh_mut().unwrap();
        let mut next = (*mesh_data.geometry).clone();
        next.index = None;
        mesh_data.geometry = Rc::new(next);
    }
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(left_px(&pixels), [255, 0, 0], "removed index draws left");
    assert_eq!(right_px(&pixels), [0, 255, 0], "removed index draws right");
    assert_eq!(renderer.geometry_cache_len(), cache_len);
}

fn check_shared_interleaved_buffer_resize_across_geometries() {
    // Stride 6 (position xyz + color rgb), initially 6 vertices (two triangles
    // forming a rectangle covering x in 0..HALF, y in 0..H/2 in red). Two
    // geometries share this InterleavedBuffer non-indexed: mesh A draws the top
    // band (y in 0..H/2) and mesh B draws the bottom band (y in H/2..H).
    let half_h = (H / 2) as f32;
    let quad_verts = |x0: f32, x1: f32, c: [f32; 3]| -> Vec<f32> {
        let pts = [
            [x0, 0.0, 0.0],
            [x1, 0.0, 0.0],
            [x1, half_h, 0.0],
            [x0, 0.0, 0.0],
            [x1, half_h, 0.0],
            [x0, half_h, 0.0],
        ];
        pts.iter()
            .flat_map(|p| [p[0], p[1], p[2], c[0], c[1], c[2]])
            .collect()
    };
    let shared = Rc::new(InterleavedBuffer::new(
        quad_verts(0.0, HALF, [1.0, 0.0, 0.0]),
        6,
    ));

    let make_geom = || {
        let mut geom = BufferGeometry::new();
        geom.set_attribute(
            "position",
            BufferAttribute::interleaved(shared.clone(), 3, 0, false),
        );
        geom.set_attribute(
            "color",
            BufferAttribute::interleaved(shared.clone(), 3, 3, false),
        );
        Rc::new(geom)
    };

    let mesh_a = Mesh::new(make_geom(), vertex_color_material());
    let mesh_b = Mesh::new(make_geom(), vertex_color_material());
    mesh_b.borrow_mut().position.y = half_h as f64;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&mesh_a);
    scene.add(&mesh_b);

    let mut camera = ortho_camera();
    let mut renderer = new_renderer();
    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(rgb(&pixels, W / 4, H / 4), [255, 0, 0]);
    assert_eq!(rgb(&pixels, 3 * W / 4, H / 4), [0, 0, 0]);
    assert_eq!(rgb(&pixels, W / 4, 3 * H / 4), [255, 0, 0]);
    assert_eq!(rgb(&pixels, 3 * W / 4, 3 * H / 4), [0, 0, 0]);

    // Grow the shared InterleavedBuffer with a second rectangle covering the
    // right half in green, queueing only a small range: reallocation must
    // upload whole and BOTH geometries must see the new GPU buffer and count.
    shared
        .array_mut()
        .extend_from_slice(&quad_verts(HALF, W as f32, [0.0, 1.0, 0.0]));
    shared.add_update_range(0, 6);
    shared.set_needs_update();

    let pixels = render_pixels(&mut renderer, &scene, &mut camera);
    assert_eq!(rgb(&pixels, W / 4, H / 4), [255, 0, 0]);
    assert_eq!(
        rgb(&pixels, 3 * W / 4, H / 4),
        [0, 255, 0],
        "first geometry sees resized shared interleaved buffer"
    );
    assert_eq!(rgb(&pixels, W / 4, 3 * H / 4), [255, 0, 0]);
    assert_eq!(
        rgb(&pixels, 3 * W / 4, 3 * H / 4),
        [0, 255, 0],
        "second geometry sees resized shared interleaved buffer and updated vertex count"
    );
    assert!(shared.update_ranges().is_empty());
    assert_eq!(renderer.info().build.buffers_written, 1);
}

#[test]
fn update_ranges_upload_only_specified_bytes() {
    check_vertex_f32_and_two_bumps_and_resize();
    check_packed_and_widened_attributes();
    check_index_u16_and_u32();
    // Uniform-buffer branch (4 * 64 = 256 <= 65536).
    check_instanced_mesh(4);
    // Vertex-buffer branch (2000 * 64 = 128000 > 65536).
    check_instanced_mesh(2000);
    check_geometry_instanced_attribute();
    check_shared_interleaved_buffer_across_geometries();
    check_storage_attribute_and_two_renderers();
    check_wireframe_rebuilds_after_index_change();
    check_index_replace_and_remove();
    check_shared_interleaved_buffer_resize_across_geometries();
}
