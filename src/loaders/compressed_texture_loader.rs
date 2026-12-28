//! Port of `three.js/src/loaders/CompressedTextureLoader.js`, the abstract
//! base of `DDSLoader`, `KTXLoader` and `PVRLoader`.
//!
//! Upstream a subclass supplies `parse()` and inherits `load()`; here it is a
//! trait with one required method. Upstream's `load()` returns one
//! `CompressedTexture` whose `image` may turn out to be six faces; here a cube
//! is a different type, so [`load`](CompressedTextureLoader::load) returns a
//! [`Texture`] and [`load_cubemap`](CompressedTextureLoader::load_cubemap) a
//! [`CubeTexture`], and either refuses a file of the other kind.

use std::path::Path;

use super::loader::{finish_all, Loader, ParseFailure};
use super::EngineFormat;
use crate::error::Error;
use crate::textures::{CubeTexture, MinFilter, Mipmap, Texture, TextureFilter};

/// The faces of a cube map.
const CUBE_FACES: usize = 6;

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
    /// The GPU format, once every level is known to hold exactly the bytes the
    /// upload of that format reads.
    fn checked_format(&self) -> Result<wgpu::TextureFormat, Error> {
        let format =
            self.format
                .compressed_gpu_format(false)
                .ok_or_else(|| Error::UnsupportedFormat {
                    what: "compressed texture format",
                    value: format!("{:?} has no WebGPU format", self.format),
                })?;
        let (block_width, block_height) = format.block_dimensions();
        let block_bytes = format
            .block_copy_size(None)
            .expect("three-rs: a colour format has one block size");
        let full_chain = self.width.max(self.height).max(1).ilog2() + 1;
        let faces = if self.is_cubemap { CUBE_FACES } else { 1 };
        if self.width == 0
            || self.height == 0
            || self.mipmap_count == 0
            || (self.mipmap_count as usize).checked_mul(faces) != Some(self.mipmaps.len())
            || !self.width.is_multiple_of(block_width)
            || !self.height.is_multiple_of(block_height)
            || self.mipmap_count > full_chain
        {
            return Err(Self::wrong_kind(&format!(
                "WebGPU has no {}x{} {:?} texture with {} levels",
                self.width, self.height, self.format, self.mipmap_count
            )));
        }
        for (index, mip) in self.mipmaps.iter().enumerate() {
            let level = index as u32 % self.mipmap_count;
            let base = |size: u32| size.checked_shr(level).unwrap_or(0).max(1);
            let expected = u128::from(mip.width.div_ceil(block_width))
                * u128::from(mip.height.div_ceil(block_height))
                * u128::from(block_bytes);
            if (mip.width, mip.height) != (base(self.width), base(self.height))
                || mip.data.len() as u128 != expected
            {
                return Err(Error::TextureLoader {
                    loader: "CompressedTextureLoader",
                    reason: format!(
                        "level {level} is {}x{} in {} bytes, which is not a level of a {}x{} {:?} \
                         texture",
                        mip.width,
                        mip.height,
                        mip.data.len(),
                        self.width,
                        self.height,
                        self.format
                    ),
                });
            }
        }
        Ok(format)
    }

    fn wrong_kind(reason: &str) -> Error {
        Error::TextureLoader {
            loader: "CompressedTextureLoader",
            reason: reason.to_string(),
        }
    }

    /// The `CompressedTexture` `load()` builds from a file that is not a cube
    /// map: `Texture` defaults, with `minFilter = LinearFilter` when there is
    /// only one level.
    pub fn into_texture(self) -> Result<Texture, Error> {
        if self.is_cubemap || self.mipmaps.is_empty() {
            return Err(Self::wrong_kind("the file is a cube map: use load_cubemap"));
        }
        let format = self.checked_format()?;
        let texture = Texture::compressed(self.mipmaps, self.width, self.height, format);
        if self.mipmap_count == 1 {
            texture.set_min_filter(MinFilter::Linear);
        }
        Ok(texture)
    }

    /// The same for a cube map. WebGPU wants the faces square, which upstream
    /// leaves to validation.
    pub fn into_cube_texture(self) -> Result<CubeTexture, Error> {
        let levels = self.mipmap_count as usize;
        if !self.is_cubemap {
            return Err(Self::wrong_kind("the file is not a cube map: use load"));
        }
        if self.width != self.height {
            return Err(Self::wrong_kind("the faces of a cube map are not square"));
        }
        let format = self.checked_format()?;
        let mut mipmaps = self.mipmaps.into_iter();
        let faces = (0..CUBE_FACES)
            .map(|_| mipmaps.by_ref().take(levels).collect())
            .collect();
        Ok(cube_texture(faces, format))
    }
}

fn cube_texture(faces: Vec<Vec<Mipmap>>, format: wgpu::TextureFormat) -> CubeTexture {
    let single_level = faces[0].len() == 1;
    let texture = CubeTexture::compressed(faces, format);
    if single_level {
        texture.set_filters(MinFilter::Linear, TextureFilter::Linear);
    }
    texture
}

fn load_file<L: CompressedTextureLoader + ?Sized, T>(
    loader: &L,
    path: &Path,
    convert: impl FnOnce(CompressedTexData) -> Result<T, Error>,
) -> Result<T, Error> {
    loader
        .base()
        .load_file(path, ParseFailure::ResolvedUrl, |_, bytes| {
            convert(loader.parse(bytes, true)?)
        })
}

/// `CompressedTextureLoader`: [`parse`](Self::parse) is the subclass's, the
/// rest is the base class's.
pub trait CompressedTextureLoader: Loader {
    /// `loader.parse( buffer, loadMipmaps )`.
    fn parse(&self, buffer: &[u8], load_mipmaps: bool) -> Result<CompressedTexData, Error>;

    /// Read the mipmaps before GPU conversion, including formats such as PVRTC.
    fn load_data(&self, path: impl AsRef<Path>) -> Result<CompressedTexData, Error> {
        load_file(self, path.as_ref(), Ok)
    }

    /// `loader.load( url )` for a file that holds a 2D texture.
    fn load<P: AsRef<Path>>(&self, path: P) -> Result<Texture, Error> {
        load_file(self, path.as_ref(), CompressedTexData::into_texture)
    }

    /// `loader.load( url )` for a file that holds all six faces of a cube map.
    fn load_cubemap<P: AsRef<Path>>(&self, path: P) -> Result<CubeTexture, Error> {
        load_file(self, path.as_ref(), CompressedTexData::into_cube_texture)
    }

    /// `loader.load( [ px, nx, py, ny, pz, nz ] )`: one file per face. Upstream
    /// takes the format of the file that arrives last; a mismatch, which would
    /// upload garbage, is an error here.
    fn load_faces<P: AsRef<Path>>(&self, paths: [P; 6]) -> Result<CubeTexture, Error> {
        let requests = paths.iter().map(|path| self.base().start(path.as_ref()));
        let mut layout = None;
        let faces = finish_all(requests.collect(), |request| {
            request.finish_file(ParseFailure::ResolvedUrl, |_, bytes| {
                let face = self.parse(bytes, true)?;
                if face.is_cubemap || face.width != face.height {
                    return Err(CompressedTexData::wrong_kind("expected one square face"));
                }
                let format = face.checked_format()?;
                let shape = (face.width, face.mipmap_count, face.format, format);
                if *layout.get_or_insert(shape) != shape {
                    return Err(CompressedTexData::wrong_kind(
                        "the six faces differ in size, format or mipmap count",
                    ));
                }
                Ok(face.mipmaps)
            })
        })?;
        let (_, _, _, format) = layout.expect("three-rs: there are six faces");
        Ok(cube_texture(faces, format))
    }
}

/// The `new Uint8Array( buffer, offset, length )` view the loaders cut each
/// level with, or the `RangeError` it throws past the end of the file.
pub(super) fn view<'a>(
    loader: &'static str,
    buffer: &'a [u8],
    offset: usize,
    length: usize,
) -> Result<&'a [u8], Error> {
    offset
        .checked_add(length)
        .and_then(|end| buffer.get(offset..end))
        .ok_or_else(|| Error::TextureLoader {
            loader,
            reason: format!(
                "{length} bytes at {offset} run past the end of a {}-byte file",
                buffer.len()
            ),
        })
}

/// The first `N` little-endian 32-bit words at `offset`.
pub(super) fn header_words<const N: usize>(
    loader: &'static str,
    buffer: &[u8],
    offset: usize,
) -> Result<[u32; N], Error> {
    let bytes = view(loader, buffer, offset, N * size_of::<u32>())?;
    let mut words = [0; N];
    for (word, bytes) in words.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    Ok(words)
}

/// The bytes of a `width` x `height` level in `block` texels of `block_bytes`,
/// `usize::MAX` when that overflows so that [`view`] refuses it.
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
