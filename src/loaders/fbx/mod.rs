//! Port of `three.js/examples/jsm/loaders/FBXLoader.js` — FBX files, binary
//! from version 6400 and text from 7000: meshes with their materials, skins,
//! morph targets, cameras, lights, NURBS curves and animations.
//!
//! Differences from three.js:
//!
//! - what three hangs on the returned group is in [`Fbx`]: the animations, the
//!   cameras' own state, and an ordered list of morph names per mesh;
//! - `load()` is synchronous. A texture that cannot be read is reported and
//!   its map left off, as three draws without one whose image fails;
//! - `ReflectionColor` maps are reported and skipped because the material's
//!   `envMap` takes a cube texture, not an equirectangular image;
//! - `userData.transformData`, three's working data, is not kept;
//! - curves that animate anything but a transform or a morph target are
//!   ignored where three throws;
//! - an invalid NURBS order, a matrix of fewer than sixteen elements, nodes
//!   nested hundreds deep, and a rotation of thousands of turns between two
//!   keys are errors.

use std::path::Path;
use std::rc::Rc;

use crate::animation::AnimationClip;
use crate::cameras::PerspectiveCamera;
use crate::core::ObjectRef;
use crate::error::Error;
use crate::textures::Texture;

use super::TextureLoader;

mod animation;
mod binary;
mod deformer;
mod geometry;
mod layer;
mod material;
mod model;
mod nurbs;
mod rotation;
mod scene;
mod text;
mod transform;
mod tree;

const LOADER: &str = "FBXLoader";
/// The oldest text format that is read.
const OLDEST_TEXT_VERSION: f64 = 7000.0;

/// What [`FbxLoader`] returns: three's group, and what is attached to it.
pub struct Fbx {
    /// The `Group`, whose models have their `Model` node's name.
    pub scene: ObjectRef,
    /// `group.animations`: a clip for each animation stack.
    pub animations: Vec<AnimationClip>,
    /// The cameras; each one's `node` is in the scene.
    pub cameras: Vec<PerspectiveCamera>,
    /// Each mesh with morph targets, and their names in order: three's
    /// `morphTargetDictionary`.
    pub morph_targets: Vec<(ObjectRef, Vec<String>)>,
}

/// An image a texture needs.
#[derive(Clone, Debug, PartialEq)]
pub enum FbxImage<'a> {
    /// A file next to the model.
    File(String),
    /// One stored in it.
    Embedded {
        /// From the extension of the image's name.
        mime_type: &'a str,
        /// The file.
        bytes: &'a [u8],
    },
}

type LoadTexture = Rc<dyn Fn(&FbxImage) -> Result<Texture, Error>>;

/// three.js' `FBXLoader`.
#[derive(Clone)]
pub struct FbxLoader {
    /// Whether to cut clips to their stack's `LocalStart` and `LocalStop`.
    /// Default `false`.
    pub trim_animation_clips: bool,
    /// The aspect ratio of a camera that has none, for which three takes the
    /// window's. Default 1.
    pub default_aspect: f64,
    load_texture: Option<LoadTexture>,
}

impl Default for FbxLoader {
    fn default() -> Self {
        Self::new()
    }
}

fn unsupported_version(version: f64) -> Error {
    tree::error(format!("FBX version not supported, FileVersion: {version}"))
}

impl FbxLoader {
    /// `new FBXLoader()`.
    pub fn new() -> Self {
        Self {
            trim_animation_clips: false,
            default_aspect: 1.0,
            load_texture: None,
        }
    }

    /// The loader for the materials' textures. By default a [`TextureLoader`].
    pub fn set_texture_loader(
        &mut self,
        load: impl Fn(&FbxImage) -> Result<Texture, Error> + 'static,
    ) -> &mut Self {
        self.load_texture = Some(Rc::new(load));
        self
    }

    fn texture(&self, image: &FbxImage) -> Result<Texture, Error> {
        match (&self.load_texture, image) {
            (Some(load), _) => load(image),
            (None, FbxImage::File(path)) => TextureLoader::new().load(path),
            (None, FbxImage::Embedded { mime_type, bytes }) => {
                TextureLoader::new().from_bytes(bytes, Some(mime_type))
            }
        }
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, url: &str) -> Result<Fbx, Error> {
        let bytes = crate::io::read(Path::new(url))?;
        // `LoaderUtils.extractUrlBase( url )`
        let base = url.rfind('/').map_or("./", |at| &url[..=at]);
        self.parse(&bytes, base)
    }

    /// `loader.parse( FBXBuffer, path )`.
    pub fn parse(&self, buffer: &[u8], path: &str) -> Result<Fbx, Error> {
        let tree = if binary::is_binary(buffer) {
            binary::parse(buffer)?
        } else {
            let text = String::from_utf8_lossy(buffer);
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            if !text::is_text(text) {
                return Err(tree::error("Unknown format."));
            }
            let version = text::version(text)?;
            if version < OLDEST_TEXT_VERSION {
                return Err(unsupported_version(version));
            }
            text::parse(text)?
        };
        let file = tree::File::new(tree)?;
        let materials = material::parse(&file, self, path)?;
        let mut deformers = deformer::Deformers::new(&file)?;
        let geometries = geometry::parse(&file, &deformers)?;
        let is_geometry: std::collections::HashSet<_> = geometries.keys().copied().collect();
        let models = model::parse(&file, self, &mut deformers, geometries, materials)?;
        let scene = scene::parse(&file, &models, &deformers, |id| is_geometry.contains(&id))?;
        let trim = self.trim_animation_clips;
        let animations = animation::AnimationParser::new(&file, &scene, &models, trim).parse()?;
        Ok(Fbx {
            scene: scene::finish(&file, scene),
            animations,
            cameras: models.cameras,
            morph_targets: models.morph_names,
        })
    }
}
