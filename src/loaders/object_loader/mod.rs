//! The synchronous scene-graph subset of r187 ObjectLoader.

mod geometry;
mod nodes;
mod texture;

use std::collections::{hash_map::Entry, HashMap};
use std::path::Path;
use std::rc::Rc;

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use super::{GltfCamera, LoadedMaterial, MaterialLoader};
use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::nodes::TextureSource;
use crate::objects::{Group, Mesh, Scene};
use crate::Error;
use serde_json::Value;

/// A native object tree and its source UUID tables.
pub struct LoadedObject {
    /// Root of the document, also the scene node for Scene documents.
    pub root: ObjectRef,
    /// Scene settings when the root is a Scene.
    pub scene: Option<Scene>,
    /// Graph nodes indexed by source UUID.
    pub objects: HashMap<String, ObjectRef>,
    /// Camera projections sharing their nodes with the graph.
    pub cameras: HashMap<String, GltfCamera>,
    /// Geometry handles shared with the meshes.
    pub geometries: HashMap<String, Rc<BufferGeometry>>,
    /// Material definitions. The first definition of each UUID wins.
    pub materials: HashMap<String, Rc<LoadedMaterial>>,
    /// Shared definitions in material slot order by mesh UUID. Native meshes
    /// own value copies with independent program IDs and shared texture handles.
    pub mesh_materials: HashMap<String, Vec<Rc<LoadedMaterial>>>,
    /// Texture handles shared with material maps.
    pub textures: HashMap<String, TextureSource>,
}

/// Loads Object3D.toJSON documents. See docs/parity.md for supported classes.
#[derive(Debug, Clone, Default)]
pub struct ObjectLoader {
    base: LoaderBase,
}

impl_loader!(ObjectLoader);

impl ObjectLoader {
    /// Use the default loading manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Load a local document. Images use resource_path, then path, then the
    /// original document directory, before manager URL rewriting.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<LoadedObject, Error> {
        let url = url.as_ref();
        let directory = if self.base.path.as_os_str().is_empty() {
            url.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        } else {
            &self.base.path
        };
        let mut images = texture::Images::default();
        let result = self.base.load_json(url, ParseFailure::GivenUrl, |json| {
            let kind = json["metadata"]["type"]
                .as_str()
                .ok_or_else(|| invalid("metadata.type"))?;
            if kind.eq_ignore_ascii_case("geometry") {
                return Err(invalid("geometry document"));
            }
            let parsed = self.build_document(&json, directory, &mut images);
            // Only document failures belong to FileLoader's itemError.
            if images.failed() {
                Ok(parsed)
            } else {
                parsed.map(Ok)
            }
        });
        images.finish();
        result?
    }

    /// Parse a document with image URLs relative to resource_path.
    pub fn parse(&self, json: &Value) -> Result<LoadedObject, Error> {
        let mut images = texture::Images::default();
        let result = self.build_document(json, Path::new(""), &mut images);
        images.finish();
        result
    }

    fn build_document(
        &self,
        json: &Value,
        directory: &Path,
        images: &mut texture::Images,
    ) -> Result<LoadedObject, Error> {
        reject(json, &["animations", "skeletons", "shapes"])?;
        let mut geometries = HashMap::new();
        for data in list(json, "geometries")? {
            geometries.insert(
                string(data, "uuid")?.to_owned(),
                Rc::new(geometry::parse(data)?),
            );
        }
        let textures = texture::parse(json, &self.base, directory, images)?;
        let loader = MaterialLoader::new().set_textures(textures.clone());
        let mut materials = HashMap::new();
        for data in list(json, "materials")? {
            if let Entry::Vacant(slot) = materials.entry(string(data, "uuid")?.to_owned()) {
                slot.insert(Rc::new(loader.parse(data)?));
            }
        }
        let data = &json["object"];
        let scene = (string(data, "type")? == "Scene")
            .then(|| nodes::scene(data))
            .transpose()?;
        let mut result = LoadedObject {
            root: Object3D::new_node(),
            scene,
            geometries,
            materials,
            textures,
            objects: HashMap::new(),
            cameras: HashMap::new(),
            mesh_materials: HashMap::new(),
        };
        let mut targets = Vec::new();
        result.root = result.build(data, &mut targets)?;
        for (node, uuid) in targets {
            if let Some(target) = result.objects.get(uuid) {
                nodes::bind_target(&node, target)?;
            }
        }
        Ok(result)
    }
}

impl LoadedObject {
    fn build<'a>(
        &mut self,
        data: &'a Value,
        targets: &mut Vec<(ObjectRef, &'a str)>,
    ) -> Result<ObjectRef, Error> {
        let uuid = string(data, "uuid")?;
        let node = match string(data, "type")? {
            "Scene" if self.objects.is_empty() => self
                .scene
                .as_ref()
                .ok_or_else(|| invalid("scene"))?
                .node
                .clone(),
            "Group" => Group::new(),
            "Object3D" => Object3D::new_node(),
            "Mesh" => self.mesh(data, uuid)?,
            "PerspectiveCamera" | "OrthographicCamera" => {
                let camera = nodes::camera(data)?;
                let node = camera.node().clone();
                self.cameras.insert(uuid.to_owned(), camera);
                node
            }
            kind => {
                let light = nodes::light(kind, data)?;
                if matches!(kind, "DirectionalLight" | "SpotLight") && data.get("target").is_some()
                {
                    targets.push((light.clone(), string(data, "target")?));
                }
                light
            }
        };
        if self.objects.insert(uuid.to_owned(), node.clone()).is_some() {
            return Err(invalid(format!("duplicate object {uuid}")));
        }
        nodes::properties(&mut node.borrow_mut(), data)?;
        for child in list(data, "children")? {
            node.add(&self.build(child, targets)?);
        }
        Ok(node)
    }

    fn mesh(&mut self, data: &Value, uuid: &str) -> Result<ObjectRef, Error> {
        let geometry = self
            .geometries
            .get(string(data, "geometry")?)
            .ok_or_else(|| invalid("geometry reference"))?
            .clone();
        let material = &data["material"];
        let references = material
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(material));
        // The renderer treats an empty vector as a single-material mesh.
        if references.is_empty() {
            return Err(invalid("empty material array"));
        }
        let slots = references
            .iter()
            .map(|id| {
                id.as_str()
                    .and_then(|key| self.materials.get(key))
                    .cloned()
                    .ok_or_else(|| invalid("material reference"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mesh = if material.is_array() {
            Mesh::with_materials(geometry, slots.iter().map(|m| m.material.clone()).collect())
        } else {
            Mesh::new(geometry, slots[0].material.clone())
        };
        self.mesh_materials.insert(uuid.to_owned(), slots);
        Ok(mesh)
    }
}

fn invalid(field: impl std::fmt::Display) -> Error {
    Error::Object {
        reason: format!("invalid or unsupported {field}"),
    }
}

fn reject(data: &Value, fields: &[&str]) -> Result<(), Error> {
    if let Some(key) = fields.iter().find(|&&key| data.get(key).is_some()) {
        return Err(invalid(key));
    }
    Ok(())
}

fn list<'a>(data: &'a Value, key: &str) -> Result<&'a [Value], Error> {
    match data.get(key) {
        None => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        _ => Err(invalid(key)),
    }
}

fn string<'a>(data: &'a Value, key: &str) -> Result<&'a str, Error> {
    data[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid(key))
}

fn number(data: &Value, key: &str, default: f64) -> Result<f64, Error> {
    data.get(key)
        .map_or(Ok(default), |v| v.as_f64().ok_or_else(|| invalid(key)))
}

fn integer(data: &Value, key: &str, default: u32) -> Result<u32, Error> {
    data.get(key).map_or(Ok(default), |v| {
        v.as_u64()
            .and_then(|n| n.try_into().ok())
            .ok_or_else(|| invalid(key))
    })
}

fn boolean(data: &Value, key: &str, default: bool) -> Result<bool, Error> {
    data.get(key)
        .map_or(Ok(default), |v| v.as_bool().ok_or_else(|| invalid(key)))
}

fn array<const N: usize>(data: &Value, key: &str) -> Result<[f64; N], Error> {
    let values: &[Value; N] = list(data, key)?.try_into().map_err(|_| invalid(key))?;
    let mut out = [0.; N];
    for (value, slot) in values.iter().zip(&mut out) {
        *slot = value.as_f64().ok_or_else(|| invalid(key))?;
    }
    Ok(out)
}
