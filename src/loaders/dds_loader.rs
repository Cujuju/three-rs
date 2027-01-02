//! Port of `three.js/examples/jsm/loaders/DDSLoader.js`: DXT1, DXT3, DXT5 and
//! ETC1, BC6H behind a DX10 header, and uncompressed 32-bit ARGB and 24-bit
//! RGB, with mipmaps and cube maps.
//!
//! Where upstream logs and returns a half-filled object, this is an error.

use std::path::Path;

use super::byte_view::ByteView;
use super::compressed_texture_loader::{impl_cube_loads, level_bytes, CompressedTexData};
use super::loader::LoaderSettings;
use super::EngineFormat;
use crate::error::Error;
use crate::textures::{Mipmap, Texture};

const LOADER: &str = "DDSLoader";

/// `'DDS '`.
const DDS_MAGIC: u32 = 0x2053_4444;
const DDSD_MIPMAPCOUNT: u32 = 0x2_0000;
const DDSCAPS2_CUBEMAP: u32 = 0x200;
/// `DDSCAPS2_CUBEMAP_POSITIVEX` to `DDSCAPS2_CUBEMAP_NEGATIVEZ`.
const DDSCAPS2_ALL_FACES: u32 = 0xfc00;
const DXGI_FORMAT_BC6H_UF16: u32 = 95;
const DXGI_FORMAT_BC6H_SF16: u32 = 96;

const HEADER_WORDS: usize = 31;
const EXTENDED_HEADER_WORDS: usize = 5;

const OFF_SIZE: usize = 1;
const OFF_FLAGS: usize = 2;
const OFF_HEIGHT: usize = 3;
const OFF_WIDTH: usize = 4;
const OFF_MIPMAP_COUNT: usize = 7;
const OFF_FOURCC: usize = 21;
const OFF_RGB_BIT_COUNT: usize = 22;
const OFF_R_MASK: usize = 23;
const OFF_G_MASK: usize = 24;
const OFF_B_MASK: usize = 25;
const OFF_A_MASK: usize = 26;
const OFF_CAPS2: usize = 28;

/// How a level is stored.
#[derive(Clone, Copy)]
enum Layout {
    /// 4x4 blocks of this many bytes.
    Blocks(u32),
    /// B, G, R, A bytes.
    Bgra,
    /// B, G, R bytes.
    Bgr,
}

/// `new DDSLoader()`.
#[derive(Clone, Debug, Default)]
pub struct DdsLoader {
    pub(super) settings: LoaderSettings,
}

fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

/// The uncompressed layout the bit count and channel masks name.
fn uncompressed_layout(header: &[u32; HEADER_WORDS]) -> Option<Layout> {
    let rgb = header[OFF_R_MASK] & 0x00ff_0000 != 0
        && header[OFF_G_MASK] & 0xff00 != 0
        && header[OFF_B_MASK] & 0xff != 0;
    match header[OFF_RGB_BIT_COUNT] {
        32 if rgb && header[OFF_A_MASK] & 0xff00_0000 != 0 => Some(Layout::Bgra),
        24 if rgb => Some(Layout::Bgr),
        _ => None,
    }
}

impl_cube_loads!(DdsLoader);

impl DdsLoader {
    /// `new DDSLoader()`.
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
        let view = ByteView::new(buffer, LOADER);
        let header: [u32; HEADER_WORDS] = view.words_le(0)?;
        if header[0] != DDS_MAGIC {
            return Err(error("Invalid magic number in DDS header."));
        }

        let mut data_offset = (header[OFF_SIZE] as usize).saturating_add(size_of::<u32>());
        let four_cc = header[OFF_FOURCC].to_le_bytes();
        let (format, layout) = match &four_cc {
            b"DXT1" => (EngineFormat::RgbS3tcDxt1, Layout::Blocks(8)),
            b"DXT3" => (EngineFormat::RgbaS3tcDxt3, Layout::Blocks(16)),
            b"DXT5" => (EngineFormat::RgbaS3tcDxt5, Layout::Blocks(16)),
            b"ETC1" => (EngineFormat::RgbEtc1, Layout::Blocks(8)),
            b"DX10" => {
                data_offset = data_offset.saturating_add(EXTENDED_HEADER_WORDS * size_of::<u32>());
                let extended: [u32; EXTENDED_HEADER_WORDS] =
                    view.words_le((HEADER_WORDS + 1) * size_of::<u32>())?;
                let format = match extended[0] {
                    DXGI_FORMAT_BC6H_SF16 => EngineFormat::RgbBptcSigned,
                    DXGI_FORMAT_BC6H_UF16 => EngineFormat::RgbBptcUnsigned,
                    other => return Err(error(format!("Unsupported DXGI_FORMAT code {other}"))),
                };
                (format, Layout::Blocks(16))
            }
            _ => match uncompressed_layout(&header) {
                Some(layout) => (EngineFormat::Rgba, layout),
                None => {
                    return Err(error(format!(
                        "Unsupported FourCC code {}",
                        four_cc.escape_ascii()
                    )))
                }
            },
        };

        // A signed count upstream, so one past `i32::MAX` clamps to 1.
        let mipmap_count = if header[OFF_FLAGS] & DDSD_MIPMAPCOUNT != 0 && load_mipmaps {
            (header[OFF_MIPMAP_COUNT] as i32).max(1) as u32
        } else {
            1
        };

        let caps2 = header[OFF_CAPS2];
        let is_cubemap = caps2 & DDSCAPS2_CUBEMAP != 0;
        if is_cubemap && caps2 & DDSCAPS2_ALL_FACES != DDSCAPS2_ALL_FACES {
            return Err(error("Incomplete cubemap faces"));
        }

        let (width, height) = (header[OFF_WIDTH], header[OFF_HEIGHT]);
        let mut mipmaps = Vec::new();
        for _face in 0..if is_cubemap { 6 } else { 1 } {
            let (mut level_width, mut level_height) = (width, height);
            for _level in 0..mipmap_count {
                let (block, bytes) = match layout {
                    Layout::Blocks(bytes) => ((4, 4), bytes),
                    Layout::Bgra => ((1, 1), 4),
                    Layout::Bgr => ((1, 1), 3),
                };
                let length = level_bytes(level_width, level_height, block, 1, bytes);
                let source = view.slice(data_offset, length)?;
                let data = match layout {
                    Layout::Blocks(_) => source.to_vec(),
                    Layout::Bgra => source
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|&[b, g, r, a]| [r, g, b, a])
                        .collect(),
                    Layout::Bgr => source
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .flat_map(|&[b, g, r]| [r, g, b, u8::MAX])
                        .collect(),
                };
                mipmaps.push(Mipmap {
                    data,
                    width: level_width,
                    height: level_height,
                });
                data_offset += length;
                level_width = (level_width >> 1).max(1);
                level_height = (level_height >> 1).max(1);
            }
        }

        Ok(CompressedTexData {
            mipmaps,
            width,
            height,
            format,
            mipmap_count,
            is_cubemap,
        })
    }
}
