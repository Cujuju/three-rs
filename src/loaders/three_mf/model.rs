//! `parseModelNode()`: a `.model` part as its resources and build items.

use std::cell::RefCell;
use std::rc::Rc;

use super::error;
use super::lattice::Lattice;
use crate::error::Error;
use crate::loaders::js_object::JsObject;
use crate::loaders::js_text::{parse_float, parse_int};
use crate::loaders::xml::XmlElement;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace, Matrix4};
use crate::textures::Texture;
use crate::utils::sort_utils::to_uint32;

/// The characters of `#RRGGBB`.
const RGB_STYLE_LENGTH: usize = 7;

/// `element.querySelectorAll( name )`.
pub(super) fn select<'a>(
    element: &'a XmlElement,
    name: &'a str,
) -> impl Iterator<Item = &'a Rc<XmlElement>> {
    let descendants = element.descendants().into_iter();
    descendants.filter(move |child| child.local_name() == name)
}

/// `element.getAttribute( name )` in a property name: `null` for none.
fn id_of(element: &XmlElement, name: &str) -> String {
    element.attribute(name).unwrap_or("null").to_string()
}

/// `parseFloat( element.getAttribute( name ) )`.
pub(super) fn float(element: &XmlElement, name: &str) -> f64 {
    element.attribute(name).map_or(f64::NAN, parse_float)
}

/// `parseInt( element.getAttribute( name ), 10 )`.
pub(super) fn integer(element: &XmlElement, name: &str) -> f64 {
    element.attribute(name).map_or(f64::NAN, parse_int)
}

/// The value of an attribute that three takes for missing when it is empty.
fn text(element: &XmlElement, name: &str) -> Option<String> {
    let value = element.attribute(name).filter(|value| !value.is_empty());
    value.map(str::to_string)
}

/// `color.setStyle( style.substring( 0, 7 ), SRGBColorSpace )`.
fn set_style(color: &mut Color, style: &str) {
    let end = style.char_indices().nth(RGB_STYLE_LENGTH);
    let style = &style[..end.map_or(style.len(), |(at, _)| at)];
    color.set_style(style, ColorSpace::Srgb);
}

/// `parseTransform( transform )`.
fn transform(element: &XmlElement) -> Option<Matrix4> {
    let text = text(element, "transform")?;
    let t: Vec<f64> = text.split(' ').map(parse_float).collect();
    let t = |i: usize| t.get(i).copied().unwrap_or(f64::NAN);
    let mut matrix = Matrix4::identity();
    matrix.elements = [
        [t(0), t(1), t(2), 0.0],
        [t(3), t(4), t(5), 0.0],
        [t(6), t(7), t(8), 0.0],
        [t(9), t(10), t(11), 1.0],
    ]
    .concat()
    .try_into()
    .expect("four columns of four");
    Some(matrix)
}

/// A `<base>` of `<basematerials>`.
pub(super) struct BaseMaterial {
    pub name: String,
    pub display_color: Option<String>,
    pub display_properties: Option<String>,
    pub build: RefCell<Option<MeshBasicNodeMaterial>>,
}

impl BaseMaterial {
    fn parse(element: &XmlElement) -> Self {
        let attribute = |name| element.attribute(name).map(str::to_string);
        Self {
            name: attribute("name").unwrap_or_default(),
            display_color: attribute("displaycolor"),
            display_properties: attribute("displaypropertiesid"),
            build: RefCell::default(),
        }
    }

    /// Its `displaycolor`'s color and opacity.
    pub fn color(&self) -> Result<(Color, f64), Error> {
        let style = self.display_color.as_deref();
        let style = style.ok_or_else(|| error("a material has no displaycolor"))?;
        let mut color = Color::new(1.0, 1.0, 1.0);
        set_style(&mut color, style);
        // Anything but "#RRGGBBAA" has no alpha.
        let alpha: Vec<char> = style.chars().skip(RGB_STYLE_LENGTH).collect();
        let opacity = match alpha[..] {
            [high, low] => match (high.to_digit(16), low.to_digit(16)) {
                (Some(high), Some(low)) => f64::from(high * 16 + low) / 255.0,
                // `parseInt()` reads as far as it can.
                (Some(high), None) => f64::from(high) / 255.0,
                _ => f64::NAN,
            },
            _ => 1.0,
        };
        Ok((color, opacity))
    }
}

/// A `<pbmetallic>`.
pub(super) struct Metallic {
    pub metalness: f64,
    pub roughness: f64,
}

/// A `<texture2d>`.
pub(super) struct Texture2d {
    pub path: String,
    pub content_type: String,
    pub tile_style: [Option<String>; 2],
    pub filter: Option<String>,
}

/// A `<texture2dgroup>`.
pub(super) struct TextureGroup {
    pub texture: String,
    pub uvs: Vec<f32>,
    pub build: RefCell<Option<Option<Texture>>>,
}

/// A `<triangle>`. Numbers three could not read are NaN.
pub(super) struct Triangle {
    /// `v1`, `v2`, `v3`.
    pub vertices: [f64; 3],
    /// `p1`, `p2`, `p3`.
    pub properties: [Option<f64>; 3],
    /// `pid`.
    pub group: Option<String>,
}

/// The geometry of an object, as a [`ThreeMfExtension`](super::ThreeMfExtension)
/// may change it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThreeMfMesh {
    /// `meshData.vertices`: x, y and z of each vertex.
    pub vertices: Vec<f32>,
    /// `meshData.triangles`: three vertices each.
    pub triangles: Vec<u32>,
}

/// `meshData`.
pub(super) struct MeshData {
    pub mesh: RefCell<ThreeMfMesh>,
    pub triangles: Vec<Triangle>,
    pub lattice: Option<Lattice>,
}

impl MeshData {
    fn parse(element: &XmlElement) -> Self {
        let mut mesh = ThreeMfMesh::default();
        for list in select(element, "vertices") {
            for vertex in select(list, "vertex") {
                let position = ["x", "y", "z"].map(|axis| float(vertex, axis) as f32);
                mesh.vertices.extend(position);
            }
        }
        let mut triangles = Vec::new();
        for triangle in select(element, "triangles").flat_map(|list| select(list, "triangle")) {
            let vertices = ["v1", "v2", "v3"].map(|name| integer(triangle, name));
            mesh.triangles.extend(vertices.map(to_uint32));
            triangles.push(Triangle {
                vertices,
                properties: ["p1", "p2", "p3"]
                    .map(|name| text(triangle, name).map(|text| parse_int(&text))),
                group: text(triangle, "pid"),
            });
        }
        Self {
            mesh: RefCell::new(mesh),
            triangles,
            lattice: Lattice::find(element),
        }
    }
}

/// A `<component>` or an `<item>`.
pub(super) struct Part {
    pub object: String,
    pub transform: Option<Matrix4>,
}

fn parts(element: &XmlElement, name: &str) -> Vec<Part> {
    let part = |element: &Rc<XmlElement>| Part {
        object: id_of(element, "objectid"),
        transform: transform(element),
    };
    select(element, name).map(part).collect()
}

pub(super) enum Shape {
    Mesh(Box<MeshData>),
    Components(Vec<Part>),
}

/// An `<object>`.
pub(super) struct Object {
    pub id: String,
    pub name: Option<String>,
    /// `pid`: the resource its triangles use by default.
    pub group: Option<String>,
    /// `pindex`: which of it.
    pub property: Option<String>,
    pub shape: Shape,
}

impl Object {
    fn parse(element: &XmlElement) -> Result<Self, Error> {
        let id = text(element, "id").unwrap_or_else(|| "undefined".to_string());
        let mesh = select(element, "mesh").next();
        let components = select(element, "components").next();
        let shape = match (mesh, components) {
            (Some(mesh), _) => Shape::Mesh(Box::new(MeshData::parse(mesh))),
            (None, Some(list)) => Shape::Components(parts(list, "component")),
            (None, None) => {
                return Err(error(format!(
                    "object {id} has neither mesh nor components"
                )))
            }
        };
        Ok(Self {
            id,
            name: text(element, "name"),
            group: text(element, "pid"),
            property: text(element, "pindex"),
            shape,
        })
    }
}

/// A `<model>`.
pub(super) struct Model {
    pub xml: Rc<XmlElement>,
    pub base_materials: JsObject<Vec<BaseMaterial>>,
    pub textures: JsObject<Texture2d>,
    pub color_groups: JsObject<Vec<f32>>,
    pub metallic: JsObject<Vec<Metallic>>,
    pub texture_groups: JsObject<TextureGroup>,
    pub objects: JsObject<Object>,
    /// `None` without a `<build>`.
    pub build: Option<Vec<Part>>,
}

fn color_group(element: &XmlElement) -> Result<Vec<f32>, Error> {
    let mut colors = Vec::new();
    // One for all: a style that cannot be read leaves the last color.
    let mut color = Color::new(1.0, 1.0, 1.0);
    for node in select(element, "color") {
        let style = node.attribute("color");
        set_style(
            &mut color,
            style.ok_or_else(|| error("a <color> has no color"))?,
        );
        colors.extend([color.r as f32, color.g as f32, color.b as f32]);
    }
    Ok(colors)
}

impl Model {
    pub fn parse(xml: Rc<XmlElement>) -> Result<Self, Error> {
        if xml.name != "model" {
            return Err(error("no 3MF document found"));
        }
        let resources = select(&xml, "resources").next().cloned();
        let resources = resources.ok_or_else(|| error("the model has no resources"))?;
        let build = select(&xml, "build").next();
        let build = build.map(|build| parts(build, "item"));
        let mut model = Self {
            base_materials: JsObject::default(),
            textures: JsObject::default(),
            color_groups: JsObject::default(),
            metallic: JsObject::default(),
            texture_groups: JsObject::default(),
            objects: JsObject::default(),
            build,
            xml,
        };
        for node in resources.descendants() {
            let id = id_of(node, "id");
            match node.local_name() {
                "basematerials" => {
                    let bases = select(node, "base").map(|base| BaseMaterial::parse(base));
                    model.base_materials.set(id, bases.collect());
                }
                "texture2d" => {
                    let attribute = |name| node.attribute(name).map(str::to_string);
                    let texture = Texture2d {
                        path: id_of(node, "path"),
                        content_type: attribute("contenttype").unwrap_or_default(),
                        tile_style: [attribute("tilestyleu"), attribute("tilestylev")],
                        filter: attribute("filter"),
                    };
                    model.textures.set(id, texture);
                }
                "colorgroup" => model.color_groups.set(id, color_group(node)?),
                "implicitfunction" => {
                    eprintln!("THREE.ThreeMFLoader: Implicit functions are not evaluated.");
                }
                "pbmetallicdisplayproperties" => {
                    let metallic = select(node, "pbmetallic").map(|node| Metallic {
                        metalness: float(node, "metallicness"),
                        roughness: float(node, "roughness"),
                    });
                    model.metallic.set(id, metallic.collect());
                }
                "texture2dgroup" => {
                    let coordinates = select(node, "tex2coord");
                    let uvs =
                        coordinates.flat_map(|c| ["u", "v"].map(|axis| float(c, axis) as f32));
                    let group = TextureGroup {
                        texture: id_of(node, "texid"),
                        uvs: uvs.collect(),
                        build: RefCell::default(),
                    };
                    model.texture_groups.set(id, group);
                }
                "object" => {
                    let object = Object::parse(node)?;
                    model.objects.set(object.id.clone(), object);
                }
                _ => {}
            }
        }
        Ok(model)
    }

    /// `modelData.extensions`: the prefixes the `<model>` gives namespaces.
    pub fn prefix_of(&self, namespace: &str) -> Option<&str> {
        let declarations = self.xml.attributes.iter().rev();
        let mut prefixes = declarations.filter(|a| a.value == namespace);
        prefixes.find_map(|a| a.name.strip_prefix("xmlns:"))
    }
}
