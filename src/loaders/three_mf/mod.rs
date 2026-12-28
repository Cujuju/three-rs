//! Port of `three.js/examples/jsm/loaders/3MFLoader.js` — the 3D
//! Manufacturing Format: meshes and components, base materials, color groups,
//! texture groups, metallic display properties and beam lattices.
//!
//! Differences from three.js:
//!
//! - `load()` is synchronous. A texture that cannot be read is reported and
//!   left off, as three draws without one whose image fails;
//! - metadata, print tickets and implicit functions, which three reads and
//!   then drops, are not read;
//! - an object made of itself is an error rather than a stack overflow.

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use std::path::Path;
use std::rc::Rc;

use crate::core::ObjectRef;
use crate::error::Error;
use crate::textures::Texture;

use super::js_object::JsObject;
use super::xml::{self, XmlElement};
use super::zip::unzip;
use super::TextureLoader;

mod build;
mod lattice;
mod model;

pub use model::ThreeMfMesh;

const LOADER: &str = "ThreeMFLoader";

/// An extension of the format, for [`ThreeMfLoader::add_extension`].
pub trait ThreeMfExtension {
    /// `extension.ns`: the namespace whose declaration asks for it.
    fn namespace(&self) -> &str;
    /// `extension.apply( modelXml, prefix, meshData )`: changes a mesh of the
    /// `<model>` before it is built.
    fn apply(&self, model: &XmlElement, prefix: &str, mesh: &mut ThreeMfMesh);
}

type LoadTexture = Rc<dyn Fn(&[u8], &str) -> Result<Texture, Error>>;

/// three.js' `ThreeMFLoader`.
#[derive(Clone, Default)]
pub struct ThreeMfLoader {
    base: LoaderBase,
    available_extensions: Vec<Rc<dyn ThreeMfExtension>>,
    load_texture: Option<LoadTexture>,
}

fn error(reason: impl Into<String>) -> Error {
    Error::model(LOADER, reason)
}

/// `loadDocument( data )`'s result.
struct Package {
    /// The part the package's relationships start at, less its slash.
    root: Option<String>,
    /// The other models before the main one.
    models: JsObject<model::Model>,
    /// The images, by the path the models give them.
    textures: JsObject<Vec<u8>>,
}

fn parse_xml(bytes: &[u8]) -> Result<Rc<XmlElement>, Error> {
    let text = String::from_utf8_lossy(bytes);
    xml::parse(text.strip_prefix('\u{feff}').unwrap_or(&text)).map_err(error)
}

/// The targets of `parseRelsXml( relsFileText )`.
fn relationship_targets(bytes: &[u8]) -> Result<Vec<String>, Error> {
    let root = parse_xml(bytes)?;
    model::select(&root, "Relationship")
        .map(|node| {
            let target = node.attribute("Target").map(str::to_string);
            target.ok_or_else(|| error("a relationship has no Target"))
        })
        .collect()
}

/// `target.substring( 1 )`.
fn without_slash(target: &str) -> &str {
    let mut rest = target.chars();
    rest.next();
    rest.as_str()
}

/// What `loadDocument()` looks for among the files' names.
enum Part {
    Relationships,
    ModelRelationships,
    MainModel,
    Model,
    Texture,
    Other,
}

impl Part {
    fn of(name: &str) -> Self {
        // `/\_rels\/.rels$/`, where the dot is any character.
        let before_rels = name.strip_suffix("rels").and_then(|rest| {
            let last = rest.chars().next_back()?;
            Some(&rest[..rest.len() - last.len_utf8()])
        });
        if before_rels.is_some_and(|rest| rest.ends_with("_rels/")) {
            return Self::Relationships;
        }
        let models_relationships = name.strip_suffix(".model.rels");
        if models_relationships.is_some_and(|rest| rest.contains("3D/_rels/")) {
            return Self::ModelRelationships;
        }
        let Some(rest) = name.strip_prefix("3D/") else {
            return Self::Other;
        };
        if let Some(rest) = rest.strip_suffix(".model") {
            return if rest.contains('/') {
                Self::Model
            } else {
                Self::MainModel
            };
        }
        if rest.starts_with("Texture/") || rest.starts_with("Textures/") {
            return Self::Texture;
        }
        Self::Other
    }
}

/// `loadDocument( data )`.
fn package(data: &[u8]) -> Result<Package, Error> {
    let zip = unzip(data, LOADER)?;
    let mut relationships = None;
    let mut model_relationships = None;
    let mut main = None;
    let mut parts = Vec::new();
    let mut images = JsObject::default();
    for (name, bytes) in zip.iter() {
        match Part::of(name) {
            Part::Relationships => relationships = Some(bytes),
            Part::ModelRelationships => model_relationships = Some(bytes),
            Part::MainModel => main = Some((name, bytes)),
            Part::Model => parts.push((name, bytes)),
            Part::Texture => images.set(name, bytes),
            Part::Other => {}
        }
    }
    // Last, for it is made of the others.
    parts.push(main.ok_or_else(|| error("the archive has no model"))?);

    let relationships = relationships
        .ok_or_else(|| error("Cannot find relationship file `rels` in 3MF archive."))?;
    let targets = relationship_targets(relationships)?;
    let is_model = |target: &&String| {
        let extension = target.rsplit('.').next().unwrap_or(target);
        extension.to_lowercase() == "model"
    };
    let root = targets.iter().find(is_model);
    let root = root.map(|target| without_slash(target).to_string());

    let mut textures = JsObject::default();
    if let Some(relationships) = model_relationships {
        for target in relationship_targets(relationships)? {
            if let Some(image) = images.get(without_slash(&target)) {
                textures.set(target, image.to_vec());
            }
        }
    }
    let mut models = JsObject::default();
    for (name, bytes) in parts {
        models.set(name, model::Model::parse(parse_xml(bytes)?)?);
    }
    Ok(Package {
        root,
        models,
        textures,
    })
}

impl_loader!(ThreeMfLoader);

impl ThreeMfLoader {
    /// `new ThreeMFLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.addExtension( extension )`.
    pub fn add_extension(&mut self, extension: impl ThreeMfExtension + 'static) -> &mut Self {
        self.available_extensions.push(Rc::new(extension));
        self
    }

    /// The decoder for the images of textures, which it gets with their MIME
    /// type. By default a [`TextureLoader`].
    pub fn set_texture_loader(
        &mut self,
        load: impl Fn(&[u8], &str) -> Result<Texture, Error> + 'static,
    ) -> &mut Self {
        self.load_texture = Some(Rc::new(load));
        self
    }

    fn texture(&self, bytes: &[u8], mime_type: &str) -> Result<Texture, Error> {
        match &self.load_texture {
            Some(load) => load(bytes, mime_type),
            None => TextureLoader::new().from_bytes(bytes, Some(mime_type)),
        }
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        let url = url.as_ref();
        self.base
            .load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }

    /// `loader.parse( data )`: a group with the objects of the file's
    /// `<build>`. As in three, Z stays up.
    pub fn parse(&self, data: &[u8]) -> Result<ObjectRef, Error> {
        let package = package(data)?;
        build::Builder::new(self, &package.textures).build(&package)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_told_apart_by_name() {
        assert!(matches!(Part::of("_rels/.rels"), Part::Relationships));
        assert!(matches!(Part::of("rels"), Part::Other));
        assert!(matches!(
            Part::of("3D/_rels/3dmodel.model.rels"),
            Part::ModelRelationships
        ));
        assert!(matches!(Part::of("3D/3dmodel.model"), Part::MainModel));
        assert!(matches!(Part::of("3D/Objects/a.model"), Part::Model));
        assert!(matches!(Part::of("3D/Texture/a.png"), Part::Texture));
        assert!(matches!(Part::of("3D/Texture"), Part::Other));
        assert!(matches!(Part::of("Metadata/thumbnail.png"), Part::Other));
    }
}
