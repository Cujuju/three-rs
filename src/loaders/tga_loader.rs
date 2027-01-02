//! Port of `three.js/examples/jsm/loaders/TGALoader.js`: indexed, true-colour
//! and grey Targa images, raw or run-length encoded, from any of the four
//! origins.
//!
//! A file that stops early decodes as if zeros followed, as reading past a
//! `Uint8Array` does upstream. Upstream's own length checks never fire: they
//! read `length` off an `ArrayBuffer`, which has none.

use std::path::Path;

use super::byte_view::image_buffer;
use super::loader::LoaderSettings;
use crate::error::Error;
use crate::textures::{MinFilter, Texture, TextureFilter};

const LOADER: &str = "TGALoader";

const HEADER_BYTES: usize = 18;

const TYPE_NO_DATA: u8 = 0;
const TYPE_INDEXED: u8 = 1;
const TYPE_RGB: u8 = 2;
const TYPE_GREY: u8 = 3;
const TYPE_RLE_INDEXED: u8 = 9;
const TYPE_RLE_RGB: u8 = 10;
const TYPE_RLE_GREY: u8 = 11;

/// `flags` bit 4: the first pixel is at the right.
const FLAG_RIGHT: u8 = 0x10;
/// `flags` bit 5: the first pixel is at the top.
const FLAG_TOP: u8 = 0x20;

const MAX_PALETTE_ENTRIES: u16 = 256;
const PALETTE_ENTRY_BITS: u8 = 24;
const PALETTE_ENTRY_BYTES: usize = 3;

/// `TGALoader.parse()`'s return value, less its constants (`flipY: true`,
/// `generateMipmaps: true`, `minFilter: LinearMipmapLinearFilter`).
#[derive(Clone, Debug)]
pub struct TgaTexData {
    /// RGBA8 rows, top row first.
    pub data: Vec<u8>,
    /// The image width, in texels.
    pub width: u32,
    /// The image height, in texels.
    pub height: u32,
}

/// `new TGALoader()`.
#[derive(Clone, Debug, Default)]
pub struct TgaLoader {
    pub(super) settings: LoaderSettings,
}

struct Header {
    id_length: u8,
    colormap_type: u8,
    image_type: u8,
    colormap_index: u16,
    colormap_length: u16,
    colormap_size: u8,
    width: u16,
    height: u16,
    pixel_size: u8,
    flags: u8,
}

fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

/// `data[ index ]`, with the zero that `undefined` becomes in a typed array.
fn at(data: &[u8], index: usize) -> u8 {
    data.get(index).copied().unwrap_or(0)
}

impl Header {
    fn read(buffer: &[u8]) -> Result<Self, Error> {
        let bytes = buffer
            .first_chunk::<HEADER_BYTES>()
            .ok_or_else(|| error("Not enough data to contain header."))?;
        let short = |offset: usize| u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        let header = Self {
            id_length: bytes[0],
            colormap_type: bytes[1],
            image_type: bytes[2],
            colormap_index: short(3),
            colormap_length: short(5),
            colormap_size: bytes[7],
            width: short(12),
            height: short(14),
            pixel_size: bytes[16],
            flags: bytes[17],
        };
        header.check()?;
        Ok(header)
    }

    /// `tgaCheckHeader( header )`.
    fn check(&self) -> Result<(), Error> {
        match self.image_type {
            TYPE_INDEXED | TYPE_RLE_INDEXED => {
                if self.colormap_length > MAX_PALETTE_ENTRIES
                    || self.colormap_size != PALETTE_ENTRY_BITS
                    || self.colormap_type != 1
                {
                    return Err(error("Invalid type colormap data for indexed type."));
                }
            }
            TYPE_RGB | TYPE_GREY | TYPE_RLE_RGB | TYPE_RLE_GREY => {
                if self.colormap_type != 0 {
                    return Err(error("Invalid type colormap data for colormap type."));
                }
            }
            TYPE_NO_DATA => return Err(error("No data.")),
            other => return Err(error(format!("Invalid type {other}"))),
        }
        if self.width == 0 || self.height == 0 {
            return Err(error("Invalid image size."));
        }
        if !matches!(self.pixel_size, 8 | 16 | 24 | 32) {
            return Err(error(format!("Invalid pixel size {}", self.pixel_size)));
        }
        if self.is_grey() && !matches!(self.pixel_size, 8 | 16) {
            return Err(error("Format not supported."));
        }
        Ok(())
    }

    fn is_rle(&self) -> bool {
        matches!(
            self.image_type,
            TYPE_RLE_INDEXED | TYPE_RLE_RGB | TYPE_RLE_GREY
        )
    }

    fn is_indexed(&self) -> bool {
        matches!(self.image_type, TYPE_INDEXED | TYPE_RLE_INDEXED)
    }

    fn is_grey(&self) -> bool {
        matches!(self.image_type, TYPE_GREY | TYPE_RLE_GREY)
    }

    /// One pixel as RGBA. `pixel` is at least `pixel_size / 8` bytes.
    fn rgba(&self, pixel: &[u8], palette: &[u8]) -> [u8; 4] {
        match (self.pixel_size, self.is_grey()) {
            (8, true) => [pixel[0], pixel[0], pixel[0], u8::MAX],
            (_, true) => [pixel[0], pixel[0], pixel[0], pixel[1]],
            (8, false) => {
                // The file leaves out the entries before `colormap_index`.
                let index = usize::from(pixel[0]).checked_sub(self.colormap_index.into());
                let channel = |i| index.map_or(0, |n| at(palette, n * PALETTE_ENTRY_BYTES + i));
                [channel(2), channel(1), channel(0), u8::MAX]
            }
            // A1R5G5B5, with the attribute bit meaning transparent.
            (16, false) => {
                let color = u16::from_le_bytes([pixel[0], pixel[1]]);
                [
                    ((color & 0x7c00) >> 7) as u8,
                    ((color & 0x03e0) >> 2) as u8,
                    ((color & 0x001f) << 3) as u8,
                    if color & 0x8000 != 0 { 0 } else { u8::MAX },
                ]
            }
            (24, false) => [pixel[2], pixel[1], pixel[0], u8::MAX],
            _ => [pixel[2], pixel[1], pixel[0], pixel[3]],
        }
    }
}

/// The run-length branch of `tgaParse()`.
fn decode_rle(data: &[u8], pixel_bytes: usize, total: usize) -> Result<Vec<u8>, Error> {
    let mut pixels = Vec::with_capacity(total.min(data.len()));
    let mut offset = 0;
    while pixels.len() < total {
        if offset >= data.len() {
            pixels.resize(total, 0);
            break;
        }
        let packet = data[offset];
        offset += 1;
        let count = usize::from(packet & 0x7f) + 1;
        if packet & 0x80 != 0 {
            if pixels.len() + count * pixel_bytes > total {
                return Err(error("a run extends past the end of the image"));
            }
            for _ in 0..count {
                pixels.extend((0..pixel_bytes).map(|i| at(data, offset + i)));
            }
            offset += pixel_bytes;
        } else {
            let length = count * pixel_bytes;
            pixels.extend((0..length).map(|i| at(data, offset + i)));
            offset += length;
        }
    }
    pixels.truncate(total);
    Ok(pixels)
}

impl TgaLoader {
    /// `new TGALoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url )`: the `DataTexture` `DataTextureLoader` builds, with
    /// `flipY`, a generated mip chain and linear filters.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Texture, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.texture(&bytes))
    }

    /// What [`load`](Self::load) makes of a file's bytes.
    pub(super) fn texture(&self, bytes: &[u8]) -> Result<Texture, Error> {
        let image = self.parse(bytes)?;
        let texture = Texture::data_rgba8(image.width, image.height, image.data);
        texture.set_flip_y(true);
        texture.set_generate_mipmaps(true);
        texture.set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);
        Ok(texture)
    }

    /// `TGALoader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<TgaTexData, Error> {
        let header = Header::read(buffer)?;
        let (width, height) = (usize::from(header.width), usize::from(header.height));
        let pixel_bytes = usize::from(header.pixel_size / 8);

        let mut data = image_buffer(LOADER, &[width, height, 4], 0)?;
        let mut body = buffer
            .get(HEADER_BYTES + usize::from(header.id_length)..)
            .unwrap_or_default();
        let mut palette: &[u8] = &[];
        if header.is_indexed() {
            let length = usize::from(header.colormap_length) * PALETTE_ENTRY_BYTES;
            (palette, body) = body.split_at(length.min(body.len()));
        }

        let decoded;
        let pixels = if header.is_rle() {
            decoded = decode_rle(body, pixel_bytes, width * height * pixel_bytes)?;
            &decoded[..]
        } else if header.is_indexed() {
            // Upstream takes one byte a pixel here whatever the pixel size.
            &body[..body.len().min(width * height)]
        } else {
            body
        };

        for i in 0..width * height {
            let mut pixel = [0; 4];
            for (k, byte) in pixel.iter_mut().enumerate().take(pixel_bytes) {
                *byte = at(pixels, i * pixel_bytes + k);
            }
            let (column, row) = (i % width, i / width);
            let x = if header.flags & FLAG_RIGHT != 0 {
                width - 1 - column
            } else {
                column
            };
            let y = if header.flags & FLAG_TOP != 0 {
                row
            } else {
                height - 1 - row
            };
            let texel = (x + width * y) * 4;
            data[texel..texel + 4].copy_from_slice(&header.rgba(&pixel, palette));
        }

        Ok(TgaTexData {
            data,
            width: width as u32,
            height: height as u32,
        })
    }
}
