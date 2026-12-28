//! Port of `three.js/src/extras/TextureUtils.js`: fitting a texture to a
//! surface, and the byte length of an image.
//!
//! A module of functions, as [`shape_utils`](super::shape_utils) is: three's
//! `TextureUtils` is a class with static methods only.

use crate::error::Error;
use crate::loaders::{EngineFormat, EngineType};
use crate::textures::Texture;

/// `image.width / image.height`, or 1 for a texture whose image has no size.
fn image_aspect(texture: &Texture) -> f64 {
    let (width, height) = texture.size();
    if width == 0 {
        1.0
    } else {
        f64::from(width) / f64::from(height)
    }
}

/// Sets `repeat` and the `offset` that centres it.
fn set_centered_repeat(texture: &Texture, x: f64, y: f64) {
    texture.set_repeat(x, y);
    texture.set_offset((1.0 - x) / 2.0, (1.0 - y) / 2.0);
}

/// `TextureUtils.contain( texture, aspect )` — the whole image inside a
/// surface of the given aspect ratio, like CSS `object-fit: contain`.
///
/// Can be called again at any time, such as on resize: materials already
/// drawn with `texture` follow it.
pub fn contain(texture: &Texture, aspect: f64) -> &Texture {
    let image_aspect = image_aspect(texture);
    if image_aspect > aspect {
        set_centered_repeat(texture, 1.0, image_aspect / aspect);
    } else {
        set_centered_repeat(texture, aspect / image_aspect, 1.0);
    }
    texture
}

/// `TextureUtils.cover( texture, aspect )` — the image fills a surface of the
/// given aspect ratio and is cropped, like CSS `object-fit: cover`.
pub fn cover(texture: &Texture, aspect: f64) -> &Texture {
    let image_aspect = image_aspect(texture);
    if image_aspect > aspect {
        set_centered_repeat(texture, aspect / image_aspect, 1.0);
    } else {
        set_centered_repeat(texture, 1.0, image_aspect / aspect);
    }
    texture
}

/// `TextureUtils.fill( texture )` — the default transform, like CSS
/// `object-fit: fill`.
pub fn fill(texture: &Texture) -> &Texture {
    set_centered_repeat(texture, 1.0, 1.0);
    texture
}

/// `getTextureTypeByteLength( type )`: bytes per element, and how many
/// components one element packs.
fn type_byte_length(texture_type: EngineType) -> Result<(f64, f64), Error> {
    use EngineType as T;
    Ok(match texture_type {
        T::UnsignedByte | T::Byte => (1.0, 1.0),
        T::UnsignedShort | T::Short | T::HalfFloat => (2.0, 1.0),
        T::UnsignedShort4444 | T::UnsignedShort5551 => (2.0, 4.0),
        T::UnsignedInt | T::Int | T::Float => (4.0, 1.0),
        T::UnsignedInt5999 | T::UnsignedInt101111 => (4.0, 3.0),
        T::UnsignedInt248 => {
            return Err(Error::UnsupportedFormat {
                what: "TextureUtils texture type",
                value: format!("{texture_type:?}"),
            })
        }
    })
}

/// `TextureUtils.getByteLength( width, height, format, type )`.
///
/// A number and not an integer, as in three.js: a packed type under a format
/// with another component count gives a fraction. `Err` where three throws:
/// depth formats, `RGBIntegerFormat` and `UnsignedInt248Type`.
pub fn get_byte_length(
    width: u32,
    height: u32,
    format: EngineFormat,
    texture_type: EngineType,
) -> Result<f64, Error> {
    use EngineFormat as F;

    let (byte_length, packed_components) = type_byte_length(texture_type)?;
    let texels = f64::from(width) * f64::from(height);
    let plain = |components: f64| texels * components / packed_components * byte_length;
    let blocks = |block_width: u32, block_height: u32, block_bytes: f64| {
        f64::from(width.div_ceil(block_width))
            * f64::from(height.div_ceil(block_height))
            * block_bytes
    };
    // PVRTC stores at least a 2x2 grid of blocks.
    let pvrtc = |min_width: u32, min_height: u32, texels_per_byte: f64| {
        f64::from(width.max(min_width)) * f64::from(height.max(min_height)) / texels_per_byte
    };

    Ok(match format {
        F::Alpha => texels,
        F::Red | F::RedInteger => plain(1.0),
        F::Rg | F::RgInteger => plain(2.0),
        F::Rgb => plain(3.0),
        F::Rgba | F::RgbaInteger => plain(4.0),

        F::RgbS3tcDxt1
        | F::RgbaS3tcDxt1
        | F::RgbEtc1
        | F::RgbEtc2
        | F::R11Eac
        | F::SignedR11Eac
        | F::RedRgtc1
        | F::SignedRedRgtc1 => blocks(4, 4, 8.0),
        F::RgbaS3tcDxt3
        | F::RgbaS3tcDxt5
        | F::RgbaEtc2Eac
        | F::Rg11Eac
        | F::SignedRg11Eac
        | F::RgbaBptc
        | F::RgbBptcSigned
        | F::RgbBptcUnsigned
        | F::RedGreenRgtc2
        | F::SignedRedGreenRgtc2
        | F::RgbaAstc4x4 => blocks(4, 4, 16.0),

        F::RgbPvrtc2bppV1 | F::RgbaPvrtc2bppV1 => pvrtc(16, 8, 4.0),
        F::RgbPvrtc4bppV1 | F::RgbaPvrtc4bppV1 => pvrtc(8, 8, 2.0),

        F::RgbaAstc5x4 => blocks(5, 4, 16.0),
        F::RgbaAstc5x5 => blocks(5, 5, 16.0),
        F::RgbaAstc6x5 => blocks(6, 5, 16.0),
        F::RgbaAstc6x6 => blocks(6, 6, 16.0),
        F::RgbaAstc8x5 => blocks(8, 5, 16.0),
        F::RgbaAstc8x6 => blocks(8, 6, 16.0),
        F::RgbaAstc8x8 => blocks(8, 8, 16.0),
        F::RgbaAstc10x5 => blocks(10, 5, 16.0),
        F::RgbaAstc10x6 => blocks(10, 6, 16.0),
        F::RgbaAstc10x8 => blocks(10, 8, 16.0),
        F::RgbaAstc10x10 => blocks(10, 10, 16.0),
        F::RgbaAstc12x10 => blocks(12, 10, 16.0),
        F::RgbaAstc12x12 => blocks(12, 12, 16.0),

        F::Depth | F::DepthStencil | F::RgbInteger => {
            return Err(Error::UnsupportedFormat {
                what: "TextureUtils texture format",
                value: format!("{format:?}"),
            })
        }
    })
}
