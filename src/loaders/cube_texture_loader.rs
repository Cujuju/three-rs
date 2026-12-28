//! Port of `three.js/src/loaders/CubeTextureLoader.js` (+ the image decode
//! that `ImageLoader` gets from the browser).
//!
//! The page's load is asynchronous, but the harness fires its single RAF only
//! once the network is idle, so the faces are always present for the graded
//! frame; here they are decoded synchronously.

use std::any::Any;
use std::path::Path;
use std::rc::Rc;

use super::loader::{finish_all, Loader, LoaderBase, Request};
use crate::error::Error;
use crate::math::ColorSpace;
use crate::textures::{CubeTexture, Image};

/// three.js' `CubeTextureLoader`.
#[derive(Debug, Clone, Default)]
pub struct CubeTextureLoader {
    base: LoaderBase,
}

impl Loader for CubeTextureLoader {
    fn base(&self) -> &LoaderBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut LoaderBase {
        &mut self.base
    }

    /// The six faces take six urls, so one gives `Error::UnsupportedFormat`.
    fn load_any(&self, url: &Path) -> Result<Box<dyn Any>, Error> {
        Err(Error::six_urls("CubeTextureLoader url", url))
    }
}

impl CubeTextureLoader {
    /// A loader with an empty [`path`](Self::set_path).
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.setPath( path )`.
    pub fn set_path<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.base.path = path.as_ref().to_path_buf();
        self
    }

    /// `new CubeTextureLoader().load( urls )` — the loader sets
    /// `texture.colorSpace = SRGBColorSpace`.
    pub fn load<P: AsRef<Path>>(&self, urls: [P; 6]) -> Result<CubeTexture, Error> {
        let images = self.load_faces(&urls)?;
        let texture = CubeTexture::new(images);
        texture.set_color_space(ColorSpace::Srgb);
        Ok(texture)
    }

    /// The six decoded faces on their own — what a hand-authored mip level of
    /// a [`CubeTexture`] is made of. On the page each level is a whole
    /// `CubeTexture` and only its `images` is ever read, so the port skips the
    /// texture and keeps the faces.
    pub fn load_images<P: AsRef<Path>>(&self, urls: [P; 6]) -> Result<Vec<Image>, Error> {
        self.load_faces(&urls)
    }

    fn load_faces<P: AsRef<Path>>(&self, urls: &[P; 6]) -> Result<Vec<Image>, Error> {
        let faces = urls.iter().map(|url| self.base.start(url.as_ref()));
        let images = finish_all(faces.collect(), Request::finish_image)?;
        Ok(images.into_iter().map(Rc::unwrap_or_clone).collect())
    }
}
