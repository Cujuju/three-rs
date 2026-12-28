//! `Loader`'s fields for the loaders that are plain public values, such as
//! `TextureLoader` and `LutImageLoader { flip: true }`, and so cannot hold
//! them without breaking the code that writes those values.

use std::any::Any;
use std::path::Path;

use super::loader::{Loader, LoaderBase};
use crate::error::Error;

/// A loader that takes the fields of [`Loader`] through
/// [`configured`](Self::configured).
///
/// ```no_run
/// use three_rs::loaders::{ConfigureLoader, Loader, LoadingManager, TextureLoader};
///
/// let manager = LoadingManager::new();
/// let loader = TextureLoader::new()
///     .configured()
///     .with_manager(manager)
///     .set_path("textures");
/// let texture = loader.load("crate.gif").unwrap();
/// ```
pub trait ConfigureLoader: Sized + 'static {
    /// What the loader's own `load()` returns.
    type Output: 'static;

    /// The loader's `load( url )` with the fields of `base`.
    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Self::Output, Error>;

    /// This loader as a [`Loader`], with that type's default fields.
    fn configured(self) -> ConfiguredLoader<Self> {
        ConfiguredLoader {
            loader: self,
            base: LoaderBase::default(),
        }
    }
}

/// A [`ConfigureLoader`] with the fields of [`Loader`].
#[derive(Debug, Clone)]
pub struct ConfiguredLoader<L> {
    /// The loader itself.
    pub loader: L,
    base: LoaderBase,
}

impl<L: ConfigureLoader> ConfiguredLoader<L> {
    /// `loader.load( url )`, synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<L::Output, Error> {
        self.loader.load_with(&self.base, url.as_ref())
    }
}

impl<L: ConfigureLoader> Loader for ConfiguredLoader<L> {
    fn base(&self) -> &LoaderBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut LoaderBase {
        &mut self.base
    }

    fn load_any(&self, url: &Path) -> Result<Box<dyn Any>, Error> {
        Ok(Box::new(self.load(url)?))
    }
}
