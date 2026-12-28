//! Port of `three.js/examples/jsm/loaders/DRACOLoader.js` — Draco compressed
//! `.drc` meshes and point clouds.
//!
//! Differences from three.js: `load()` is synchronous, and the decoder is
//! built in, so there are no decoder paths, workers or `preload()`.

use super::loader::{LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;

use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::math::srgb_to_linear;

use super::draco::{decode_file, DracoArray};

const LOADER: &str = "DRACOLoader";

/// `new DRACOLoader()`.
#[derive(Debug, Clone, Default)]
pub struct DracoLoader;

impl ConfigureLoader for DracoLoader {
    type Output = BufferGeometry;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<BufferGeometry, Error> {
        base.load_file(url, ParseFailure::Unreported, |_, bytes| self.parse(bytes))
    }
}

impl DracoLoader {
    /// `new DRACOLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( buffer )`: `position`, `normal`, `color` and `uv` as the
    /// file has them, indexed for a mesh. Colors are taken as sRGB.
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        let decoded = decode_file(buffer).map_err(|reason| Error::model(LOADER, reason))?;
        let mut geometry = BufferGeometry::new();
        if let Some(index) = decoded.index {
            geometry.set_index_attribute(BufferAttribute::uint32(index, 1, false));
        }
        for attribute in decoded.attributes {
            let DracoArray::F32(mut array) = attribute.array else {
                unreachable!("decode_file() reads floats");
            };
            if attribute.name == "color" {
                srgb_colors_to_working(&mut array, attribute.item_size);
            }
            geometry.set_attribute(
                &attribute.name,
                BufferAttribute::new(array, attribute.item_size),
            );
        }
        Ok(geometry)
    }
}

/// `_assignVertexColorSpace()`. `getZ()` and `setXYZ()` ignore the item size,
/// so colors of fewer than three components run into their neighbours.
fn srgb_colors_to_working(array: &mut [f32], item_size: usize) {
    for start in (0..array.len()).step_by(item_size) {
        let end = array.len().min(start + 3);
        for component in &mut array[start..end] {
            *component = srgb_to_linear(f64::from(*component)) as f32;
        }
    }
}
