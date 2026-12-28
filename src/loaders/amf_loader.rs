//! Port of `three.js/examples/jsm/loaders/AMFLoader.js` — Additive
//! Manufacturing Files, zipped or not.
//!
//! `load()` is synchronous.

use super::loader::{LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Color;
use crate::objects::{Group, Mesh};

use super::js_object::JsObject;
use super::ultra_hdr_loader::js_number;
use super::xml::{self, XmlElement};
use super::zip::unzip;

const LOADER: &str = "AMFLoader";
/// `Loader.DEFAULT_MATERIAL_NAME`.
const DEFAULT_MATERIAL_NAME: &str = "__DEFAULT";
const DEFAULT_COLOR: u32 = 0xaaaaff;
const ZIP_MAGIC: &[u8] = b"PK";

/// three.js' `AMFLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AmfLoader;

fn error(reason: impl Into<String>) -> Error {
    Error::model(LOADER, reason)
}

/// `element.attributes[ name ]`, which the format requires.
fn required<'a>(element: &'a XmlElement, name: &str) -> Result<&'a str, Error> {
    let value = element.attribute(name);
    value.ok_or_else(|| error(format!("<{}> has no {name}", element.name)))
}

/// `element.getElementsByTagName( name )[ 0 ].textContent`, as a number.
fn number(element: &XmlElement, name: &str) -> Result<f64, Error> {
    let descendants = element.descendants();
    let found = descendants.iter().find(|child| child.name == name);
    let found = found.ok_or_else(|| error(format!("<{}> has no <{name}>", element.name)))?;
    Ok(js_number(&found.text_content()))
}

/// The text of a `<metadata type="…">`.
fn metadata<'a>(element: &'a XmlElement, kind: &str) -> Option<&'a XmlElement> {
    let is_it = element.name == "metadata" && element.attribute("type") == Some(kind);
    is_it.then_some(element)
}

/// `loadDocument( data )`.
fn document(data: &[u8]) -> Result<Rc<XmlElement>, Error> {
    let parse = |text: &[u8]| {
        let text = String::from_utf8_lossy(text);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        xml::parse(text).map_err(error)
    };
    let root = if data.starts_with(ZIP_MAGIC) {
        let zip = unzip(data, LOADER)?;
        let is_amf = |name: &str| name.to_lowercase().ends_with(".amf");
        let file = zip.iter().find(|(name, _)| is_amf(name));
        let file = file.or_else(|| zip.iter().last());
        parse(file.ok_or_else(|| error("the archive is empty"))?.1)?
    } else {
        parse(data)?
    };
    if root.name.to_lowercase() != "amf" {
        return Err(error("no AMF document found"));
    }
    Ok(root)
}

/// `loadDocumentScale( node )`: the unit in millimeters.
fn document_scale(root: &XmlElement) -> f64 {
    match root.attribute("unit").map(str::to_lowercase).as_deref() {
        Some("inch") => 25.4,
        Some("feet") => 304.8,
        Some("meter") => 1000.0,
        Some("micron") => 0.001,
        _ => 1.0,
    }
}

/// `loadColor( node )`. A color with an alpha is transparent, even at 1: three
/// compares its text to a number.
#[derive(Clone, Copy)]
struct AmfColor {
    rgb: [f64; 3],
    alpha: Option<f64>,
}

impl AmfColor {
    fn of(element: &XmlElement) -> Self {
        let mut color = Self {
            rgb: [1.0; 3],
            alpha: None,
        };
        for channel in element.elements() {
            let value = js_number(&channel.text_content());
            match &*channel.name {
                "r" => color.rgb[0] = value,
                "g" => color.rgb[1] = value,
                "b" => color.rgb[2] = value,
                "a" => color.alpha = Some(value),
                _ => {}
            }
        }
        color
    }

    fn apply(self, material: &mut MeshBasicNodeMaterial) {
        let [r, g, b] = self.rgb;
        material.color = Color::new(r, g, b);
        if let Some(alpha) = self.alpha {
            material.transparent = true;
            material.opacity = alpha;
        }
    }
}

fn phong(color: Color, name: &str) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::phong(color);
    material.flat_shading = true;
    material.name = name.to_string().into();
    material
}

/// `loadMaterials( node )`.
fn material(element: &XmlElement) -> MeshBasicNodeMaterial {
    let mut material = phong(Color::new(1.0, 1.0, 1.0), "AMF Material");
    for child in element.elements() {
        if let Some(name) = metadata(child, "name") {
            material.name = name.text_content().into();
        } else if child.name == "color" {
            material.transparent = false;
            material.opacity = 1.0;
            AmfColor::of(child).apply(&mut material);
        }
    }
    material
}

struct Volume {
    triangles: Vec<u32>,
    material: Option<String>,
}

#[derive(Default)]
struct AmfMesh {
    vertices: Vec<f32>,
    normals: Vec<f32>,
    volumes: Vec<Volume>,
    color: Option<AmfColor>,
}

/// `loadMeshVolume( node )`.
fn volume(element: &XmlElement) -> Result<Volume, Error> {
    let mut triangles = Vec::new();
    for triangle in element.elements().filter(|child| child.name == "triangle") {
        for corner in ["v1", "v2", "v3"] {
            // As storing it in a `Uint32Array` converts it.
            triangles.push(crate::utils::sort_utils::to_uint32(number(
                triangle, corner,
            )?));
        }
    }
    Ok(Volume {
        triangles,
        material: element.attribute("materialid").map(str::to_string),
    })
}

impl AmfMesh {
    fn of(element: &XmlElement, color: Option<AmfColor>) -> Result<Self, Error> {
        let mut mesh = Self {
            color,
            ..Self::default()
        };
        for child in element.elements() {
            match &*child.name {
                "vertices" => mesh.add_vertices(child)?,
                "volume" => mesh.volumes.push(volume(child)?),
                _ => {}
            }
        }
        Ok(mesh)
    }

    /// `loadMeshVertices( node )`.
    fn add_vertices(&mut self, element: &XmlElement) -> Result<(), Error> {
        let vertices = element.elements().filter(|child| child.name == "vertex");
        for child in vertices.flat_map(|vertex| vertex.elements()) {
            let (out, axes) = match &*child.name {
                "coordinates" => (&mut self.vertices, ["x", "y", "z"]),
                "normal" => (&mut self.normals, ["nx", "ny", "nz"]),
                _ => continue,
            };
            for axis in axes {
                out.push(number(child, axis)? as f32);
            }
        }
        Ok(())
    }

    /// Adds a mesh to `group` for each volume.
    fn build(&self, group: &ObjectRef, scale: f64, materials: &JsObject<MeshBasicNodeMaterial>) {
        let mut default = phong(Color::from_hex(DEFAULT_COLOR), DEFAULT_MATERIAL_NAME);
        if let Some(color) = self.color {
            color.apply(&mut default);
        }
        for volume in &self.volumes {
            let mut geometry = BufferGeometry::new();
            geometry.set_index(&volume.triangles);
            let position = BufferAttribute::new(self.vertices.clone(), 3);
            geometry.set_attribute("position", position);
            if !self.normals.is_empty() {
                let normal = BufferAttribute::new(self.normals.clone(), 3);
                geometry.set_attribute("normal", normal);
            }
            geometry.scale(scale, scale, scale);
            let material = volume.material.as_deref().and_then(|id| materials.get(id));
            let material = material.unwrap_or(&default).clone();
            group.add(&Mesh::new(Rc::new(geometry), material));
        }
    }
}

/// `loadObject( node )`.
fn object(element: &XmlElement) -> Result<(String, Vec<AmfMesh>), Error> {
    let mut name = "amfobject".to_string();
    let mut meshes = Vec::new();
    let mut color = None;
    for child in element.elements() {
        if let Some(text) = metadata(child, "name") {
            name = text.text_content();
        } else if child.name == "color" {
            color = Some(AmfColor::of(child));
        } else if child.name == "mesh" {
            meshes.push(AmfMesh::of(child, color)?);
        }
    }
    Ok((name, meshes))
}

impl ConfigureLoader for AmfLoader {
    type Output = ObjectRef;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<ObjectRef, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }
}

impl AmfLoader {
    /// `new AMFLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( data )`: a group with a group for each object of the
    /// file. The author is in its `user_data`.
    pub fn parse(&self, data: &[u8]) -> Result<ObjectRef, Error> {
        let root = document(data)?;
        let scale = document_scale(&root);
        let mut name = String::new();
        let mut author = String::new();
        let mut materials = JsObject::default();
        let mut objects = JsObject::default();
        for child in root.elements() {
            if let Some(text) = metadata(child, "name") {
                name = text.text_content();
            } else if let Some(text) = metadata(child, "author") {
                author = text.text_content();
            } else if child.name == "material" {
                materials.set(required(child, "id")?, material(child));
            } else if child.name == "object" {
                objects.set(required(child, "id")?, object(child)?);
            }
        }

        let scene = Group::new();
        {
            let mut scene = scene.borrow_mut();
            scene.name = name;
            scene.user_data.insert("author".into(), author.into());
            scene.user_data.insert("loader".into(), "AMF".into());
        }
        for (_, (name, meshes)) in objects.iter() {
            let group = Group::new();
            group.borrow_mut().name = name.clone();
            for mesh in meshes {
                mesh.build(&group, scale, &materials);
            }
            scene.add(&group);
        }
        Ok(scene)
    }
}
