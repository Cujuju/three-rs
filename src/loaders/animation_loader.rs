//! Port of `three.js/src/loaders/AnimationLoader.js`.

use std::path::Path;

use serde_json::Value;

use super::loader::{parse_json, LoaderSettings};
use crate::animation::AnimationClip;
use crate::error::Error;

/// `new AnimationLoader()`: a JSON array of what `AnimationClip.toJSON()`
/// writes.
#[derive(Debug, Clone, Default)]
pub struct AnimationLoader {
    pub(super) settings: LoaderSettings,
}

impl AnimationLoader {
    /// `new AnimationLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Vec<AnimationClip>, Error> {
        self.settings.load_with(path.as_ref(), |path, bytes| {
            self.parse(&parse_json(path, &bytes)?)
        })
    }

    /// `loader.parse( json )`. JSON that is not an array holds no clips, as in
    /// three, where it has no `length`.
    pub fn parse(&self, json: &Value) -> Result<Vec<AnimationClip>, Error> {
        let clips = json.as_array().into_iter().flatten();
        clips.map(AnimationClip::parse).collect()
    }
}
