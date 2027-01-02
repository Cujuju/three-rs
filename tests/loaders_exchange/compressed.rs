//! What the compressed texture containers share.

use serde_json::{json, Value};
use three_rs::loaders::{CompressedTexData, EngineFormat};
use three_rs::textures::{MinFilter, Mipmap};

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
    let mut cube = dxt1(&[8]);
    cube.is_cubemap = true;
    assert!(cube.into_texture().is_err());
}
