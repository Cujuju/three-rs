//! Port of `three.js/examples/jsm/loaders/TIFFLoader.js` and the parts of its
//! `libs/utif.module.js` (UTIF.js) that reach the texture: the first image of
//! the file, converted to 8-bit RGBA.
//!
//! Where UTIF misreads a valid file, this reads it by the format: grayscale
//! JPEG, 2-bit white-is-zero and 4-bit grayscale, 16-bit samples with extra
//! channels, big-endian floats, little-endian LogLuv and any YCbCr
//! subsampling. What UTIF would turn into a blank or garbled image is an
//! error: camera raw data and its codecs, separate planes and old-style JPEG
//! without its own header. As upstream, an image the file cuts short is blank
//! from there on.

mod codecs;
mod fax;
mod ifd;
mod jpeg;
mod rgba;

use std::path::Path;

use super::loader::{impl_loader, LoaderBase};
use super::{image_buffer, inflate::unzlib, MAX_DECODED_BYTES};
use super::{DataTextureLoader, TexData, TexelData};
use crate::error::Error;
use crate::textures::{MinFilter, Texture};
use ifd::{Ifd, Tag};

const LOADER: &str = "TIFFLoader";

fn error(reason: impl Into<String>) -> Error {
    Error::TextureLoader {
        loader: LOADER,
        reason: reason.into(),
    }
}

fn unsupported(what: &'static str, value: impl ToString) -> Error {
    Error::UnsupportedFormat {
        what,
        value: value.to_string(),
    }
}

/// `TIFFLoader.parse()`'s return value, less the fields that are constants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TiffTexData {
    /// 8-bit RGBA texels, top row first.
    pub data: Vec<u8>,
    /// The width, in texels.
    pub width: u32,
    /// The height, in texels.
    pub height: u32,
}

/// `new TIFFLoader()`.
#[derive(Debug, Clone, Default)]
pub struct TiffLoader {
    base: LoaderBase,
}

impl_loader!(TiffLoader);

impl DataTextureLoader for TiffLoader {
    fn parse_tex_data(&self, buffer: &[u8]) -> Result<TexData, Error> {
        let image = self.parse(buffer)?;
        Ok(TexData {
            flip_y: Some(true),
            min_filter: Some(MinFilter::LinearMipmapLinear),
            generate_mipmaps: Some(false),
            ..TexData::new(image.width, image.height, TexelData::Rgba8(image.data))
        })
    }
}

impl TiffLoader {
    /// `new TIFFLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url )`. As upstream the colour space is left unset.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Texture, Error> {
        self.load_data_texture(path.as_ref())
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<TiffTexData, Error> {
        let ifd = Ifd::read(buffer)?;
        let image = decode_image(buffer, &ifd)?;
        Ok(TiffTexData {
            data: rgba::convert(&image, &ifd)?,
            width: image.width as u32,
            height: image.height as u32,
        })
    }
}

/// An image's samples, decompressed; 16- and 32-bit ones are little-endian.
struct Image {
    width: usize,
    height: usize,
    bits: usize,
    samples: usize,
    photometric: u32,
    /// Bytes in a row, which starts on a whole byte.
    row_bytes: usize,
    data: Vec<u8>,
}

/// How strips and tiles are stored.
struct Layout<'a> {
    ifd: &'a Ifd<'a>,
    compression: u32,
    bits: usize,
    samples: usize,
}

const RGBA_BYTES: usize = 4;
const PHOTOMETRIC_WHITE_IS_ZERO: u32 = 0;
const PHOTOMETRIC_RGB: u32 = 2;
const PHOTOMETRIC_YCBCR: u32 = 6;
const COMPRESSION_NONE: u32 = 1;
const COMPRESSION_OLD_JPEG: u32 = 6;
const COMPRESSION_JPEG: u32 = 7;
const COMPRESSION_LOGLUV: u32 = 34676;

/// `UTIF.decodeImage()`.
fn decode_image(file: &[u8], ifd: &Ifd) -> Result<Image, Error> {
    let size = |tag: Tag| ifd.first(tag).filter(|size| *size > 0);
    let (width, height) = size(Tag::Width)
        .zip(size(Tag::Height))
        .map(|(width, height)| (width as usize, height as usize))
        .ok_or_else(|| error("the first image has no size"))?;
    let bits = ifd.first(Tag::BitsPerSample).unwrap_or(1).min(32) as usize;
    let compression = ifd.first(Tag::Compression).unwrap_or(COMPRESSION_NONE);
    let mut photometric = ifd.first(Tag::Photometric).unwrap_or(match bits {
        1 => PHOTOMETRIC_WHITE_IS_ZERO,
        _ => PHOTOMETRIC_RGB,
    });
    let samples = ifd.first(Tag::SamplesPerPixel).unwrap_or(1) as usize;
    if samples == 0 || bits == 0 {
        return Err(error("a texel has no samples"));
    }
    if ifd.first(Tag::PlanarConfiguration) == Some(2) && samples > 1 {
        return Err(unsupported("TIFF planar configuration", 2));
    }
    if let Some(predictor) = ifd.first(Tag::Predictor).filter(|p| !matches!(p, 1 | 2)) {
        return Err(unsupported("TIFF predictor", predictor));
    }

    let row_bytes = |columns: usize| {
        let bits = columns.checked_mul(samples)?.checked_mul(bits)?;
        Some(bits.div_ceil(8))
    };
    let too_large = || error("the image is too large");
    let row = row_bytes(width).ok_or_else(too_large)?;
    // The RGBA result must fit too.
    let rgba = width
        .checked_mul(RGBA_BYTES)
        .and_then(|row| row.checked_mul(height));
    if rgba.is_none_or(|bytes| bytes > MAX_DECODED_BYTES) {
        return Err(too_large());
    }
    let mut data = image_buffer(&[row, height], 0).ok_or_else(too_large)?;

    let layout = Layout {
        ifd,
        compression,
        bits,
        samples,
    };
    if let Some(tile_width) = size(Tag::TileWidth) {
        if photometric == PHOTOMETRIC_YCBCR
            && !matches!(compression, COMPRESSION_JPEG | COMPRESSION_OLD_JPEG)
        {
            return Err(unsupported("TIFF tiles of photometric", photometric));
        }
        let tile_width = tile_width as usize;
        let tile_height = size(Tag::TileHeight).ok_or_else(|| error("a tile has no height"))?;
        let tile_height = tile_height as usize;
        let tile_row = row_bytes(tile_width).ok_or_else(|| error("a tile is too large"))?;
        let across = width.div_ceil(tile_width);
        for index in 0..across * height.div_ceil(tile_height) {
            let (x, y) = (index % across * tile_width, index / across * tile_height);
            let source = ifd.chunk(file, Tag::TileOffsets, Tag::TileByteCounts, index)?;
            // Tiles are padded past the edges, so this many rows are used.
            let rows = tile_height.min(height - y);
            let mut tile =
                image_buffer(&[tile_row, rows], 0).ok_or_else(|| error("a tile is too large"))?;
            let whole = tile_row.saturating_mul(tile_height);
            layout.decompress(source, &mut tile, whole, tile_width, rows)?;
            let left = row_bytes(x).unwrap_or(row);
            let used = tile_row.min(row - left);
            for (line, tile) in tile.chunks_exact(tile_row).enumerate() {
                let at = (y + line) * row + left;
                data[at..at + used].copy_from_slice(&tile[..used]);
            }
        }
    } else {
        let rows = size(Tag::RowsPerStrip).map_or(height, |rows| (rows as usize).min(height));
        for (index, strip) in data.chunks_mut(row * rows).enumerate() {
            let lines = strip.len() / row;
            let source = if compression == COMPRESSION_NONE {
                ifd.raw_chunk(file, Tag::StripOffsets, index, strip.len())?
            } else {
                ifd.chunk(file, Tag::StripOffsets, Tag::StripByteCounts, index)?
            };
            layout.decompress(source, strip, row * rows, width, lines)?;
        }
    }

    // The JPEG decoder has already converted to RGB.
    if photometric == PHOTOMETRIC_YCBCR
        && matches!(compression, COMPRESSION_JPEG | COMPRESSION_OLD_JPEG)
    {
        photometric = PHOTOMETRIC_RGB;
    }
    Ok(Image {
        width,
        height,
        bits,
        samples,
        photometric,
        row_bytes: row,
        data,
    })
}

impl Layout<'_> {
    /// `UTIF.decode._decompress()`: one strip or tile, `columns` by `lines`.
    /// `whole` is its size with the rows past the image some writers keep.
    fn decompress(
        &self,
        source: &[u8],
        out: &mut [u8],
        whole: usize,
        columns: usize,
        lines: usize,
    ) -> Result<(), Error> {
        let reversed = self.ifd.first(Tag::FillOrder) == Some(2);
        match self.compression {
            COMPRESSION_NONE => codecs::copy(source, out),
            2 => fax::group2(source, reversed, out, columns),
            3 => {
                let options = self.ifd.first(Tag::T4Options).unwrap_or(0);
                fax::group3(source, reversed, out, columns, options & 1 == 1);
            }
            4 => fax::group4(source, reversed, out, columns),
            5 => codecs::lzw(source, out),
            COMPRESSION_OLD_JPEG | COMPRESSION_JPEG => {
                if matches!(self.ifd.first(Tag::Photometric), Some(32803 | 34892)) {
                    return Err(unsupported("TIFF compression", "lossless JPEG"));
                }
                if self.bits != 8 {
                    return Err(unsupported("TIFF JPEG bits per sample", self.bits));
                }
                let tables = self.ifd.bytes(Tag::JpegTables).unwrap_or(&[]);
                let rgb = self.ifd.first(Tag::Photometric) == Some(PHOTOMETRIC_RGB);
                jpeg::decode(tables, source, rgb)?.store(out, columns, lines, self.samples)?;
            }
            8 | 32946 => {
                let bytes = unzlib(source, whole.min(MAX_DECODED_BYTES), LOADER)?;
                codecs::copy(&bytes, out);
            }
            32773 => codecs::pack_bits(source, out),
            32809 => codecs::thunder(source, out),
            COMPRESSION_LOGLUV => {
                if (self.bits, self.samples) != (16, 3) {
                    return Err(unsupported("TIFF LogLuv bits per sample", self.bits));
                }
                codecs::log_luv(source, out, columns);
            }
            compression => return Err(unsupported("TIFF compression", compression)),
        }

        // Samples become little-endian, except bytes LogLuv already ordered.
        if self.ifd.big_endian && self.compression != COMPRESSION_LOGLUV {
            match self.bits {
                16 => out
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .for_each(|b| b.reverse()),
                32 => out
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|b| b.reverse()),
                _ => {}
            }
        }
        if self.ifd.first(Tag::Predictor) == Some(2) {
            let row = (columns * self.samples * self.bits).div_ceil(8);
            for line in out.chunks_exact_mut(row).take(lines) {
                self.add_differences(line)?;
            }
        }
        Ok(())
    }

    /// Horizontal differencing: each sample is relative to the last texel's.
    fn add_differences(&self, line: &mut [u8]) -> Result<(), Error> {
        let back = self.samples * self.bits / 8;
        match self.bits {
            8 => {
                for i in back..line.len() {
                    line[i] = line[i].wrapping_add(line[i - back]);
                }
            }
            16 => {
                for i in (back..line.len()).step_by(2) {
                    let word = |at: usize| u16::from_le_bytes([line[at], line[at + 1]]);
                    let sum = word(i).wrapping_add(word(i - back));
                    line[i..i + 2].copy_from_slice(&sum.to_le_bytes());
                }
            }
            bits => return Err(unsupported("TIFF predictor bits per sample", bits)),
        }
        Ok(())
    }
}
