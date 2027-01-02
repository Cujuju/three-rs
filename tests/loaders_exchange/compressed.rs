//! What the compressed texture containers share.

use serde_json::{json, Value};
use three_rs::loaders::{CompressedTexData, EngineFormat};
use three_rs::textures::{MinFilter, Mipmap};
use three_rs::ColorSpace;

use crate::describe::array;

/// `compressed()` in `describe.mjs`.
pub fn compressed(data: &CompressedTexData) -> Value {
    let mipmaps = data.mipmaps.iter();
    json!({
        "width": data.width,
        "height": data.height,
        "format": data.format as u32,
        "mipmapCount": data.mipmap_count,
        "isCubemap": data.is_cubemap,
        "mipmaps": mipmaps
            .map(|m| json!([m.width, m.height, array(&m.data)]))
            .collect::<Vec<_>>(),
    })
}

fn dxt1(sizes: &[u32]) -> CompressedTexData {
    let level = |size: &u32| Mipmap {
        data: vec![0; (size.div_ceil(4) * size.div_ceil(4) * 8) as usize],
        width: *size,
        height: *size,
    };
    CompressedTexData {
        mipmaps: sizes.iter().map(level).collect(),
        width: sizes[0],
        height: sizes[0],
        format: EngineFormat::RgbS3tcDxt1,
        mipmap_count: sizes.len() as u32,
        is_cubemap: false,
    }
}

/// `CompressedTextureLoader` filters a lone level linearly.
#[test]
fn one_level_is_not_mipmap_filtered() {
    let min_filter = |sizes| dxt1(sizes).into_texture().unwrap().borrow().min_filter;
    assert_eq!(min_filter(&[4]), MinFilter::Linear);
    assert_eq!(min_filter(&[4, 2, 1]), MinFilter::LinearMipmapLinear);
}

/// An error here, rather than a validation error when it is drawn.
#[test]
fn what_webgpu_has_no_texture_for_is_an_error() {
    // Too many levels, a size off the block grid and a level that does not
    // halve the one above.
    for sizes in [&[4, 2, 1, 1][..], &[6], &[8, 2]] {
        assert!(dxt1(sizes).into_texture().is_err(), "{sizes:?}");
    }
    let mut short = dxt1(&[8]);
    short.mipmaps[0].data.pop();
    assert!(short.into_texture().is_err());
    let mut pvrtc = dxt1(&[8]);
    pvrtc.format = EngineFormat::RgbPvrtc4bppV1;
    assert!(pvrtc.into_texture().is_err());
}

/// `faces` squares of 8 texels with two levels each.
fn cube(faces: usize) -> CompressedTexData {
    let mut cube = dxt1(&[8, 4]);
    cube.mipmaps = vec![cube.mipmaps; faces].concat();
    cube.is_cubemap = true;
    cube
}

#[test]
fn a_cube_map_is_a_cube_texture() {
    let texture = cube(6).into_cube_texture().unwrap();
    assert_eq!(texture.size(), (8, 8));
    assert_eq!(texture.mip_level_count(), 2);
    assert_eq!(texture.gpu_format(), wgpu::TextureFormat::Bc1RgbaUnorm);
    texture.set_color_space(ColorSpace::Srgb);
    assert_eq!(texture.gpu_format(), wgpu::TextureFormat::Bc1RgbaUnormSrgb);

    assert!(cube(6).into_texture().is_err(), "each refuses the other's");
    assert!(dxt1(&[8]).into_cube_texture().is_err());
    assert!(cube(5).into_cube_texture().is_err(), "a missing face");
    let mut oblong = cube(6);
    oblong.height = 4;
    assert!(oblong.into_cube_texture().is_err());
    let mut short = cube(6);
    short.mipmaps[11].data.pop();
    assert!(short.into_cube_texture().is_err());
}
