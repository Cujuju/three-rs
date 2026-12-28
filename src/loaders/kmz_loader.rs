//! Port of `three.js/examples/jsm/loaders/KMZLoader.js` — zipped Google Earth
//! files, which hold a COLLADA model and its images.
//!
//! `load()` is synchronous, and a file without a model is an error, where three
//! logs one and returns an empty group.

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use std::path::Path;
use std::rc::Rc;

use crate::error::Error;
use crate::textures::Texture;

use super::collada::{Collada, ColladaLoader};
use super::js_object::JsObject;
use super::xml::{self, XmlElement, XmlNode};
use super::zip::unzip;
use super::TextureLoader;

const LOADER: &str = "KMZLoader";
const MAIN_FILE: &str = "doc.kml";
/// The elements around the model's reference, each inside the one before.
const MODEL_PATH: [&str; 4] = ["Placemark", "Model", "Link", "href"];

type LoadTexture = Rc<dyn Fn(&str, Option<&[u8]>) -> Result<Texture, Error>>;

/// three.js' `KMZLoader`.
#[derive(Clone, Default)]
pub struct KmzLoader {
    base: LoaderBase,
    load_texture: Option<LoadTexture>,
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
fn find_file<'a>(zip: &'a JsObject<Vec<u8>>, url: &str) -> Option<&'a [u8]> {
    let is_it = |path: &str| !url.is_empty() && path.ends_with(url);
    let file = zip.iter().find(|(path, _)| is_it(path));
    file.map(|(_, bytes)| &**bytes)
}

impl_loader!(KmzLoader);

impl KmzLoader {
    /// `new KMZLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The loader for the materials' textures, given their URL and, for those
    /// in the archive, their bytes. By default a [`TextureLoader`].
    pub fn set_texture_loader(
        &mut self,
        load: impl Fn(&str, Option<&[u8]>) -> Result<Texture, Error> + 'static,
    ) -> &mut Self {
        self.load_texture = Some(Rc::new(load));
        self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Collada, Error> {
        let url = url.as_ref();
        self.base
            .load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }

    /// `loader.parse( data )`.
    pub fn parse(&self, data: &[u8]) -> Result<Collada, Error> {
        let error = |reason: &str| Error::model(LOADER, reason);
        let zip = Rc::new(unzip(data, LOADER)?);
        let model = if let Some(kml) = zip.get(MAIN_FILE) {
            let kml = String::from_utf8_lossy(kml);
            let kml = kml.strip_prefix('\u{feff}').unwrap_or(&kml);
            let root = xml::parse(kml).map_err(|reason| error(&reason))?;
            let root = XmlElement {
                children: vec![XmlNode::Element(root)],
                ..Default::default()
            };
            let href = select(&root, &MODEL_PATH);
            href.map(|href| zip.get(&href.text_content()).cloned().unwrap_or_default())
        } else {
            eprintln!("THREE.KMZLoader: Missing {MAIN_FILE} file.");
            let is_model = |path: &str| {
                let extension = path.rsplit('.').next().unwrap_or(path);
                extension.eq_ignore_ascii_case("dae")
            };
            let file = zip.iter().find(|(path, _)| is_model(path));
            file.map(|(_, bytes)| bytes.clone())
        };
        let model = model.ok_or_else(|| error("the archive has no .dae file"))?;

        let mut loader = ColladaLoader::new();
        let load = self.load_texture.clone();
        let manager = self.base.manager.clone();
        loader.set_texture_loader(move |url| {
            let bytes = find_file(&zip, url);
            match (&load, bytes) {
                (Some(load), _) => load(url, bytes),
                (None, Some(bytes)) => TextureLoader::new().from_bytes(bytes, None),
                (None, None) => manager.load_texture(url.as_ref()),
            }
        });
        let text = String::from_utf8_lossy(&model);
        loader.parse(text.strip_prefix('\u{feff}').unwrap_or(&text), "")
    }
}
