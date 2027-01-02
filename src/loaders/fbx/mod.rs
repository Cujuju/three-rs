//! Port of `three.js/examples/jsm/loaders/FBXLoader.js` — FBX files, binary
//! from version 6400 and text from 7000: meshes with their materials, skins,
//! morph targets, cameras, lights, NURBS curves and animations.
//!
//! Kept of three's quirks: every polygon vertex is its own vertex; objects are
//! visited in JavaScript's property order; ids are doubles, so two that round
//! to the same one are one; `vertexColors` lands on the material, and so on
//! every mesh sharing it; and a file whose scene is a single `Group` returns
//! that group.
//!
//! Differences from three.js:
//!
//! - what three hangs on the returned group is in [`Fbx`]: the animations, the
//!   cameras' own state, and the morph targets' names;
//! - `load()` is synchronous, and a texture that cannot be read is an error:
//!   for a file that names some it does not come with, give the manager a
//!   handler that has another;
//! - a material's name is not kept, as [`MeshBasicNodeMaterial::name`] is a
//!   constant, nor is `userData.transformData`, three's working data;
//! - what three warns of and leaves out (orthographic cameras, all but the
//!   first layer of a texture or an animation, a fifth weight on a vertex) is
//!   left out without a warning;
//! - a `ReflectionColor` map is an [`Error::UnsupportedFormat`], as `env_map`
//!   takes a cube texture and not an equirectangular image. So is a layer with
//!   a mapping three does not know, where it repeats what it read last;
//! - an embedded TGA image is decoded without a handler for it;
//! - errors too: an invalid NURBS order, a matrix of fewer than sixteen
//!   elements, a compressed array that does not have its stated length, nodes
//!   or models nested hundreds deep, and a rotation of thousands of turns
//!   between two keys.
//!
//! [`MeshBasicNodeMaterial::name`]: crate::materials::MeshBasicNodeMaterial::name

use std::path::Path;

use crate::animation::AnimationClip;
use crate::cameras::PerspectiveCamera;
use crate::core::ObjectRef;
use crate::error::Error;

use super::loader::{decode_text, LoaderSettings};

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

/// How deep models, and the nodes of a binary file, go.
const MAX_NESTING: usize = 512;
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
    /// `morphTargetDictionary`, which a [`Mesh`](crate::objects::Mesh) here
    /// does not have.
    pub morph_targets: Vec<(ObjectRef, Vec<String>)>,
}

/// `new FBXLoader()`.
#[derive(Debug, Clone)]
pub struct FbxLoader {
    pub(super) settings: LoaderSettings,
    /// `loader.trimAnimationClips`: whether to cut clips to their stack's
    /// `LocalStart` and `LocalStop`. Default `false`.
    pub trim_animation_clips: bool,
    /// The aspect ratio of a camera that has none, for which three takes the
    /// window's. Default 1.
    pub default_aspect: f64,
}

impl Default for FbxLoader {
    fn default() -> Self {
        Self {
            settings: LoaderSettings::default(),
            trim_animation_clips: false,
            default_aspect: 1.0,
        }
    }
}

/// What the file is, or has, that is not read.
fn unsupported(value: impl Into<String>) -> Error {
    Error::UnsupportedFormat {
        what: "FBX",
        value: value.into(),
    }
}

fn unsupported_version(version: f64) -> Error {
    unsupported(format!("FileVersion: {version}"))
}

impl FbxLoader {
    /// `new FBXLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously. Textures are relative to the
    /// loader's resource path, else to its path, else to the file.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Fbx, Error> {
        let url = url.as_ref();
        self.settings.load_with(url, |_, bytes| {
            let path = match self.settings.path.as_os_str().is_empty() {
                true => url.parent().unwrap_or(Path::new("")),
                false => &self.settings.path,
            };
            self.parse(&bytes, path)
        })
    }

    /// `loader.parse( FBXBuffer, path )`. `path` is the directory of the
    /// textures when the loader has no resource path.
    pub fn parse(&self, buffer: &[u8], path: impl AsRef<Path>) -> Result<Fbx, Error> {
        let tree = if binary::is_binary(buffer) {
            binary::parse(buffer)?
        } else {
            let text = decode_text(buffer);
            if !text::is_text(&text) {
                return Err(unsupported("Unknown format."));
            }
            let version = text::version(&text)?;
            if version < OLDEST_TEXT_VERSION {
                return Err(unsupported_version(version));
            }
            text::parse(&text)?
        };
        let file = tree::File::new(tree)?;
        let directory = match self.settings.resource_path.as_os_str().is_empty() {
            true => path.as_ref(),
            false => &self.settings.resource_path,
        };
        let materials = material::parse(&file, self, directory)?;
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
