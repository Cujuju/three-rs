//! `UTIF.toRGBA8()`.

use super::ifd::{Ifd, Tag};
use super::{
    error, unsupported, Image, LOADER, PHOTOMETRIC_RGB, PHOTOMETRIC_WHITE_IS_ZERO,
    PHOTOMETRIC_YCBCR,
};
use crate::error::Error;
use crate::loaders::byte_view::image_buffer;

const BLACK_IS_ZERO: u32 = 1;
const PALETTE: u32 = 3;
const CMYK: u32 = 5;
const LOG_LUV: u32 = 32845;
/// The `SampleFormat` of floats.
const FLOAT: u32 = 3;

/// The sRGB transfer function.
fn gamma(x: f64) -> f64 {
    if x < 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// `~~( 0.5 + x )` stored in a `Uint8Array`, which wraps.
fn round(x: f64) -> u8 {
    if x.is_finite() {
        (0.5 + x) as i64 as u8
    } else {
        0
    }
}

impl Image {
    /// Sample `index` of row `y`, of up to 16 bits.
    fn sample(&self, y: usize, index: usize) -> u16 {
        let row = &self.data[y * self.row_bytes..][..self.row_bytes];
        match self.bits {
            16 => u16::from_le_bytes([row[index * 2], row[index * 2 + 1]]),
            8 => u16::from(row[index]),
            bits => {
                let bit = index * bits;
                let byte = u16::from(row[bit / 8]);
                byte >> (8 - bits - bit % 8) & ((1 << bits) - 1)
            }
        }
    }

    fn float(&self, index: usize) -> f64 {
        f64::from(f32::from_le_bytes(self.data.as_chunks().0[index]))
    }

    /// A sample as eight bits.
    fn byte(&self, y: usize, index: usize) -> u8 {
        let sample = self.sample(y, index);
        match self.bits {
            16 => (sample >> 8) as u8,
            8 => sample as u8,
            bits => (sample * (255 / ((1 << bits) - 1))) as u8,
        }
    }
}

/// The image as 8-bit RGBA.
pub(super) fn convert(image: &Image, ifd: &Ifd) -> Result<Vec<u8>, Error> {
    let Image {
        width,
        height,
        bits,
        samples,
        photometric,
        ..
    } = *image;
    let bits_unsupported = || unsupported("TIFF bits per sample", bits);
    let samples_unsupported = || unsupported("TIFF samples per pixel", samples);
    if photometric == PHOTOMETRIC_YCBCR {
        return ycbcr(image, ifd);
    }
    if !matches!(bits, 1 | 2 | 4 | 8 | 16 | 32) {
        return Err(bits_unsupported());
    }

    let texel: Box<dyn Fn(usize, usize) -> [u8; 4]> = match (photometric, bits) {
        (PHOTOMETRIC_WHITE_IS_ZERO, ..=16) => Box::new(|x, y| {
            let value = 255 - image.byte(y, x * samples);
            [value, value, value, 255]
        }),
        (BLACK_IS_ZERO, ..=16) => Box::new(|x, y| {
            let value = image.byte(y, x * samples);
            [value, value, value, 255]
        }),
        (BLACK_IS_ZERO, 32) if ifd.first(Tag::SampleFormat) == Some(FLOAT) => Box::new(|x, y| {
            let value = round(255.0 * image.float((y * width + x) * samples));
            [value, value, value, 255]
        }),
        (PHOTOMETRIC_RGB, 8) if samples == 1 => Box::new(|x, y| {
            let value = image.byte(y, x);
            [value, value, value, 255]
        }),
        (PHOTOMETRIC_RGB, 8 | 16) if samples >= 3 => Box::new(|x, y| {
            let byte = |i: usize| image.byte(y, x * samples + i);
            let alpha = if samples > 3 { byte(3) } else { 255 };
            [byte(0), byte(1), byte(2), alpha]
        }),
        (PHOTOMETRIC_RGB, 32) if matches!(samples, 3 | 4) => Box::new(|x, y| {
            // Through UTIF's table of 65536 gamma corrected values.
            let byte = |i: usize| {
                let value = image.float((y * width + x) * samples + i);
                let index = (0.5 + value.clamp(0.0, 1.0) * 65535.0) as u16;
                let corrected = gamma(f64::from(index) / 65535.0) as f32;
                round(f64::from(corrected) * 255.0)
            };
            let alpha = if samples == 4 { byte(3) } else { 255 };
            [byte(0), byte(1), byte(2), alpha]
        }),
        (PALETTE, ..=8) => {
            let alpha = bits == 8 && samples > 1 && ifd.first(Tag::ExtraSamples).unwrap_or(0) != 0;
            Box::new(move |x, y| {
                let index = usize::from(image.sample(y, x * samples));
                let colour = |plane: usize| {
                    let entry = ifd.get(Tag::ColorMap, (plane << bits) + index);
                    (entry.unwrap_or(0) >> 8) as u8
                };
                let alpha = if alpha {
                    image.byte(y, x * samples + 1)
                } else {
                    255
                };
                [colour(0), colour(1), colour(2), alpha]
            })
        }
        (CMYK, 8) if samples >= 4 => Box::new(|x, y| {
            let ink = |i: usize| f64::from(255 - image.byte(y, x * samples + i));
            let black = ink(3) * (1.0 / 255.0);
            let alpha = if samples > 4 {
                image.byte(y, x * samples + 4)
            } else {
                255
            };
            let [r, g, b] = [0, 1, 2].map(|i| round(ink(i) * black));
            [r, g, b, alpha]
        }),
        (LOG_LUV, 16) if samples == 3 => {
            Box::new(|x, y| log_luv([0, 1, 2].map(|i| image.sample(y, x * samples + i))))
        }
        (PHOTOMETRIC_RGB, 8 | 16 | 32) | (CMYK, 8) | (LOG_LUV, 16) => {
            return Err(samples_unsupported())
        }
        (
            PHOTOMETRIC_WHITE_IS_ZERO | BLACK_IS_ZERO | PHOTOMETRIC_RGB | PALETTE | CMYK | LOG_LUV,
            _,
        ) => return Err(bits_unsupported()),
        _ => return Err(unsupported("TIFF photometric interpretation", photometric)),
    };

    let mut out = image_buffer(LOADER, &[width, height, 4], 0)?;
    for (i, out) in out.as_chunks_mut().0.iter_mut().enumerate() {
        *out = texel(i % width, i / width);
    }
    Ok(out)
}

/// A LogLuv texel. Colours outside sRGB are clamped, where UTIF's wrap.
fn log_luv([luminance, u, v]: [u16; 3]) -> [u8; 4] {
    let luminance = ((f64::from(luminance) + 0.5) / 256.0 - 64.0).exp2();
    let [u, v] = [u, v].map(|c| (f64::from(c >> 8) + 0.5) / 410.0);
    let x = (9.0 * u) / (6.0 * u - 16.0 * v + 12.0);
    let y = (4.0 * v) / (6.0 * u - 16.0 * v + 12.0);
    let (x, y, z) = (x * luminance / y, luminance, (1.0 - x - y) * luminance / y);
    let [r, g, b] = [
        2.690 * x - 1.276 * y - 0.414 * z,
        -1.022 * x + 1.978 * y + 0.044 * z,
        0.061 * x - 0.224 * y + 1.163 * z,
    ]
    .map(|colour| (gamma(colour.min(1.0)) * 255.0) as u8);
    [r, g, b, 255]
}

/// Uncompressed YCbCr: each strip as units of `across` by `down` luminances
/// and their shared chroma.
fn ycbcr(image: &Image, ifd: &Ifd) -> Result<Vec<u8>, Error> {
    let (width, height) = (image.width, image.height);
    if (image.bits, image.samples) != (8, 3) {
        return Err(unsupported("TIFF YCbCr bits per sample", image.bits));
    }
    let subsampling = |index: usize| ifd.get(Tag::YcbcrSubsampling, index).unwrap_or(2) as usize;
    let (across, down) = (subsampling(0), subsampling(1));
    if !matches!(across, 1 | 2 | 4) || !matches!(down, 1 | 2 | 4) {
        return Err(error("invalid YCbCr subsampling"));
    }
    let rows = ifd.first(Tag::RowsPerStrip).filter(|rows| *rows > 0);
    let rows = rows.map_or(height, |rows| (rows as usize).min(height));

    let unit = across * down + 2;
    let mut out = image_buffer(LOADER, &[width, height, 4], 0)?;
    for (i, out) in out.as_chunks_mut().0.iter_mut().enumerate() {
        let (x, y) = (i % width, i / width);
        let strip = &image.data[y / rows * rows * image.row_bytes..];
        let line = y % rows;
        let at = (line / down * width.div_ceil(across) + x / across) * unit;
        let byte = |i: usize| i32::from(strip.get(at + i).copied().unwrap_or(0));
        let y = byte(line % down * across + x % across);
        let cb = byte(unit - 2) - 128;
        let cr = byte(unit - 1) - 128;
        let r = y + (cr >> 2) + (cr >> 3) + (cr >> 5);
        let g = y
            - ((cb >> 2) + (cb >> 4) + (cb >> 5))
            - ((cr >> 1) + (cr >> 3) + (cr >> 4) + (cr >> 5));
        let b = y + cb + (cb >> 1) + (cb >> 2) + (cb >> 6);
        *out = [r, g, b, 255].map(|colour| colour.clamp(0, 255) as u8);
    }
    Ok(out)
}
