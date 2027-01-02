//! `buildObjects()` and `build()`: the scene from the resources.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::model::{BaseMaterial, MeshData, Model, Object, Part, Shape, TextureGroup, Triangle};
use super::{error, Package, ThreeMfLoader};
use crate::core::{BufferAttribute, BufferGeometry, Index, ObjectRef};
use crate::error::Error;
use crate::loaders::mtl_loader::array_index;
use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::ultra_hdr_loader::js_number;
use crate::loaders::{TextureLoader, DEFAULT_MATERIAL_NAME};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace};
use crate::objects::{clone_tree, Group, Mesh};
use crate::textures::{MinFilter, Texture, TextureFilter, Wrapping};

/// The most objects a file may have copied. Each level of components can double
/// them, so a short file could ask for any number.
pub(super) const MAX_NODES: usize = 1 << 20;
/// The most levels of components: building and cloning them recurse.
pub(super) const MAX_DEPTH: usize = 256;
/// The resource of triangles without one.
const DEFAULT_RESOURCE: &str = "default";

/// `new MeshPhongMaterial( { flatShading: true } )`.
fn phong() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::phong(Color::new(1.0, 1.0, 1.0));
    material.flat_shading = true;
    material
}

pub(super) fn default_material() -> MeshBasicNodeMaterial {
    let mut material = phong();
    material.name = DEFAULT_MATERIAL_NAME;
    material
}

/// `array[ index ]`: NaN where there is none.
pub(super) fn at(array: &[f32], index: f64) -> f64 {
    let is_index = index >= 0.0 && index.fract() == 0.0;
    let value = is_index.then(|| array.get(index as usize)).flatten();
    value.map_or(f64::NAN, |&v| f64::from(v))
}

/// Appends the `size` numbers of element `index`.
fn push(out: &mut Vec<f32>, array: &[f32], index: f64, size: u8) {
    out.extend((0..size).map(|i| at(array, index * f64::from(size) + f64::from(i)) as f32));
}

/// A geometry of the triangles' corners, unindexed.
fn corners(vertices: &[f32], triangles: &[&Triangle]) -> BufferGeometry {
    let mut position = Vec::with_capacity(triangles.len() * 9);
    for vertex in triangles.iter().flat_map(|triangle| triangle.vertices) {
        push(&mut position, vertices, vertex, 3);
    }
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(position, 3));
    geometry
}

/// An object that is built, with how many it is made of and how deep.
struct Built {
    object: ObjectRef,
    nodes: usize,
    depth: usize,
}

fn wrapping(style: Option<&str>) -> Wrapping {
    match style {
        Some("mirror") => Wrapping::MirroredRepeat,
        Some("none" | "clamp") => Wrapping::ClampToEdge,
        _ => Wrapping::Repeat,
    }
}

pub(super) struct Builder<'a> {
    loader: &'a ThreeMfLoader,
    textures: &'a OrderedMap<Vec<u8>>,
    /// `objects`: what is built, from every model of the package.
    objects: HashMap<String, Built>,
    /// The objects whose components are being built.
    pending: HashSet<String>,
    /// How many objects were copied so far.
    copied: usize,
}

impl<'a> Builder<'a> {
    pub fn new(loader: &'a ThreeMfLoader, textures: &'a OrderedMap<Vec<u8>>) -> Self {
        Self {
            loader,
            textures,
            objects: HashMap::new(),
            pending: HashSet::new(),
            copied: 0,
        }
    }

    /// `build( objects, data3mf )`.
    pub fn build(mut self, package: &Package) -> Result<ObjectRef, Error> {
        for (_, model) in package.models.iter() {
            // A component may have built an object of this model already.
            let mut built = HashSet::new();
            for (id, _) in model.objects.iter() {
                self.object(model, id, &mut built)?;
            }
        }
        let root = package.root.as_deref();
        let root = root.and_then(|root| package.models.get(root));
        let root = root.ok_or_else(|| error("the package has no root model"))?;
        let items = root.build.as_ref();
        let items = items.ok_or_else(|| error("the model has no build"))?;
        Ok(self.group(items)?.object)
    }

    /// A group of a copy of each part's object.
    fn group(&mut self, parts: &[Part]) -> Result<Built, Error> {
        let group = Group::new();
        let (mut nodes, mut depth) = (1, 0);
        for part in parts {
            let object = self.objects.get(&part.object);
            let object =
                object.ok_or_else(|| error(format!("there is no object {}", part.object)))?;
            nodes += object.nodes;
            self.copied += object.nodes;
            depth = depth.max(object.depth + 1);
            if self.copied > MAX_NODES || depth > MAX_DEPTH {
                return Err(error(format!("object {} has too many parts", part.object)));
            }
            let object = clone_tree(&object.object);
            if let Some(transform) = &part.transform {
                object.apply_matrix4(transform);
            }
            group.add(&object);
        }
        Ok(Built {
            object: group,
            nodes,
            depth,
        })
    }

    /// `buildObject( objectId, objects, modelData, textureData )`.
    fn object(
        &mut self,
        model: &Model,
        id: &str,
        built: &mut HashSet<String>,
    ) -> Result<(), Error> {
        if built.contains(id) {
            return Ok(());
        }
        let object = model.objects.get(id);
        let object = object.ok_or_else(|| error(format!("there is no object {id}")))?;
        if !self.pending.insert(id.to_string()) {
            return Err(error(format!("object {id} is made of itself")));
        }
        if self.pending.len() > MAX_DEPTH {
            return Err(error(format!("object {id} has too many parts")));
        }
        let done = match &object.shape {
            Shape::Mesh(mesh) => {
                self.apply_extensions(model, mesh);
                self.mesh(model, object, mesh)?
            }
            Shape::Components(parts) => {
                for part in parts {
                    if !self.objects.contains_key(&part.object) {
                        self.object(model, &part.object, built)?;
                    }
                }
                self.group(parts)?
            }
        };
        self.pending.remove(id);
        if let Some(name) = &object.name {
            done.object.borrow_mut().name = name.clone();
        }
        built.insert(id.to_string());
        self.objects.insert(id.to_string(), done);
        Ok(())
    }

    /// `applyExtensions( extensions, meshData, modelXml )`.
    fn apply_extensions(&self, model: &Model, mesh: &MeshData) {
        for extension in &self.loader.available_extensions {
            if let Some(prefix) = model.prefix_of(extension.namespace()) {
                extension.apply(&model.xml, prefix, &mut mesh.mesh.borrow_mut());
            }
        }
    }

    /// `buildGroup()`: a mesh for each resource the triangles use, and one for
    /// the lattice.
    fn mesh(&self, model: &Model, object: &Object, data: &MeshData) -> Result<Built, Error> {
        let mesh = data.mesh.borrow();
        let mut resources: OrderedMap<Vec<&Triangle>> = OrderedMap::default();
        for triangle in &data.triangles {
            let group = triangle.group.as_ref().or(object.group.as_ref());
            let group = group.map_or(DEFAULT_RESOURCE, String::as_str);
            resources.or_default(group).push(triangle);
        }
        let mut meshes = Vec::new();
        for (id, triangles) in resources.iter() {
            if let Some(group) = model.texture_groups.get(id) {
                meshes.push(self.textured(model, group, &mesh.vertices, triangles)?);
            } else if let Some(bases) = model.base_materials.get(id) {
                base_materials(model, object, bases, &mesh.vertices, triangles, &mut meshes)?;
            } else if let Some(colors) = model.color_groups.get(id) {
                meshes.push(colored(object, colors, &mesh.vertices, triangles));
            } else if id == DEFAULT_RESOURCE {
                let mut geometry = BufferGeometry::new();
                geometry.set_index_attribute(Index::U32(mesh.triangles.clone()));
                let position = BufferAttribute::new(mesh.vertices.clone(), 3);
                geometry.set_attribute("position", position);
                meshes.push(Mesh::new(Rc::new(geometry), default_material()));
            }
            // Any other resource is not drawn, which three logs.
        }
        if let Some(lattice) = &data.lattice {
            meshes.push(lattice.build(&mesh.vertices)?);
        }
        let group = Group::new();
        let nodes = meshes.len() + 1;
        for mesh in meshes {
            if let Some(name) = &object.name {
                mesh.borrow_mut().name = name.clone();
            }
            group.add(&mesh);
        }
        Ok(Built {
            object: group,
            nodes,
            depth: 1,
        })
    }

    /// `buildTexturedMesh()`.
    fn textured(
        &self,
        model: &Model,
        group: &TextureGroup,
        vertices: &[f32],
        triangles: &[&Triangle],
    ) -> Result<ObjectRef, Error> {
        let mut geometry = corners(vertices, triangles);
        let mut uvs = Vec::new();
        for property in triangles.iter().flat_map(|triangle| triangle.properties) {
            push(&mut uvs, &group.uvs, property.unwrap_or(f64::NAN), 2);
        }
        geometry.set_attribute("uv", BufferAttribute::new(uvs, 2));
        let mut material = phong();
        let mut build = group.build.borrow_mut();
        material.map = match &*build {
            Some(texture) => texture.clone(),
            None => build.insert(self.texture(model, group)?).clone(),
        };
        Ok(Mesh::new(Rc::new(geometry), material))
    }

    /// `buildTexture()`.
    fn texture(&self, model: &Model, group: &TextureGroup) -> Result<Option<Texture>, Error> {
        let Some(data) = model.textures.get(&group.texture) else {
            return Ok(None);
        };
        let image = self.textures.get(&data.path);
        let image = image.ok_or_else(|| error(format!("there is no texture {}", data.path)))?;
        let content_type = Some(data.content_type.as_str());
        let texture = TextureLoader::new().from_bytes(image, content_type)?;
        texture.set_color_space(ColorSpace::Srgb);
        let [u, v] = &data.tile_style;
        texture.set_wrapping(wrapping(u.as_deref()), wrapping(v.as_deref()));
        let (mag, min) = match data.filter.as_deref() {
            Some("linear") => (TextureFilter::Linear, MinFilter::Linear),
            Some("nearest") => (TextureFilter::Nearest, MinFilter::Nearest),
            _ => (TextureFilter::Linear, MinFilter::LinearMipmapLinear),
        };
        texture.set_mag_filter(mag);
        texture.set_min_filter(min);
        if min != MinFilter::LinearMipmapLinear {
            texture.set_generate_mipmaps(false);
        }
        Ok(Some(texture))
    }
}

/// `buildBasematerialsMeshes()`: a mesh for each material used.
fn base_materials(
    model: &Model,
    object: &Object,
    bases: &[BaseMaterial],
    vertices: &[f32],
    triangles: &[&Triangle],
    meshes: &mut Vec<ObjectRef>,
) -> Result<(), Error> {
    let mut used: OrderedMap<Vec<&Triangle>> = OrderedMap::default();
    for triangle in triangles {
        let index = triangle.properties[0].map(|index| index.to_string());
        let index = index.or_else(|| object.property.clone());
        let index = index.unwrap_or_else(|| "undefined".to_string());
        used.or_default(&index).push(triangle);
    }
    for (index, triangles) in used.iter() {
        let position = array_index(index).map(|index| index as usize);
        let base = position.and_then(|i| Some((i, bases.get(i)?)));
        let (position, base) =
            base.ok_or_else(|| error(format!("there is no material {index}")))?;
        let mut build = base.build.borrow_mut();
        let material = match &*build {
            Some(material) => material.clone(),
            None => build.insert(base_material(model, position, base)?).clone(),
        };
        let geometry = Rc::new(corners(vertices, triangles));
        meshes.push(Mesh::new(geometry, material));
    }
    Ok(())
}

/// `buildBasematerial()`.
fn base_material(
    model: &Model,
    index: usize,
    base: &BaseMaterial,
) -> Result<MeshBasicNodeMaterial, Error> {
    let (color, opacity) = base.color()?;
    let properties = base.display_properties.as_deref();
    let metallic = properties.and_then(|id| model.metallic.get(id));
    let mut material = match metallic {
        Some(metallic) => {
            let metallic = metallic.get(index);
            let metallic = metallic.ok_or_else(|| error("a material has no <pbmetallic>"))?;
            let mut material =
                MeshBasicNodeMaterial::standard(color, metallic.roughness, metallic.metalness);
            material.flat_shading = true;
            material
        }
        None => phong(),
    };
    material.color = color;
    // As in three, the material is not made transparent.
    material.opacity = opacity;
    Ok(material)
}

/// `buildVertexColorMesh()`.
fn colored(
    object: &Object,
    colors: &[f32],
    vertices: &[f32],
    triangles: &[&Triangle],
) -> ObjectRef {
    let default = object.property.as_deref().map_or(f64::NAN, js_number);
    let mut geometry = corners(vertices, triangles);
    let mut out = Vec::with_capacity(triangles.len() * 9);
    for triangle in triangles {
        let [first, second, third] = triangle.properties;
        let first = first.unwrap_or(default);
        for property in [first, second.unwrap_or(first), third.unwrap_or(first)] {
            push(&mut out, colors, property, 3);
        }
    }
    geometry.set_attribute("color", BufferAttribute::new(out, 3));
    let mut material = phong();
    material.vertex_colors = true;
    Mesh::new(Rc::new(geometry), material)
}
