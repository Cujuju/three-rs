//! CPU-drawn and per-frame live `Texture` updates (issue #13).
//!
//! One test function: each renderer builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::nodes::tsl::{float, texture, texture_level, uv};
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    Renderer, RendererParameters, Scene, Texture,
};

const SIZE: u32 = 32;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const YELLOW: [u8; 4] = [255, 255, 0, 255];
const CYAN: [u8; 4] = [0, 255, 255, 255];
const MAGENTA: [u8; 4] = [255, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 10.0;
    camera.update_matrix_world();
    camera
}

fn quad(material: MeshBasicNodeMaterial, x: f64, y: f64, w: f64, h: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(w, h, 1, 1)), Some(material));
    mesh.borrow_mut().position.set(x, y, 0.0);
    mesh
}

fn quadrant_rgba(tl: [u8; 4], tr: [u8; 4], bl: [u8; 4], br: [u8; 4]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(4 * 4 * 4);
    for y in 0..4 {
        for x in 0..4 {
            let color = match (y < 2, x < 2) {
                (true, true) => tl,
                (true, false) => tr,
                (false, true) => bl,
                (false, false) => br,
            };
            bytes.extend_from_slice(&color);
        }
    }
    bytes
}

fn pixel(renderer: &mut Renderer, x: u32, y: u32) -> [u8; 3] {
    let (w, _, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = (y as usize * w as usize + x as usize) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn clear_scene(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let empty = Scene::new();
    for _ in 0..6 {
        renderer.render(&empty, &mut *camera);
    }
}

#[test]
fn canvas_texture_cpu_updates() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    let mut camera = camera();

    multi_frame_updates_and_flip_y(&mut renderer, &mut camera);
    clear_scene(&mut renderer, &mut camera);

    mipmaps_regenerate_each_frame(&mut renderer, &mut camera);
    clear_scene(&mut renderer, &mut camera);

    resize_via_set_size_and_set_data(&mut renderer, &mut camera);
}

/// Redrawing a CPU-backed texture across three frames updates every quadrant
/// in place without rebuilding the GPU texture, views or bind groups, and
/// honours `flip_y` on both `true` (default) and `false`.
fn multi_frame_updates_and_flip_y(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let flipped = Texture::new(4, 4, Some(quadrant_rgba(RED, GREEN, BLUE, YELLOW)));
    flipped.set_color_space(ColorSpace::Srgb);
    flipped.set_mag_filter(TextureFilter::Nearest);
    flipped.set_min_filter(MinFilter::Nearest);

    let unflipped = Texture::new(4, 4, Some(quadrant_rgba(RED, GREEN, BLUE, YELLOW)));
    unflipped.set_color_space(ColorSpace::Srgb);
    unflipped.set_flip_y(false);
    unflipped.set_mag_filter(TextureFilter::Nearest);
    unflipped.set_min_filter(MinFilter::Nearest);

    let scene = Scene::new();
    let mut m_left = MeshBasicNodeMaterial::new();
    m_left.color_node = Some(texture(&flipped));
    let mut m_right = MeshBasicNodeMaterial::new();
    m_right.color_node = Some(texture(&unflipped));
    scene.add(&quad(m_left, -0.5, 0.0, 1.0, 2.0));
    scene.add(&quad(m_right, 0.5, 0.0, 1.0, 2.0));

    // Frame 1: default flip_y=true puts row 0 at top; flip_y=false puts row 0 at bottom.
    renderer.render(&scene, &mut *camera);
    let gpu_left = flipped.with_gpu(|g| g.clone());
    let gpu_right = unflipped.with_gpu(|g| g.clone());
    let (_, views_before, bgs_before) = renderer.binding_cache_lens();

    assert_eq!(
        pixel(renderer, 4, 8),
        [255, 0, 0],
        "f1 flipped top-left RED"
    );
    assert_eq!(
        pixel(renderer, 12, 8),
        [0, 255, 0],
        "f1 flipped top-right GREEN"
    );
    assert_eq!(
        pixel(renderer, 4, 24),
        [0, 0, 255],
        "f1 flipped bottom-left BLUE"
    );
    assert_eq!(
        pixel(renderer, 12, 24),
        [255, 255, 0],
        "f1 flipped bottom-right YELLOW"
    );

    assert_eq!(
        pixel(renderer, 20, 8),
        [0, 0, 255],
        "f1 unflipped top-left BLUE"
    );
    assert_eq!(
        pixel(renderer, 28, 8),
        [255, 255, 0],
        "f1 unflipped top-right YELLOW"
    );
    assert_eq!(
        pixel(renderer, 20, 24),
        [255, 0, 0],
        "f1 unflipped bottom-left RED"
    );
    assert_eq!(
        pixel(renderer, 28, 24),
        [0, 255, 0],
        "f1 unflipped bottom-right GREEN"
    );

    // Frame 2: new pixels via set_data rewrite in place with zero view/bind-group rebuilds.
    flipped.set_data(quadrant_rgba(CYAN, MAGENTA, YELLOW, WHITE));
    unflipped.set_data(quadrant_rgba(CYAN, MAGENTA, YELLOW, WHITE));
    renderer.render(&scene, &mut *camera);
    assert!(
        flipped.with_gpu(|g| g == &gpu_left),
        "in-place GPU reuse (flipped)"
    );
    assert!(
        unflipped.with_gpu(|g| g == &gpu_right),
        "in-place GPU reuse (unflipped)"
    );
    let (_, views_f2, bgs_f2) = renderer.binding_cache_lens();
    assert_eq!((views_f2, bgs_f2), (views_before, bgs_before));

    assert_eq!(
        pixel(renderer, 4, 8),
        [0, 255, 255],
        "f2 flipped top-left CYAN"
    );
    assert_eq!(
        pixel(renderer, 12, 8),
        [255, 0, 255],
        "f2 flipped top-right MAGENTA"
    );
    assert_eq!(
        pixel(renderer, 4, 24),
        [255, 255, 0],
        "f2 flipped bottom-left YELLOW"
    );
    assert_eq!(
        pixel(renderer, 12, 24),
        [255, 255, 255],
        "f2 flipped bottom-right WHITE"
    );
    assert_eq!(
        pixel(renderer, 20, 8),
        [255, 255, 0],
        "f2 unflipped top-left YELLOW"
    );
    assert_eq!(
        pixel(renderer, 20, 24),
        [0, 255, 255],
        "f2 unflipped bottom-left CYAN"
    );

    // Frame 3: third frame updates again in place.
    flipped.set_data(quadrant_rgba(BLUE, RED, WHITE, GREEN));
    renderer.render(&scene, &mut *camera);
    assert!(flipped.with_gpu(|g| g == &gpu_left));
    assert_eq!(
        pixel(renderer, 4, 8),
        [0, 0, 255],
        "f3 flipped top-left BLUE"
    );
    assert_eq!(
        pixel(renderer, 12, 8),
        [255, 0, 0],
        "f3 flipped top-right RED"
    );
    assert_eq!(
        pixel(renderer, 4, 24),
        [255, 255, 255],
        "f3 flipped bottom-left WHITE"
    );
    assert_eq!(
        pixel(renderer, 12, 24),
        [0, 255, 0],
        "f3 flipped bottom-right GREEN"
    );
}

/// With default `generate_mipmaps = true`, every `set_data` call regenerates
/// the mip chain so sampling the top mip level reflects each frame's pixels.
fn mipmaps_regenerate_each_frame(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let tex = Texture::new(4, 4, Some(RED.repeat(16)));
    let scene = Scene::new();
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color_node = Some(texture_level(&tex, uv(), float(2.0)));
    scene.add(&quad(mat, 0.0, 0.0, 2.0, 2.0));

    renderer.render(&scene, &mut *camera);
    assert_eq!(tex.with_gpu(|g| g.mip_level_count()), 3);
    assert_eq!(pixel(renderer, 16, 16), [255, 0, 0], "mip 2 starts RED");

    tex.set_data(GREEN.repeat(16));
    renderer.render(&scene, &mut *camera);
    assert_eq!(
        pixel(renderer, 16, 16),
        [0, 255, 0],
        "mip 2 updates to GREEN"
    );

    // Half RED, half BLUE averages to mid-purple in mip level 2 (1x1).
    let mut split = Vec::with_capacity(4 * 4 * 4);
    for y in 0..4 {
        for _ in 0..4 {
            split.extend_from_slice(if y < 2 { &RED } else { &BLUE });
        }
    }
    tex.set_data(split);
    renderer.render(&scene, &mut *camera);
    let px = pixel(renderer, 16, 16);
    assert!(
        px[0] > 100 && px[0] < 210 && px[1] < 10 && px[2] > 100 && px[2] < 210,
        "mip 2 must reflect the downsampled average of RED and BLUE, got {px:?}"
    );
}

/// Resizing a CPU-backed texture with `set_size` + `set_data` reallocates the
/// GPU texture to the new dimensions, both growing and shrinking.
fn resize_via_set_size_and_set_data(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let tex = Texture::new(4, 4, Some(RED.repeat(16)));
    tex.set_mag_filter(TextureFilter::Nearest);
    tex.set_min_filter(MinFilter::Nearest);

    let scene = Scene::new();
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color_node = Some(texture(&tex));
    scene.add(&quad(mat, 0.0, 0.0, 2.0, 2.0));

    renderer.render(&scene, &mut *camera);
    assert_eq!(tex.with_gpu(|g| (g.width(), g.height())), (4, 4));
    assert_eq!(pixel(renderer, 16, 16), [255, 0, 0]);

    // Grow to 8x4: left half CYAN, right half MAGENTA.
    let mut wide = Vec::with_capacity(8 * 4 * 4);
    for _y in 0..4 {
        for x in 0..8 {
            wide.extend_from_slice(if x < 4 { &CYAN } else { &MAGENTA });
        }
    }
    tex.set_size(8, 4);
    tex.set_data(wide);
    renderer.render(&scene, &mut *camera);
    assert_eq!(tex.with_gpu(|g| (g.width(), g.height())), (8, 4));
    assert_eq!(pixel(renderer, 8, 16), [0, 255, 255], "resized left CYAN");
    assert_eq!(
        pixel(renderer, 24, 16),
        [255, 0, 255],
        "resized right MAGENTA"
    );

    // Shrink to 2x2 YELLOW.
    tex.set_size(2, 2);
    tex.set_data(YELLOW.repeat(4));
    renderer.render(&scene, &mut *camera);
    assert_eq!(tex.with_gpu(|g| (g.width(), g.height())), (2, 2));
    assert_eq!(pixel(renderer, 16, 16), [255, 255, 0], "shrunk YELLOW");
}
