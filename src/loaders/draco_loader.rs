//! Port of `three.js/examples/jsm/loaders/DRACOLoader.js` — Draco compressed
//! `.drc` meshes and point clouds. What `GLTFLoader` asks of it is
//! [`draco`](super::draco).
//!
//! Differences from three.js: `load()` is synchronous, and the decoder is
//! built in, so there are no decoder paths, workers or `preload()`.

use std::path::Path;

use super::draco::{decode_file, DracoArray};
use super::loader::LoaderSettings;
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::math::srgb_to_linear;

const LOADER: &str = "DRACOLoader";

/// `new DRACOLoader()`.
#[derive(Debug, Clone, Default)]
pub struct DracoLoader {
    pub(super) settings: LoaderSettings,
}

impl DracoLoader {
    /// `new DRACOLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<BufferGeometry, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&bytes))
    }

    /// `loader.parse( buffer )`: `position`, `normal`, `color` and `uv` as the
    /// file has them, indexed for a mesh. Colors are taken as sRGB.
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        let decoded = decode_file(buffer).map_err(|reason| Error::parse(LOADER, reason))?;
        let mut geometry = BufferGeometry::new();
        if let Some(index) = decoded.index {
            geometry.set_index(&index);
        }
        for attribute in decoded.attributes {
            let DracoArray::F32(mut array) = attribute.array else {
                unreachable!("decode_file() reads floats");
            };
            if attribute.name == "color" {
                srgb_colors_to_working(&mut array, attribute.item_size);
            }
            let array = BufferAttribute::new(array, attribute.item_size);
            geometry.set_attribute(&attribute.name, array);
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
