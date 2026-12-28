//! Port of `three.js/src/loaders/AnimationLoader.js`.

use std::path::Path;

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use crate::animation::AnimationClip;
use crate::error::Error;

/// three.js' `AnimationLoader`: a JSON array of `AnimationClip.toJSON()`s.
#[derive(Debug, Clone, Default)]
pub struct AnimationLoader {
    base: LoaderBase,
}

impl_loader!(AnimationLoader);

impl AnimationLoader {
    /// `new AnimationLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url, onLoad )`, synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Vec<AnimationClip>, Error> {
        self.base
            .load_json(url.as_ref(), ParseFailure::GivenUrl, |json| {
                self.parse(&json)
            })
    }

    /// `loader.parse( json )`. As in three.js, JSON with no `length` holds no
    /// clips.
    pub fn parse(&self, json: &serde_json::Value) -> Result<Vec<AnimationClip>, Error> {
        json.as_array()
            .into_iter()
            .flatten()
            .map(AnimationClip::parse)
            .collect()
    }
}
