//! Port of `three.js/examples/jsm/loaders/SPLATLoader.js` — fixed-width
//! Gaussian splat `.splat` files, as the geometry
//! [`create_gaussian_splat_geometry`] describes.
//!
//! Difference from three.js: `load()` is synchronous.

use super::loader::{LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;

use crate::addons::gaussian_splat_utils::{covariance, create_gaussian_splat_geometry};
use crate::core::{BufferGeometry, TypedArray};
use crate::error::Error;

use super::byte_view::ByteView;

const LOADER: &str = "SPLATLoader";
const ROW_SIZE_BYTES: usize = 32;

/// `new SPLATLoader()`.
#[derive(Debug, Clone, Default)]
pub struct SplatLoader;

impl ConfigureLoader for SplatLoader {
    type Output = BufferGeometry;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<BufferGeometry, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }
}

impl SplatLoader {
    /// `new SPLATLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        if !buffer.len().is_multiple_of(ROW_SIZE_BYTES) {
            return Err(Error::model(LOADER, "Invalid .splat byte length."));
        }
        let count = buffer.len() / ROW_SIZE_BYTES;
        let mut centers = Vec::with_capacity(count * 3);
        let mut covariances = Vec::with_capacity(count * 6);
        let mut colors = Vec::with_capacity(count * 4);

        for row in buffer.as_chunks::<ROW_SIZE_BYTES>().0 {
            let view = ByteView::new(row, LOADER);
            for axis in 0..3 {
                centers.push(view.f32_le(axis * 4)?);
            }
            let scale = [view.f32_le(12)?, view.f32_le(16)?, view.f32_le(20)?];
            colors.extend_from_slice(&row[24..28]);
            // Standard .splat stores quaternion bytes as w, x, y, z.
            let [w, x, y, z] = [28, 29, 30, 31].map(|i| (f64::from(row[i]) - 128.0) / 128.0);
            covariances.extend(covariance(scale.map(f64::from), [x, y, z, w]));
        }

        create_gaussian_splat_geometry(
            centers,
            covariances,
            TypedArray::U8(colors),
            [None, None, None],
        )
    }
}
