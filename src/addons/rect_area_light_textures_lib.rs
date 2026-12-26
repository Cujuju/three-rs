//! Port of `three.js/examples/jsm/lights/RectAreaLightTexturesLib.js` — the
//! 64×64 Linearly Transformed Cosines (LTC) BRDF lookup tables for
//! [`RectAreaLight`](crate::lights::RectAreaLight).
//!
//! Reference: Eric Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt,
//! *Real-Time Polygonal-Light Shading with Linearly Transformed Cosines*
//! (`https://github.com/selfshadow/ltc_code/tree/master/fit/results/ltc.js`).
//!
//! `ltc_tables.bin.zst` next to this file holds the seven non-constant
//! `f32` channels from three.js commit `5f610f5`
//! `examples/jsm/lights/RectAreaLightTexturesLib.js` (`LTC_FLOAT_1` and
//! `LTC_FLOAT_2`, each 64×64×4 `f32`):
//!
//! 1. Collect 7 channel planes of 4,096 `f32` values (28,672 floats,
//!    114,688 bytes) in channel-major order: `LTC_MAT_1` R, G, B, A followed
//!    by `LTC_MAT_2` R, G, A (`LTC_MAT_2` B is omitted because every texel
//!    is identically `+0.0f32`). Within each plane, texels stay in three.js's
//!    flat row-major order `0..4096`.
//! 2. Encode each `f32` in IEEE-754 little-endian (`to_le_bytes`) and
//!    transpose into 4 contiguous byte planes of 28,672 bytes each: all
//!    byte 0s (LSB), then byte 1s, byte 2s, and byte 3s (MSB).
//! 3. Compress the 114,688-byte buffer as a single Zstandard frame at level
//!    19 (`zstd -19`).
//!
//! Reversing these steps yields the exact `Float32Array` bytes three.js
//! uploads for `LTC_FLOAT_1` and `LTC_FLOAT_2`, and converting each element
//! with [`to_half_float`](crate::extras::data_utils::to_half_float) yields
//! the exact `Uint16Array` bytes for `LTC_HALF_1` and `LTC_HALF_2`.

use std::cell::RefCell;

use ruzstd::io::Read as _;

use crate::extras::data_utils::to_half_float;
use crate::textures::{MinFilter, Texture};

/// Side length of each square LTC lookup table.
const LUT_SIZE: u32 = 64;
/// Texels per table (`64 * 64`).
const TEXEL_COUNT: usize = (LUT_SIZE * LUT_SIZE) as usize;
/// Four RGBA channels of `LTC_MAT_1` plus three non-zero channels (R, G, A)
/// of `LTC_MAT_2`.
const STORED_CHANNELS: usize = 7;
/// Total `f32` values stored in `ltc_tables.bin.zst`.
const STORED_FLOATS: usize = STORED_CHANNELS * TEXEL_COUNT;
/// Uncompressed byte length of `ltc_tables.bin.zst`.
const UNCOMPRESSED_BYTES: usize = STORED_FLOATS * 4;

const LTC_TABLES_ZST: &[u8] = include_bytes!("ltc_tables.bin.zst");

/// `class RectAreaLightTexturesLib` — the four 64×64 LTC lookup textures
/// (`LTC_FLOAT_1`, `LTC_FLOAT_2`, `LTC_HALF_1`, `LTC_HALF_2`).
///
/// [`init`](Self::init) builds and caches the textures once per thread so
/// repeated calls share the same texture handles and GPU uploads.
#[derive(Clone, Debug)]
pub struct RectAreaLightTexturesLib {
    /// First LTC FP32 lookup texture (`64×64`, `rgba32float`, linear mag /
    /// nearest min, clamp to edge).
    pub ltc_float_1: Texture,
    /// Second LTC FP32 lookup texture (`64×64`, `rgba32float`, linear mag /
    /// nearest min, clamp to edge).
    pub ltc_float_2: Texture,
    /// First LTC FP16 lookup texture (`64×64`, `rgba16float`, linear mag /
    /// nearest min, clamp to edge).
    pub ltc_half_1: Texture,
    /// Second LTC FP16 lookup texture (`64×64`, `rgba16float`, linear mag /
    /// nearest min, clamp to edge).
    pub ltc_half_2: Texture,
}

impl RectAreaLightTexturesLib {
    /// `RectAreaLightTexturesLib.init()` — returns the four LTC lookup
    /// textures, lazily decoded once per thread.
    pub fn init() -> Self {
        thread_local! {
            static CACHED: RefCell<Option<RectAreaLightTexturesLib>> = const { RefCell::new(None) };
        }
        CACHED.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = Some(build_tables());
            }
            slot.as_ref()
                .expect("three-rs: LTC tables slot was filled just above")
                .clone()
        })
    }
}

fn decode_ltc_floats() -> (Vec<f32>, Vec<f32>) {
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(LTC_TABLES_ZST)
        .expect("three-rs: built-in LTC zstd header is valid");
    let mut planes = vec![0u8; UNCOMPRESSED_BYTES];
    decoder
        .read_exact(&mut planes)
        .expect("three-rs: built-in LTC zstd payload matches expected length");

    let mut flat = vec![0.0f32; STORED_FLOATS];
    for (i, dst) in flat.iter_mut().enumerate() {
        let bytes = [
            planes[i],
            planes[STORED_FLOATS + i],
            planes[2 * STORED_FLOATS + i],
            planes[3 * STORED_FLOATS + i],
        ];
        *dst = f32::from_le_bytes(bytes);
    }

    let mut mat1 = vec![0.0f32; TEXEL_COUNT * 4];
    for i in 0..TEXEL_COUNT {
        mat1[i * 4] = flat[i];
        mat1[i * 4 + 1] = flat[TEXEL_COUNT + i];
        mat1[i * 4 + 2] = flat[2 * TEXEL_COUNT + i];
        mat1[i * 4 + 3] = flat[3 * TEXEL_COUNT + i];
    }

    let mut mat2 = vec![0.0f32; TEXEL_COUNT * 4];
    for i in 0..TEXEL_COUNT {
        mat2[i * 4] = flat[4 * TEXEL_COUNT + i];
        mat2[i * 4 + 1] = flat[5 * TEXEL_COUNT + i];
        // Channel 2 is identically 0.0 across all 4096 texels in three.js.
        mat2[i * 4 + 2] = 0.0;
        mat2[i * 4 + 3] = flat[6 * TEXEL_COUNT + i];
    }

    (mat1, mat2)
}

fn ltc_float_texture(data: &[f32]) -> Texture {
    let texture = Texture::data_rgba32float(LUT_SIZE, LUT_SIZE, data);
    // `new DataTexture( ..., LinearFilter, NearestFilter, 1 )`: mag is linear,
    // min is nearest.
    texture.set_min_filter(MinFilter::Nearest);
    texture
}

fn ltc_half_texture(data: &[f32]) -> Texture {
    let half: Vec<u16> = data.iter().map(|&x| to_half_float(x as f64)).collect();
    let texture = Texture::data_rgba16float(LUT_SIZE, LUT_SIZE, &half);
    texture.set_min_filter(MinFilter::Nearest);
    texture
}

fn build_tables() -> RectAreaLightTexturesLib {
    let (mat1, mat2) = decode_ltc_floats();
    RectAreaLightTexturesLib {
        ltc_float_1: ltc_float_texture(&mat1),
        ltc_float_2: ltc_float_texture(&mat2),
        ltc_half_1: ltc_half_texture(&mat1),
        ltc_half_2: ltc_half_texture(&mat2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::ColorSpace;
    use crate::textures::{TextureFilter, Wrapping};

    #[test]
    fn init_textures_have_three_js_descriptors_and_are_cached() {
        let a = RectAreaLightTexturesLib::init();
        let b = RectAreaLightTexturesLib::init();
        assert_eq!(a.ltc_float_1.id(), b.ltc_float_1.id());
        assert_eq!(a.ltc_float_2.id(), b.ltc_float_2.id());
        assert_eq!(a.ltc_half_1.id(), b.ltc_half_1.id());
        assert_eq!(a.ltc_half_2.id(), b.ltc_half_2.id());

        for (tex, expected_format, expected_bytes) in [
            (
                &a.ltc_float_1,
                wgpu::TextureFormat::Rgba32Float,
                64 * 64 * 16,
            ),
            (
                &a.ltc_float_2,
                wgpu::TextureFormat::Rgba32Float,
                64 * 64 * 16,
            ),
            (&a.ltc_half_1, wgpu::TextureFormat::Rgba16Float, 64 * 64 * 8),
            (&a.ltc_half_2, wgpu::TextureFormat::Rgba16Float, 64 * 64 * 8),
        ] {
            let inner = tex.borrow();
            assert_eq!((inner.width, inner.height), (64, 64));
            assert_eq!(inner.format, expected_format);
            assert!(!inner.flip_y);
            assert!(!inner.generate_mipmaps);
            assert_eq!(inner.wrap_s, Wrapping::ClampToEdge);
            assert_eq!(inner.wrap_t, Wrapping::ClampToEdge);
            assert_eq!(inner.mag_filter, TextureFilter::Linear);
            assert_eq!(inner.min_filter, MinFilter::Nearest);
            assert_eq!(inner.anisotropy, 1);
            assert_eq!(inner.color_space, ColorSpace::NoColorSpace);
            assert_eq!(inner.data.as_ref().unwrap().len(), expected_bytes);
            drop(inner);
            assert!(!tex.is_unfilterable());
        }

        // Spot-check first texel of LTC_MAT_1: [1, 0, 0, 2e-05]
        let f1_bytes = a.ltc_float_1.borrow().data.clone().unwrap();
        let f1: &[f32] = bytemuck::cast_slice(&f1_bytes);
        assert_eq!(f1[0], 1.0);
        assert_eq!(f1[1], 0.0);
        assert_eq!(f1[2], 0.0);
        assert_eq!(f1[3], 2e-5_f32);
        // Distinct non-zero payloads for all four buffers.
        let f2_bytes = a.ltc_float_2.borrow().data.clone().unwrap();
        let h1_bytes = a.ltc_half_1.borrow().data.clone().unwrap();
        let h2_bytes = a.ltc_half_2.borrow().data.clone().unwrap();
        assert_ne!(f1_bytes, f2_bytes);
        assert_ne!(h1_bytes, h2_bytes);
    }
}
