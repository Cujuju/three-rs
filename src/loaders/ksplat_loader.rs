//! Port of `three.js/examples/jsm/loaders/KSPLATLoader.js` — GaussianSplats3D
//! `.ksplat` files, as the geometry [`create_gaussian_splat_geometry`]
//! describes.
//!
//! Difference from three.js: `load()` is synchronous.

use super::loader::{LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;

use crate::addons::gaussian_splat_utils::{
    clamped_byte, covariance, create_gaussian_splat_geometry,
    create_packed_spherical_harmonics_band, MAX_SH_DEGREE, SH_BAND_WORDS,
};
use crate::core::{BufferGeometry, TypedArray};
use crate::error::Error;
use crate::extras::data_utils::from_half_float;

use super::byte_view::{zeroed, ByteView};

const LOADER: &str = "KSPLATLoader";
const HEADER_SIZE_BYTES: usize = 4096;
const SECTION_HEADER_SIZE_BYTES: usize = 1024;
const CURRENT_VERSION_MAJOR: u8 = 0;
const CURRENT_VERSION_MINOR: u8 = 1;
const MAX_SPLATS: usize = 10_000_000;
const DEFAULT_SH_COEFFICIENT_RANGE: f64 = 1.5;
/// `SH_DEGREE_TO_COMPONENTS`.
const SH_DEGREE_TO_COMPONENTS: [usize; MAX_SH_DEGREE + 1] = [0, 9, 24, 45];
/// `SH_BAND_INDEX`: where the file keeps each coefficient of a band.
const SH_BAND_INDEX: [&[usize]; MAX_SH_DEGREE + 1] = [
    &[],
    &[0, 3, 6, 1, 4, 7, 2, 5, 8],
    &[9, 14, 19, 10, 15, 20, 11, 16, 21, 12, 17, 22, 13, 18, 23],
    &[
        24, 31, 38, 25, 32, 39, 26, 33, 40, 27, 34, 41, 28, 35, 42, 29, 36, 43, 30, 37, 44,
    ],
];
const BYTES_PER_COLOR: usize = 4;

/// One of `COMPRESSION_LEVELS`: a splat is its center, scale, rotation, color
/// and spherical harmonics, in that order.
struct Compression {
    /// Whether centers are 16-bit steps from their bucket's.
    bucketed: bool,
    /// Bytes per component of the scale and rotation, and of the center.
    component_bytes: usize,
    sh_bytes: usize,
    scale_range: u32,
}

const COMPRESSION_LEVELS: [Compression; 3] = [
    Compression {
        bucketed: false,
        component_bytes: 4,
        sh_bytes: 4,
        scale_range: 1,
    },
    Compression {
        bucketed: true,
        component_bytes: 2,
        sh_bytes: 2,
        scale_range: 32767,
    },
    Compression {
        bucketed: true,
        component_bytes: 2,
        sh_bytes: 1,
        scale_range: 32767,
    },
];

impl Compression {
    fn color_offset(&self) -> usize {
        // center, scale, rotation
        self.component_bytes * (3 + 3 + 4)
    }

    fn sh_offset(&self) -> usize {
        self.color_offset() + BYTES_PER_COLOR
    }

    /// A float of `bytes` bytes: `readCompressedFloat( … )`.
    fn float(view: &ByteView, offset: usize, bytes: usize) -> Result<f64, Error> {
        Ok(if bytes == 4 {
            f64::from(view.f32_le(offset)?)
        } else {
            f64::from(from_half_float(view.u16_le(offset)?))
        })
    }
}

/// `parseSectionHeader( … )`.
struct Section {
    splat_count: usize,
    max_splat_count: usize,
    bucket_size: usize,
    bucket_count: usize,
    bucket_block_size: f64,
    bucket_storage_size_bytes: usize,
    compression_scale_range: f64,
    full_bucket_count: usize,
    partially_filled_bucket_count: usize,
    sh_degree: usize,
}

impl Section {
    fn read(view: &ByteView, offset: usize, compression: &Compression) -> Result<Self, Error> {
        let u32_at = |at: usize| view.u32_le(offset + at);
        let sh_degree = usize::from(view.u16_le(offset + 40)?);
        if sh_degree > MAX_SH_DEGREE {
            return Err(Error::model(
                LOADER,
                format!("Unsupported KSPLAT spherical harmonics degree {sh_degree}."),
            ));
        }
        let scale_range = match u32_at(24)? {
            0 => compression.scale_range,
            range => range,
        };
        Ok(Self {
            splat_count: u32_at(0)? as usize,
            max_splat_count: u32_at(4)? as usize,
            bucket_size: u32_at(8)? as usize,
            bucket_count: u32_at(12)? as usize,
            bucket_block_size: f64::from(view.f32_le(offset + 16)?),
            bucket_storage_size_bytes: usize::from(view.u16_le(offset + 20)?),
            compression_scale_range: f64::from(scale_range),
            full_bucket_count: u32_at(32)? as usize,
            partially_filled_bucket_count: u32_at(36)? as usize,
            sh_degree,
        })
    }
}

/// `getBucketIndex( … )`: the bucket of each splat, asked for in order.
struct Buckets<'a> {
    view: ByteView<'a>,
    section: &'a Section,
    /// The lengths of the partially filled buckets.
    lengths: usize,
    partial_index: usize,
    partial_base: usize,
}

impl Buckets<'_> {
    fn of(&mut self, splat: usize) -> Result<usize, Error> {
        let section = self.section;
        if section.bucket_count == 0 {
            return Ok(0);
        }
        if splat
            < section
                .full_bucket_count
                .saturating_mul(section.bucket_size)
        {
            return Ok(splat / section.bucket_size);
        }
        while self.partial_index < section.bucket_count {
            let partial = self.partial_index - section.full_bucket_count;
            let length = self
                .view
                .u32_le(self.lengths.saturating_add(partial.saturating_mul(4)))?;
            let end = self.partial_base.saturating_add(length as usize);
            if splat < end {
                return Ok(self.partial_index);
            }
            self.partial_index += 1;
            self.partial_base = end;
        }
        Err(Error::model(LOADER, "Invalid KSPLAT bucket data."))
    }
}

/// `new KSPLATLoader()`.
#[derive(Debug, Clone, Default)]
pub struct KsplatLoader;

/// The arrays the sections fill, and the header's spherical harmonics range.
struct Splats {
    count: usize,
    centers: Vec<f32>,
    covariances: Vec<f32>,
    colors: Vec<u8>,
    bands: [Option<Vec<u8>>; MAX_SH_DEGREE],
    sh_range: [f64; 2],
}

impl ConfigureLoader for KsplatLoader {
    type Output = BufferGeometry;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<BufferGeometry, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }
}

impl KsplatLoader {
    /// `new KSPLATLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        let view = ByteView::new(buffer, LOADER);
        if view.len() < HEADER_SIZE_BYTES {
            return Err(Error::model(LOADER, "Invalid KSPLAT header."));
        }
        let (major, minor) = (view.u8(0)?, view.u8(1)?);
        if major != CURRENT_VERSION_MAJOR || minor < CURRENT_VERSION_MINOR {
            return Err(Error::model(
                LOADER,
                format!("Unsupported KSPLAT version {major}.{minor}."),
            ));
        }
        let level = view.u16_le(20)?;
        let compression = COMPRESSION_LEVELS.get(usize::from(level)).ok_or_else(|| {
            Error::model(
                LOADER,
                format!("Unsupported KSPLAT compression level {level}."),
            )
        })?;
        let count = view.u32_le(16)? as usize;
        if count > MAX_SPLATS {
            return Err(Error::model(
                LOADER,
                format!("KSPLAT file contains too many splats ({count})."),
            ));
        }
        let max_section_count = view.u32_le(4)? as usize;
        let mut section_base = max_section_count
            .saturating_mul(SECTION_HEADER_SIZE_BYTES)
            .saturating_add(HEADER_SIZE_BYTES);
        if view.len() < section_base {
            return Err(Error::model(LOADER, "Invalid KSPLAT section headers."));
        }

        // `value || fallback`
        let or = |value: f32, fallback: f64| {
            if value == 0.0 || value.is_nan() {
                fallback
            } else {
                f64::from(value)
            }
        };
        let mut splats = Splats {
            count,
            centers: zeroed(LOADER, Some(count * 3))?,
            covariances: zeroed(LOADER, Some(count * 6))?,
            colors: zeroed(LOADER, Some(count * 4))?,
            bands: [None, None, None],
            sh_range: [
                or(view.f32_le(36)?, -DEFAULT_SH_COEFFICIENT_RANGE),
                or(view.f32_le(40)?, DEFAULT_SH_COEFFICIENT_RANGE),
            ],
        };
        let mut splat_offset = 0;
        for i in 0..max_section_count {
            let header = HEADER_SIZE_BYTES + i * SECTION_HEADER_SIZE_BYTES;
            let section = Section::read(&view, header, compression)?;
            section_base =
                splats.read_section(&view, &section, compression, section_base, splat_offset)?;
            splat_offset += section.splat_count;
        }
        if splat_offset != count {
            return Err(Error::model(LOADER, "KSPLAT splat count mismatch."));
        }

        create_gaussian_splat_geometry(
            splats.centers,
            splats.covariances,
            TypedArray::U8Clamped(splats.colors),
            splats.bands,
        )
    }
}

impl Splats {
    /// `readSection( … )`. Returns where the next section starts.
    fn read_section(
        &mut self,
        view: &ByteView,
        section: &Section,
        compression: &Compression,
        section_base: usize,
        splat_offset: usize,
    ) -> Result<usize, Error> {
        let bytes_per_splat = compression.sh_offset()
            + SH_DEGREE_TO_COMPONENTS[section.sh_degree] * compression.sh_bytes;
        let buckets_base =
            section_base.saturating_add(section.partially_filled_bucket_count.saturating_mul(4));
        let data_base = section
            .bucket_storage_size_bytes
            .saturating_mul(section.bucket_count)
            .saturating_add(buckets_base);
        let section_end = bytes_per_splat
            .saturating_mul(section.max_splat_count)
            .saturating_add(data_base);
        if section_end > view.len() {
            return Err(Error::model(LOADER, "Invalid KSPLAT byte length."));
        }
        // three ignores the writes past the arrays' end, then rejects the count.
        if section.splat_count > self.count - splat_offset {
            return Err(Error::model(LOADER, "KSPLAT splat count mismatch."));
        }
        if section.splat_count == 0 {
            return Ok(section_end);
        }

        for degree in 1..=section.sh_degree {
            self.bands[degree - 1]
                .get_or_insert_with(|| create_packed_spherical_harmonics_band(self.count, degree));
        }
        let mut buckets = Buckets {
            view: *view,
            section,
            lengths: section_base,
            partial_index: section.full_bucket_count,
            partial_base: section
                .full_bucket_count
                .saturating_mul(section.bucket_size),
        };
        let step = section.bucket_block_size / 2.0 / section.compression_scale_range;
        let size = compression.component_bytes;

        for i in 0..section.splat_count {
            let bucket = buckets.of(i)?;
            let row = data_base.saturating_add(i.saturating_mul(bytes_per_splat));
            let out = splat_offset + i;

            for axis in 0..3 {
                self.centers[out * 3 + axis] = if compression.bucketed {
                    let bucket = buckets_base
                        .saturating_add(bucket.saturating_mul(section.bucket_storage_size_bytes));
                    let steps = f64::from(view.u16_le(row + axis * 2)?);
                    let center = f64::from(view.f32_le(bucket.saturating_add(axis * 4))?);
                    ((steps - section.compression_scale_range) * step + center) as f32
                } else {
                    view.f32_le(row + axis * 4)?
                };
            }

            // The scale and the quaternion, w first, follow the center.
            let mut floats = [0.0; 7];
            for (c, float) in floats.iter_mut().enumerate() {
                *float = Compression::float(view, row + (3 + c) * size, size)?;
            }
            let [sx, sy, sz, qw, qx, qy, qz] = floats;
            self.covariances[out * 6..][..6]
                .copy_from_slice(&covariance([sx, sy, sz], [qx, qy, qz, qw]));

            let color = view.slice(row + compression.color_offset(), BYTES_PER_COLOR)?;
            self.colors[out * 4..][..4].copy_from_slice(color);

            for degree in 1..=section.sh_degree {
                let Some(band) = &mut self.bands[degree - 1] else {
                    continue;
                };
                let target = &mut band[out * SH_BAND_WORDS[degree] * 4..];
                for (target, component) in target.iter_mut().zip(SH_BAND_INDEX[degree]) {
                    let at = row + compression.sh_offset() + component * compression.sh_bytes;
                    let value = if compression.sh_bytes == 1 {
                        let [min, max] = self.sh_range;
                        min + f64::from(view.u8(at)?) / 255.0 * (max - min)
                    } else {
                        Compression::float(view, at, compression.sh_bytes)?
                    };
                    *target = clamped_byte(value * 128.0 + 128.0);
                }
            }
        }
        Ok(section_end)
    }
}
