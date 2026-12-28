//! Port of `three.js/examples/jsm/loaders/USDLoader.js` and the parsers and
//! composer of `loaders/usd` — USD layers as text and binary, and USDZ
//! packages: meshes with their materials, skins and subsets, shapes, cameras,
//! lights, variants, references and animations.
//!
//! Differences from three.js:
//!
//! - what three hangs on the returned group is in [`Usd`]: the animations, the
//!   skeleton and the cameras' own state;
//! - `load()` is synchronous. A texture that cannot be read is reported and
//!   its map left off, as three draws without one whose image fails;
//! - a pivot outside `xformOpOrder` is part of the object's position: objects
//!   here have no `pivot`;
//! - a binary layer's dictionaries, which nothing here reads, are not parsed;
//! - data that ends early, prims or references nested hundreds deep, and faces
//!   that do not match their indices are errors, where three fills in what is
//!   missing, overflows the stack or throws.

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::animation::AnimationClip;
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::objects::Skeleton;
use crate::textures::Texture;

use super::js_object::JsObject;
use super::zip::unzip;
use super::TextureLoader;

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
    Error::model(LOADER, reason.to_string())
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
    /// The orthographic ones.
    pub orthographic_cameras: Vec<OrthographicCamera>,
}

type LoadTexture = Rc<dyn Fn(&str, Option<&[u8]>) -> Result<Texture, Error>>;

/// A file of a package.
enum Asset {
    Layer(Specs),
    Image(Vec<u8>),
}

/// three.js' `USDLoader`.
#[derive(Clone, Default)]
pub struct UsdLoader {
    base: LoaderBase,
    load_texture: Option<LoadTexture>,
}

/// three.js' `USDZLoader`.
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
    let layer = String::from_utf8_lossy(bytes);
    text::parse(layer.strip_prefix('\u{feff}').unwrap_or(&layer))
}

/// `parseAssets( zip )`.
fn parse_assets(zip: JsObject<Vec<u8>>) -> Result<JsObject<Asset>, Error> {
    let mut assets = JsObject::default();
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

impl_loader!(UsdLoader);

impl UsdLoader {
    /// `new USDLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The loader for the materials' textures, given their URL and, for those
    /// in the package, their bytes. By default a [`TextureLoader`].
    pub fn set_texture_loader(
        &mut self,
        load: impl Fn(&str, Option<&[u8]>) -> Result<Texture, Error> + 'static,
    ) -> &mut Self {
        self.load_texture = Some(Rc::new(load));
        self
    }

    fn texture(&self, url: &str, bytes: Option<&[u8]>) -> Result<Texture, Error> {
        match (&self.load_texture, bytes) {
            (Some(load), _) => load(url, bytes),
            (None, Some(bytes)) => TextureLoader::new().from_bytes(bytes, None),
            (None, None) => self.base.manager.load_texture(url.as_ref()),
        }
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Usd, Error> {
        let url = url.as_ref();
        self.base
            .load_file(url, ParseFailure::GivenUrl, |_, bytes| {
                self.parse(bytes, &self.base.scene_path(url))
            })
    }

    /// `loader.parse( buffer, path )`. `path` is where the textures of a file
    /// that is not a package are.
    pub fn parse(&self, buffer: &[u8], path: &str) -> Result<Usd, Error> {
        if !buffer.starts_with(ZIP_MAGIC) {
            let layer = parse_layer(buffer)?;
            return Composer::new(self, &layer, &JsObject::default(), path).compose();
        }
        let zip = unzip(buffer, LOADER)?;
        let root = zip.iter().next().map(|(name, _)| name.to_string());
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
