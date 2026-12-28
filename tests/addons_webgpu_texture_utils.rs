//! `WebGPUTextureUtils.decompress()`: BC blocks with a known texel in every
//! corner, read back and drawn beside their source.

use std::rc::Rc;

use three_rs::addons::webgpu_texture_utils::decompress;
use three_rs::nodes::tsl::texture;
use three_rs::textures::{Image, MinFilter, TextureFilter, Wrapping};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene, Texture,
};

const RED_565: u16 = 0xf800;
const GREEN_565: u16 = 0x07e0;
const BLUE_565: u16 = 0x001f;
const WHITE_565: u16 = 0xffff;
/// Channels 16, 16 and 16 of 31, 63 and 31: 132, 65, 132 once expanded.
const MIXED_565: u16 = 0x8210;

/// A BC1 block of one colour.
fn bc1(color: u16) -> Vec<u8> {
    let [low, high] = color.to_le_bytes();
    vec![low, high, low, high, 0, 0, 0, 0]
}

/// A BC3 block: one alpha, one colour.
fn bc3(alpha: u8, color: u16) -> Vec<u8> {
    [vec![alpha, alpha, 0, 0, 0, 0, 0, 0], bc1(color)].concat()
}

fn compressed(blocks: Vec<Vec<u8>>, format: wgpu::TextureFormat) -> Texture {
    let level = Image {
        width: 8,
        height: 8,
        data: blocks.concat(),
    };
    Texture::compressed(vec![level], 8, 8, format)
}

/// `[ top left, top right, bottom left, bottom right ]` pixels of a drawn map.
fn draw(renderer: &mut Renderer, map: &Texture) -> [[u8; 4]; 4] {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(texture(map));
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        material,
    ));
    let mut camera = OrthographicCamera::new(-0.5, 0.5, 0.5, -0.5, -1.0, 1.0);
    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    [
        (1, 1),
        (width - 2, 1),
        (1, height - 2),
        (width - 2, height - 2),
    ]
    .map(|(x, y)| {
        let at = ((y * width + x) * 4) as usize;
        pixels[at..at + 4].try_into().unwrap()
    })
}

#[test]
fn decompress_returns_a_readable_copy() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(32.0, 16.0);
    if !renderer
        .device()
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        eprintln!("skipped: this adapter has no BC textures");
        return;
    }

    // -- orientation, sampler state, and the renderer left as it was --------
    let source = compressed(
        [RED_565, GREEN_565, BLUE_565, WHITE_565].map(bc1).to_vec(),
        wgpu::TextureFormat::Bc1RgbaUnorm,
    );
    source.set_filters(MinFilter::Linear, TextureFilter::Linear);
    source.set_wrapping(Wrapping::Repeat, Wrapping::MirroredRepeat);
    let expected = draw(&mut renderer, &source);
    let copy = decompress(&source, None, &mut renderer).unwrap();

    assert!(renderer.render_target().is_none());
    assert_eq!(copy.size(), (8, 8));
    assert_eq!(copy.format(), wgpu::TextureFormat::Rgba8Unorm);
    assert_eq!(
        copy.wrapping(),
        (Wrapping::Repeat, Wrapping::MirroredRepeat)
    );
    {
        let inner = copy.borrow();
        assert_eq!(inner.min_filter, MinFilter::Linear);
        assert_eq!(inner.mag_filter, TextureFilter::Linear);
        // Like three's canvas, the image starts with the source's last row.
        let data = inner.data.as_ref().unwrap();
        assert_eq!(
            data[..4],
            [0, 0, 255, 255],
            "blue, the source's third block"
        );
        assert_eq!(data[7 * 8 * 4..][..4], [255, 0, 0, 255], "red, its first");
    }
    // Drawing also shows that the renderer still has its 32x16 canvas.
    assert_eq!(draw(&mut renderer, &copy), expected);

    // -- an sRGB source keeps its stored bytes ------------------------------
    let source = compressed(
        vec![bc1(MIXED_565); 4],
        wgpu::TextureFormat::Bc1RgbaUnormSrgb,
    );
    source.set_color_space(ColorSpace::Srgb);
    let copy = decompress(&source, None, &mut renderer).unwrap();
    assert_eq!(copy.color_space(), ColorSpace::Srgb);
    let inner = copy.borrow();
    let texel = &inner.data.as_ref().unwrap()[..4];
    for (actual, expected) in texel.iter().zip([132u8, 65, 132, 255]) {
        assert!(actual.abs_diff(expected) <= 1, "sRGB texel {texel:?}");
    }
    drop(inner);

    // -- alpha survives, and so does the colour under it --------------------
    let source = compressed(vec![bc3(51, RED_565); 4], wgpu::TextureFormat::Bc3RgbaUnorm);
    let copy = decompress(&source, None, &mut renderer).unwrap();
    assert_eq!(copy.borrow().data.as_ref().unwrap()[..4], [255, 0, 0, 51]);

    // -- maxTextureSize -----------------------------------------------------
    let copy = decompress(&source, Some(2), &mut renderer).unwrap();
    assert_eq!(copy.size(), (2, 2));
    assert_eq!(copy.data_len(), 2 * 2 * 4);
}
