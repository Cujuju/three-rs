//! Port of `three.js/examples/jsm/utils/WebGPUTextureUtils.js`.

use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::ColorSpace;
use crate::nodes::tsl::{texture_uv, uv};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::Texture;

/// `WebGPUTextureUtils.decompress( blitTexture, maxTextureSize, renderer )` —
/// an RGBA8 copy of a compressed texture whose texels the CPU can read, with
/// the source's filters, wrapping and colour space.
///
/// `max_texture_size` caps each side on its own, as in three.js; `None` is its
/// `Infinity`. The copy samples the same way up as the source: its rows are
/// stored bottom-up and `flip_y` is on.
///
/// Three divergences. The renderer is required, because a compressed texture
/// needs the device whose features it was loaded for. It draws into its own
/// target, so the renderer keeps its size, render target and MRT. And texels
/// keep their colour under partial alpha, where three's round trip through a
/// premultiplied 2D canvas rounds it off.
///
/// Blocks until the GPU has finished, so it is not for the browser's main
/// thread. `Err` when the pixels cannot be read back.
pub fn decompress(
    blit_texture: &Texture,
    max_texture_size: Option<u32>,
    renderer: &mut Renderer,
) -> Result<Texture, Error> {
    let limit = max_texture_size.unwrap_or(u32::MAX);
    let (width, height) = blit_texture.size();
    let (width, height) = (width.min(limit), height.min(limit));

    let target = RenderTarget::new_with_options(
        width,
        height,
        RenderTargetOptions {
            depth_buffer: false,
            ..RenderTargetOptions::default()
        },
    )?;
    // `renderer.outputColorSpace = blitTexture.colorSpace`: an sRGB source is
    // decoded when sampled, so it has to be encoded again when written.
    let is_srgb = blit_texture.format().is_srgb();
    if is_srgb {
        target
            .texture()
            .set_format(wgpu::TextureFormat::Rgba8UnormSrgb);
    }

    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(texture_uv(blit_texture, uv().flip_y()));

    let previous_target = renderer.render_target();
    let previous_level = renderer.active_mipmap_level();
    let previous_mrt = renderer.mrt();
    renderer.set_mrt(None);
    renderer.set_render_target(Some(target.clone()));
    renderer.render_quad(&QuadMesh::new(material));
    renderer.set_render_target_level(previous_target, previous_level);
    renderer.set_mrt(previous_mrt);

    let pixels = renderer.read_render_target_pixels(&target, 0, 0, width, height, 0)?;

    let readable = Texture::new(width, height, Some(pixels));
    {
        let source = blit_texture.borrow();
        readable.set_min_filter(source.min_filter);
        readable.set_mag_filter(source.mag_filter);
        readable.set_wrapping(source.wrap_s, source.wrap_t);
        // `Texture::compressed` takes an sRGB format without setting `color_space`.
        readable.set_color_space(if is_srgb {
            ColorSpace::Srgb
        } else {
            source.color_space
        });
    }
    Ok(readable)
}
