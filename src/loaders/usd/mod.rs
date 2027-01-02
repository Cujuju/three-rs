//! Port of `three.js/examples/jsm/loaders/USDLoader.js` and the parsers and
//! composer of `loaders/usd` — USD layers as text and binary, and USDZ
//! packages: meshes with their materials, skins and subsets, shapes, cameras,
//! lights, variants, references and animations.
//!
//! Differences from three.js:
//!
//! - what three hangs on the returned group is in [`Usd`]: the animations, the
//!   skeleton and the cameras' own state;
//! - `load()` is synchronous, and a texture that cannot be read is an error;
//! - what three warns of and leaves out (a skin without a skeleton, an array of
//!   a type it does not read) is left out without a warning;
//! - a pivot outside `xformOpOrder` is part of the object's position: objects
//!   here have no `pivot`;
//! - a texture of a third set of UVs, which three's meshes do not get, is an
//!   error;
//! - a binary layer's dictionaries, which nothing here reads, are not parsed;
//! - data that ends early, prims or references nested hundreds deep, layers
//!   that refer to themselves, and faces that do not match their indices are
//!   errors, where three fills in what is missing, overflows the stack or
//!   throws.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::addons::libs::fflate::unzip_entries;
use crate::animation::AnimationClip;
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::objects::Skeleton;

use super::loader::{decode_text, LoaderSettings};
use super::loader_utils::extract_url_base;
use super::ordered_map::OrderedMap;

mod animation;
mod composer;
mod compression;
mod crate_file;
mod geometry;
mod material;
mod shapes;
mod skeleton;
mod stage;
mod text;
mod transform;
mod triangulate;
mod value;

use composer::Composer;
use value::Specs;

const LOADER: &str = "USDLoader";
/// How deep prims, with the layers they refer to, and connections go.
const MAX_NESTING: usize = 256;
const ZIP_MAGIC: &[u8] = b"PK";
const DEPTH_ERROR: &str = "the prims or references are nested too deeply";

fn error(reason: impl std::fmt::Display) -> Error {
    Error::parse(LOADER, reason.to_string())
}

/// What [`UsdLoader`] returns: three's group, and what is attached to it.
pub struct Usd {
    /// The `Group`, whose objects have their prims' names.
    pub scene: ObjectRef,
    /// `group.animations`: a clip for each `SkelAnimation`, and
    /// `TransformAnimation` for the prims that move.
    pub animations: Vec<AnimationClip>,
    /// `group.skeleton`: the skeleton, if there is exactly one.
    pub skeleton: Option<Rc<RefCell<Skeleton>>>,
    /// The perspective cameras; each one's `node` is in the scene.
    pub cameras: Vec<PerspectiveCamera>,
    /// The orthographic ones, each with the object that has its place in the
    /// scene, as an [`OrthographicCamera`] is not in one itself.
    pub orthographic_cameras: Vec<(ObjectRef, OrthographicCamera)>,
}

/// A file of a package.
enum Asset {
    Layer(Specs),
    Image(Vec<u8>),
}

/// `new USDLoader()`.
#[derive(Debug, Clone, Default)]
pub struct UsdLoader {
    pub(super) settings: LoaderSettings,
}

/// `USDZLoader`.
#[deprecated(note = "renamed to `UsdLoader`")]
pub type UsdzLoader = UsdLoader;

/// `getLowercaseExtension( filename )`.
fn extension(name: &str) -> String {
    let name = name.rsplit('/').next().unwrap_or(name);
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.unwrap_or("").to_lowercase()
}

/// The path up to its last slash, without it.
fn directory(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..slash])
}

fn parse_layer(bytes: &[u8]) -> Result<Specs, Error> {
    if bytes.starts_with(crate_file::MAGIC) {
        return crate_file::parse(bytes);
    }
    text::parse(&decode_text(bytes))
}

/// `parseAssets( zip )`.
fn parse_assets(zip: Vec<(String, Vec<u8>)>) -> Result<OrderedMap<Asset>, Error> {
    let mut assets = OrderedMap::default();
    for (name, bytes) in zip {
        let asset = match &*extension(&name) {
            "png" | "jpg" | "jpeg" | "avif" => Asset::Image(bytes),
            "usd" | "usda" | "usdc" => Asset::Layer(parse_layer(&bytes)?),
            _ => continue,
        };
        assets.set(name, asset);
    }
    Ok(assets)
}

impl UsdLoader {
    /// `new USDLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously. Textures outside a package are
    /// relative to the loader's path, else to the file.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Usd, Error> {
        let url = url.as_ref();
        self.settings.load_with(url, |_, bytes| {
            let path = self.settings.path.to_string_lossy();
            if path.is_empty() {
                self.parse(&bytes, extract_url_base(&url.to_string_lossy()))
            } else {
                self.parse(&bytes, &path)
            }
        })
    }

    /// `loader.parse( buffer, path )`. `path` is where the textures of a file
    /// that is not a package are.
    pub fn parse(&self, buffer: &[u8], path: &str) -> Result<Usd, Error> {
        if !buffer.starts_with(ZIP_MAGIC) {
            let layer = parse_layer(buffer)?;
            return Composer::new(self, &layer, &OrderedMap::default(), path).compose();
        }
        let zip = unzip_entries(buffer)?;
        let root = zip.first().map(|(name, _)| name.clone());
        let is_layer = |name: &String| matches!(&*extension(name), "usd" | "usda" | "usdc");
        let root = root.filter(is_layer).ok_or_else(|| {
            error("the first file of a package must be a USD layer (.usd/.usda/.usdc)")
        })?;
        let assets = parse_assets(zip)?;
        let Some(Asset::Layer(layer)) = assets.get(&root) else {
            return Err(error("the package has no root layer"));
        };
        Composer::new(self, layer, &assets, directory(&root)).compose()
    }
}

#[cfg(test)]
mod tests;
