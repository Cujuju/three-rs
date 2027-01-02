//! Port of `three.js/examples/jsm/loaders/KMZLoader.js` — zipped Google Earth
//! files, which hold a COLLADA model and its images.
//!
//! `load()` is synchronous, and a file without a model is an error, where three
//! logs one and returns an empty group. The rest is as [`ColladaLoader`] has it.

use std::path::Path;
use std::rc::Rc;

use crate::error::Error;
use crate::textures::Texture;

use super::collada::{Collada, ColladaLoader};
use super::loader::{decode_text, Loader, LoaderSettings};
use super::xml::{self, XmlElement, XmlNode};
use super::{LoadingManager, TextureLoader};
use crate::addons::libs::fflate::unzip_entries;

const LOADER: &str = "KMZLoader";
const MAIN_FILE: &str = "doc.kml";
/// The elements around the model's reference, each inside the one before.
const MODEL_PATH: [&str; 4] = ["Placemark", "Model", "Link", "href"];

type Files = Vec<(String, Vec<u8>)>;

/// `new KMZLoader()`.
#[derive(Debug, Clone, Default)]
pub struct KmzLoader {
    pub(super) settings: LoaderSettings,
}

/// `querySelector( path )`: the first element at the end of `path`.
fn select(element: &XmlElement, path: &[&str]) -> Option<Rc<XmlElement>> {
    element.elements().find_map(|child| {
        let rest = match path.split_first() {
            Some((name, rest)) if child.local_name() == *name => rest,
            _ => path,
        };
        if rest.is_empty() {
            Some(child.clone())
        } else {
            select(child, rest)
        }
    })
}

/// `findFile( url )`: the first file whose path ends with `url`.
fn find_file<'a>(zip: &'a Files, url: &str) -> Option<&'a [u8]> {
    let is_it = |path: &str| !url.is_empty() && path.ends_with(url);
    let file = zip.iter().find(|(path, _)| is_it(path));
    file.map(|(_, bytes)| &**bytes)
}

/// The manager's URL modifier: textures out of the archive, and from the
/// loader's own manager those that are not in it.
struct ZipTextures {
    zip: Rc<Files>,
    settings: LoaderSettings,
}

impl Loader for ZipTextures {
    type Output = Texture;

    fn settings(&self) -> &LoaderSettings {
        &self.settings
    }

    fn settings_mut(&mut self) -> &mut LoaderSettings {
        &mut self.settings
    }

    fn load(&self, url: &Path) -> Result<Texture, Error> {
        match find_file(&self.zip, &url.to_string_lossy()) {
            Some(bytes) => TextureLoader::new().from_bytes(bytes, None),
            None => self.settings.manager.load_texture(url),
        }
    }
}

impl KmzLoader {
    /// `new KMZLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Collada, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&bytes))
    }

    /// `loader.parse( data )`.
    pub fn parse(&self, data: &[u8]) -> Result<Collada, Error> {
        let error = |reason: &str| Error::parse(LOADER, reason);
        let zip = Rc::new(unzip_entries(data)?);
        let file = |name: &str| {
            let file = zip.iter().find(|(path, _)| path == name);
            file.map(|(_, bytes)| &bytes[..])
        };
        let model = if let Some(kml) = file(MAIN_FILE) {
            let root = xml::parse(&decode_text(kml)).map_err(|reason| error(&reason))?;
            let root = XmlElement {
                children: vec![XmlNode::Element(root)],
                ..Default::default()
            };
            let href = select(&root, &MODEL_PATH);
            href.map(|href| file(&href.text_content()).unwrap_or_default())
        } else {
            let is_model = |path: &str| {
                let extension = path.rsplit('.').next().unwrap_or(path);
                extension.eq_ignore_ascii_case("dae")
            };
            let file = zip.iter().find(|(path, _)| is_model(path));
            file.map(|(_, bytes)| &bytes[..])
        };
        let model = model.ok_or_else(|| error("the archive has no .dae file"))?;

        let manager = LoadingManager::new();
        let textures = ZipTextures {
            zip: zip.clone(),
            settings: self.settings.clone(),
        };
        manager.add_handler(|_| true, textures);
        ColladaLoader::with_manager(manager).parse(&decode_text(model), "")
    }
}
