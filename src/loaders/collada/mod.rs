//! Port of `three.js/examples/jsm/loaders/ColladaLoader.js` with its
//! `ColladaParser` and `ColladaComposer` — COLLADA files: meshes and lines with
//! their materials, skins, cameras, lights, animations and kinematics.
//!
//! Differences from three.js:
//!
//! - what three returns next to the scene is in [`Collada`]. The parsed
//!   `library`, an intermediate of three's, is not returned;
//! - tracks name their node by its id where three's have its `uuid`;
//! - `load()` is synchronous, and a texture that cannot be read is an error;
//! - a material's name is not kept, as [`MeshBasicNodeMaterial::name`] is a
//!   constant, and lines of several materials are an object for each, as
//!   [`LineSegments`](crate::objects::LineSegments) has one;
//! - what three warns of and leaves out (morphs, an id that is not there, a
//!   second node with an id) is left out without a warning;
//! - a malformed file is an error, where three logs the parser's message and
//!   returns null;
//! - errors too: a primitive that ends before its last polygon, vertex data of
//!   more than sixteen components, an input without an offset, and a skin that
//!   names a joint or weight it does not have, where three fills in NaNs; and a
//!   node inside itself or with more in it than the limits in `composer.rs`.
//!
//! [`MeshBasicNodeMaterial::name`]: crate::materials::MeshBasicNodeMaterial::name

use std::path::Path;
use std::rc::Rc;

use crate::animation::AnimationClip;
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::objects::Scene;
use crate::textures::Texture;

use super::loader::{decode_text, LoaderSettings};
use super::obj_loader::{is_js_whitespace, parse_float, split_whitespace_runs};
use super::pcd_loader::parse_int_auto;
use super::xml::{self, XmlElement};
use super::TgaLoader;

mod animation;
mod composer;
mod geometry;
mod kinematics;
mod library;
mod material;
mod node;
mod skin;
mod tracks;

pub(super) use composer::set_matrix;
pub use kinematics::{ColladaJoint, ColladaJointType, ColladaKinematics};

const LOADER: &str = "ColladaLoader";

/// What [`ColladaLoader`] returns.
pub struct Collada {
    /// The visual scene, turned to Y-up and scaled to meters.
    pub scene: ObjectRef,
    /// `scene.animations`: the file's clips, or one called `default`.
    pub animations: Vec<AnimationClip>,
    /// The perspective cameras; each one's `node` is in the scene.
    pub cameras: Vec<PerspectiveCamera>,
    /// The orthographic ones, each with the object that has its place in the
    /// scene, as an [`OrthographicCamera`] is not in one itself.
    pub orthographic_cameras: Vec<(ObjectRef, OrthographicCamera)>,
    /// The joints that can be moved, if the file has any.
    pub kinematics: Option<ColladaKinematics>,
}

/// `new ColladaLoader()`.
#[derive(Debug, Clone, Default)]
pub struct ColladaLoader {
    pub(super) settings: LoaderSettings,
}

fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

/// `element.getAttribute( name )` as a property key: null is `"null"`.
fn key<'a>(element: &'a XmlElement, name: &str) -> &'a str {
    element.attribute(name).unwrap_or("null")
}

/// `element.getAttribute( name )`, which three goes on to use as a string.
fn required<'a>(element: &'a XmlElement, name: &str) -> Result<&'a str, Error> {
    let value = element.attribute(name);
    value.ok_or_else(|| error(format!("<{}> has no {name}", element.name)))
}

/// `parseId( text )`: a reference less its `#`.
fn parse_id(text: &str) -> &str {
    let mut chars = text.chars();
    chars.next();
    chars.as_str()
}

/// `parseId( element.getAttribute( name ) )`.
fn reference(element: &XmlElement, name: &str) -> Result<String, Error> {
    required(element, name).map(|text| parse_id(text).to_string())
}

/// The first child element of a name.
fn child<'a>(element: &'a XmlElement, name: &str) -> Option<&'a Rc<XmlElement>> {
    element.elements().find(|child| child.name == name)
}

/// The child elements of a name.
fn children<'a>(
    element: &'a XmlElement,
    name: &'a str,
) -> impl Iterator<Item = &'a Rc<XmlElement>> {
    element.elements().filter(move |child| child.name == name)
}

/// `parseStrings()`.
fn strings(element: &XmlElement) -> Vec<String> {
    let text = element.text_content();
    if text.is_empty() {
        return Vec::new();
    }
    let pieces = split_whitespace_runs(text.trim_matches(is_js_whitespace));
    pieces.into_iter().map(str::to_string).collect()
}

/// `parseFloats()`.
fn floats(element: &XmlElement) -> Vec<f64> {
    strings(element).iter().map(|s| parse_float(s)).collect()
}

/// `parseInts()`.
fn ints(element: &XmlElement) -> Vec<f64> {
    strings(element).iter().map(|s| parse_int_auto(s)).collect()
}

/// `parseFloat( element.textContent )`.
fn float(element: &XmlElement) -> f64 {
    parse_float(&element.text_content())
}

/// `parseInt( element.getAttribute( name ) )`.
fn int_attribute(element: &XmlElement, name: &str) -> f64 {
    element.attribute(name).map_or(f64::NAN, parse_int_auto)
}

/// `array[ index ]`; what is not there is undefined, and so NaN.
fn at(array: &[f64], index: f64) -> f64 {
    component(array, index).unwrap_or(f64::NAN)
}

fn component(array: &[f64], index: f64) -> Option<f64> {
    let is_index = index >= 0.0 && index.fract() == 0.0;
    is_index.then(|| array.get(index as usize).copied())?
}

/// The first `N` of `array`.
fn first<const N: usize>(array: &[f64]) -> [f64; N] {
    std::array::from_fn(|i| at(array, i as f64))
}

impl ColladaLoader {
    /// `new ColladaLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `getTextureLoader( image ).load( image )`.
    fn texture(&self, url: &Path) -> Result<Texture, Error> {
        let manager = &self.settings.manager;
        let is_tga = url
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tga"));
        if is_tga && manager.get_handler(&url.to_string_lossy()).is_none() {
            let mut loader = TgaLoader::new();
            loader.settings.manager = manager.clone();
            return loader.load(url);
        }
        manager.load_texture(url)
    }

    /// `loader.loadAsync( url )`, synchronously. Textures are relative to the
    /// loader's resource path, else to its path, else to the file.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Collada, Error> {
        let url = path.as_ref();
        self.settings.load_with(url, |_, bytes| {
            let path = match self.settings.path.as_os_str().is_empty() {
                true => url.parent().unwrap_or(Path::new("")),
                false => &self.settings.path,
            };
            self.parse(&decode_text(&bytes), path)
        })
    }

    /// `loader.parse( text, path )`. `path` is the directory of the textures
    /// when the loader has no resource path.
    pub fn parse(&self, text: &str, path: impl AsRef<Path>) -> Result<Collada, Error> {
        if text.is_empty() {
            return Ok(Collada {
                scene: Scene::new().node,
                animations: Vec::new(),
                cameras: Vec::new(),
                orthographic_cameras: Vec::new(),
                kinematics: None,
            });
        }
        let root = xml::parse(text).map_err(error)?;
        if root.name != "COLLADA" {
            return Err(error("no <COLLADA> found"));
        }
        let asset = child(&root, "asset").ok_or_else(|| error("no <asset> found"))?;
        let library = library::Library::parse(&root)?;
        let path = match self.settings.resource_path.as_os_str().is_empty() {
            true => path.as_ref(),
            false => &self.settings.resource_path,
        };
        let load = |image: &str| self.texture(&path.join(image));
        let collada = composer::Composer::new(&library, &root, &load).compose()?;

        let mut scene = collada.scene.borrow_mut();
        if child(asset, "up_axis").is_some_and(|axis| axis.text_content() == "Z_UP") {
            scene.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        }
        let unit = child(asset, "unit").and_then(|unit| unit.attribute("meter"));
        scene.scale.multiply_scalar(unit.map_or(1.0, parse_float));
        drop(scene);
        Ok(collada)
    }
}
