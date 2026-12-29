//! Port of `three.js/examples/jsm/loaders/KTX2Loader.js` — KTX 2.0 textures,
//! Basis Universal (ETC1S, UASTC, UASTC HDR 4x4) transcoded to whatever the
//! device can sample, everything else handed through as stored.
//!
//! Three does this in three pieces, and so does the port:
//!
//! * the container is read by `ktx-parse` upstream and by the [`ktx2`] crate
//!   here;
//! * Basis Universal payloads go through Binomial's C++ transcoder, compiled
//!   to wasm (`examples/jsm/libs/basis/basis_transcoder.wasm`) and run in a
//!   Web Worker upstream, and through [`basisu`], a pure-Rust port of the same
//!   transcoder, here — synchronously, because the port's loaders are (see
//!   `crate::io`);
//! * Zstandard-supercompressed levels of non-Basis files are inflated by
//!   `zstddec` upstream and by [`ruzstd`] here. Those of Basis files are
//!   inflated by the Basis transcoder upstream, and by [`ruzstd`] here too,
//!   before `basisu` sees the file.
//!
//! Everything around those — which transcode target a device gets
//! (`getTranscoderFormat`), which texture class and filters come out
//! (`_createTextureFrom`, `createRawTexture`), the colour space
//! (`parseColorSpace`) — is ported line for line. `tests/ktx2_loader.rs` runs
//! three's own `KTX2Loader` under node (`tools/ktx2_reference.mjs`) over every
//! `.ktx2` in the three.js checkout, for four device profiles, and asserts this
//! loader produces the same class, format, type, colour space, filters and —
//! byte for byte — the same mip levels.
//!
//! # `basisu` against three's wasm
//!
//! `basisu` tracks Basis Universal v2.1; three vendors an older build. They
//! agree bit for bit on every target the loader asks for but one: ETC1S to
//! BC7, where v2 added a cross-block chroma-filtering pass that three's build
//! does not run. The port turns it off (`NO_ETC1S_CHROMA_FILTERING`), which is
//! what makes that path exact too; see [`transcode_flags`].
//!
//! # What the result is
//!
//! [`Ktx2Loader::parse`] returns a [`Ktx2Texture`]: the class three would
//! construct plus every field three's texture carries, in three's own terms
//! ([`EngineFormat`], [`EngineType`], [`Ktx2ColorSpace`]). That is what the
//! oracle test compares. [`Ktx2Texture::into_texture`] turns it into the
//! port's [`Texture`], resolving `( format, type, colorSpace )` to one
//! `wgpu::TextureFormat` the way `WebGPUTextureUtils.getFormat()` does.
//! A `CompressedCubeTexture` becomes a [`CubeTexture`] through
//! [`Ktx2Texture::into_cube_texture`]. `Data3DTexture` results load (and are
//! checked by the oracle) but have no renderer path yet, so `into_texture`
//! refuses them rather than hand back something that samples wrong.

use std::borrow::Cow;
use std::path::Path;

use basisu::{DecodeFlags, SourceFormat, TargetFormat, Transcoder};
use ktx2::{ColorPrimaries, Format, SupercompressionScheme, TransferFunction};

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use crate::error::Error;
use crate::math::ColorSpace;
use crate::textures::{CubeTexture, MinFilter, Mipmap, Texture, TextureFilter};

/// `KTX2Loader.workerConfig` — which compressed families the device can
/// sample, as `detectSupport()` found them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Ktx2Support {
    /// `texture-compression-astc`.
    pub astc: bool,
    /// `WEBGL_compressed_texture_etc1` — never true on WebGPU (see
    /// [`Ktx2Support::from_features`]).
    pub etc1: bool,
    /// `texture-compression-etc2`.
    pub etc2: bool,
    /// `WEBGL_compressed_texture_s3tc` — never true on WebGPU; DXT is reached
    /// through `bptc` instead (see [`Ktx2Support::from_features`]).
    pub dxt: bool,
    /// `texture-compression-bc`.
    pub bptc: bool,
    /// `WEBGL_compressed_texture_pvrtc` — never true on WebGPU (see
    /// [`Ktx2Support::from_features`]).
    pub pvrtc: bool,
}

impl Ktx2Support {
    /// `detectSupport( renderer )` for a `WebGPURenderer`: each flag is
    /// `renderer.hasFeature( 'texture-compression-…' )`.
    ///
    /// WebGPU names three of the families three asks about —
    /// `texture-compression-astc`, `-etc2` and `-bc` — and those map onto
    /// wgpu's features one to one. `-etc1`, `-s3tc` and `-pvrtc` are not
    /// WebGPU feature names at all, so `hasFeature` is false for them in every
    /// browser: DXT is reached through `bptc` (which ranks above it for every
    /// Basis format anyway), and ETC1 and PVRTC never are. `astcHDRSupported`
    /// is hardcoded false upstream (gpuweb/gpuweb#3856), so UASTC HDR always
    /// transcodes.
    pub fn from_features(features: wgpu::Features) -> Self {
        Self {
            astc: features.contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC),
            etc1: false,
            etc2: features.contains(wgpu::Features::TEXTURE_COMPRESSION_ETC2),
            dxt: false,
            bptc: features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
            pvrtc: false,
        }
    }
}

/// `KTX2Loader`.
#[derive(Clone, Debug, Default)]
pub struct Ktx2Loader {
    base: LoaderBase,
    config: Ktx2Support,
}

impl_loader!(Ktx2Loader);

/// Which texture class three's loader constructs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ktx2Class {
    /// `CompressedTexture`.
    CompressedTexture,
    /// `CompressedArrayTexture`.
    CompressedArrayTexture,
    /// `CompressedCubeTexture`.
    CompressedCubeTexture,
    /// `DataTexture`.
    DataTexture,
    /// `Data3DTexture`.
    Data3DTexture,
}

impl Ktx2Class {
    /// `texture.constructor.name`.
    pub fn name(self) -> &'static str {
        match self {
            Ktx2Class::CompressedTexture => "CompressedTexture",
            Ktx2Class::CompressedArrayTexture => "CompressedArrayTexture",
            Ktx2Class::CompressedCubeTexture => "CompressedCubeTexture",
            Ktx2Class::DataTexture => "DataTexture",
            Ktx2Class::Data3DTexture => "Data3DTexture",
        }
    }
}

/// `texture.format` — the texture format constants of `constants.js`. The
/// discriminant *is* the constant, so `format as u32` is what three's texture
/// holds. `KTX2Loader` produces a subset of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
#[non_exhaustive]
pub enum EngineFormat {
    /// `AlphaFormat`.
    Alpha = 1021,
    /// `RGBFormat`.
    Rgb = 1022,
    /// `RGBAFormat`.
    Rgba = 1023,
    /// `DepthFormat`.
    Depth = 1026,
    /// `DepthStencilFormat`.
    DepthStencil = 1027,
    /// `RedFormat`.
    Red = 1028,
    /// `RedIntegerFormat`.
    RedInteger = 1029,
    /// `RGFormat`.
    Rg = 1030,
    /// `RGIntegerFormat`.
    RgInteger = 1031,
    /// `RGBIntegerFormat`.
    RgbInteger = 1032,
    /// `RGBAIntegerFormat`.
    RgbaInteger = 1033,
    /// `RGB_S3TC_DXT1_Format`.
    RgbS3tcDxt1 = 33776,
    /// `RGBA_S3TC_DXT1_Format`.
    RgbaS3tcDxt1 = 33777,
    /// `RGBA_S3TC_DXT3_Format`.
    RgbaS3tcDxt3 = 33778,
    /// `RGBA_S3TC_DXT5_Format`.
    RgbaS3tcDxt5 = 33779,
    /// `RGB_PVRTC_4BPPV1_Format`.
    RgbPvrtc4bppV1 = 35840,
    /// `RGB_PVRTC_2BPPV1_Format`.
    RgbPvrtc2bppV1 = 35841,
    /// `RGBA_PVRTC_4BPPV1_Format`.
    RgbaPvrtc4bppV1 = 35842,
    /// `RGBA_PVRTC_2BPPV1_Format`.
    RgbaPvrtc2bppV1 = 35843,
    /// `RGB_ETC1_Format`.
    RgbEtc1 = 36196,
    /// `RED_RGTC1_Format`.
    RedRgtc1 = 36283,
    /// `SIGNED_RED_RGTC1_Format`.
    SignedRedRgtc1 = 36284,
    /// `RED_GREEN_RGTC2_Format`.
    RedGreenRgtc2 = 36285,
    /// `SIGNED_RED_GREEN_RGTC2_Format`.
    SignedRedGreenRgtc2 = 36286,
    /// `RGBA_BPTC_Format`.
    RgbaBptc = 36492,
    /// `RGB_BPTC_SIGNED_Format`.
    RgbBptcSigned = 36494,
    /// `RGB_BPTC_UNSIGNED_Format`.
    RgbBptcUnsigned = 36495,
    /// `R11_EAC_Format`.
    R11Eac = 37488,
    /// `SIGNED_R11_EAC_Format`.
    SignedR11Eac = 37489,
    /// `RG11_EAC_Format`.
    Rg11Eac = 37490,
    /// `SIGNED_RG11_EAC_Format`.
    SignedRg11Eac = 37491,
    /// `RGB_ETC2_Format`.
    RgbEtc2 = 37492,
    /// `RGBA_ETC2_EAC_Format`.
    RgbaEtc2Eac = 37496,
    /// `RGBA_ASTC_4x4_Format`.
    RgbaAstc4x4 = 37808,
    /// `RGBA_ASTC_5x4_Format`.
    RgbaAstc5x4 = 37809,
    /// `RGBA_ASTC_5x5_Format`.
    RgbaAstc5x5 = 37810,
    /// `RGBA_ASTC_6x5_Format`.
    RgbaAstc6x5 = 37811,
    /// `RGBA_ASTC_6x6_Format`.
    RgbaAstc6x6 = 37812,
    /// `RGBA_ASTC_8x5_Format`.
    RgbaAstc8x5 = 37813,
    /// `RGBA_ASTC_8x6_Format`.
    RgbaAstc8x6 = 37814,
    /// `RGBA_ASTC_8x8_Format`.
    RgbaAstc8x8 = 37815,
    /// `RGBA_ASTC_10x5_Format`.
    RgbaAstc10x5 = 37816,
    /// `RGBA_ASTC_10x6_Format`.
    RgbaAstc10x6 = 37817,
    /// `RGBA_ASTC_10x8_Format`.
    RgbaAstc10x8 = 37818,
    /// `RGBA_ASTC_10x10_Format`.
    RgbaAstc10x10 = 37819,
    /// `RGBA_ASTC_12x10_Format`.
    RgbaAstc12x10 = 37820,
    /// `RGBA_ASTC_12x12_Format`.
    RgbaAstc12x12 = 37821,
}

impl EngineFormat {
    /// Every variant, for [`from_constant`](Self::from_constant).
    const ALL: &[Self] = &[
        Self::Alpha,
        Self::Rgb,
        Self::Rgba,
        Self::Depth,
        Self::DepthStencil,
        Self::Red,
        Self::RedInteger,
        Self::Rg,
        Self::RgInteger,
        Self::RgbInteger,
        Self::RgbaInteger,
        Self::RgbS3tcDxt1,
        Self::RgbaS3tcDxt1,
        Self::RgbaS3tcDxt3,
        Self::RgbaS3tcDxt5,
        Self::RgbPvrtc4bppV1,
        Self::RgbPvrtc2bppV1,
        Self::RgbaPvrtc4bppV1,
        Self::RgbaPvrtc2bppV1,
        Self::RgbEtc1,
        Self::RedRgtc1,
        Self::SignedRedRgtc1,
        Self::RedGreenRgtc2,
        Self::SignedRedGreenRgtc2,
        Self::RgbaBptc,
        Self::RgbBptcSigned,
        Self::RgbBptcUnsigned,
        Self::R11Eac,
        Self::SignedR11Eac,
        Self::Rg11Eac,
        Self::SignedRg11Eac,
        Self::RgbEtc2,
        Self::RgbaEtc2Eac,
        Self::RgbaAstc4x4,
        Self::RgbaAstc5x4,
        Self::RgbaAstc5x5,
        Self::RgbaAstc6x5,
        Self::RgbaAstc6x6,
        Self::RgbaAstc8x5,
        Self::RgbaAstc8x6,
        Self::RgbaAstc8x8,
        Self::RgbaAstc10x5,
        Self::RgbaAstc10x6,
        Self::RgbaAstc10x8,
        Self::RgbaAstc10x10,
        Self::RgbaAstc12x10,
        Self::RgbaAstc12x12,
    ];

    /// The format a three.js constant names. The compressed ones are the
    /// OpenGL enums, which is what a KTX 1.0 file stores.
    pub fn from_constant(constant: u32) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|format| *format as u32 == constant)
    }

    /// `WebGPUTextureUtils.getFormat()` for a `CompressedTexture` of
    /// `UnsignedByteType`: every block format, and the `RGBAFormat` that
    /// `DDSLoader` gives an uncompressed file. `None` where WebGPU has no such
    /// format, as for PVRTC.
    pub(crate) fn compressed_gpu_format(self, srgb: bool) -> Option<wgpu::TextureFormat> {
        use wgpu::{AstcBlock as B, AstcChannel, TextureFormat as G};
        let astc = |block| G::Astc {
            block,
            channel: AstcChannel::Unorm,
        };
        let linear = match self {
            Self::Rgba => G::Rgba8Unorm,
            Self::RgbS3tcDxt1 | Self::RgbaS3tcDxt1 => G::Bc1RgbaUnorm,
            Self::RgbaS3tcDxt3 => G::Bc2RgbaUnorm,
            Self::RgbaS3tcDxt5 => G::Bc3RgbaUnorm,
            Self::RedRgtc1 => G::Bc4RUnorm,
            Self::SignedRedRgtc1 => G::Bc4RSnorm,
            Self::RedGreenRgtc2 => G::Bc5RgUnorm,
            Self::SignedRedGreenRgtc2 => G::Bc5RgSnorm,
            Self::RgbaBptc => G::Bc7RgbaUnorm,
            Self::RgbBptcSigned => G::Bc6hRgbFloat,
            Self::RgbBptcUnsigned => G::Bc6hRgbUfloat,
            Self::RgbEtc1 | Self::RgbEtc2 => G::Etc2Rgb8Unorm,
            Self::RgbaEtc2Eac => G::Etc2Rgba8Unorm,
            Self::R11Eac => G::EacR11Unorm,
            Self::SignedR11Eac => G::EacR11Snorm,
            Self::Rg11Eac => G::EacRg11Unorm,
            Self::SignedRg11Eac => G::EacRg11Snorm,
            Self::RgbaAstc4x4 => astc(B::B4x4),
            Self::RgbaAstc5x4 => astc(B::B5x4),
            Self::RgbaAstc5x5 => astc(B::B5x5),
            Self::RgbaAstc6x5 => astc(B::B6x5),
            Self::RgbaAstc6x6 => astc(B::B6x6),
            Self::RgbaAstc8x5 => astc(B::B8x5),
            Self::RgbaAstc8x6 => astc(B::B8x6),
            Self::RgbaAstc8x8 => astc(B::B8x8),
            Self::RgbaAstc10x5 => astc(B::B10x5),
            Self::RgbaAstc10x6 => astc(B::B10x6),
            Self::RgbaAstc10x8 => astc(B::B10x8),
            Self::RgbaAstc10x10 => astc(B::B10x10),
            Self::RgbaAstc12x10 => astc(B::B12x10),
            Self::RgbaAstc12x12 => astc(B::B12x12),
            Self::Alpha
            | Self::Rgb
            | Self::Depth
            | Self::DepthStencil
            | Self::RedInteger
            | Self::RgInteger
            | Self::RgbInteger
            | Self::RgbaInteger
            | Self::Red
            | Self::Rg
            | Self::RgbPvrtc4bppV1
            | Self::RgbPvrtc2bppV1
            | Self::RgbaPvrtc4bppV1
            | Self::RgbaPvrtc2bppV1 => return None,
        };
        Some(if srgb {
            linear.add_srgb_suffix()
        } else {
            linear
        })
    }
}

/// `texture.type` — likewise the `constants.js` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
#[non_exhaustive]
pub enum EngineType {
    /// `UnsignedByteType`.
    UnsignedByte = 1009,
    /// `ByteType`.
    Byte = 1010,
    /// `ShortType`.
    Short = 1011,
    /// `UnsignedShortType`.
    UnsignedShort = 1012,
    /// `IntType`.
    Int = 1013,
    /// `UnsignedIntType`.
    UnsignedInt = 1014,
    /// `FloatType`.
    Float = 1015,
    /// `HalfFloatType`.
    HalfFloat = 1016,
    /// `UnsignedShort4444Type`.
    UnsignedShort4444 = 1017,
    /// `UnsignedShort5551Type`.
    UnsignedShort5551 = 1018,
    /// `UnsignedInt248Type`.
    UnsignedInt248 = 1020,
    /// `UnsignedInt101111Type`.
    UnsignedInt101111 = 35899,
    /// `UnsignedInt5999Type`.
    UnsignedInt5999 = 35902,
}

/// `parseColorSpace( container )`'s answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ktx2ColorSpace {
    /// `NoColorSpace` — `''`.
    NoColorSpace,
    /// `SRGBColorSpace` — `'srgb'`.
    Srgb,
    /// `LinearSRGBColorSpace` — `'srgb-linear'`.
    LinearSrgb,
    /// `DisplayP3ColorSpace` — `'display-p3'`.
    DisplayP3,
    /// `LinearDisplayP3ColorSpace` — `'display-p3-linear'`.
    LinearDisplayP3,
}

impl Ktx2ColorSpace {
    /// The same space as `texture.colorSpace` takes it.
    fn engine(self) -> ColorSpace {
        match self {
            Ktx2ColorSpace::NoColorSpace => ColorSpace::NoColorSpace,
            Ktx2ColorSpace::Srgb => ColorSpace::Srgb,
            Ktx2ColorSpace::LinearSrgb => ColorSpace::LinearSrgb,
            Ktx2ColorSpace::DisplayP3 => ColorSpace::DisplayP3,
            Ktx2ColorSpace::LinearDisplayP3 => ColorSpace::LinearDisplayP3,
        }
    }

    /// The string three's colour-space constants are.
    pub fn name(self) -> &'static str {
        match self {
            Ktx2ColorSpace::NoColorSpace => "",
            Ktx2ColorSpace::Srgb => "srgb",
            Ktx2ColorSpace::LinearSrgb => "srgb-linear",
            Ktx2ColorSpace::DisplayP3 => "display-p3",
            Ktx2ColorSpace::LinearDisplayP3 => "display-p3-linear",
        }
    }

    /// `ColorManagement.getTransfer( colorSpace ) === SRGBTransfer` — whether
    /// `getFormat()` picks the `-srgb` GPU format.
    pub(crate) fn is_srgb_transfer(self) -> bool {
        matches!(self, Ktx2ColorSpace::Srgb | Ktx2ColorSpace::DisplayP3)
    }
}

/// What `KTX2Loader.parse()` hands to `onLoad`: the texture three builds, as
/// data.
#[derive(Clone, Debug)]
pub struct Ktx2Texture {
    /// `texture.constructor.name`.
    pub class: Ktx2Class,
    /// `texture.format`.
    pub format: EngineFormat,
    /// `texture.type`.
    pub texture_type: EngineType,
    /// `texture.colorSpace`.
    pub color_space: Ktx2ColorSpace,
    /// `texture.premultiplyAlpha`.
    pub premultiply_alpha: bool,
    /// `texture.minFilter`.
    pub min_filter: MinFilter,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.generateMipmaps`.
    pub generate_mipmaps: bool,
    /// `texture.normalized` — true only for `R16G16B16A16_UNORM`.
    pub normalized: bool,
    /// `image.width` / `image.height` (face 0's, for a cube).
    pub width: u32,
    /// `image.height` (face 0's, for a cube).
    pub height: u32,
    /// `image.depth`: the layer count of a `CompressedArrayTexture`, the
    /// depth of a `Data3DTexture`, 0 otherwise.
    pub depth: u32,
    /// `texture.mipmaps`, or for a `CompressedCubeTexture` each of the six
    /// faces' `mipmaps` — always one entry otherwise.
    pub faces: Vec<Vec<Mipmap>>,
}

impl Ktx2Loader {
    /// `new KTX2Loader()` before `detectSupport()`: no compressed family at
    /// all, so every Basis texture transcodes to its uncompressed fallback
    /// (`RGBA32`, or `RGBA_HALF` for HDR), which any device samples.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.detectSupport( renderer )`.
    pub fn detect_support(mut self, renderer: &crate::renderer::Renderer) -> Self {
        self.config = Ktx2Support::from_features(renderer.features());
        self
    }

    /// `detectSupport()` against a feature set rather than a renderer — for
    /// a host that knows its device, and for the tests, which describe one.
    pub fn with_support(mut self, support: Ktx2Support) -> Self {
        self.config = support;
        self
    }

    /// The compressed-texture families this loader was configured to use.
    pub fn support(&self) -> Ktx2Support {
        self.config
    }

    /// `loader.load( url, onLoad )`, synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Ktx2Texture, Error> {
        self.base
            .load_file(url.as_ref(), ParseFailure::Unreported, |_, buffer| {
                self.parse(buffer)
            })
    }

    /// `loader.parse( buffer, onLoad )` — `_createTexture( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<Ktx2Texture, Error> {
        let container = ktx2::Reader::new(buffer)
            .map_err(|error| ktx2_error(format!("Invalid or unsupported .ktx2 file: {error}")))?;
        let header = container.header();

        // Basis UASTC HDR is a subset of ASTC, which can be transcoded
        // efficiently to BC6H. To detect whether a KTX2 file uses Basis UASTC
        // HDR, or default ASTC, inspect the DFD color model.
        let is_basis_hdr = header.format == Some(Format::ASTC_4x4_SFLOAT_BLOCK)
            && container.color_model().map(|model| model.value()) == Some(0xA7);

        // `astcHDRSupported` is always false on WebGPU (see `Ktx2Support`).
        let needs_transcoder = header.format.is_none() || is_basis_hdr;

        if !needs_transcoder {
            return create_raw_texture(&container);
        }

        let transcoded = self.transcode(&inflate_basis_levels(buffer, &container)?)?;
        Ok(create_texture_from(transcoded, &container))
    }

    /// `KTX2Loader.BasisWorker`'s `transcode( buffer )`.
    fn transcode(&self, buffer: &[u8]) -> Result<Transcoded, Error> {
        let file = Transcoder::new(buffer)
            .map_err(|_| ktx2_error("Invalid or unsupported .ktx2 file".to_string()))?;

        let basis_format = match file.source_format() {
            SourceFormat::UastcLdr => BasisFormat::Uastc,
            SourceFormat::Etc1s => BasisFormat::Etc1s,
            SourceFormat::UastcHdr4x4 => BasisFormat::UastcHdr,
            // three's transcoder predates XUASTC and the 6x6 HDR codecs:
            // `ktx2File.isUASTC() / isETC1S() / isHDR()` all answer no.
            _ => return Err(ktx2_error("Unknown Basis encoding".to_string())),
        };

        let (width, height) = file.base_dimensions();
        let layer_count = file.layer_count().max(1);
        let level_count = file.level_count();
        let face_count = file.face_count().max(1);
        let has_alpha = file.has_alpha();

        let choice = transcoder_format(&self.config, basis_format, width, height, has_alpha)?;

        if width == 0 || height == 0 || level_count == 0 {
            return Err(ktx2_error("Invalid texture".to_string()));
        }

        let flags = transcode_flags(basis_format, choice.transcoder_format);

        let mut faces = Vec::with_capacity(face_count as usize);
        for face in 0..face_count {
            let mut mipmaps = Vec::with_capacity(level_count as usize);
            for mip in 0..level_count {
                let info = file
                    .image_level_info(mip)
                    .map_err(|error| ktx2_error(format!(".transcodeImage failed: {error:?}")))?;

                let (mip_width, mip_height) = if level_count > 1 {
                    // `levelInfo.origWidth` / `origHeight`.
                    ((width >> mip).max(1), (height >> mip).max(1))
                } else {
                    // `levelInfo.width` / `height`: the size rounded up to
                    // whole 4x4 blocks, which is what lets a single-level
                    // texture with non-multiple-of-four dimensions upload
                    // (mrdoob/three.js#25908).
                    let (block_width, block_height) = file.source_format().block_dims();
                    (
                        info.num_blocks_x * block_width,
                        info.num_blocks_y * block_height,
                    )
                };

                // `concat( layerMips )`.
                let mut data = Vec::new();
                for layer in 0..layer_count {
                    let image = file
                        .transcode_image(mip, layer, face, choice.transcoder_format, flags)
                        .map_err(|error| {
                            ktx2_error(format!(".transcodeImage failed: {error:?}"))
                        })?;
                    data.extend_from_slice(&image);
                }

                mipmaps.push(Mipmap {
                    data,
                    width: mip_width,
                    height: mip_height,
                });
            }
            faces.push(mipmaps);
        }

        Ok(Transcoded {
            faces,
            width,
            height,
            format: choice.engine_format,
            texture_type: choice.engine_type,
        })
    }
}

/// `KTX2Loader.BasisFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BasisFormat {
    Etc1s,
    Uastc,
    UastcHdr,
}

/// The worker's reply: `{ faces, width, height, format, type }`.
struct Transcoded {
    faces: Vec<Vec<Mipmap>>,
    width: u32,
    height: u32,
    format: EngineFormat,
    texture_type: EngineType,
}

struct Choice {
    transcoder_format: TargetFormat,
    engine_format: EngineFormat,
    engine_type: EngineType,
}

/// One row of the worker's `FORMAT_OPTIONS`.
struct FormatOption {
    /// `opt.if` — `None` for the uncompressed fallbacks.
    supported: Option<fn(&Ktx2Support) -> bool>,
    basis_format: &'static [BasisFormat],
    /// `[ opaque, alpha ]`, or just one when the target has no alpha variant.
    transcoder_format: &'static [TargetFormat],
    engine_format: &'static [EngineFormat],
    engine_type: EngineType,
    priority_etc1s: u32,
    priority_uastc: u32,
    priority_hdr: u32,
    needs_power_of_two: bool,
}

/// `Infinity` in the priority columns: never chosen for that format.
const NEVER: u32 = u32::MAX;

/// `FORMAT_OPTIONS`, in the worker's order. The ETC1S and UASTC rankings are
/// "high quality > low quality > uncompressed"; UASTC HDR has BC6H and the
/// half-float fallback.
const FORMAT_OPTIONS: &[FormatOption] = &[
    FormatOption {
        supported: Some(|c| c.astc),
        basis_format: &[BasisFormat::Uastc],
        transcoder_format: &[TargetFormat::Astc4x4Rgba, TargetFormat::Astc4x4Rgba],
        engine_format: &[EngineFormat::RgbaAstc4x4, EngineFormat::RgbaAstc4x4],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: NEVER,
        priority_uastc: 1,
        priority_hdr: NEVER,
        needs_power_of_two: false,
    },
    FormatOption {
        supported: Some(|c| c.bptc),
        basis_format: &[BasisFormat::Etc1s, BasisFormat::Uastc],
        // `TranscoderFormat.BC7_M5` is 7 upstream, which the current
        // transcoder no longer has: its `transcoder_texture_format` 6 is the
        // one BC7 target, and three's wasm treats 7 as 6 (the output of the
        // two is identical there).
        transcoder_format: &[TargetFormat::Bc7Rgba, TargetFormat::Bc7Rgba],
        engine_format: &[EngineFormat::RgbaBptc, EngineFormat::RgbaBptc],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: 3,
        priority_uastc: 2,
        priority_hdr: NEVER,
        needs_power_of_two: false,
    },
    FormatOption {
        supported: Some(|c| c.dxt),
        basis_format: &[BasisFormat::Etc1s, BasisFormat::Uastc],
        transcoder_format: &[TargetFormat::Bc1Rgb, TargetFormat::Bc3Rgba],
        engine_format: &[EngineFormat::RgbaS3tcDxt1, EngineFormat::RgbaS3tcDxt5],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: 4,
        priority_uastc: 5,
        priority_hdr: NEVER,
        needs_power_of_two: false,
    },
    FormatOption {
        supported: Some(|c| c.etc2),
        basis_format: &[BasisFormat::Etc1s, BasisFormat::Uastc],
        transcoder_format: &[TargetFormat::Etc1Rgb, TargetFormat::Etc2Rgba],
        engine_format: &[EngineFormat::RgbEtc2, EngineFormat::RgbaEtc2Eac],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: 1,
        priority_uastc: 3,
        priority_hdr: NEVER,
        needs_power_of_two: false,
    },
    FormatOption {
        supported: Some(|c| c.etc1),
        basis_format: &[BasisFormat::Etc1s, BasisFormat::Uastc],
        transcoder_format: &[TargetFormat::Etc1Rgb],
        engine_format: &[EngineFormat::RgbEtc1],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: 2,
        priority_uastc: 4,
        priority_hdr: NEVER,
        needs_power_of_two: false,
    },
    FormatOption {
        supported: Some(|c| c.pvrtc),
        basis_format: &[BasisFormat::Etc1s, BasisFormat::Uastc],
        transcoder_format: &[TargetFormat::Pvrtc1_4Rgb, TargetFormat::Pvrtc1_4Rgba],
        engine_format: &[EngineFormat::RgbPvrtc4bppV1, EngineFormat::RgbaPvrtc4bppV1],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: 5,
        priority_uastc: 6,
        priority_hdr: NEVER,
        needs_power_of_two: true,
    },
    FormatOption {
        supported: Some(|c| c.bptc),
        basis_format: &[BasisFormat::UastcHdr],
        transcoder_format: &[TargetFormat::Bc6h],
        engine_format: &[EngineFormat::RgbBptcUnsigned],
        engine_type: EngineType::HalfFloat,
        priority_etc1s: NEVER,
        priority_uastc: NEVER,
        priority_hdr: 1,
        needs_power_of_two: false,
    },
    // Uncompressed fallbacks.
    FormatOption {
        supported: None,
        basis_format: &[BasisFormat::Etc1s, BasisFormat::Uastc],
        transcoder_format: &[TargetFormat::Rgba32, TargetFormat::Rgba32],
        engine_format: &[EngineFormat::Rgba, EngineFormat::Rgba],
        engine_type: EngineType::UnsignedByte,
        priority_etc1s: 100,
        priority_uastc: 100,
        priority_hdr: NEVER,
        needs_power_of_two: false,
    },
    FormatOption {
        supported: None,
        basis_format: &[BasisFormat::UastcHdr],
        transcoder_format: &[TargetFormat::RgbaHalf],
        engine_format: &[EngineFormat::Rgba],
        engine_type: EngineType::HalfFloat,
        priority_etc1s: NEVER,
        priority_uastc: NEVER,
        priority_hdr: 100,
        needs_power_of_two: false,
    },
];

/// `getTranscoderFormat( basisFormat, width, height, hasAlpha )`: the first
/// option, by the format's own priority, that the device supports.
fn transcoder_format(
    config: &Ktx2Support,
    basis_format: BasisFormat,
    width: u32,
    height: u32,
    has_alpha: bool,
) -> Result<Choice, Error> {
    let priority = |option: &FormatOption| match basis_format {
        BasisFormat::Etc1s => option.priority_etc1s,
        BasisFormat::Uastc => option.priority_uastc,
        BasisFormat::UastcHdr => option.priority_hdr,
    };

    // `OPTIONS[ basisFormat ]`: filtered to the format, stably sorted by its
    // priority, as `Array.prototype.sort` is.
    let mut options: Vec<&FormatOption> = FORMAT_OPTIONS
        .iter()
        .filter(|option| option.basis_format.contains(&basis_format))
        .collect();
    options.sort_by_key(|option| priority(option));

    for option in options {
        if let Some(supported) = option.supported {
            if !supported(config) {
                continue;
            }
        }
        if has_alpha && option.transcoder_format.len() < 2 {
            continue;
        }
        if option.needs_power_of_two && !(is_power_of_two(width) && is_power_of_two(height)) {
            continue;
        }

        let index = usize::from(has_alpha);
        return Ok(Choice {
            transcoder_format: option.transcoder_format[index],
            engine_format: option.engine_format[index],
            engine_type: option.engine_type,
        });
    }

    Err(ktx2_error(
        "Failed to identify transcoding target.".to_string(),
    ))
}

fn is_power_of_two(value: u32) -> bool {
    if value <= 2 {
        return true;
    }
    value & (value - 1) == 0
}

/// The worker calls `transcodeImage( dst, mip, layer, face, format, 0, -1, -1 )`
/// — decode flags 0 — on a Basis Universal 1.x build.
///
/// **Divergence, closed**: Basis Universal v2 (which `basisu` tracks) added a
/// cross-block chroma-filtering pass to the ETC1S → BC7 transcode and turns it
/// on by default. With it on, 13 of the 100 BC7 blocks of `2d_etc1s.ktx2`'s
/// top level differ from three's — and are further from the ETC1S → RGBA32
/// decode than three's are. `NO_ETC1S_CHROMA_FILTERING` is v2's own switch
/// back to the 1.x behaviour, and with it the output matches three's byte for
/// byte. No other target is affected by the flag (`docs/nodes.md` divergence
/// list, KTX2).
fn transcode_flags(basis_format: BasisFormat, target: TargetFormat) -> DecodeFlags {
    if basis_format == BasisFormat::Etc1s && target == TargetFormat::Bc7Rgba {
        DecodeFlags::NO_ETC1S_CHROMA_FILTERING
    } else {
        DecodeFlags::NONE
    }
}

/// `_createTextureFrom( transcodeResult, container )`.
fn create_texture_from(transcoded: Transcoded, container: &ktx2::Reader<&[u8]>) -> Ktx2Texture {
    let header = container.header();
    let single_level = transcoded.faces[0].len() == 1;

    let (class, depth) = if header.face_count == 6 {
        (Ktx2Class::CompressedCubeTexture, 0)
    } else if header.layer_count > 1 {
        (Ktx2Class::CompressedArrayTexture, header.layer_count)
    } else {
        (Ktx2Class::CompressedTexture, 0)
    };

    Ktx2Texture {
        class,
        format: transcoded.format,
        texture_type: transcoded.texture_type,
        color_space: parse_color_space(container),
        premultiply_alpha: container.is_alpha_premultiplied().unwrap_or(false),
        min_filter: if single_level {
            MinFilter::Linear
        } else {
            MinFilter::LinearMipmapLinear
        },
        mag_filter: TextureFilter::Linear,
        generate_mipmaps: false,
        normalized: false,
        width: transcoded.width,
        height: transcoded.height,
        depth,
        faces: transcoded.faces,
    }
}

/// `FORMAT_MAP[ vkFormat ]` and `TYPE_MAP[ vkFormat ]` together.
fn raw_format(format: Format) -> Option<(EngineFormat, EngineType)> {
    use EngineFormat as F;
    use EngineType as T;
    Some(match format {
        Format::R32G32B32A32_SFLOAT => (F::Rgba, T::Float),
        Format::R32G32_SFLOAT => (F::Rg, T::Float),
        Format::R32_SFLOAT => (F::Red, T::Float),

        Format::R16G16B16A16_SFLOAT => (F::Rgba, T::HalfFloat),
        Format::R16G16_SFLOAT => (F::Rg, T::HalfFloat),
        Format::R16_SFLOAT => (F::Red, T::HalfFloat),

        Format::R16G16B16A16_UNORM => (F::Rgba, T::UnsignedShort),

        Format::R8G8B8A8_SRGB | Format::R8G8B8A8_UNORM => (F::Rgba, T::UnsignedByte),
        Format::R8G8_SRGB | Format::R8G8_UNORM => (F::Rg, T::UnsignedByte),
        Format::R8_SRGB | Format::R8_UNORM => (F::Red, T::UnsignedByte),

        Format::E5B9G9R9_UFLOAT_PACK32 => (F::Rgb, T::UnsignedInt5999),
        Format::B10G11R11_UFLOAT_PACK32 => (F::Rgb, T::UnsignedInt101111),

        Format::ETC2_R8G8B8A8_SRGB_BLOCK => (F::RgbaEtc2Eac, T::UnsignedByte),
        Format::ETC2_R8G8B8_SRGB_BLOCK => (F::RgbEtc2, T::UnsignedByte),
        Format::EAC_R11_UNORM_BLOCK => (F::R11Eac, T::UnsignedByte),
        Format::EAC_R11_SNORM_BLOCK => (F::SignedR11Eac, T::UnsignedByte),
        Format::EAC_R11G11_UNORM_BLOCK => (F::Rg11Eac, T::UnsignedByte),
        Format::EAC_R11G11_SNORM_BLOCK => (F::SignedRg11Eac, T::UnsignedByte),

        Format::ASTC_4x4_SFLOAT_BLOCK => (F::RgbaAstc4x4, T::HalfFloat),
        Format::ASTC_4x4_SRGB_BLOCK | Format::ASTC_4x4_UNORM_BLOCK => {
            (F::RgbaAstc4x4, T::UnsignedByte)
        }
        Format::ASTC_6x6_SFLOAT_BLOCK => (F::RgbaAstc6x6, T::HalfFloat),
        Format::ASTC_6x6_SRGB_BLOCK | Format::ASTC_6x6_UNORM_BLOCK => {
            (F::RgbaAstc6x6, T::UnsignedByte)
        }

        Format::BC1_RGBA_SRGB_BLOCK | Format::BC1_RGBA_UNORM_BLOCK => {
            (F::RgbaS3tcDxt1, T::UnsignedByte)
        }
        Format::BC1_RGB_SRGB_BLOCK | Format::BC1_RGB_UNORM_BLOCK => {
            (F::RgbS3tcDxt1, T::UnsignedByte)
        }

        Format::BC3_SRGB_BLOCK | Format::BC3_UNORM_BLOCK => (F::RgbaS3tcDxt5, T::UnsignedByte),

        Format::BC4_SNORM_BLOCK => (F::SignedRedRgtc1, T::UnsignedByte),
        Format::BC4_UNORM_BLOCK => (F::RedRgtc1, T::UnsignedByte),

        Format::BC5_SNORM_BLOCK => (F::SignedRedGreenRgtc2, T::UnsignedByte),
        Format::BC5_UNORM_BLOCK => (F::RedGreenRgtc2, T::UnsignedByte),

        Format::BC7_SRGB_BLOCK | Format::BC7_UNORM_BLOCK => (F::RgbaBptc, T::UnsignedByte),

        Format::PVRTC1_4BPP_SRGB_BLOCK | Format::PVRTC1_4BPP_UNORM_BLOCK => {
            (F::RgbaPvrtc4bppV1, T::UnsignedByte)
        }
        Format::PVRTC1_2BPP_SRGB_BLOCK | Format::PVRTC1_2BPP_UNORM_BLOCK => {
            (F::RgbaPvrtc2bppV1, T::UnsignedByte)
        }

        _ => return None,
    })
}

/// `createRawTexture( container )` — a non-Basis file: its levels, inflated
/// if they are Zstandard-supercompressed, as the texture's mipmaps.
fn create_raw_texture(container: &ktx2::Reader<&[u8]>) -> Result<Ktx2Texture, Error> {
    let header = container.header();
    let vk_format = header.format.expect("a raw texture has a vkFormat");

    let (format, texture_type) = raw_format(vk_format)
        .ok_or_else(|| ktx2_error(format!("Unsupported vkFormat: {}", vk_format.value())))?;

    let mut mipmaps = Vec::new();
    for (level_index, level) in container.levels().enumerate() {
        let level_width = (header.pixel_width >> level_index).max(1);
        let level_height = (header.pixel_height >> level_index).max(1);

        let data = match header.supercompression_scheme {
            None => level.data.to_vec(),
            Some(SupercompressionScheme::Zstandard) => {
                zstd_decode(level.data, level.uncompressed_byte_length as usize)?
            }
            Some(_) => {
                return Err(ktx2_error(
                    "Unsupported supercompressionScheme.".to_string(),
                ))
            }
        };

        // The typed-array views three wraps the bytes in (`Float32Array`,
        // `Uint16Array`, `Uint32Array`) are views over these same bytes.
        mipmaps.push(Mipmap {
            data,
            width: level_width,
            height: level_height,
        });
    }

    // levelCount = 0 implies runtime-generated mipmaps.
    let use_mipmaps = header.level_count == 0 || mipmaps.len() > 1;

    let uncompressed = matches!(
        format,
        EngineFormat::Rgba | EngineFormat::Rgb | EngineFormat::Rg | EngineFormat::Red
    );

    let color_space = parse_color_space(container);

    if uncompressed {
        let (class, depth) = if header.pixel_depth == 0 {
            (Ktx2Class::DataTexture, 0)
        } else {
            (Ktx2Class::Data3DTexture, header.pixel_depth)
        };
        return Ok(Ktx2Texture {
            class,
            format,
            texture_type,
            color_space,
            premultiply_alpha: false,
            min_filter: if use_mipmaps {
                MinFilter::NearestMipmapNearest
            } else {
                MinFilter::Nearest
            },
            mag_filter: TextureFilter::Nearest,
            generate_mipmaps: header.level_count == 0,
            normalized: vk_format == Format::R16G16B16A16_UNORM,
            width: header.pixel_width,
            height: header.pixel_height,
            depth,
            faces: vec![mipmaps],
        });
    }

    if header.pixel_depth > 0 {
        return Err(ktx2_error("Unsupported pixelDepth.".to_string()));
    }

    let (class, faces) = if header.face_count == 6 {
        // Each level holds the six faces back to back; `subarray` splits it.
        let faces = (0..6)
            .map(|face| {
                mipmaps
                    .iter()
                    .map(|mipmap| {
                        let face_length = mipmap.data.len() / 6;
                        Mipmap {
                            data: mipmap.data[face * face_length..(face + 1) * face_length]
                                .to_vec(),
                            width: mipmap.width,
                            height: mipmap.height,
                        }
                    })
                    .collect()
            })
            .collect();
        (Ktx2Class::CompressedCubeTexture, faces)
    } else {
        (Ktx2Class::CompressedTexture, vec![mipmaps])
    };

    Ok(Ktx2Texture {
        class,
        format,
        texture_type,
        color_space,
        premultiply_alpha: false,
        min_filter: if use_mipmaps {
            MinFilter::LinearMipmapLinear
        } else {
            MinFilter::Linear
        },
        mag_filter: TextureFilter::Linear,
        // `CompressedTexture`'s constructor default, untouched by the loader.
        generate_mipmaps: false,
        normalized: false,
        width: header.pixel_width,
        height: header.pixel_height,
        depth: 0,
        faces,
    })
}

/// `zstd.decode( levelData, uncompressedByteLength )`.
fn zstd_decode(compressed: &[u8], uncompressed_length: usize) -> Result<Vec<u8>, Error> {
    let mut decoder = zstd_decoder(compressed)?;
    zstd_read(&mut decoder, uncompressed_length)
}

/// A Basis file with its Zstandard-supercompressed levels inflated, rewritten
/// as `supercompressionScheme = 0`; the file itself when it is not
/// Zstandard-supercompressed.
///
/// Upstream, the Basis Universal transcoder (`ktx2_transcoder`) inflates a
/// zstd level itself, and so does [`basisu`] with its `zstd` feature. Doing it
/// here instead, with the decoder [`zstd_decode`] uses, lets `basisu` be built
/// without that feature and its own `ruzstd`, so the tree carries one
/// Zstandard decoder. What the transcoder then sees is the same level bytes:
/// the rewritten file is the original (header, DFD, key/value and global data
/// unchanged; the compressed levels left in place, unreferenced) with each
/// inflated level appended and the level index patched to point at it.
///
/// The inflate is as strict as `basisu`'s: a level must inflate to exactly
/// its `uncompressedByteLength`, with nothing left over.
fn inflate_basis_levels<'a>(
    buffer: &'a [u8],
    container: &ktx2::Reader<&[u8]>,
) -> Result<Cow<'a, [u8]>, Error> {
    if container.header().supercompression_scheme != Some(SupercompressionScheme::Zstandard) {
        return Ok(Cow::Borrowed(buffer));
    }

    let mut file = buffer.to_vec();
    file[44..48].copy_from_slice(&0u32.to_le_bytes());
    for (index, level) in container.levels().enumerate() {
        let mut decoder = zstd_decoder(level.data)?;
        let data = zstd_read(&mut decoder, level.uncompressed_byte_length as usize)?;
        let mut extra = [0u8; 1];
        if ruzstd::io::Read::read(&mut decoder, &mut extra)
            .map_err(|error| ktx2_error(format!("zstd: {error:?}")))?
            != 0
        {
            return Err(ktx2_error(
                "zstd: level is longer than its uncompressedByteLength".to_string(),
            ));
        }

        // KTX 2.0 aligns unsupercompressed levels to lcm(texel block size, 4):
        // 16 for every Basis block format.
        file.resize(file.len().next_multiple_of(16), 0);
        let offset = file.len() as u64;
        let entry = 80 + index * 24;
        file[entry..entry + 8].copy_from_slice(&offset.to_le_bytes());
        file[entry + 8..entry + 16].copy_from_slice(&(data.len() as u64).to_le_bytes());
        file.extend_from_slice(&data);
    }
    Ok(Cow::Owned(file))
}

fn zstd_decoder(
    compressed: &[u8],
) -> Result<ruzstd::decoding::StreamingDecoder<&[u8], ruzstd::decoding::FrameDecoder>, Error> {
    ruzstd::decoding::StreamingDecoder::new(compressed)
        .map_err(|error| ktx2_error(format!("zstd: {error}")))
}

/// Exactly `length` bytes out of `decoder`; an error if it has fewer.
fn zstd_read(decoder: &mut impl ruzstd::io::Read, length: usize) -> Result<Vec<u8>, Error> {
    let mut out = vec![0u8; length];
    decoder
        .read_exact(&mut out)
        .map_err(|error| ktx2_error(format!("zstd: {error:?}")))?;
    Ok(out)
}

/// At most `limit` bytes out of a Zstandard stream, allocated as they arrive so
/// that a false length cannot exhaust memory. The error is the reason alone.
pub(super) fn zstd_read_up_to(compressed: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    use ruzstd::io::Read;

    let mut decoder = ruzstd::decoding::StreamingDecoder::new(compressed)
        .map_err(|error| format!("zstd: {error}"))?;
    let mut out = Vec::new();
    let mut block = [0u8; 1 << 14];
    while out.len() < limit {
        let wanted = block.len().min(limit - out.len());
        let read = decoder
            .read(&mut block[..wanted])
            .map_err(|error| format!("zstd: {error:?}"))?;
        if read == 0 {
            break;
        }
        out.extend_from_slice(&block[..read]);
    }
    Ok(out)
}

/// `parseColorSpace( container )`, from the first DFD block.
fn parse_color_space(container: &ktx2::Reader<&[u8]>) -> Ktx2ColorSpace {
    let srgb = container.transfer_function() == Some(TransferFunction::SRGB);
    match container.color_primaries() {
        Some(ColorPrimaries::BT709) => {
            if srgb {
                Ktx2ColorSpace::Srgb
            } else {
                Ktx2ColorSpace::LinearSrgb
            }
        }
        Some(ColorPrimaries::DISPLAYP3) => {
            if srgb {
                Ktx2ColorSpace::DisplayP3
            } else {
                Ktx2ColorSpace::LinearDisplayP3
            }
        }
        // `KHR_DF_PRIMARIES_UNSPECIFIED`, and — after a `console.warn` —
        // everything else.
        _ => Ktx2ColorSpace::NoColorSpace,
    }
}

fn ktx2_error(reason: String) -> Error {
    Error::Ktx2 { reason }
}

impl Ktx2Texture {
    /// `WebGPUTextureUtils.getFormat( texture )`: the GPU format three's
    /// backend creates this texture with.
    ///
    /// `RGBA16Unorm` is what three picks when the device has
    /// `texture-formats-tier1`, and `RGBA16Uint` (which a float sampler
    /// cannot read) when it does not; the port always asks for the former,
    /// and wgpu gates it behind `TEXTURE_FORMAT_16BIT_NORM`.
    ///
    /// ASTC `SFLOAT` files (not Basis UASTC HDR, which transcodes) come out of
    /// `FORMAT_MAP` as `RGBA_ASTC_4x4_Format` + `HalfFloatType`, and three
    /// then creates an LDR `astc-4x4-unorm` texture for them — WebGPU has no
    /// HDR ASTC at all. The port does the same rather than invent an HDR
    /// path; no file in the three.js checkout is one.
    pub(crate) fn gpu_format(&self) -> Result<wgpu::TextureFormat, Error> {
        use wgpu::TextureFormat as G;
        let srgb = self.color_space.is_srgb_transfer();
        let pick = |linear: G, srgb_format: G| if srgb { srgb_format } else { linear };
        use EngineFormat as F;
        use EngineType as T;
        Ok(match (self.format, self.texture_type) {
            (F::Rgba, T::UnsignedByte) => pick(G::Rgba8Unorm, G::Rgba8UnormSrgb),
            (F::Rgba, T::HalfFloat) => G::Rgba16Float,
            (F::Rgba, T::Float) => G::Rgba32Float,
            (F::Rgba, T::UnsignedShort) => G::Rgba16Unorm,
            (F::Rg, T::UnsignedByte) => G::Rg8Unorm,
            (F::Rg, T::HalfFloat) => G::Rg16Float,
            (F::Rg, T::Float) => G::Rg32Float,
            (F::Red, T::UnsignedByte) => G::R8Unorm,
            (F::Red, T::HalfFloat) => G::R16Float,
            (F::Red, T::Float) => G::R32Float,
            (F::Rgb, T::UnsignedInt5999) => G::Rgb9e5Ufloat,
            (F::Rgb, T::UnsignedInt101111) => G::Rg11b10Ufloat,

            (format, texture_type) => {
                return match format.compressed_gpu_format(srgb) {
                    Some(compressed) if compressed.is_compressed() => Ok(compressed),
                    _ => Err(Error::UnsupportedFormat {
                        what: "KTX2 texture format",
                        value: format!("{format:?} / {texture_type:?} has no WebGPU format"),
                    }),
                }
            }
        })
    }

    /// The port's [`Texture`] for this result, carrying the same mipmaps,
    /// filters and colour space three's texture does.
    ///
    /// A Display P3 texture keeps its colour space, which picks an `-srgb`
    /// format. As in three's WebGPU backend, sampling it undoes the transfer
    /// but does not convert its primaries: do that in the material with
    /// `convert_color_space( texel, LinearDisplayP3, LinearSrgb )`.
    pub fn into_texture(self) -> Result<Texture, Error> {
        let format = self.gpu_format()?;
        let color_space = self.color_space.engine();

        let mut faces = self.faces;
        let mipmaps = faces.swap_remove(0);

        let texture = match self.class {
            Ktx2Class::CompressedTexture | Ktx2Class::DataTexture => {
                Texture::compressed(mipmaps, self.width, self.height, format)
            }
            Ktx2Class::CompressedArrayTexture => {
                Texture::compressed_array(mipmaps, self.width, self.height, self.depth, format)
            }
            Ktx2Class::CompressedCubeTexture | Ktx2Class::Data3DTexture => {
                return Err(Error::UnsupportedFormat {
                    what: "KTX2 texture class",
                    value: format!(
                        "{} is not a 2D texture (a cube is into_cube_texture's; the renderer has no \
                         upload path for a 3D one)",
                        self.class.name()
                    ),
                })
            }
        };

        {
            let mut inner = texture.borrow_mut_inner();
            inner.color_space = color_space;
            inner.min_filter = self.min_filter;
            inner.mag_filter = self.mag_filter;
            inner.premultiply_alpha = self.premultiply_alpha;
            // `DataTexture` with `levelCount = 0` asks for a generated chain:
            // mip 0 becomes the image and the renderer builds the rest.
            if self.generate_mipmaps {
                let base = inner.mipmaps.remove(0);
                inner.data = Some(base.data);
                inner.mipmaps.clear();
                inner.generate_mipmaps = true;
            }
        }

        Ok(texture)
    }

    /// The same for a `CompressedCubeTexture`, the class of a six-face file.
    pub fn into_cube_texture(self) -> Result<CubeTexture, Error> {
        if self.class != Ktx2Class::CompressedCubeTexture {
            return Err(Error::UnsupportedFormat {
                what: "KTX2 texture class",
                value: format!("{} is not a cube texture", self.class.name()),
            });
        }
        let format = self.gpu_format()?;
        let texture = CubeTexture::compressed(self.faces, format);
        texture.set_color_space(self.color_space.engine());
        texture.set_filters(self.min_filter, self.mag_filter);
        Ok(texture)
    }
}
