//! Port of `three.js/examples/jsm/loaders/MDDLoader.js` — a vertex cache: every
//! vertex position of every frame, as morph targets and the clip that steps
//! through them.
//!
//! `load()` is synchronous, and three's `RangeError` for a truncated file is an
//! [`Error::Model`]. three writes `morph_<i>` to each attribute's `name`; a
//! [`BufferAttribute`] has none, so the names are in [`Mdd::morph_target_names`].

use std::path::Path;

use crate::animation::{AnimationBlendMode, AnimationClip, KeyframeTrack};
use crate::core::BufferAttribute;
use crate::error::Error;

use super::byte_view::{zeroed, ByteView};

const LOADER: &str = "MDDLoader";
/// `totalFrames` and `totalPoints`.
const HEADER_BYTES: usize = 8;

/// `MDDLoader.parse()`'s return value.
pub struct Mdd {
    /// A clip named `default` with one `.morphTargetInfluences` track.
    pub clip: AnimationClip,
    /// `geometry.morphAttributes.position`, one target per frame.
    pub morph_targets: Vec<BufferAttribute>,
    /// `morphTargets[ i ].name`.
    pub morph_target_names: Vec<String>,
}

/// `new MDDLoader()`.
#[derive(Debug, Clone, Default)]
pub struct MddLoader;

impl MddLoader {
    /// `new MDDLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Mdd, Error> {
        self.parse(&crate::io::read(path.as_ref())?)
    }

    /// `loader.parse( data )`.
    pub fn parse(&self, data: &[u8]) -> Result<Mdd, Error> {
        let view = ByteView::new(data, LOADER);
        let total_frames = view.u32_be(0)? as usize;
        let total_points = view.u32_be(4)? as usize;
        let floats = |offset: usize, count: usize| -> Result<Vec<f32>, Error> {
            let bytes = view.slice(offset, count.saturating_mul(4))?;
            let words = bytes.as_chunks::<4>().0.iter();
            Ok(words.map(|word| f32::from_be_bytes(*word)).collect())
        };

        // animation clip
        let times = floats(HEADER_BYTES, total_frames)?;
        let mut values = zeroed(LOADER, total_frames.checked_mul(total_frames))?;
        for i in 0..total_frames {
            values[total_frames * i + i] = 1.0;
        }
        let duration = times.last().copied().map_or(f64::NAN, f64::from);
        let track = KeyframeTrack::number(
            ".morphTargetInfluences",
            times.into_iter().map(f64::from).collect(),
            values,
            None,
        )?;
        let clip = AnimationClip::new("default", duration, vec![track], AnimationBlendMode::Normal);

        // morph targets
        let components = total_points.saturating_mul(3);
        let first = HEADER_BYTES + total_frames * 4;
        let morph_targets = (0..total_frames)
            .map(|i| {
                let offset = i.saturating_mul(components.saturating_mul(4));
                Ok(BufferAttribute::new(
                    floats(first.saturating_add(offset), components)?,
                    3,
                ))
            })
            .collect::<Result<_, Error>>()?;

        Ok(Mdd {
            clip,
            morph_targets,
            morph_target_names: (0..total_frames).map(|i| format!("morph_{i}")).collect(),
        })
    }
}
