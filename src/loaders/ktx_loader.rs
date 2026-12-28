//! Port of `three.js/examples/jsm/loaders/KTXLoader.js`: the KTX 1.0 container
//! around one block-compressed 2D texture. KTX 2.0 is
//! [`Ktx2Loader`](super::Ktx2Loader).
//!
//! Where upstream warns and carries on with a half-read header, this is an
//! error, except for a cube map. Upstream warns about its six faces and then
//! loads it, which works for one level only: the file stores faces inside
//! levels, and `CompressedTextureLoader` expects levels inside faces. Here the
//! levels are put in that order, so every cube map loads.
//!
//! Two more deviations, both where upstream misreads a valid file: `imageSize`
//! follows the file's own byte order, and a level's size is rounded down as
//! OpenGL does rather than halved into a fraction.

use super::compressed_texture_loader::{header_words, view};
use super::loader::{impl_loader, LoaderBase};
use super::{CompressedTexData, CompressedTextureLoader, EngineFormat};
use crate::error::Error;
use crate::textures::Mipmap;

const LOADER: &str = "KTXLoader";

const IDENTIFIER: [u8; 12] = *b"\xABKTX 11\xBB\r\n\x1A\n";
const HEADER_WORDS: usize = 13;
/// `endianness` when the file's byte order is the reader's.
const SAME_ENDIAN: u32 = 0x0403_0201;

/// `new KTXLoader()`.
#[derive(Clone, Debug, Default)]
pub struct KtxLoader {
    base: LoaderBase,
}

impl_loader!(KtxLoader);

impl KtxLoader {
    /// `new KTXLoader()`.
    pub fn new() -> Self {
        Self::default()
    }
}

fn error(reason: impl Into<String>) -> Error {
    Error::TextureLoader {
        loader: LOADER,
        reason: reason.into(),
    }
}

impl CompressedTextureLoader for KtxLoader {
    fn parse(&self, buffer: &[u8], load_mipmaps: bool) -> Result<CompressedTexData, Error> {
        if !buffer.starts_with(&IDENTIFIER) {
            return Err(error("texture missing KTX identifier"));
        }
        let header: [u32; HEADER_WORDS] = header_words(LOADER, buffer, IDENTIFIER.len())?;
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
        let format = EngineFormat::from_constant(gl_internal_format).ok_or_else(|| {
            Error::UnsupportedFormat {
                what: "KTX glInternalFormat",
                value: format!("{gl_internal_format:#x}"),
            }
        })?;

        let mipmap_count = if load_mipmaps { levels.max(1) } else { 1 };
        let mut data_offset = (IDENTIFIER.len() + HEADER_WORDS * size_of::<u32>())
            .saturating_add(key_value_bytes as usize);
        let mut by_face = vec![Vec::new(); faces as usize];
        let (mut level_width, mut level_height) = (width, height);
        for _level in 0..mipmap_count {
            let [image_size] = header_words(LOADER, buffer, data_offset)?.map(native);
            let image_size = image_size as usize;
            data_offset += size_of::<u32>();
            for face in &mut by_face {
                face.push(Mipmap {
                    data: view(LOADER, buffer, data_offset, image_size)?.to_vec(),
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
            format,
            mipmap_count,
            is_cubemap: faces == 6,
        })
    }
}
