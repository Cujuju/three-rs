//! `WebGPUTextureUtils.decompress()` against three.js' own, run in Chrome over
//! the same BC blocks: `tests/fixtures/textures/decompress.json` is the output
//! of `tools/webgpu_texture_utils_reference.mjs`. The copy is also drawn beside
//! its source.

use std::rc::Rc;

use serde_json::Value;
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
/// Mid-range channels: 132, 65, 132 once expanded to 8 bits.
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

/// The pixels of one case of three's run, and its image size.
fn three(case: &str) -> ((u32, u32), Vec<u8>) {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/textures/decompress.json")).unwrap();
    let case = &fixture[case];
    assert_eq!(case["flipY"], true);
    assert_eq!(case["keepsSampler"], true);
    let size = |key: &str| case[key].as_u64().unwrap() as u32;
    (
        (size("width"), size("height")),
        serde_json::from_value(case["rgba"].clone()).unwrap(),
    )
}

/// `tolerance` is for the sRGB decode and encode, which each GPU rounds itself.
#[track_caller]
fn assert_matches_three(copy: &Texture, case: &str, tolerance: u8) {
    let (size, expected) = three(case);
    assert_eq!(copy.size(), size, "{case}");
    let inner = copy.borrow();
    assert!(inner.flip_y, "{case}");
    let actual = inner.data.as_ref().unwrap();
    assert_eq!(actual.len(), expected.len(), "{case}");
    for (i, (a, b)) in actual.iter().zip(&expected).enumerate() {
        assert!(a.abs_diff(*b) <= tolerance, "{case} byte {i}: {a} for {b}");
    }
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
    }
    assert_matches_three(&copy, "corners", 0);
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
    assert_matches_three(&copy, "srgb", 1);

    // -- as does one whose format alone says sRGB ---------------------------
    let source = compressed(
        vec![bc1(MIXED_565); 4],
        wgpu::TextureFormat::Bc1RgbaUnormSrgb,
    );
    let copy = decompress(&source, None, &mut renderer).unwrap();
    assert_eq!(copy.format(), wgpu::TextureFormat::Rgba8UnormSrgb);
    assert_matches_three(&copy, "srgb", 1);

    // -- alpha survives, and so does the colour under it --------------------
    let source = compressed(vec![bc3(51, RED_565); 4], wgpu::TextureFormat::Bc3RgbaUnorm);
    let copy = decompress(&source, None, &mut renderer).unwrap();
    assert_matches_three(&copy, "alpha", 0);

    // -- maxTextureSize -----------------------------------------------------
    let source = compressed(
        [RED_565, GREEN_565, BLUE_565, WHITE_565].map(bc1).to_vec(),
        wgpu::TextureFormat::Bc1RgbaUnorm,
    );
    source.set_filters(MinFilter::Linear, TextureFilter::Linear);
    let copy = decompress(&source, Some(2), &mut renderer).unwrap();
    assert_matches_three(&copy, "limited", 0);
}
