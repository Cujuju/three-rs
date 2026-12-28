//! Port of `three.js/src/loaders/DataTextureLoader.js`: the base of loaders
//! whose `parse()` gives texel data rather than a texture.

use std::path::Path;

use super::loader::{Loader, ParseFailure};
use crate::error::Error;
use crate::math::ColorSpace;
use crate::textures::{Image, MinFilter, Texture, TextureFilter, Wrapping};

/// `texData.data`, with `texData.format` and `texData.type`: rows of texels.
#[derive(Debug, Clone, PartialEq)]
pub enum TexelData {
    /// `RGBAFormat`, `UnsignedByteType`: three.js' defaults.
    Rgba8(Vec<u8>),
    /// `RGBAFormat`, `HalfFloatType`.
    Rgba16Float(Vec<u16>),
    /// `RGBAFormat`, `FloatType`.
    Rgba32Float(Vec<f32>),
    /// `RGFormat`, `HalfFloatType`.
    Rg16Float(Vec<u16>),
    /// `RGFormat`, `FloatType`.
    Rg32Float(Vec<f32>),
    /// `RedFormat`, `UnsignedByteType`.
    R8(Vec<u8>),
    /// `RedFormat`, `HalfFloatType`.
    R16Float(Vec<u16>),
    /// `RedFormat`, `FloatType`.
    R32Float(Vec<f32>),
}

/// `DataTextureLoader~TexData`: what a `parse()` returns. A `None` leaves
/// three.js' default, which the field names.
#[derive(Debug, Clone)]
pub struct TexData {
    /// `texData.width`.
    pub width: u32,
    /// `texData.height`.
    pub height: u32,
    /// `texData.data`, or `texData.image.data`.
    pub data: TexelData,
    /// `texData.wrapS`: `ClampToEdgeWrapping`.
    pub wrap_s: Option<Wrapping>,
    /// `texData.wrapT`: `ClampToEdgeWrapping`.
    pub wrap_t: Option<Wrapping>,
    /// `texData.magFilter`: `LinearFilter`.
    pub mag_filter: Option<TextureFilter>,
    /// `texData.minFilter`: `LinearFilter`. [`mipmaps`](Self::mipmaps)
    /// override it.
    pub min_filter: Option<MinFilter>,
    /// `texData.anisotropy`: 1.
    pub anisotropy: Option<u16>,
    /// `texData.colorSpace`: `NoColorSpace`.
    pub color_space: Option<ColorSpace>,
    /// `texData.flipY`: `false`.
    pub flip_y: Option<bool>,
    /// `texData.generateMipmaps`: `false`.
    pub generate_mipmaps: Option<bool>,
    /// `texData.mipmaps`, level 0 first, in the format of `data`. They set
    /// `minFilter` to `LinearMipmapLinearFilter`.
    pub mipmaps: Option<Vec<Image>>,
    /// `texData.mipmapCount`: 1 sets `minFilter` to `LinearFilter`.
    pub mipmap_count: Option<u32>,
}

impl TexData {
    /// Texel data with every setting at its default.
    pub fn new(width: u32, height: u32, data: TexelData) -> Self {
        Self {
            width,
            height,
            data,
            wrap_s: None,
            wrap_t: None,
            mag_filter: None,
            min_filter: None,
            anisotropy: None,
            color_space: None,
            flip_y: None,
            generate_mipmaps: None,
            mipmaps: None,
            mipmap_count: None,
        }
    }

    /// `_applyTexData( new DataTexture(), texData )`. Panics if `data` does
    /// not hold `width * height` texels, as the [`Texture`] constructors do.
    pub fn into_texture(self) -> Texture {
        let (width, height) = (self.width, self.height);
        let texture = match self.data {
            TexelData::Rgba8(data) => Texture::data_rgba8(width, height, data),
            TexelData::Rgba16Float(data) => Texture::data_rgba16float(width, height, &data),
            TexelData::Rgba32Float(data) => Texture::data_rgba32float(width, height, &data),
            TexelData::Rg16Float(data) => Texture::data_float(
                width,
                height,
                wgpu::TextureFormat::Rg16Float,
                bytemuck::cast_slice(&data),
            ),
            TexelData::Rg32Float(data) => Texture::data_float(
                width,
                height,
                wgpu::TextureFormat::Rg32Float,
                bytemuck::cast_slice(&data),
            ),
            TexelData::R8(data) => Texture::data_r8(width, height, &data),
            TexelData::R16Float(data) => Texture::data_r16float(width, height, &data),
            TexelData::R32Float(data) => Texture::data_r32float(width, height, &data),
        };
        // `DataTexture`'s own defaults, which the constructors above share only
        // in part.
        texture.set_flip_y(self.flip_y.unwrap_or(false));
        texture.set_generate_mipmaps(self.generate_mipmaps.unwrap_or(false));
        texture.set_color_space(self.color_space.unwrap_or(ColorSpace::NoColorSpace));

        texture.set_wrapping(
            self.wrap_s.unwrap_or(Wrapping::ClampToEdge),
            self.wrap_t.unwrap_or(Wrapping::ClampToEdge),
        );
        texture.set_mag_filter(self.mag_filter.unwrap_or(TextureFilter::Linear));
        texture.set_min_filter(self.min_filter.unwrap_or(MinFilter::Linear));
        texture.set_anisotropy(self.anisotropy.unwrap_or(1));
        if let Some(mipmaps) = self.mipmaps {
            texture.set_mipmaps(mipmaps);
            texture.set_min_filter(MinFilter::LinearMipmapLinear);
        }
        if self.mipmap_count == Some(1) {
            texture.set_min_filter(MinFilter::Linear);
        }
        texture.set_needs_update();
        texture
    }
}

/// three.js' `DataTextureLoader`: implement [`parse_tex_data`] and get
/// `load()` and `createDataTexture()`.
///
/// [`parse_tex_data`]: Self::parse_tex_data
pub trait DataTextureLoader: Loader {
    /// `loader.parse( buffer )`, which a subclass implements.
    fn parse_tex_data(&self, buffer: &[u8]) -> Result<TexData, Error>;

    /// `DataTextureLoader.load( url )`, synchronously. As in three.js, a file
    /// that does not parse is not reported to the manager's `on_error`.
    fn load_data_texture(&self, url: &Path) -> Result<Texture, Error> {
        self.base()
            .load_file(url, ParseFailure::Unreported, |_, buffer| {
                self.create_data_texture(buffer)
            })
    }

    /// `loader.createDataTexture( buffer )`.
    fn create_data_texture(&self, buffer: &[u8]) -> Result<Texture, Error> {
        Ok(self.parse_tex_data(buffer)?.into_texture())
    }
}
