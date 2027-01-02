//! `UTIF.decode()`: the tags of the first image. Sub-images, EXIF and maker
//! notes do not reach the texture and are not read.

use std::collections::HashMap;

use super::error;
use crate::error::Error;

/// The tags the decoder uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub(super) enum Tag {
    Width = 256,
    Height = 257,
    BitsPerSample = 258,
    Compression = 259,
    Photometric = 262,
    FillOrder = 266,
    StripOffsets = 273,
    SamplesPerPixel = 277,
    RowsPerStrip = 278,
    StripByteCounts = 279,
    PlanarConfiguration = 284,
    T4Options = 292,
    Predictor = 317,
    ColorMap = 320,
    TileWidth = 322,
    TileHeight = 323,
    TileOffsets = 324,
    TileByteCounts = 325,
    ExtraSamples = 338,
    SampleFormat = 339,
    JpegTables = 347,
    YcbcrSubsampling = 530,
}

impl Tag {
    const ALL: [Self; 22] = [
        Self::Width,
        Self::Height,
        Self::BitsPerSample,
        Self::Compression,
        Self::Photometric,
        Self::FillOrder,
        Self::StripOffsets,
        Self::SamplesPerPixel,
        Self::RowsPerStrip,
        Self::StripByteCounts,
        Self::PlanarConfiguration,
        Self::T4Options,
        Self::Predictor,
        Self::ColorMap,
        Self::TileWidth,
        Self::TileHeight,
        Self::TileOffsets,
        Self::TileByteCounts,
        Self::ExtraSamples,
        Self::SampleFormat,
        Self::JpegTables,
        Self::YcbcrSubsampling,
    ];
}

/// A tag's values, as they are in the file.
struct Values<'a> {
    bytes: &'a [u8],
    size: usize,
}

pub(super) struct Ifd<'a> {
    pub big_endian: bool,
    tags: HashMap<Tag, Values<'a>>,
}

/// The first `bytes` as a number; zeros where they are missing.
fn number(bytes: &[u8], big_endian: bool) -> u32 {
    let join = |number: u32, byte: &u8| number << 8 | u32::from(*byte);
    if big_endian {
        bytes.iter().fold(0, join)
    } else {
        bytes.iter().rev().fold(0, join)
    }
}

impl<'a> Ifd<'a> {
    pub fn read(file: &'a [u8]) -> Result<Self, Error> {
        const ENTRY_BYTES: usize = 12;
        /// Values up to this size are in the entry itself.
        const INLINE_BYTES: usize = 4;
        let big_endian = match file.get(..2) {
            Some(b"II") => false,
            Some(b"MM") => true,
            _ => return Err(error("not a TIFF file")),
        };
        let field = |at: usize, size: usize| {
            at.checked_add(size)
                .and_then(|end| file.get(at..end))
                .map(|bytes| number(bytes, big_endian) as usize)
                .ok_or_else(|| error("unexpected end of file"))
        };

        let start = field(4, 4)?;
        let count = field(start, 2)?;
        let mut tags = HashMap::new();
        for index in 0..count {
            let entry = start + 2 + index * ENTRY_BYTES;
            let id = field(entry, 2)?;
            let size = match field(entry + 2, 2)? {
                1 | 7 => 1,
                3 | 8 => 2,
                4 | 9 | 13 => 4,
                _ => continue,
            };
            let count = field(entry + 4, 4)?;
            let Some(tag) = Tag::ALL.into_iter().find(|tag| *tag as usize == id) else {
                continue;
            };
            let length = count.saturating_mul(size);
            let at = if length <= INLINE_BYTES {
                entry + 8
            } else {
                field(entry + 8, 4)?
            };
            // A list the file cuts short keeps what is there.
            let bytes = file.get(at..).unwrap_or(&[]);
            let bytes = &bytes[..length.min(bytes.len())];
            tags.insert(tag, Values { bytes, size });
        }
        Ok(Self { big_endian, tags })
    }

    pub fn get(&self, tag: Tag, index: usize) -> Option<u32> {
        let values = self.tags.get(&tag)?;
        let value = values.bytes.chunks_exact(values.size).nth(index)?;
        Some(number(value, self.big_endian))
    }

    pub fn first(&self, tag: Tag) -> Option<u32> {
        self.get(tag, 0)
    }

    pub fn bytes(&self, tag: Tag) -> Option<&'a [u8]> {
        self.tags.get(&tag).map(|values| values.bytes)
    }

    /// Strip or tile `index` of `file`, up to the file's end.
    pub fn chunk<'f>(
        &self,
        file: &'f [u8],
        offsets: Tag,
        counts: Tag,
        index: usize,
    ) -> Result<&'f [u8], Error> {
        // Some writers leave out the size of a lone strip.
        let count = self.get(counts, index).map_or(usize::MAX, |c| c as usize);
        self.raw_chunk(file, offsets, index, count)
    }

    /// The same, of a known size.
    pub fn raw_chunk<'f>(
        &self,
        file: &'f [u8],
        offsets: Tag,
        index: usize,
        size: usize,
    ) -> Result<&'f [u8], Error> {
        self.get(offsets, index)
            .and_then(|offset| file.get(offset as usize..))
            // A sparse file gives a blank tile no bytes; others must have some.
            .filter(|bytes| !bytes.is_empty() || size == 0)
            .map(|bytes| &bytes[..size.min(bytes.len())])
            .ok_or_else(|| error(format!("strip or tile {index} is missing")))
    }
}
