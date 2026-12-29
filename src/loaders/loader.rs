//! Port of `three.js/src/loaders/Loader.js`, and the file and image requests
//! three.js' loaders make through `FileLoader` and `ImageLoader`.

use std::any::Any;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::cache;
use super::loading_manager::{default_loading_manager, AbortSignal, LoadingManager};
use super::texture_loader::decode_image;
use crate::error::Error;
use crate::textures::Image;

/// `Loader.DEFAULT_MATERIAL_NAME`.
pub const DEFAULT_MATERIAL_NAME: &str = "__DEFAULT";

/// The fields of three.js' `Loader`, which every loader here carries.
#[derive(Debug, Clone)]
pub struct LoaderBase {
    /// `loader.manager`.
    pub manager: LoadingManager,
    /// `loader.crossOrigin`. Kept for the host: files are read, not fetched.
    pub cross_origin: String,
    /// `loader.withCredentials`. Kept for the host, as above.
    pub with_credentials: bool,
    /// `loader.path`, which a loaded path is joined onto. three.js
    /// concatenates, so there the path must end in `/`.
    pub path: PathBuf,
    /// `loader.resourcePath`: where files named by the loaded one are.
    pub resource_path: PathBuf,
    /// `loader.requestHeader`. Kept for the host, as above.
    pub request_header: BTreeMap<String, String>,
}

impl Default for LoaderBase {
    fn default() -> Self {
        Self::new(default_loading_manager())
    }
}

/// three.js' `Loader`: what every loader shares.
///
/// The setters consume and return the loader, so they chain off `new()`.
pub trait Loader: Any {
    /// The shared fields.
    fn base(&self) -> &LoaderBase;

    /// The shared fields, to change.
    fn base_mut(&mut self) -> &mut LoaderBase;

    /// `loader.load( url )` for a loader whose type is not known, such as one
    /// from [`LoadingManager::get_handler`]: the box holds what the loader's
    /// own `load()` returns.
    fn load_any(&self, url: &Path) -> Result<Box<dyn Any>, Error>;

    /// `loader.abort()`: nothing by default, as in three.js. Loads are
    /// synchronous; see [`LoadingManager::abort`].
    fn abort(&self) {}

    /// `new XLoader( manager )`.
    fn with_manager(mut self, manager: LoadingManager) -> Self
    where
        Self: Sized,
    {
        self.base_mut().manager = manager;
        self
    }

    /// `loader.setCrossOrigin( crossOrigin )`.
    fn set_cross_origin(mut self, cross_origin: impl Into<String>) -> Self
    where
        Self: Sized,
    {
        self.base_mut().cross_origin = cross_origin.into();
        self
    }

    /// `loader.setWithCredentials( value )`.
    fn set_with_credentials(mut self, with_credentials: bool) -> Self
    where
        Self: Sized,
    {
        self.base_mut().with_credentials = with_credentials;
        self
    }

    /// `loader.setPath( path )`.
    fn set_path(mut self, path: impl AsRef<Path>) -> Self
    where
        Self: Sized,
    {
        self.base_mut().path = path.as_ref().to_path_buf();
        self
    }

    /// `loader.setResourcePath( resourcePath )`.
    fn set_resource_path(mut self, resource_path: impl AsRef<Path>) -> Self
    where
        Self: Sized,
    {
        self.base_mut().resource_path = resource_path.as_ref().to_path_buf();
        self
    }

    /// `loader.setRequestHeader( requestHeader )`.
    fn set_request_header(mut self, request_header: BTreeMap<String, String>) -> Self
    where
        Self: Sized,
    {
        self.base_mut().request_header = request_header;
        self
    }
}

/// Implements [`Loader`] for a type with a `base: LoaderBase` field and an
/// inherent one-file `load()`.
macro_rules! impl_loader {
    ($loader:ty) => {
        impl $crate::loaders::Loader for $loader {
            fn base(&self) -> &$crate::loaders::LoaderBase {
                &self.base
            }

            fn base_mut(&mut self) -> &mut $crate::loaders::LoaderBase {
                &mut self.base
            }

            fn load_any(
                &self,
                url: &std::path::Path,
            ) -> Result<Box<dyn std::any::Any>, $crate::error::Error> {
                Ok(Box::new(self.load(url)?))
            }
        }
    };
}
pub(super) use impl_loader;

/// Manager events and cache keys use URL separators. A backslash is a
/// filename character on Unix.
pub(super) fn path_url(path: &Path) -> Cow<'_, str> {
    let text = path.to_string_lossy();
    if cfg!(windows) && text.contains('\\') {
        Cow::Owned(text.replace('\\', "/"))
    } else {
        text
    }
}

fn native_path(path: PathBuf) -> PathBuf {
    if cfg!(windows) {
        windows_path(path)
    } else {
        path
    }
}

/// Windows verbatim paths from canonicalize require backslashes, including
/// when a scene supplied a URL and the manager returned it unchanged.
fn windows_path(path: PathBuf) -> PathBuf {
    if let Some(url) = path
        .to_str()
        .filter(|url| url.starts_with("//?/") || (url.starts_with(r"\\?\") && url.contains('/')))
    {
        return PathBuf::from(url.replace('/', "\\"));
    }
    path
}

fn directory_url(path: &Path) -> String {
    let mut url = path_url(path).into_owned();
    if !url.ends_with('/') {
        url.push('/');
    }
    url
}

/// Which URL `itemError` gets when a file was read but did not parse. three.js'
/// loaders differ, by where each one catches the exception.
#[derive(Clone, Copy)]
pub(super) enum ParseFailure {
    /// No `itemError`: only the caller hears of it.
    Unreported,
    /// The URL as given to `load()`.
    GivenUrl,
    /// The URL as read, after `path` and the URL modifier.
    ResolvedUrl,
}

/// A file or image that has started and must be finished.
///
/// Loaders of several files start all of them first, as three.js does, so that
/// the manager's `on_load` waits for the last.
#[must_use = "a started request must be finished, or its manager never loads"]
pub(super) struct Request {
    manager: LoadingManager,
    signal: AbortSignal,
    given: PathBuf,
    /// The path before `resolve_url`, when only NFC changed it: a file whose
    /// name on disk is not NFC is still found.
    unnormalized: Option<PathBuf>,
    resolved: PathBuf,
}

impl LoaderBase {
    /// `new Loader( manager )`.
    pub fn new(manager: LoadingManager) -> Self {
        Self {
            manager,
            cross_origin: "anonymous".to_string(),
            with_credentials: false,
            path: PathBuf::new(),
            resource_path: PathBuf::new(),
            request_header: BTreeMap::new(),
        }
    }

    /// Directory for scene references before the manager rewrites the file URL.
    pub(super) fn scene_path(&self, url: &Path) -> String {
        if self.path.as_os_str().is_empty() {
            let url = path_url(url);
            return url
                .rfind('/')
                .map_or_else(|| "./".into(), |at| url[..=at].into());
        }
        directory_url(&self.path)
    }

    /// An explicit texture directory takes precedence over the scene directory.
    pub(super) fn texture_path<'a>(&self, scene: &'a str) -> Cow<'a, str> {
        if self.resource_path.as_os_str().is_empty() {
            Cow::Borrowed(scene)
        } else {
            Cow::Owned(directory_url(&self.resource_path))
        }
    }

    /// The first half of `FileLoader.load()` or `ImageLoader.load()`: resolves
    /// the URL and calls `itemStart`.
    pub(super) fn start(&self, url: &Path) -> Request {
        let joined = self.path.join(url);
        // A path that is not UTF-8 is no URL, so no modifier sees it.
        let modified = self.manager.has_url_modifier();
        let resolved = joined.to_str().map(|native| {
            if modified {
                let url = path_url(&joined);
                let resolved = self.manager.resolve_url(&url);
                if resolved == url {
                    return joined.clone();
                }
                PathBuf::from(resolved)
            } else {
                PathBuf::from(self.manager.resolve_url(native))
            }
        });
        let (resolved, unnormalized) = match resolved {
            Some(resolved) if resolved != joined && !modified => (resolved, Some(joined)),
            Some(resolved) => (resolved, None),
            None => (joined, None),
        };
        self.start_resolved(url, resolved, unnormalized)
    }

    /// Start a request whose URL has already passed through the manager.
    pub(super) fn start_resolved(
        &self,
        url: &Path,
        resolved: PathBuf,
        unnormalized: Option<PathBuf>,
    ) -> Request {
        let request = Request {
            manager: self.manager.clone(),
            signal: self.manager.abort_controller().signal(),
            given: url.to_path_buf(),
            unnormalized: unnormalized.map(native_path),
            resolved: native_path(resolved),
        };
        request.manager.item_start(&request.url());
        request
    }

    /// Reads one file and parses it, reporting to the manager.
    pub(super) fn load_file<T>(
        &self,
        url: &Path,
        failure: ParseFailure,
        parse: impl FnOnce(&Path, &[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.start(url).finish_file(failure, parse)
    }

    /// Reads one JSON file and parses it, reporting to the manager.
    pub(super) fn load_json<T>(
        &self,
        url: &Path,
        failure: ParseFailure,
        parse: impl FnOnce(serde_json::Value) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.load_file(url, failure, |path, bytes| {
            let json = serde_json::from_str(&decode_text(bytes)).map_err(|source| Error::Json {
                path: Some(path.to_path_buf()),
                source,
            })?;
            parse(json)
        })
    }
}

/// `response.text()`: UTF-8, malformed sequences replaced and one leading
/// byte-order mark dropped.
pub(super) fn decode_text(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";
    String::from_utf8_lossy(bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes))
}

/// Finishes every request, then returns the results or the first error.
pub(super) fn finish_all<T>(
    requests: Vec<Request>,
    finish: impl FnMut(Request) -> Result<T, Error>,
) -> Result<Vec<T>, Error> {
    let results: Vec<_> = requests.into_iter().map(finish).collect();
    results.into_iter().collect()
}

impl Request {
    fn url(&self) -> String {
        path_url(&self.resolved).into_owned()
    }

    /// The second half of `FileLoader.load()`: the bytes, from the cache or
    /// the file, then the loader's own `onLoad`, then `itemEnd`.
    pub(super) fn finish_file<T>(
        self,
        failure: ParseFailure,
        parse: impl FnOnce(&Path, &[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let url = self.url();
        let result = match self.file_bytes(&url) {
            Ok(bytes) => {
                let parsed = parse(&self.resolved, &bytes);
                match failure {
                    _ if parsed.is_ok() => {}
                    ParseFailure::Unreported => {}
                    ParseFailure::GivenUrl => {
                        self.manager.item_error(&path_url(&self.given));
                    }
                    ParseFailure::ResolvedUrl => self.manager.item_error(&url),
                }
                parsed
            }
            Err(error) => {
                self.manager.item_error(&url);
                Err(error)
            }
        };
        self.manager.item_end(&url);
        result
    }

    /// The second half of `ImageLoader.load()`: the decoded image, from the
    /// cache or the file, then `itemEnd`.
    pub(super) fn finish_image(self) -> Result<Rc<Image>, Error> {
        self.finish_image_with(|image| Ok(image.clone()))
    }

    /// [`finish_image`](Self::finish_image), with an `onLoad` whose failure
    /// is reported under the URL given to `load()`.
    pub(super) fn finish_image_with<T>(
        self,
        on_load: impl FnOnce(&Rc<Image>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let url = self.url();
        let result = match self.image(&url, || self.read()) {
            Ok(image) => on_load(&image).inspect_err(|_| {
                self.manager.item_error(&path_url(&self.given));
            }),
            Err(error) => {
                self.manager.item_error(&url);
                Err(error)
            }
        };
        self.manager.item_end(&url);
        result
    }

    fn file_bytes(&self, url: &str) -> Result<Rc<Vec<u8>>, Error> {
        let key = format!("file:{url}");
        if let Some(bytes) = cache::get::<Vec<u8>>(&key) {
            return Ok(bytes);
        }
        if let Some(text) = cache::get::<String>(&key) {
            return Ok(Rc::new(text.as_bytes().to_vec()));
        }
        let bytes = Rc::new(self.read()?);
        cache::add(&key, bytes.clone());
        Ok(bytes)
    }

    /// ObjectLoader resolves image URLs through the manager before deciding
    /// whether they are local paths or embedded bytes.
    pub(super) fn scene_image(&self) -> Result<Rc<Image>, Error> {
        let url = self.url();
        self.image(&url, || {
            if let Some(data) = super::loader_utils::strip_prefix_ignore_case(&url, "data:") {
                self.check_abort()?;
                return super::texture_loader::image_data(data);
            }
            if !self.resolved.is_absolute() && super::loader_utils::ignores_base(&url) {
                return Err(Error::image(
                    &self.resolved,
                    "image URL requires a local remap",
                ));
            }
            self.read()
        })
    }

    /// Scene images finish after the document, even on parse failure.
    pub(super) fn end_scene_image(self, failed: bool) {
        let url = self.url();
        if failed {
            self.manager.item_error(&url);
        }
        self.manager.item_end(&url);
    }

    fn image(
        &self,
        url: &str,
        read: impl FnOnce() -> Result<Vec<u8>, Error>,
    ) -> Result<Rc<Image>, Error> {
        let key = format!("image:{url}");
        if let Some(image) = cache::get::<Image>(&key) {
            return Ok(image);
        }
        let bytes = read()?;
        let image = Rc::new(decode_image(&self.resolved, &bytes)?);
        cache::add(&key, image.clone());
        Ok(image)
    }

    fn check_abort(&self) -> Result<(), Error> {
        if self.signal.aborted() {
            return Err(Error::Aborted {
                path: self.resolved.clone(),
            });
        }
        Ok(())
    }

    fn read(&self) -> Result<Vec<u8>, Error> {
        self.check_abort()?;
        match (&self.unnormalized, crate::io::read(&self.resolved)) {
            (Some(path), Err(Error::Io { source, .. }))
                if source.kind() == std::io::ErrorKind::NotFound =>
            {
                crate::io::read(path)
            }
            (_, result) => result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::windows_path;

    #[test]
    fn verbatim_paths_accept_url_and_native_prefixes() {
        for (input, expected) in [
            ("//?/C:/dir/maps/image.png", r"\\?\C:\dir\maps\image.png"),
            (r"\\?\C:\dir\maps/image.png", r"\\?\C:\dir\maps\image.png"),
            (
                r"\\?\UNC\host\share/maps/a.png",
                r"\\?\UNC\host\share\maps\a.png",
            ),
            (r"\\?\C:\dir\file", r"\\?\C:\dir\file"),
            ("maps/image.png", "maps/image.png"),
        ] {
            assert_eq!(windows_path(input.into()).to_str(), Some(expected));
        }
    }
}
