//! Port of `three.js/examples/jsm/loaders/SPZLoader.js` — compressed Gaussian
//! splat `.spz` files, versions 1 to 4, as the geometry
//! [`create_gaussian_splat_geometry`] describes.
//!
//! Differences from three.js:
//!
//! - `load()` and `parse()` are synchronous for version 4 too;
//! - a version 4 file with a spherical harmonics degree above 4 is an error,
//!   where three does not check;
//! - the antialiased flag, which three leaves in `userData` for its
//!   `GaussianSplat`, is not kept: the geometry has no such field;
//! - the warning about skipped vendor extensions is not printed.
use std::path::Path;

use super::byte_view::ByteView;
use super::loader::LoaderSettings;
use crate::addons::libs::fflate::gunzip_sync;
use crate::addons::utils::gaussian_splat_utils::{
    clamped_byte, covariance, create_gaussian_splat_geometry,
    create_packed_spherical_harmonics_band, MAX_SH_DEGREE, SH_BAND_COMPONENTS, SH_BAND_WORDS,
    SH_C0,
};
use crate::core::{BufferGeometry, TypedArray};
use crate::error::Error;
use crate::extras::data_utils::from_half_float;

const LOADER: &str = "SPZLoader";
/// `"NGSP"`.
const MAGIC: u32 = 0x5053_474e;
const HEADER_SIZE_BYTES: usize = 16;
const COLOR_SCALE: f64 = SH_C0 / 0.15;
const FLAG_LOD: u8 = 0x80;
const LOD_BYTES_PER_SPLAT: u64 = 6;
const TOC_ENTRY_BYTES: usize = 16;
/// `SH_DEGREE_TO_VECTORS`. A degree 4 is stored but not decoded.
const SH_DEGREE_TO_VECTORS: [usize; 5] = [0, 3, 8, 15, 24];

/// `new SPZLoader()`.
#[derive(Debug, Clone, Default)]
pub struct SpzLoader {
    pub(super) settings: LoaderSettings,
}

/// The header fields both layouts share.
struct Header {
    version: u32,
    count: usize,
    stored_sh_degree: usize,
    fractional_bits: u8,
    flags: u8,
}

impl Header {
    fn read(view: &ByteView, version: u32) -> Result<Self, Error> {
        let stored_sh_degree = usize::from(view.u8(12)?);
        if stored_sh_degree >= SH_DEGREE_TO_VECTORS.len() {
            return Err(Error::parse(
                LOADER,
                format!("Unsupported SPZ spherical harmonics degree {stored_sh_degree}."),
            ));
        }
        Ok(Self {
            version,
            count: view.u32_le(8)? as usize,
            stored_sh_degree,
            fractional_bits: view.u8(13)?,
            flags: view.u8(14)?,
        })
    }

    /// Bytes per splat of the positions, alphas, colors, scales, rotations and
    /// spherical harmonics.
    fn strides(&self) -> [usize; 6] {
        let position = if self.version == 1 { 6 } else { 9 };
        let rotation = if self.version >= 3 { 4 } else { 3 };
        let sh = SH_DEGREE_TO_VECTORS[self.stored_sh_degree] * 3;
        [position, 1, 3, 3, rotation, sh]
    }
}

impl SpzLoader {
    /// `new SPZLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<BufferGeometry, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&bytes))
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        let view = ByteView::new(buffer, LOADER);
        if view.len() >= 8 && view.u32_le(0)? == MAGIC {
            let version = view.u32_le(4)?;
            if version != 4 {
                return Err(unsupported_version(version));
            }
            return parse_raw_v4(&view);
        }
        parse_raw(&gunzip_sync(buffer)?)
    }
}

fn unsupported_version(version: u32) -> Error {
    Error::parse(LOADER, format!("SPZ version {version} is not supported."))
}

/// `parseRawSPZ( bytes )`: versions 1 to 3, after gzip decompression.
fn parse_raw(bytes: &[u8]) -> Result<BufferGeometry, Error> {
    let view = ByteView::new(bytes, LOADER);
    if view.len() < HEADER_SIZE_BYTES {
        return Err(Error::parse(LOADER, "Invalid SPZ header."));
    }
    if view.u32_le(0)? != MAGIC {
        return Err(Error::parse(LOADER, "Invalid SPZ magic."));
    }
    let version = view.u32_le(4)?;
    if !(1..=3).contains(&version) {
        return Err(unsupported_version(version));
    }
    let header = Header::read(&view, version)?;

    let strides = header.strides();
    let lod = if header.flags & FLAG_LOD != 0 {
        LOD_BYTES_PER_SPLAT
    } else {
        0
    };
    let bytes_per_splat = strides.iter().sum::<usize>() as u64 + lod;
    // At most 2³² splats of under 2⁸ bytes: no overflow.
    let expected = HEADER_SIZE_BYTES as u64 + header.count as u64 * bytes_per_splat;
    if bytes.len() as u64 != expected {
        return Err(Error::parse(LOADER, "Invalid SPZ byte length."));
    }

    let mut offset = HEADER_SIZE_BYTES;
    let sections = strides.map(|stride| {
        let start = offset;
        offset += stride * header.count;
        &bytes[start..offset]
    });
    parse_attributes(&header, sections)
}

/// `parseRawSPZV4( bytes, zstd )`: a plain header, a table of contents and one
/// Zstandard stream per attribute that has any bytes.
fn parse_raw_v4(view: &ByteView) -> Result<BufferGeometry, Error> {
    let header = Header::read(view, 4)?;
    let num_streams = usize::from(view.u8(15)?);
    let toc = view.u32_le(16)? as usize;

    let mut compressed_offset = toc.saturating_add(num_streams * TOC_ENTRY_BYTES);
    let mut entries = Vec::with_capacity(num_streams);
    for i in 0..num_streams {
        let entry = view.slice(toc.saturating_add(i * TOC_ENTRY_BYTES), TOC_ENTRY_BYTES)?;
        let size = u64::from_le_bytes(entry.as_chunks().0[0]);
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        entries.push((compressed_offset, size));
        compressed_offset = compressed_offset.saturating_add(size);
    }

    let mut entries = entries.into_iter();
    let mut streams: [Vec<u8>; 6] = Default::default();
    for (stream, stride) in streams.iter_mut().zip(header.strides()) {
        let length = header.count.saturating_mul(stride);
        if length == 0 {
            continue;
        }
        let (offset, size) = entries
            .next()
            .ok_or_else(|| Error::parse(LOADER, "An SPZ stream is missing."))?;
        *stream = decode_zstd_stream(view.slice(offset, size)?, length)?;
    }
    parse_attributes(&header, streams.each_ref().map(Vec::as_slice))
}

/// `decodeZSTDStream( zstd, compressed, size )`. The output grows as it arrives,
/// so that a false size cannot exhaust memory.
fn decode_zstd_stream(compressed: &[u8], size: usize) -> Result<Vec<u8>, Error> {
    use ruzstd::io::Read;

    const READ_BYTES: usize = 1 << 14;
    let corrupt = |reason: String| Error::parse(LOADER, format!("zstd: {reason}"));
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(compressed)
        .map_err(|error| corrupt(error.to_string()))?;
    let mut out = Vec::new();
    let mut part = [0; READ_BYTES];
    loop {
        let read = decoder
            .read(&mut part)
            .map_err(|error| corrupt(format!("{error:?}")))?;
        if read == 0 {
            break;
        }
        if out.len() + read > size {
            let reason = format!("ZSTD stream decoded to more than {size} bytes.");
            return Err(Error::parse(LOADER, reason));
        }
        out.extend_from_slice(&part[..read]);
    }
    if out.len() != size {
        let length = out.len();
        let reason = format!("ZSTD stream decoded to {length} bytes, expected {size}.");
        return Err(Error::parse(LOADER, reason));
    }
    Ok(out)
}

/// `parseSPZAttributes( … )`.
fn parse_attributes(header: &Header, sections: [&[u8]; 6]) -> Result<BufferGeometry, Error> {
    let [positions, alphas, colors, scales, rotations, spherical_harmonics] = sections;
    let count = header.count;

    let scale_lut: [f32; 256] = std::array::from_fn(|i| (i as f64 / 16.0 - 10.0).exp() as f32);
    let color_lut: [u8; 256] = std::array::from_fn(|i| {
        clamped_byte(((i as f64 / 255.0 - 0.5) * COLOR_SCALE + 0.5) * 255.0)
    });

    let mut covariances = Vec::with_capacity(count * 6);
    let mut color_bytes = Vec::with_capacity(count * 4);
    for i in 0..count {
        let scale = [0, 1, 2].map(|c| f64::from(scale_lut[usize::from(scales[i * 3 + c])]));
        let rotation = if header.version >= 3 {
            smallest_three_quaternion(u32::from_le_bytes(rotations.as_chunks().0[i]))
        } else {
            xyz_quaternion(rotations.as_chunks().0[i])
        };
        covariances.extend(covariance(scale, rotation));
        let color = [0, 1, 2].map(|c| color_lut[usize::from(colors[i * 3 + c])]);
        color_bytes.extend(color);
        color_bytes.push(alphas[i]);
    }

    let mut bands = [None, None, None];
    let source_stride = SH_DEGREE_TO_VECTORS[header.stored_sh_degree] * 3;
    let mut source = 0;
    for degree in 1..=header.stored_sh_degree.min(MAX_SH_DEGREE) {
        let components = SH_BAND_COMPONENTS[degree];
        let mut band = create_packed_spherical_harmonics_band(count, degree);
        let targets = band.chunks_exact_mut(SH_BAND_WORDS[degree] * 4);
        for (target, splat) in targets.zip(spherical_harmonics.chunks_exact(source_stride)) {
            target[..components].copy_from_slice(&splat[source..source + components]);
        }
        source += components;
        bands[degree - 1] = Some(band);
    }

    create_gaussian_splat_geometry(
        read_centers(positions, header),
        covariances,
        TypedArray::U8Clamped(color_bytes),
        bands,
    )
}

/// `readCenters( … )`: half floats in version 1, 24-bit fixed point after.
fn read_centers(bytes: &[u8], header: &Header) -> Vec<f32> {
    if header.version == 1 {
        let halves = bytes.as_chunks().0.iter();
        return halves
            .map(|&b| from_half_float(u16::from_le_bytes(b)))
            .collect();
    }
    // JavaScript shifts an int32, by the low five bits of the count.
    let fixed_scale = 1.0 / f64::from(1i32.wrapping_shl(header.fractional_bits.into()));
    let values = bytes.as_chunks::<3>().0.iter();
    values
        .map(|&[a, b, c]| {
            // The arithmetic shift right sign-extends the 24-bit value.
            let value = i32::from_le_bytes([0, a, b, c]) >> 8;
            (f64::from(value) * fixed_scale) as f32
        })
        .collect()
}

/// `readXYZQuaternion( … )`: versions 1 and 2.
fn xyz_quaternion(bytes: [u8; 3]) -> [f64; 4] {
    let [x, y, z] = bytes.map(|b| f64::from(b) / 127.5 - 1.0);
    [x, y, z, (1.0 - x * x - y * y - z * z).max(0.0).sqrt()]
}

/// `readSmallestThreeQuaternion( … )`: the top two bits index the largest
/// component; the others follow, each 9 bits of magnitude and a sign.
fn smallest_three_quaternion(packed: u32) -> [f64; 4] {
    const MAGNITUDE_MAX: u32 = 511;
    const SIGN: u32 = 512;
    let component = |shift: u32| {
        let bits = packed >> shift;
        let value = std::f64::consts::FRAC_1_SQRT_2
            * (f64::from(bits & MAGNITUDE_MAX) / f64::from(MAGNITUDE_MAX));
        if bits & SIGN != 0 {
            -value
        } else {
            value
        }
    };
    let [a, b, c] = [component(0), component(10), component(20)];
    let largest = (1.0 - (a * a + b * b + c * c)).max(0.0).sqrt();
    match packed >> 30 {
        0 => [largest, c, b, a],
        1 => [c, largest, b, a],
        2 => [c, b, largest, a],
        _ => [c, b, a, largest],
    }
}
