//! Port of `three.js/src/loaders/FileLoader.js`, for the pages that call it
//! directly.
//!
//! Synchronous, as every loader here is (see [`crate::io`]), and always
//! `setResponseType( 'arraybuffer' )`: it returns the file's bytes. The
//! manager, the cache and the request headers have no counterpart.

use std::path::Path;

use crate::error::Error;

/// `new FileLoader().setResponseType( 'arraybuffer' )`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileLoader;

impl FileLoader {
    /// `new FileLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.load( url, onLoad )`: the bytes `onLoad` is called with.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Vec<u8>, Error> {
        crate::io::read(path.as_ref())
    }
}
