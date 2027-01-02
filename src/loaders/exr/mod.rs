// Referred to the original Industrial Light & Magic OpenEXR implementation and the TinyEXR / Syoyo Fujita
// implementation, so I have preserved their copyright notices.

// /*
// Copyright (c) 2014 - 2017, Syoyo Fujita
// All rights reserved.

// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//     * Redistributions of source code must retain the above copyright
//       notice, this list of conditions and the following disclaimer.
//     * Redistributions in binary form must reproduce the above copyright
//       notice, this list of conditions and the following disclaimer in the
//       documentation and/or other materials provided with the distribution.
//     * Neither the name of the Syoyo Fujita nor the
//       names of its contributors may be used to endorse or promote products
//       derived from this software without specific prior written permission.

// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
// ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
// WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL <COPYRIGHT HOLDER> BE LIABLE FOR ANY
// DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
// (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
// LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
// ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
// SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
// */
// // TinyEXR contains some OpenEXR code, which is licensed under ------------

// ///////////////////////////////////////////////////////////////////////////
// //
// // Copyright (c) 2002, Industrial Light & Magic, a division of Lucas
// // Digital Ltd. LLC
// //
// // All rights reserved.
// //
// // Redistribution and use in source and binary forms, with or without
// // modification, are permitted provided that the following conditions are
// // met:
// // *       Redistributions of source code must retain the above copyright
// // notice, this list of conditions and the following disclaimer.
// // *       Redistributions in binary form must reproduce the above
// // copyright notice, this list of conditions and the following disclaimer
// // in the documentation and/or other materials provided with the
// // distribution.
// // *       Neither the name of Industrial Light & Magic nor the names of
// // its contributors may be used to endorse or promote products derived
// // from this software without specific prior written permission.
// //
// // THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// // "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// // LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// // A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// // OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// // SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// // LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// // DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// // THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// // (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// // OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
// //
// ///////////////////////////////////////////////////////////////////////////

// // End of OpenEXR license -------------------------------------------------

//! Port of `three.js/examples/jsm/loaders/EXRLoader.js`: the OpenEXR decoder.
//!
//! Reads scanline, tiled (the largest level), multi-part scanline and deep
//! scanline files, in every compression upstream decodes. As upstream, rows
//! come out bottom to top and `flipY` stays false.
//!
//! Where upstream misreads a valid file, this reads it by the format:
//! channels of different pixel types may be mixed, `UINT` channels that are
//! not shown are stepped over, DWA files may hold several lossy, run length
//! or deflated planes, and deep blocks may be stored uncompressed. Tiled parts
//! of multi-part files, deep tiles and subsampled channels outside B44 decode
//! to noise upstream and are errors here.

mod block;
mod dwa;
mod header;
mod huffman;
mod piz;
mod reader;

use std::borrow::Cow;
use std::path::Path;

use crate::error::Error;
use crate::extras::{from_half_float, to_half_float};
use crate::math::ColorSpace;
use crate::textures::{MinFilter, Texture, TextureFilter, TextureType};

use super::byte_view::{image_buffer, MAX_IMAGE_BYTES};
use super::hdr_loader::HdrData;
use super::loader::LoaderSettings;
pub use header::{
    ExrAttribute, ExrChannel, ExrCompression, ExrHeader, ExrLevelMode, ExrPixelType, ExrTiles,
};
use reader::Reader;

/// Bytes of one chunk table entry.
const CHUNK_OFFSET_BYTES: usize = 8;
/// The part number that starts each chunk of a multi-part file.
const PART_NUMBER_BYTES: usize = 4;
/// The most a deflate stream can expand by, which bounds the texels a file of
/// a given length can hold. A run length block's bound, 64, is below it.
const MAX_EXPANSION: usize = 1032;

fn error(reason: impl Into<String>) -> Error {
    Error::Exr {
        reason: reason.into(),
    }
}

/// Makes room in a decoder's output for `count` more values. `false` if that
/// would pass `limit` values or there is no memory for them.
fn reserve_within<T>(out: &mut Vec<T>, count: usize, limit: usize) -> bool {
    let length = out.len().checked_add(count);
    length.is_some_and(|length| length <= limit) && out.try_reserve(count).is_ok()
}

/// `outputFormat`: the channels of a decoded texel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExrFormat {
    /// `RGBAFormat`.
    Rgba,
    /// `RGFormat`.
    Rg,
    /// `RedFormat`.
    Red,
}

impl ExrFormat {
    fn channels(self) -> usize {
        match self {
            Self::Rgba => 4,
            Self::Rg => 2,
            Self::Red => 1,
        }
    }
}

/// `EXRLoader.parse()`'s return value, less the fields that are constants
/// (`LinearSRGBColorSpace`, `LinearFilter`, no mipmaps, `flipY: false`).
#[derive(Debug, Clone)]
pub struct ExrTexData {
    /// The decoded part's header.
    pub header: ExrHeader,
    /// The data window's width, in texels.
    pub width: u32,
    /// The data window's height, in texels.
    pub height: u32,
    /// The channels of each texel in `data`.
    pub format: ExrFormat,
    /// The texels, **bottom row first**, each of `format`'s one, two or four
    /// channels. [`HdrData::len`] counts in fours whatever the format.
    pub data: HdrData,
}

impl ExrTexData {
    /// The `DataTexture` `DataTextureLoader` builds from this: linear colour,
    /// `LinearFilter` on both, no mip chain and `flipY = false`.
    pub fn into_texture(self) -> Texture {
        use wgpu::TextureFormat as Gpu;
        let (bytes, format) = match &self.data {
            HdrData::HalfFloat(data) => (
                bytemuck::cast_slice(data),
                match self.format {
                    ExrFormat::Rgba => Gpu::Rgba16Float,
                    ExrFormat::Rg => Gpu::Rg16Float,
                    ExrFormat::Red => Gpu::R16Float,
                },
            ),
            HdrData::Float(data) => (
                bytemuck::cast_slice(data),
                match self.format {
                    ExrFormat::Rgba => Gpu::Rgba32Float,
                    ExrFormat::Rg => Gpu::Rg32Float,
                    ExrFormat::Red => Gpu::R32Float,
                },
            ),
        };
        let bytes: &[u8] = bytes;
        let texture = Texture::new(self.width, self.height, Some(bytes.to_vec()));
        texture.set_format(format);
        texture.set_color_space(ColorSpace::LinearSrgb);
        texture.set_flip_y(false);
        texture.set_generate_mipmaps(false);
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        texture
    }
}

/// `new EXRLoader()`.
#[derive(Debug, Clone)]
pub struct ExrLoader {
    pub(super) settings: LoaderSettings,
    texture_type: TextureType,
    output_format: ExrFormat,
    part: usize,
}

impl Default for ExrLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ExrLoader {
    /// `HalfFloatType`, `RGBAFormat`, part 0.
    pub fn new() -> Self {
        Self {
            settings: LoaderSettings::default(),
            texture_type: TextureType::HalfFloat,
            output_format: ExrFormat::Rgba,
            part: 0,
        }
    }

    /// `loader.setDataType( value )`: `HalfFloatType` or `FloatType`.
    pub fn set_data_type(&mut self, texture_type: TextureType) -> Result<&mut Self, Error> {
        if !matches!(texture_type, TextureType::HalfFloat | TextureType::Float) {
            return Err(Error::UnsupportedTextureType {
                what: "EXR",
                texture_type,
            });
        }
        self.texture_type = texture_type;
        Ok(self)
    }

    /// `loader.type`: `HalfFloatType` or `FloatType`.
    pub fn data_type(&self) -> TextureType {
        self.texture_type
    }

    /// `loader.setOutputFormat( value )`: `RGBAFormat`, `RGFormat` or
    /// `RedFormat`. Luminance/chroma images are always `RGBAFormat`.
    pub fn set_output_format(&mut self, format: ExrFormat) -> &mut Self {
        self.output_format = format;
        self
    }

    /// `loader.setPart( value )`: which part of a multi-part file to decode.
    /// Past the end is the last part.
    pub fn set_part(&mut self, part: usize) -> &mut Self {
        self.part = part;
        self
    }

    /// `loader.load( url )`: the `DataTexture` `DataTextureLoader` builds from
    /// [`parse`](Self::parse)'s result.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Texture, Error> {
        let data = self
            .settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&bytes))?;
        Ok(data.into_texture())
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<ExrTexData, Error> {
        let mut reader = Reader::new(buffer);
        let mut headers = header::parse(&mut reader)?;
        let part = self.part.min(headers.len() - 1);

        // Multi-part and deep files say how many chunks each part has.
        let mut chunks = None;
        if headers[part].multi_part || headers[part].deep {
            for (index, header) in headers.iter().enumerate() {
                let offsets = reader.take(header.chunk_count()?, CHUNK_OFFSET_BYTES)?;
                if index == part {
                    let (offsets, _) = offsets.as_chunks::<CHUNK_OFFSET_BYTES>();
                    chunks = Some(offsets.iter().map(|o| u64::from_le_bytes(*o)).collect());
                }
            }
        }

        let header = headers.swap_remove(part);
        let decoder = Decoder::new(&header, self.output_format)?;
        let data = match self.texture_type {
            TextureType::Float => HdrData::Float(decoder.decode(reader, chunks)?),
            _ => HdrData::HalfFloat(decoder.decode(reader, chunks)?),
        };
        let (width, height, format) = (decoder.width, decoder.height, decoder.format);
        Ok(ExrTexData {
            header,
            width: width as u32,
            height: height as u32,
            format,
            data,
        })
    }
}

/// One element of the output: a half's bits or a float.
trait Sample: Copy {
    const ZERO: Self;
    const ONE: Self;
    fn from_half(bits: u16) -> Self;
    fn from_float(value: f32) -> Self;
    /// A computed value, narrowed as the typed array store does.
    fn from_f64(value: f64) -> Self;
    fn to_f64(self) -> f64;
}

impl Sample for u16 {
    const ZERO: Self = 0;
    const ONE: Self = 0x3c00;
    fn from_half(bits: u16) -> Self {
        bits
    }
    fn from_float(value: f32) -> Self {
        to_half_float(f64::from(value))
    }
    fn from_f64(value: f64) -> Self {
        to_half_float(value)
    }
    fn to_f64(self) -> f64 {
        f64::from(from_half_float(self))
    }
}

impl Sample for f32 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
    fn from_half(bits: u16) -> Self {
        from_half_float(bits)
    }
    fn from_float(value: f32) -> Self {
        value
    }
    fn from_f64(value: f64) -> Self {
        value as f32
    }
    fn to_f64(self) -> f64 {
        f64::from(self)
    }
}

/// `Math.max( 0, x )`.
fn max_zero(x: f64) -> f64 {
    if x > 0.0 || x.is_nan() {
        x
    } else {
        0.0
    }
}

/// What the second pass does with the decoded channels.
#[derive(Clone, Copy, PartialEq)]
enum Finish {
    Nothing,
    /// `shouldExpand`: luminance into the other colour channels.
    Expand,
    /// `yCbCr`: Y, RY and BY into R, G and B.
    LumaChroma,
}

/// A block of texels: a scanline chunk or a tile.
struct Area {
    x: usize,
    y: usize,
    columns: usize,
    lines: usize,
}

/// `setupDecoder()`.
struct Decoder<'a> {
    header: &'a ExrHeader,
    channels: &'a [ExrChannel],
    compression: ExrCompression,
    width: usize,
    height: usize,
    top: i64,
    format: ExrFormat,
    outputs: usize,
    fill_alpha: bool,
    finish: Finish,
    /// Each channel's place in an output texel, if it has one.
    slots: Vec<Option<usize>>,
}

impl<'a> Decoder<'a> {
    fn new(header: &'a ExrHeader, output_format: ExrFormat) -> Result<Self, Error> {
        let channels = header.channels()?;
        let compression = header.compression()?;
        let (width, height, top) = header.data_window()?;
        if (header.multi_part || header.deep) && header.is_tiled() {
            return Err(error("tiled parts and deep tiles are unsupported."));
        }

        let has = |name: &str| channels.iter().any(|channel| channel.name == name);
        let mut format = output_format;
        let fill_alpha;
        let mut finish = Finish::Nothing;
        let names: &[&str] = if has("Y") && has("RY") && has("BY") {
            format = ExrFormat::Rgba;
            fill_alpha = true;
            finish = Finish::LumaChroma;
            &["Y", "RY", "BY"]
        } else if has("R") && has("G") && has("B") {
            fill_alpha = format == ExrFormat::Rgba && !has("A");
            &["R", "G", "B", "A"]
        } else if has("Y") {
            fill_alpha = format == ExrFormat::Rgba;
            if format != ExrFormat::Red {
                finish = Finish::Expand;
            }
            &["Y"]
        } else {
            return Err(error("file contains unsupported data channels."));
        };
        let outputs = format.channels();

        let mut slots = Vec::with_capacity(channels.len());
        for channel in channels {
            let slot = names
                .iter()
                .take(outputs)
                .position(|name| *name == channel.name);
            if slot.is_some() && channel.pixel_type == ExrPixelType::Uint {
                return Err(error(format!(
                    "unsupported pixelType 0 for {compression:?}."
                )));
            }
            let subsampled = (channel.x_sampling, channel.y_sampling) != (1, 1);
            if subsampled && !compression.is_b44() {
                return Err(error(format!(
                    "subsampled channels are unsupported for {compression:?}."
                )));
            }
            slots.push(slot);
        }

        Ok(Self {
            header,
            channels,
            compression,
            width,
            height,
            top,
            format,
            outputs,
            fill_alpha,
            finish,
            slots,
        })
    }

    fn decode<T: Sample>(
        &self,
        mut reader: Reader,
        chunks: Option<Vec<u64>>,
    ) -> Result<Vec<T>, Error> {
        let file_bytes = reader.rest().len();
        let rows = self.height.div_ceil(self.compression.block_height());
        if let Some(chunks) = &chunks {
            if chunks.len() < rows {
                return Err(error("chunkCount does not cover the data window"));
            }
        } else {
            let entries = match self.header.single_tile {
                true => self.header.tiles()?.count(self.width, self.height)?,
                false => rows,
            };
            reader.take(entries, CHUNK_OFFSET_BYTES)?;
        }

        let texel: usize = self.channels.iter().map(|c| c.pixel_type.bytes()).sum();
        let held = file_bytes.saturating_mul(MAX_EXPANSION);
        if self.compression.is_bounded()
            && !self.header.deep
            && self.width * self.height > held / texel
        {
            return Err(error("the data window is larger than the file can hold."));
        }

        let fill = if self.fill_alpha { T::ONE } else { T::ZERO };
        let mut out = image_buffer("EXRLoader", &[self.width, self.height, self.outputs], fill)?;

        if let Some(chunks) = chunks {
            for offset in chunks {
                let offset = usize::try_from(offset).unwrap_or(usize::MAX);
                reader.seek(offset);
                if self.header.multi_part {
                    reader.skip(PART_NUMBER_BYTES)?;
                }
                if self.header.deep {
                    self.deep_line(&mut reader, &mut out)?;
                } else {
                    self.scanlines(&mut reader, &mut out)?;
                }
            }
        } else if self.header.single_tile {
            self.tiles(&mut reader, &mut out)?;
        } else {
            for _ in 0..rows {
                self.scanlines(&mut reader, &mut out)?;
            }
        }

        self.finish(&mut out);
        Ok(out)
    }

    /// The row a chunk's line number names.
    fn row(&self, reader: &mut Reader) -> Result<usize, Error> {
        let row = i64::from(reader.i32()?) - self.top;
        usize::try_from(row)
            .ok()
            .filter(|row| *row < self.height)
            .ok_or_else(|| error("a scanline is outside the data window"))
    }

    /// One pass of `parseScanline()`'s loop.
    fn scanlines<T: Sample>(&self, reader: &mut Reader, out: &mut [T]) -> Result<(), Error> {
        let y = self.row(reader)?;
        let area = Area {
            x: 0,
            y,
            columns: self.width,
            lines: self.compression.block_height().min(self.height - y),
        };
        self.block(reader, &area, out)
    }

    /// `parseTiles()`.
    fn tiles<T: Sample>(&self, reader: &mut Reader, out: &mut [T]) -> Result<(), Error> {
        const LEVEL_BYTES: usize = 8;
        let tiles = self.header.tiles()?;
        let [tile_width, tile_height] = [tiles.x_size as usize, tiles.y_size as usize];
        for _ in 0..self.width.div_ceil(tile_width) * self.height.div_ceil(tile_height) {
            let (x, y) = (reader.u32()? as usize, reader.u32()? as usize);
            reader.skip(LEVEL_BYTES)?;
            let (x, y) = (x.saturating_mul(tile_width), y.saturating_mul(tile_height));
            if x >= self.width || y >= self.height {
                return Err(error("a tile is outside the data window"));
            }
            let area = Area {
                x,
                y,
                columns: tile_width.min(self.width - x),
                lines: tile_height.min(self.height - y),
            };
            self.block(reader, &area, out)?;
        }
        Ok(())
    }

    /// Decompresses the next `area` of the file into the output.
    fn block<T: Sample>(
        &self,
        reader: &mut Reader,
        area: &Area,
        out: &mut [T],
    ) -> Result<(), Error> {
        let size = reader.u32()? as usize;
        let data = reader.take(size, 1)?;
        let texel: usize = self.channels.iter().map(|c| c.pixel_type.bytes()).sum();
        let block_bytes = area
            .columns
            .checked_mul(texel)
            .and_then(|line| line.checked_mul(area.lines))
            .filter(|bytes| *bytes <= MAX_IMAGE_BYTES)
            .ok_or_else(|| error("a block is too large"))?;
        let line_bytes = area.columns * texel;
        let raw = if size < block_bytes {
            self.decompress(data, area, block_bytes)?
        } else {
            Cow::Borrowed(data)
        };
        if raw.len() < block_bytes {
            return Err(error("a block is shorter than its texels"));
        }

        for (line, bytes) in raw.chunks_exact(line_bytes).take(area.lines).enumerate() {
            let row = self.height - 1 - (area.y + line);
            let start = (row * self.width + area.x) * self.outputs;
            let texels = &mut out[start..start + area.columns * self.outputs];
            let mut rest = bytes;
            for (channel, slot) in self.channels.iter().zip(&self.slots) {
                let (plane, after) = rest.split_at(area.columns * channel.pixel_type.bytes());
                rest = after;
                if let Some(slot) = *slot {
                    let texels = texels[slot..].iter_mut().step_by(self.outputs);
                    store(plane, channel.pixel_type, texels);
                }
            }
        }
        Ok(())
    }

    /// `block_bytes` is what the area's texels take.
    fn decompress<'d>(
        &self,
        data: &'d [u8],
        area: &Area,
        block_bytes: usize,
    ) -> Result<Cow<'d, [u8]>, Error> {
        let (channels, columns, lines) = (self.channels, area.columns, area.lines);
        Ok(Cow::Owned(match self.compression {
            ExrCompression::None => return Ok(Cow::Borrowed(data)),
            ExrCompression::Rle => block::rle(data, block_bytes)?,
            ExrCompression::Zips | ExrCompression::Zip => block::zip(data, block_bytes)?,
            ExrCompression::Piz => piz::uncompress(data, channels, columns, lines)?,
            ExrCompression::Pxr24 => block::pxr24(data, channels, columns, lines)?,
            ExrCompression::B44 => block::b44(data, channels, columns, lines, false)?,
            ExrCompression::B44a => block::b44(data, channels, columns, lines, true)?,
            ExrCompression::Dwaa | ExrCompression::Dwab => {
                dwa::uncompress(data, channels, columns, lines)?
            }
        }))
    }

    /// One pass of `parseDeepScanline()`'s loop: a line's samples composited
    /// front to back, their colours premultiplied.
    fn deep_line<T: Sample>(&self, reader: &mut Reader, out: &mut [T]) -> Result<(), Error> {
        let row = self.row(reader)?;
        let counts_size = reader.size()?;
        let data_size = reader.size()?;
        let raw_size = reader.size()?;
        let counts = reader.take(counts_size, 1)?;
        let data = reader.take(data_size, 1)?;
        if counts.is_empty() {
            return Ok(());
        }
        let counts_bytes = self.width * size_of::<u32>();
        let counts = self.deep_data(counts, counts_bytes, counts_bytes)?;
        let (ends, _) = counts.as_chunks::<4>();
        if ends.len() < self.width {
            return Err(error("a deep line has too few sample counts"));
        }
        let ends = ends[..self.width].iter().map(|e| u32::from_le_bytes(*e));
        let total = ends.clone().next_back().unwrap_or(0) as usize;
        if total == 0 {
            return Ok(());
        }

        let texel: usize = self.channels.iter().map(|c| c.pixel_type.bytes()).sum();
        let line_bytes = total
            .checked_mul(texel)
            .filter(|bytes| *bytes <= MAX_IMAGE_BYTES)
            .ok_or_else(|| error("a deep line is too large"))?;
        let data = self.deep_data(data, raw_size, line_bytes)?;
        let mut planes = Vec::with_capacity(self.channels.len());
        let mut rest = &data[..];
        for channel in self.channels {
            let (plane, after) = total
                .checked_mul(channel.pixel_type.bytes())
                .and_then(|bytes| rest.split_at_checked(bytes))
                .ok_or_else(|| error("a deep line is shorter than its samples"))?;
            planes.push((plane, channel.pixel_type));
            rest = after;
        }
        let alpha = self.channels.iter().position(|c| c.name == "A");
        let value = |channel: usize, sample: usize| -> f64 {
            let (plane, pixel_type) = planes[channel];
            f64::from(pixel_type.read(plane, sample))
        };

        let start = (self.height - 1 - row) * self.width * self.outputs;
        let texels = out[start..].chunks_exact_mut(self.outputs);
        let mut first = 0;
        for (texel, end) in texels.zip(ends) {
            let samples = first..end as usize;
            if samples.end < samples.start || samples.end > total {
                return Err(error("a deep line's sample counts decrease"));
            }
            first = samples.end;
            if samples.is_empty() {
                continue;
            }
            let mut composited = [0f32; 4];
            let mut covered = 0.0;
            for sample in samples {
                let factor = 1.0 - covered;
                if factor <= 0.0 {
                    break;
                }
                for (channel, slot) in self.slots.iter().enumerate() {
                    if let Some(slot) = *slot {
                        let sum = f64::from(composited[slot]) + value(channel, sample) * factor;
                        composited[slot] = sum as f32;
                    }
                }
                covered += alpha.map_or(1.0, |alpha| value(alpha, sample)) * factor;
            }
            // Samples without alpha are opaque.
            composited[3] = covered as f32;
            for (out, value) in texel.iter_mut().zip(composited) {
                *out = T::from_float(value);
            }
        }
        Ok(())
    }

    /// `decompressDeepData()`, to at most `limit` bytes. `raw_size` is what
    /// the file says it decompresses to.
    fn deep_data<'d>(
        &self,
        data: &'d [u8],
        raw_size: usize,
        limit: usize,
    ) -> Result<Cow<'d, [u8]>, Error> {
        match self.compression {
            ExrCompression::None => Ok(Cow::Borrowed(data)),
            ExrCompression::Rle | ExrCompression::Zips if data.len() >= raw_size => {
                Ok(Cow::Borrowed(data))
            }
            ExrCompression::Rle => block::rle(data, limit).map(Cow::Owned),
            ExrCompression::Zips => block::zip(data, limit).map(Cow::Owned),
            compression => Err(error(format!(
                "{compression:?} is unsupported for deep data"
            ))),
        }
    }

    /// `parse()`'s output texture post-processing.
    fn finish<T: Sample>(&self, out: &mut [T]) {
        match self.finish {
            Finish::Nothing => {}
            Finish::Expand => {
                for texel in out.chunks_exact_mut(self.outputs) {
                    let luminance = texel[0];
                    let colours = texel.len().min(3);
                    texel[1..colours].fill(luminance);
                }
            }
            Finish::LumaChroma => {
                let (texels, _) = out.as_chunks_mut::<4>();
                for texel in texels {
                    let [y, ry, by] = [texel[0], texel[1], texel[2]].map(T::to_f64);
                    let r = (1.0 + ry) * y;
                    let b = (1.0 + by) * y;
                    let g = (y - r * 0.2126 - b * 0.0722) / 0.7152;
                    for (out, value) in texel.iter_mut().zip([r, g, b]) {
                        *out = T::from_f64(max_zero(value));
                    }
                }
            }
        }
    }
}

/// `EXRDecoder.getter` over one line of one channel.
fn store<'t, T: Sample + 't>(
    plane: &[u8],
    pixel_type: ExrPixelType,
    texels: impl Iterator<Item = &'t mut T>,
) {
    if pixel_type == ExrPixelType::Half {
        for (out, bits) in texels.zip(plane.as_chunks::<2>().0) {
            *out = T::from_half(u16::from_le_bytes(*bits));
        }
    } else {
        for (out, bits) in texels.zip(plane.as_chunks::<4>().0) {
            *out = T::from_float(f32::from_le_bytes(*bits));
        }
    }
}
