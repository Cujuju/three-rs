//! Port of `three.js/examples/jsm/loaders/PVRLoader.js`: PVR v2 and v3
//! containers of PVRTC textures and cube maps.
//!
//! WebGPU has no PVRTC format, so three.js' own `WebGPURenderer` cannot sample
//! one either. [`parse`](PvrLoader::parse) reads the file;
//! turning the result into a texture is an
//! [`Error::UnsupportedFormat`](crate::Error::UnsupportedFormat).

use std::path::Path;

use super::byte_view::ByteView;
use super::compressed_texture_loader::{level_bytes, CompressedTexData};
use super::loader::LoaderSettings;
use super::EngineFormat;
use crate::error::Error;
use crate::textures::{Mipmap, Texture};

const LOADER: &str = "PVRLoader";

const HEADER_WORDS: usize = 13;
/// `'PVR\x03'`, the first word of a v3 file.
const V3_MAGIC: u32 = 0x0352_5650;
/// `'PVR!'`, word 11 of a v2 file.
const V2_MAGIC: u32 = 0x2152_5650;
const V3_HEADER_BYTES: usize = 52;

const V2_TYPE_MASK: u32 = 0xff;
const V2_PVRTC_2BPP: u32 = 24;
const V2_PVRTC_4BPP: u32 = 25;

/// PVRTC decodes from a 2x2 neighbourhood, so a level has two blocks a side.
const MINIMUM_BLOCKS: u32 = 2;
const BLOCK_BYTES: u32 = 8;
/// More levels than a 32-bit size can be halved into.
const MAX_LEVELS: u32 = 32;
const CUBE_FACES: u32 = 6;

/// `new PVRLoader()`.
#[derive(Clone, Debug, Default)]
pub struct PvrLoader {
    pub(super) settings: LoaderSettings,
}

fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

/// `pvrDatas`, what the two header layouts have in common.
struct PvrHeader {
    data_offset: usize,
    format: EngineFormat,
    width: u32,
    height: u32,
    surfaces: u32,
    levels: u32,
}

fn parse_v3(header: &[u32; HEADER_WORDS]) -> Result<PvrHeader, Error> {
    let format = match header[2] {
        0 => EngineFormat::RgbPvrtc2bppV1,
        1 => EngineFormat::RgbaPvrtc2bppV1,
        2 => EngineFormat::RgbPvrtc4bppV1,
        3 => EngineFormat::RgbaPvrtc4bppV1,
        other => return Err(error(format!("Unsupported PVR format: {other}"))),
    };
    Ok(PvrHeader {
        data_offset: V3_HEADER_BYTES.saturating_add(header[12] as usize),
        format,
        width: header[7],
        height: header[6],
        surfaces: header[10],
        levels: header[11],
    })
}

fn parse_v2(header: &[u32; HEADER_WORDS]) -> Result<PvrHeader, Error> {
    let has_alpha = header[10] > 0;
    let format = match (header[4] & V2_TYPE_MASK, has_alpha) {
        (V2_PVRTC_4BPP, true) => EngineFormat::RgbaPvrtc4bppV1,
        (V2_PVRTC_4BPP, false) => EngineFormat::RgbPvrtc4bppV1,
        (V2_PVRTC_2BPP, true) => EngineFormat::RgbaPvrtc2bppV1,
        (V2_PVRTC_2BPP, false) => EngineFormat::RgbPvrtc2bppV1,
        (other, _) => return Err(error(format!("Unknown PVR format: {other}"))),
    };
    Ok(PvrHeader {
        data_offset: header[0] as usize,
        format,
        width: header[2],
        height: header[1],
        surfaces: header[12],
        // The header does not count the base level.
        levels: header[3].saturating_add(1),
    })
}

impl PvrLoader {
    /// `new PVRLoader()`.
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

    /// `loader.parse( buffer, loadMipmaps )`. `load_mipmaps` is ignored, as
    /// upstream ignores it.
    pub fn parse(&self, buffer: &[u8], _load_mipmaps: bool) -> Result<CompressedTexData, Error> {
        let view = ByteView::new(buffer, LOADER);
        let header: [u32; HEADER_WORDS] = view.words_le(0)?;
        let pvr = if header[0] == V3_MAGIC {
            parse_v3(&header)?
        } else if header[11] == V2_MAGIC {
            parse_v2(&header)?
        } else {
            return Err(error("Unknown PVR format."));
        };
        if pvr.levels > MAX_LEVELS {
            return Err(error(format!("{} mipmap levels", pvr.levels)));
        }
        if pvr.surfaces != 1 && pvr.surfaces != CUBE_FACES {
            return Err(error(format!("{} surfaces, not 1 or 6", pvr.surfaces)));
        }

        let block = match pvr.format {
            EngineFormat::RgbPvrtc2bppV1 | EngineFormat::RgbaPvrtc2bppV1 => (8, 4),
            _ => (4, 4),
        };
        // The file holds every surface of a level before the next level.
        let mut by_surface = vec![Vec::new(); pvr.surfaces as usize];
        let mut data_offset = pvr.data_offset;
        for level in 0..pvr.levels {
            let [width, height] = [pvr.width, pvr.height].map(|size| (size >> level).max(1));
            let length = level_bytes(width, height, block, MINIMUM_BLOCKS, BLOCK_BYTES);
            for surface in &mut by_surface {
                surface.push(Mipmap {
                    data: view.slice(data_offset, length)?.to_vec(),
                    width,
                    height,
                });
                data_offset += length;
            }
        }

        Ok(CompressedTexData {
            mipmaps: by_surface.into_iter().flatten().collect(),
            width: pvr.width,
            height: pvr.height,
            format: pvr.format,
            mipmap_count: pvr.levels,
            is_cubemap: pvr.surfaces == CUBE_FACES,
        })
    }
}
