//! `RenderTarget3D` on a real device: `setRenderTarget( target, slice )`
//! draws into one depth slice, the volume then samples as a `texture3D()`,
//! and `RendererUtils` carries the slice through a nested render.
//!
//! One `#[test]` for the passes that share a renderer: each `Renderer::new`
//! builds its own device.

use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::Color;
use three_rs::nodes::display::viewport_shared_texture;
use three_rs::nodes::tsl::{float, join, texture_3d, texture_uv, uv, vec4, vec4_join};
use three_rs::nodes::{mrt, NodeRef, Type};
use three_rs::renderer::{
    reset_renderer_state, restore_renderer_state, RenderTarget, RenderTarget3D,
};
use three_rs::{QuadMesh, Renderer, RendererParameters, Texture};

const SIZE: u32 = 4;
const SLICES: u32 = 3;

/// One 8-bit-exact colour per slice.
const COLORS: [[u8; 4]; SLICES as usize] =
    [[255, 0, 51, 255], [0, 255, 102, 255], [51, 102, 255, 255]];

fn renderer() -> Renderer {
    Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device")
}

fn solid(color: [u8; 4]) -> NodeRef {
    let [r, g, b, a] = color.map(|c| f64::from(c) / 255.0);
    vec4(r, g, b, a)
}

fn quad(fragment: NodeRef) -> QuadMesh {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(fragment);
    material.depth_test = false;
    material.depth_write = false;
    QuadMesh::new(material)
}

fn draw_slice(renderer: &mut Renderer, target: &RenderTarget3D, slice: u32, fragment: NodeRef) {
    renderer.set_render_target_face(Some(RenderTarget::clone(target)), slice, 0);
    renderer.render_quad(&quad(fragment));
    renderer.set_render_target(None);
}

/// Every texel of one slice, which must all be the same.
#[track_caller]
fn slice_color(
    renderer: &mut Renderer,
    target: &RenderTarget3D,
    attachment: usize,
    slice: u32,
) -> [u8; 4] {
    let (width, height) = target.size();
    let pixels = renderer
        .read_render_target_face_pixels(target, 0, 0, width, height, attachment, slice)
        .expect("a readback");
    let texels = pixels.as_chunks::<4>().0;
    assert_eq!(texels.len(), (width * height) as usize);
    assert!(texels.iter().all(|t| *t == texels[0]), "slice {slice}");
    texels[0]
}

#[test]
fn slices_draw_sample_and_restore() {
    let mut renderer = renderer();
    each_slice_keeps_its_own_draw(&mut renderer);
    the_volume_samples_every_slice(&mut renderer);
    every_mrt_attachment_is_a_volume(&mut renderer);
    a_resize_reallocates_the_volume(&mut renderer);
    a_framebuffer_copy_reads_the_bound_slice(&mut renderer);
    copy_between_passes_reads_the_bound_slice(&mut renderer);
    renderer_state_carries_the_slice(&mut renderer);
    a_readback_past_the_depth_is_an_error(&mut renderer);
}

fn filled(renderer: &mut Renderer) -> RenderTarget3D {
    let target = RenderTarget3D::new(SIZE, SIZE, SLICES);
    // Out of order, so a slice that ignored its index would show.
    for slice in [2, 0, 1] {
        draw_slice(renderer, &target, slice, solid(COLORS[slice as usize]));
    }
    target
}

fn each_slice_keeps_its_own_draw(renderer: &mut Renderer) {
    let target = filled(renderer);
    for slice in 0..SLICES {
        assert_eq!(
            slice_color(renderer, &target, 0, slice),
            COLORS[slice as usize]
        );
    }
}

fn the_volume_samples_every_slice(renderer: &mut Renderer) {
    let volume = filled(renderer);
    let flat = RenderTarget::new(SIZE, SIZE);
    for slice in 0..SLICES {
        let w = (f64::from(slice) + 0.5) / f64::from(SLICES);
        let node = texture_3d(&volume.texture(), float(0.0));
        let sample = node.sample(join(Type::Vec3, vec![uv().x(), uv().y(), float(w)]));
        renderer.set_render_target(Some(flat.clone()));
        renderer.render_quad(&quad(sample));
        renderer.set_render_target(None);
        let pixels = renderer
            .read_render_target_pixels(&flat, 0, 0, SIZE, SIZE, 0)
            .unwrap();
        for texel in pixels.as_chunks::<4>().0 {
            assert_eq!(*texel, COLORS[slice as usize], "slice {slice}");
        }
    }
}

fn every_mrt_attachment_is_a_volume(renderer: &mut Renderer) {
    let target = RenderTarget3D::new(SIZE, SIZE, 2);
    target.set_count(2);
    target.set_texture_name(1, "second");
    renderer.set_mrt(Some(mrt(vec![
        ("output", solid(COLORS[0])),
        ("second", solid(COLORS[1])),
    ])));
    let mut material = MeshBasicNodeMaterial::new();
    material.depth_test = false;
    renderer.set_render_target_face(Some(RenderTarget::clone(&target)), 1, 0);
    renderer.render_quad(&QuadMesh::new(material));
    renderer.set_render_target(None);
    renderer.set_mrt(None);

    assert_eq!(slice_color(renderer, &target, 0, 1), COLORS[0]);
    assert_eq!(slice_color(renderer, &target, 1, 1), COLORS[1]);
    assert_eq!(slice_color(renderer, &target, 1, 0), [0; 4], "untouched");
}

fn a_resize_reallocates_the_volume(renderer: &mut Renderer) {
    let target = filled(renderer);
    target.set_size(SIZE * 2, SIZE, SLICES + 1);
    draw_slice(renderer, &target, SLICES, solid(COLORS[1]));
    assert_eq!(slice_color(renderer, &target, 0, SLICES), COLORS[1]);
    assert_eq!(slice_color(renderer, &target, 0, 0), [0; 4]);
}

/// `viewportSharedTexture()` copies the slice being drawn, not slice 0.
fn a_framebuffer_copy_reads_the_bound_slice(renderer: &mut Renderer) {
    let target = filled(renderer);
    renderer.auto_clear = false;
    let swapped = viewport_shared_texture();
    draw_slice(
        renderer,
        &target,
        1,
        vec4_join(vec![swapped.y(), swapped.x(), swapped.z(), float(1.0)]),
    );
    renderer.auto_clear = true;
    let [r, g, b, a] = COLORS[1];
    assert_eq!(slice_color(renderer, &target, 0, 1), [g, r, b, a]);
    assert_eq!(slice_color(renderer, &target, 0, 0), COLORS[0]);
}

fn copy_between_passes_reads_the_bound_slice(renderer: &mut Renderer) {
    let source = filled(renderer);
    let copy = Texture::new(SIZE, SIZE, None);
    copy.set_generate_mipmaps(false);
    renderer.set_render_target_face(Some(RenderTarget::clone(&source)), 2, 0);
    renderer.copy_framebuffer_to_texture(&copy, None).unwrap();
    let target = RenderTarget3D::new(SIZE, SIZE, SLICES);
    draw_slice(renderer, &target, 0, texture_uv(&copy, uv()));
    assert_eq!(slice_color(renderer, &target, 0, 0), COLORS[2]);
    renderer.set_render_target_face(Some(RenderTarget::clone(&source)), SLICES, 0);
    assert!(renderer.copy_framebuffer_to_texture(&copy, None).is_err());
    renderer.set_render_target(None);
}

fn renderer_state_carries_the_slice(renderer: &mut Renderer) {
    let target = filled(renderer);
    renderer.set_render_target_face(Some(RenderTarget::clone(&target)), 2, 0);
    renderer.set_clear_color(Color::new(0.0, 1.0, 0.0), 0.5);
    renderer.auto_clear = false;

    let state = reset_renderer_state(renderer);
    assert!(renderer.auto_clear);
    assert_eq!(renderer.clear_alpha(), 1.0);
    assert_eq!(renderer.active_cube_face(), 2, "a reset keeps the target");
    renderer.set_render_target(Some(RenderTarget::new(SIZE, SIZE)));
    renderer.render_quad(&quad(solid(COLORS[0])));
    assert_eq!(renderer.active_cube_face(), 0);

    restore_renderer_state(renderer, &state);
    assert!(!renderer.auto_clear);
    assert_eq!(renderer.clear_alpha(), 0.5);
    assert_eq!(renderer.active_cube_face(), 2);
    renderer.render_quad(&quad(solid(COLORS[0])));
    renderer.set_render_target(None);
    renderer.auto_clear = true;

    assert_eq!(slice_color(renderer, &target, 0, 2), COLORS[0]);
    assert_eq!(slice_color(renderer, &target, 0, 1), COLORS[1]);
}

fn a_readback_past_the_depth_is_an_error(renderer: &mut Renderer) {
    let target = RenderTarget3D::new(SIZE, SIZE, SLICES);
    let read = renderer.read_render_target_face_pixels(&target, 0, 0, 1, 1, 0, SLICES);
    assert!(read.is_err());
}

#[test]
#[should_panic(expected = "active cube face 3 is past the 3D render target's 3 slice(s)")]
fn a_slice_past_the_depth_panics() {
    let target = RenderTarget3D::new(SIZE, SIZE, SLICES);
    draw_slice(&mut renderer(), &target, SLICES, solid(COLORS[0]));
}
