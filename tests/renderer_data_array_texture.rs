//! `DataArrayTexture.layerUpdates` / `addLayerUpdate()` / `clearLayerUpdates()`
//! and the matching `WebGPUTextureUtils.updateTexture()` path.
//!
//! Renders four non-overlapping strips, each sampling texel `(1, 1)` of one
//! layer of a 2x2x4 `rgba32float` `DataArrayTexture` via `texture_load_array`:
//! - First upload sends every layer even if a layer was pre-flagged, and clears
//!   `layer_updates`.
//! - A steady frame uploads nothing.
//! - After mutating every layer in CPU memory and flagging only layers 1 and 3,
//!   only layers 1 and 3 change on the GPU; unflagged layers 0 and 2 keep their
//!   prior GPU data, and `layer_updates` is cleared without recreating views or
//!   bind groups.
//! - `add_layer_update` without a version bump uploads nothing until
//!   `set_needs_update()` is called.
//! - `set_needs_update()` with no flagged layers (or after `clear_layer_updates`)
//!   re-uploads every layer.

use std::rc::Rc;

use three_rs::nodes::node::Type;
use three_rs::nodes::tsl::{int, join, texture_load_array};
use three_rs::textures::DataArrayTexture;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const CANVAS_W: u32 = 32;
const CANVAS_H: u32 = 8;
const TEX_W: u32 = 2;
const TEX_H: u32 = 2;
const LAYERS: u32 = 4;
const FLOATS_PER_TEXEL: usize = 4;
const LAYER_FLOATS: usize = TEX_W as usize * TEX_H as usize * FLOATS_PER_TEXEL;
/// Non-zero `(1, 1)` texel within each 2x2 layer to exercise `bytes_per_row`,
/// `rows_per_image`, and per-layer offsets.
const SAMPLE_X: usize = 1;
const SAMPLE_Y: usize = 1;
const SAMPLE_OFFSET: usize = (SAMPLE_Y * TEX_W as usize + SAMPLE_X) * FLOATS_PER_TEXEL;

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const YELLOW: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
const CYAN: [f32; 4] = [0.0, 1.0, 1.0, 1.0];
const MAGENTA: [f32; 4] = [1.0, 0.0, 1.0, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

fn set_layer_sample(data: &mut [f32], layer: u32, rgba: [f32; 4]) {
    let base = layer as usize * LAYER_FLOATS + SAMPLE_OFFSET;
    data[base..base + FLOATS_PER_TEXEL].copy_from_slice(&rgba);
}

fn strip_rgb(pixels: &[u8], layer: u32) -> [u8; 3] {
    let strip_w = CANVAS_W / LAYERS;
    let x = layer * strip_w + strip_w / 2;
    let y = CANVAS_H / 2;
    let i = (y as usize * CANVAS_W as usize + x as usize) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[test]
fn data_array_texture_uploads_only_flagged_layers() {
    let mut camera = OrthographicCamera::new(-2.0, 2.0, 0.5, -0.5, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(CANVAS_W as f64, CANVAS_H as f64);

    let mut initial = vec![0.0f32; LAYER_FLOATS * LAYERS as usize];
    set_layer_sample(&mut initial, 0, RED);
    set_layer_sample(&mut initial, 1, GREEN);
    set_layer_sample(&mut initial, 2, BLUE);
    set_layer_sample(&mut initial, 3, YELLOW);
    let tex = DataArrayTexture::new(initial, TEX_W, TEX_H, LAYERS);
    // Pre-flag one layer before first upload to verify first upload is whole
    // and still clears `layer_updates`.
    tex.add_layer_update(1);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let quad = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
    for layer in 0..LAYERS {
        let mut mat = MeshBasicNodeMaterial::new();
        let coord = join(
            Type::IVec2,
            vec![int(SAMPLE_X as i64), int(SAMPLE_Y as i64)],
        );
        mat.color_node = Some(texture_load_array(&tex, coord, int(layer as i64)).xyz());
        let mesh = Mesh::new(quad.clone(), mat);
        mesh.borrow_mut().position.x = -1.5 + f64::from(layer);
        scene.add(&mesh);
    }

    // 1. First upload sends every layer and clears pre-flagged layers.
    renderer.render(&scene, &mut camera);
    assert!(tex.layer_updates().is_empty());
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(strip_rgb(&pixels, 0), [255, 0, 0]);
    assert_eq!(strip_rgb(&pixels, 1), [0, 255, 0]);
    assert_eq!(strip_rgb(&pixels, 2), [0, 0, 255]);
    assert_eq!(strip_rgb(&pixels, 3), [255, 255, 0]);

    // 2. Steady frame uploads and builds nothing.
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.total(), 0);

    // 3. Mutate every layer on the CPU, but flag only layers 1 and 3.
    tex.with_f32_mut(|data| {
        set_layer_sample(data, 0, CYAN);
        set_layer_sample(data, 1, MAGENTA);
        set_layer_sample(data, 2, WHITE);
        set_layer_sample(data, 3, BLACK);
    });
    tex.add_layer_update(1);
    tex.add_layer_update(3);

    renderer.render(&scene, &mut camera);
    assert!(tex.layer_updates().is_empty());
    let build = renderer.info().build;
    assert_eq!(build.textures_uploaded, 1);
    assert_eq!(build.views_created, 0);
    assert_eq!(build.bind_groups_created, 0);
    assert_eq!(build.programs_compiled, 0);
    assert_eq!(build.pipelines_built, 0);

    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    // Unflagged layers 0 and 2 must keep their pre-mutation GPU values.
    assert_eq!(strip_rgb(&pixels, 0), [255, 0, 0]);
    assert_eq!(strip_rgb(&pixels, 1), [255, 0, 255]);
    assert_eq!(strip_rgb(&pixels, 2), [0, 0, 255]);
    assert_eq!(strip_rgb(&pixels, 3), [0, 0, 0]);

    // 4. Flagging a layer without bumping version does not upload.
    tex.add_layer_update(0);
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.total(), 0);
    assert!(tex.layer_updates().contains(&0));
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(strip_rgb(&pixels, 0), [255, 0, 0]);

    // Bumping version uploads the queued layer 0 alone; layer 2 stays stale.
    tex.set_needs_update();
    renderer.render(&scene, &mut camera);
    assert!(tex.layer_updates().is_empty());
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(strip_rgb(&pixels, 0), [0, 255, 255]);
    assert_eq!(strip_rgb(&pixels, 2), [0, 0, 255]);

    // 5. An update with no flagged layers re-uploads everything (layer 2 updates).
    tex.set_needs_update();
    renderer.render(&scene, &mut camera);
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(strip_rgb(&pixels, 0), [0, 255, 255]);
    assert_eq!(strip_rgb(&pixels, 1), [255, 0, 255]);
    assert_eq!(strip_rgb(&pixels, 2), [255, 255, 255]);
    assert_eq!(strip_rgb(&pixels, 3), [0, 0, 0]);

    // 6. `clear_layer_updates` falls back to a full upload on the next update.
    tex.with_f32_mut(|data| {
        set_layer_sample(data, 0, RED);
        set_layer_sample(data, 2, GREEN);
    });
    tex.add_layer_update(0);
    tex.clear_layer_updates();
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(strip_rgb(&pixels, 0), [255, 0, 0]);
    assert_eq!(strip_rgb(&pixels, 2), [0, 255, 0]);

    // A second renderer misses one consumed layer and sees a different queued layer.
    let mut lagging = Renderer::new(RendererParameters::default()).unwrap();
    lagging.set_size(CANVAS_W as f64, CANVAS_H as f64);
    lagging.render(&scene, &mut camera);
    tex.with_f32_mut(|data| set_layer_sample(data, 0, BLUE));
    tex.add_layer_update(0);
    renderer.render(&scene, &mut camera);
    assert!(tex.layer_updates().is_empty());
    tex.with_f32_mut(|data| set_layer_sample(data, 2, RED));
    tex.add_layer_update(2);
    lagging.render(&scene, &mut camera);
    let (_, _, pixels) = lagging.read_canvas_pixels().unwrap();
    assert_eq!(strip_rgb(&pixels, 0), [0, 0, 255]);
    assert_eq!(strip_rgb(&pixels, 2), [255, 0, 0]);
}
