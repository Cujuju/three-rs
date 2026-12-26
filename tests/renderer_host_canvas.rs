//! Host-supplied canvas colour texture (`Renderer::set_canvas_texture`).
//!
//! One `#[test]`, run on one device: cargo runs test functions in a binary
//! concurrently and the GPU is shared.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::math::ColorSpace;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters, Scene,
};

const W: u32 = 64;
const H: u32 = 64;

const CANVAS_USAGES: wgpu::TextureUsages = wgpu::TextureUsages::RENDER_ATTACHMENT
    .union(wgpu::TextureUsages::COPY_SRC)
    .union(wgpu::TextureUsages::TEXTURE_BINDING);

fn make_canvas_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("host canvas texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// Reads an `Rgba8Unorm` texture back directly on the host's device/queue.
fn read_texture_direct(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Vec<u8> {
    let width = texture.width();
    let height = texture.height();
    let unpadded_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_row = unpadded_row.div_ceil(align) * align;

    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("host direct readback"),
        size: (padded_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("host direct readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));

    let slice = staging.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll direct readback");

    let mapped = slice.get_mapped_range().expect("mapped range");
    let mut pixels = Vec::with_capacity((unpadded_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_row as usize;
        pixels.extend_from_slice(&mapped[start..start + unpadded_row as usize]);
    }
    drop(mapped);
    staging.unmap();
    pixels
}

fn pixel_camera(width: u32, height: u32) -> OrthographicCamera {
    OrthographicCamera::new(0.0, width as f64, height as f64, 0.0, -1.0, 1.0)
}

/// Rotated quad over a contrasting background so MSAA produces partial coverage.
fn rotated_quad_scene(width: u32, height: u32, quad_hex: u32, bg_hex: u32) -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(bg_hex));

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(quad_hex);

    let quad = Mesh::new(
        Rc::new(plane_geometry(
            width as f64 * 0.6,
            height as f64 * 0.6,
            1,
            1,
        )),
        material,
    );
    quad.borrow_mut()
        .position
        .set(width as f64 / 2.0, height as f64 / 2.0, 0.0);
    quad.borrow_mut().rotation.z = 0.35;
    scene.add(&quad);
    scene
}

fn rgb(pixels: &[u8], width: u32, column: u32, row: u32) -> [u8; 3] {
    let at = ((row * width + column) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
fn host_canvas_texture() {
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
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("host canvas texture test device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .expect("no wgpu device");

    let mut params = RendererParameters::default();
    params.antialias = true;

    let mut renderer = Renderer::with_device(params, adapter, device.clone(), queue.clone());
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);

    let scene = rotated_quad_scene(W, H, 0xff0000, 0x000040);
    let mut camera = pixel_camera(W, H);

    // 1. MSAA on: normal canvas vs host texture gives identical pixels.
    renderer.render(&scene, &mut camera);
    let (w_own, h_own, own_pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w_own, h_own), (W, H));

    let host_tex = make_canvas_texture(
        &device,
        W,
        H,
        wgpu::TextureFormat::Rgba8Unorm,
        CANVAS_USAGES,
    );
    renderer.set_canvas_texture(Some(host_tex.clone()));
    renderer.render(&scene, &mut camera);
    let (w_host, h_host, host_pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w_host, h_host), (W, H));
    assert_eq!(
        own_pixels, host_pixels,
        "1. MSAA on: host texture pixels must match renderer-owned canvas"
    );

    // 2. Host texture itself holds the frame, read back directly without present().
    let direct_pixels = read_texture_direct(&device, &queue, &host_tex);
    assert_eq!(
        direct_pixels, own_pixels,
        "2. direct readback of host texture must match rendered frame"
    );

    // present() still works with a host texture.
    let present_dst = make_canvas_texture(
        &device,
        W,
        H,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let present_view = present_dst.create_view(&Default::default());
    assert!(
        renderer.present(&present_view, wgpu::TextureFormat::Rgba8Unorm),
        "2. present() must return true with a rendered host texture"
    );
    let presented_pixels = read_texture_direct(&device, &queue, &present_dst);
    assert_eq!(
        presented_pixels, own_pixels,
        "2. present() must blit the host texture"
    );

    // Also verify direct-to-canvas MSAA (no output pass) keeps pipelines across swaps.
    renderer.set_output_color_space(ColorSpace::LinearSrgb);

    // 3. Swapping between two same-size host textures puts each frame in its own texture.
    let tex_a = make_canvas_texture(
        &device,
        W,
        H,
        wgpu::TextureFormat::Rgba8Unorm,
        CANVAS_USAGES,
    );
    let tex_b = make_canvas_texture(
        &device,
        W,
        H,
        wgpu::TextureFormat::Rgba8Unorm,
        CANVAS_USAGES,
    );
    let scene_red = rotated_quad_scene(W, H, 0xff0000, 0x000000);
    let scene_blue = rotated_quad_scene(W, H, 0x0000ff, 0x000000);

    renderer.set_canvas_texture(Some(tex_a.clone()));
    renderer.render(&scene_red, &mut camera);
    renderer.set_canvas_texture(Some(tex_b.clone()));
    renderer.render(&scene_blue, &mut camera);

    assert_eq!(
        renderer.info().build.pipelines_built,
        0,
        "3. swapping same-size host textures must keep pipelines"
    );

    let pixels_a = read_texture_direct(&device, &queue, &tex_a);
    let pixels_b = read_texture_direct(&device, &queue, &tex_b);
    assert_eq!(
        rgb(&pixels_a, W, W / 2, H / 2),
        [255, 0, 0],
        "3. first host texture must keep its red frame"
    );
    assert_eq!(
        rgb(&pixels_b, W, W / 2, H / 2),
        [0, 0, 255],
        "3. second host texture must hold its blue frame"
    );

    // 4. Resizing with a new texture works; wrong size or format is reported.
    let w2 = 96u32;
    let h2 = 48u32;
    let tex_resized = make_canvas_texture(
        &device,
        w2,
        h2,
        wgpu::TextureFormat::Rgba8Unorm,
        CANVAS_USAGES,
    );
    // Order A: set_canvas_texture before set_size.
    renderer.set_canvas_texture(Some(tex_resized.clone()));
    renderer.set_size(w2 as f64, h2 as f64);
    let scene_resized = rotated_quad_scene(w2, h2, 0x00ff00, 0x000000);
    let mut camera_resized = pixel_camera(w2, h2);
    renderer.render(&scene_resized, &mut camera_resized);
    let resized_pixels = read_texture_direct(&device, &queue, &tex_resized);
    assert_eq!(
        rgb(&resized_pixels, w2, w2 / 2, h2 / 2),
        [0, 255, 0],
        "4. resized host texture must receive the frame"
    );

    // Order B: set_size before set_canvas_texture.
    let w3 = 48u32;
    let h3 = 80u32;
    let tex_resized_b = make_canvas_texture(
        &device,
        w3,
        h3,
        wgpu::TextureFormat::Rgba8Unorm,
        CANVAS_USAGES,
    );
    renderer.set_size(w3 as f64, h3 as f64);
    renderer.set_canvas_texture(Some(tex_resized_b.clone()));
    let scene_resized_b = rotated_quad_scene(w3, h3, 0xff00ff, 0x000000);
    let mut camera_resized_b = pixel_camera(w3, h3);
    renderer.render(&scene_resized_b, &mut camera_resized_b);
    let resized_pixels_b = read_texture_direct(&device, &queue, &tex_resized_b);
    assert_eq!(
        rgb(&resized_pixels_b, w3, w3 / 2, h3 / 2),
        [255, 0, 255],
        "4. resized host texture (set_size first) must receive the frame"
    );

    // Wrong size: change renderer size without replacing host texture.
    renderer.set_size(W as f64, H as f64);
    let wrong_size = catch_unwind(AssertUnwindSafe(|| {
        renderer.render(&scene_red, &mut camera);
    }));
    let size_msg = wrong_size
        .expect_err("4. wrong host texture size must be reported on render")
        .downcast::<String>()
        .map(|s| *s)
        .unwrap_or_default();
    assert!(
        size_msg.contains("three-rs:") && size_msg.contains("size"),
        "4. wrong-size error must be a three-rs check naming size, got: {size_msg}"
    );

    // Wrong format: Bgra8Unorm instead of Rgba8Unorm.
    let bad_format = make_canvas_texture(
        &device,
        W,
        H,
        wgpu::TextureFormat::Bgra8Unorm,
        CANVAS_USAGES,
    );
    renderer.set_canvas_texture(Some(bad_format));
    let wrong_format = catch_unwind(AssertUnwindSafe(|| {
        renderer.render(&scene_red, &mut camera);
    }));
    let format_msg = wrong_format
        .expect_err("4. wrong host texture format must be reported on render")
        .downcast::<String>()
        .map(|s| *s)
        .unwrap_or_default();
    assert!(
        format_msg.contains("three-rs:") && format_msg.contains("format"),
        "4. wrong-format error must be a three-rs check naming format, got: {format_msg}"
    );

    // 5. set_canvas_texture(None) goes back to the renderer's own canvas.
    renderer.set_canvas_texture(Some(tex_a.clone()));
    renderer.render(&scene_red, &mut camera);
    renderer.set_canvas_texture(None);
    renderer.render(&scene_blue, &mut camera);

    let (w_back, h_back, back_pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w_back, h_back), (W, H));
    assert_eq!(
        rgb(&back_pixels, W, W / 2, H / 2),
        [0, 0, 255],
        "5. set_canvas_texture(None) must render into renderer's own canvas"
    );
    let tex_a_after = read_texture_direct(&device, &queue, &tex_a);
    assert_eq!(
        rgb(&tex_a_after, W, W / 2, H / 2),
        [255, 0, 0],
        "5. previous host texture must stay untouched after set_canvas_texture(None)"
    );
}
