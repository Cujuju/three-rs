//! Port of `three.js/src/loaders/CompressedTextureLoader.js`: what `DDSLoader`,
//! `KTXLoader` and `PVRLoader` parse a file to, and the texture it becomes.
//!
//! Upstream's `load()` also takes six files, one per face of a cube map. That
//! is not ported, and a file that holds a cube map parses but does not load:
//! [`CubeTexture`](crate::textures::CubeTexture) has no compressed form yet.

use super::{EngineFormat, EngineType};
use crate::error::Error;
use crate::textures::{MinFilter, Mipmap, Texture};

/// `CompressedTextureLoader~TexData`, what `parse()` returns.
#[derive(Clone, Debug)]
pub struct CompressedTexData {
    /// Every level of face 0, then every level of face 1, and so on.
    pub mipmaps: Vec<Mipmap>,
    /// The width of the base level.
    pub width: u32,
    /// The height of the base level.
    pub height: u32,
    /// The three.js format constant.
    pub format: EngineFormat,
    /// The number of levels each face has here. Upstream's KTX loader gives
    /// the file's own count even when only the base level was asked for.
    pub mipmap_count: u32,
    /// Whether the data is a cube map.
    pub is_cubemap: bool,
}

impl CompressedTexData {
    /// The `CompressedTexture` `load()` builds: `Texture` defaults, with
    /// `minFilter = LinearFilter` when there is only one level. An error for a
    /// cube map, and for what WebGPU would refuse: a format it has no name for,
    /// such as PVRTC, and levels that are not those of a texture this size.
    pub fn into_texture(self) -> Result<Texture, Error> {
        if self.is_cubemap {
            return Err(Error::UnsupportedFormat {
                what: "compressed texture",
                value: "a cube map (the loader reads it; CubeTexture has no compressed form yet)"
                    .to_string(),
            });
        }
        let format = self.format.gpu_format(EngineType::UnsignedByte, false)?;
        self.check_levels(format)?;
        let texture = Texture::compressed(self.mipmaps, self.width, self.height, format);
        if self.mipmap_count == 1 {
            texture.set_min_filter(MinFilter::Linear);
        }
        Ok(texture)
    }

    /// Whether every level has the size and bytes the upload will read.
    fn check_levels(&self, format: wgpu::TextureFormat) -> Result<(), Error> {
        let refuse = |reason: String| Error::parse("CompressedTextureLoader", reason);
        let (block_width, block_height) = format.block_dimensions();
        let block_bytes = format
            .block_copy_size(None)
            .expect("three-rs: a colour format has one block size");
        if self.width == 0
            || self.height == 0
            || !self.width.is_multiple_of(block_width)
            || !self.height.is_multiple_of(block_height)
            || self.mipmaps.is_empty()
            || self.mipmaps.len() > self.width.max(self.height).ilog2() as usize + 1
        {
            return Err(refuse(format!(
                "WebGPU has no {}x{} {format:?} texture with {} levels",
                self.width,
                self.height,
                self.mipmaps.len()
            )));
        }
        for (level, mip) in self.mipmaps.iter().enumerate() {
            let size = [self.width, self.height].map(|size| (size >> level).max(1));
            let bytes = level_bytes(
                mip.width,
                mip.height,
                (block_width, block_height),
                1,
                block_bytes,
            );
            if [mip.width, mip.height] != size || mip.data.len() != bytes {
                return Err(refuse(format!(
                    "level {level} is {}x{} in {} bytes, which is not one of a {}x{} {format:?} \
                     texture",
                    mip.width,
                    mip.height,
                    mip.data.len(),
                    self.width,
                    self.height
                )));
            }
        }
        Ok(())
    }
}

/// The bytes of a `width` x `height` level in `block` texels of `block_bytes`,
/// `usize::MAX` when that overflows so that
/// [`ByteView::slice`](super::byte_view::ByteView::slice) refuses it.
pub(super) fn level_bytes(
    width: u32,
    height: u32,
    block: (u32, u32),
    minimum_blocks: u32,
    block_bytes: u32,
) -> usize {
    let blocks = |size: u32, block: u32| u64::from(size.div_ceil(block).max(minimum_blocks));
    blocks(width, block.0)
        .checked_mul(blocks(height, block.1))
        .and_then(|blocks| blocks.checked_mul(u64::from(block_bytes)))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .unwrap_or(usize::MAX)
}
