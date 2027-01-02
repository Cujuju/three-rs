//! Port of `three.js/examples/jsm/loaders/KTXLoader.js`: the KTX 1.0 container
//! around one block-compressed 2D texture. KTX 2.0 is
//! [`Ktx2Loader`](super::Ktx2Loader).
//!
//! Where upstream warns and carries on with a half-read header, this is an
//! error, except for a cube map. Upstream warns about its six faces and then
//! loads it, which works for one level only: the file stores faces inside
//! levels, and `CompressedTextureLoader` expects levels inside faces. Here the
//! levels are put in that order, so every cube map loads.

use std::path::Path;

use super::byte_view::ByteView;
use super::compressed_texture_loader::{impl_cube_loads, CompressedTexData};
use super::loader::LoaderSettings;
use super::EngineFormat;
use crate::error::Error;
use crate::textures::{Mipmap, Texture};

const LOADER: &str = "KTXLoader";

const IDENTIFIER: [u8; 12] = *b"\xABKTX 11\xBB\r\n\x1A\n";
const HEADER_WORDS: usize = 13;
/// `endianness` when the file's byte order is the reader's.
const SAME_ENDIAN: u32 = 0x0403_0201;

/// What `glInternalFormat` can be: three's constants for compressed formats are
/// OpenGL's.
const FORMATS: &[EngineFormat] = &[
    EngineFormat::RgbS3tcDxt1,
    EngineFormat::RgbaS3tcDxt1,
    EngineFormat::RgbaS3tcDxt3,
    EngineFormat::RgbaS3tcDxt5,
    EngineFormat::RgbPvrtc4bppV1,
    EngineFormat::RgbPvrtc2bppV1,
    EngineFormat::RgbaPvrtc4bppV1,
    EngineFormat::RgbaPvrtc2bppV1,
    EngineFormat::RgbEtc1,
    EngineFormat::RedRgtc1,
    EngineFormat::SignedRedRgtc1,
    EngineFormat::RedGreenRgtc2,
    EngineFormat::SignedRedGreenRgtc2,
    EngineFormat::RgbaBptc,
    EngineFormat::RgbBptcSigned,
    EngineFormat::RgbBptcUnsigned,
    EngineFormat::R11Eac,
    EngineFormat::SignedR11Eac,
    EngineFormat::Rg11Eac,
    EngineFormat::SignedRg11Eac,
    EngineFormat::RgbEtc2,
    EngineFormat::RgbaEtc2Eac,
    EngineFormat::RgbaAstc4x4,
    EngineFormat::RgbaAstc5x4,
    EngineFormat::RgbaAstc5x5,
    EngineFormat::RgbaAstc6x5,
    EngineFormat::RgbaAstc6x6,
    EngineFormat::RgbaAstc8x5,
    EngineFormat::RgbaAstc8x6,
    EngineFormat::RgbaAstc8x8,
    EngineFormat::RgbaAstc10x5,
    EngineFormat::RgbaAstc10x6,
    EngineFormat::RgbaAstc10x8,
    EngineFormat::RgbaAstc10x10,
    EngineFormat::RgbaAstc12x10,
    EngineFormat::RgbaAstc12x12,
];

/// `new KTXLoader()`.
#[derive(Clone, Debug, Default)]
pub struct KtxLoader {
    pub(super) settings: LoaderSettings,
}

fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

impl_cube_loads!(KtxLoader);

impl KtxLoader {
    /// `new KTXLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url )`, synchronously: the file at `path` through
    /// [`parse`](Self::parse) and
    /// [`into_texture`](CompressedTexData::into_texture).
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Texture, Error> {
        self.settings.load_with(path.as_ref(), |_, bytes| {
            self.parse(&bytes, true)?.into_texture()
        })
    }

    /// `loader.parse( buffer, loadMipmaps )`.
    pub fn parse(&self, buffer: &[u8], load_mipmaps: bool) -> Result<CompressedTexData, Error> {
        if !buffer.starts_with(&IDENTIFIER) {
            return Err(error("texture missing KTX identifier"));
        }
        let view = ByteView::new(buffer, LOADER);
        let header: [u32; HEADER_WORDS] = view.words_le(IDENTIFIER.len())?;
        let little_endian = header[0] == SAME_ENDIAN;
        let native = |word: u32| {
            if little_endian {
                word
            } else {
                word.swap_bytes()
            }
        };
        let [_, gl_type, _, _, gl_internal_format, _, width, height, depth, array_elements, faces, levels, key_value_bytes] =
            header.map(native);

        if gl_type != 0 {
            return Err(error("only compressed formats currently supported"));
        }
        if height == 0 || depth != 0 {
            return Err(error("only 2D textures currently supported"));
        }
        if array_elements != 0 {
            return Err(error("texture arrays not currently supported"));
        }
        if faces != 1 && faces != 6 {
            return Err(error(format!(
                "number of faces expected 1, but found {faces}"
            )));
        }
        let format = FORMATS
            .iter()
            .find(|format| **format as u32 == gl_internal_format)
            .ok_or_else(|| Error::UnsupportedFormat {
                what: "KTX glInternalFormat",
                value: format!("{gl_internal_format:#x}"),
            })?;

        let mipmap_count = if load_mipmaps { levels.max(1) } else { 1 };
        let mut data_offset = (IDENTIFIER.len() + HEADER_WORDS * size_of::<u32>())
            .saturating_add(key_value_bytes as usize);
        let mut by_face = vec![Vec::new(); faces as usize];
        let (mut level_width, mut level_height) = (width, height);
        for _level in 0..mipmap_count {
            let image_size = native(view.u32_le(data_offset)?) as usize;
            data_offset += size_of::<u32>();
            for face in &mut by_face {
                face.push(Mipmap {
                    data: view.slice(data_offset, image_size)?.to_vec(),
                    width: level_width,
                    height: level_height,
                });
                data_offset += image_size.next_multiple_of(size_of::<u32>());
            }
            level_width = (level_width >> 1).max(1);
            level_height = (level_height >> 1).max(1);
        }

        Ok(CompressedTexData {
            mipmaps: by_face.into_iter().flatten().collect(),
            width,
            height,
            format: *format,
            mipmap_count,
            is_cubemap: faces == 6,
        })
    }
}
