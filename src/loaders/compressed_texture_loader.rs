//! Port of `three.js/src/loaders/CompressedTextureLoader.js`: what `DDSLoader`,
//! `KTXLoader` and `PVRLoader` parse a file to, and the texture it becomes.
//!
//! Upstream's `load()` returns a 2D or a cube texture by what the file holds,
//! and takes six files for the faces of a cube map. Here those are `load()`,
//! `load_cube()` and `load_cube_faces()`.

use std::path::Path;

use super::loader::LoaderSettings;
use super::{EngineFormat, EngineType};
use crate::error::Error;
use crate::textures::{CubeTexture, MinFilter, Mipmap, Texture, TextureFilter};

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
    /// The `CompressedTexture` `load()` builds: `Texture` defaults, with
    /// `minFilter = LinearFilter` when there is only one level. An error for a
    /// cube map, and for what WebGPU would refuse: a format it has no name for,
    /// such as PVRTC, and levels that are not those of a texture this size.
    pub fn into_texture(self) -> Result<Texture, Error> {
        if self.is_cubemap {
            return Err(refuse("the file is a cube map: use load_cube()"));
        }
        let format = self.checked_format(1)?;
        let texture = Texture::compressed(self.mipmaps, self.width, self.height, format);
        if self.mipmap_count == 1 {
            texture.set_min_filter(MinFilter::Linear);
        }
        Ok(texture)
    }

    /// The same for a cube map: a `CompressedCubeTexture`. WebGPU wants its
    /// faces square, which upstream leaves to validation.
    pub fn into_cube_texture(self) -> Result<CubeTexture, Error> {
        if !self.is_cubemap {
            return Err(refuse("the file is not a cube map: use load()"));
        }
        if self.width != self.height {
            return Err(refuse("the faces of a cube map are not square"));
        }
        let format = self.checked_format(CUBE_FACES)?;
        let levels = self.mipmaps.len() / CUBE_FACES;
        let mut mipmaps = self.mipmaps.into_iter();
        let faces = (0..CUBE_FACES)
            .map(|_| mipmaps.by_ref().take(levels).collect())
            .collect();
        Ok(cube_texture(faces, format))
    }

    /// The GPU format, once every level of each of the `faces` is known to
    /// have the size and bytes the upload will read.
    fn checked_format(&self, faces: usize) -> Result<wgpu::TextureFormat, Error> {
        let format = self.format.gpu_format(EngineType::UnsignedByte, false)?;
        let levels = self.mipmaps.len() / faces;
        let (block_width, block_height) = format.block_dimensions();
        let block_bytes = format
            .block_copy_size(None)
            .expect("three-rs: a colour format has one block size");
        if self.width == 0
            || self.height == 0
            || !self.width.is_multiple_of(block_width)
            || !self.height.is_multiple_of(block_height)
            || levels == 0
            || !self.mipmaps.len().is_multiple_of(faces)
            || levels > self.width.max(self.height).ilog2() as usize + 1
        {
            return Err(refuse(format!(
                "WebGPU has no {}x{} {format:?} texture with {levels} levels",
                self.width, self.height
            )));
        }
        for (index, mip) in self.mipmaps.iter().enumerate() {
            let level = index % levels;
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
        Ok(format)
    }
}

fn refuse(reason: impl Into<String>) -> Error {
    Error::parse("CompressedTextureLoader", reason.into())
}

fn cube_texture(faces: Vec<Vec<Mipmap>>, format: wgpu::TextureFormat) -> CubeTexture {
    let single_level = faces[0].len() == 1;
    let texture = CubeTexture::compressed(faces, format);
    if single_level {
        texture.set_filters(MinFilter::Linear, TextureFilter::Linear);
    }
    texture
}

/// `load( [ px, nx, py, ny, pz, nz ] )`. Upstream takes the format of the file
/// that arrives last; files that differ are an error here.
pub(super) fn load_faces<P: AsRef<Path>>(
    settings: &LoaderSettings,
    parse: impl Fn(&[u8]) -> Result<CompressedTexData, Error>,
    paths: [P; CUBE_FACES],
) -> Result<CubeTexture, Error> {
    let mut shape = None;
    let mut faces = Vec::with_capacity(CUBE_FACES);
    for path in &paths {
        faces.push(settings.load_with(path.as_ref(), |_, bytes| {
            let face = parse(&bytes)?;
            if face.is_cubemap || face.width != face.height {
                return Err(refuse("expected one square face in each file"));
            }
            let of_this = (face.checked_format(1)?, face.width, face.mipmaps.len());
            if *shape.get_or_insert(of_this) != of_this {
                return Err(refuse("the six faces differ in size, format or levels"));
            }
            Ok(face.mipmaps)
        })?);
    }
    let (format, ..) = shape.expect("three-rs: there are six faces");
    Ok(cube_texture(faces, format))
}

/// `CompressedTextureLoader.load()` for cube maps, for a loader with
/// `settings` and a `parse( buffer, loadMipmaps )`.
macro_rules! impl_cube_loads {
    ($loader:ident) => {
        impl $loader {
            /// `loader.load( url )` for a file that holds all six faces of a
            /// cube map, synchronously.
            pub fn load_cube(
                &self,
                path: impl AsRef<std::path::Path>,
            ) -> Result<crate::textures::CubeTexture, crate::error::Error> {
                self.settings.load_with(path.as_ref(), |_, bytes| {
                    self.parse(&bytes, true)?.into_cube_texture()
                })
            }

            /// `loader.load( [ px, nx, py, ny, pz, nz ] )`, synchronously: one
            /// file for each face of a cube map.
            pub fn load_cube_faces<P: AsRef<std::path::Path>>(
                &self,
                paths: [P; 6],
            ) -> Result<crate::textures::CubeTexture, crate::error::Error> {
                crate::loaders::compressed_texture_loader::load_faces(
                    &self.settings,
                    |bytes| self.parse(bytes, true),
                    paths,
                )
            }
        }
    };
}
pub(super) use impl_cube_loads;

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
