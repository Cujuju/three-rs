//! `parseModels()`: an object for each `Model`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::deformer::Deformers;
use super::geometry::Geometry;
use super::material::Materials;
use super::transform::TransformData;
use super::tree::{error, File, Id, Node, Property, Relations};
use super::{FbxLoader, MAX_NESTING};
use crate::animation::property_binding::sanitize_node_name;
use crate::cameras::PerspectiveCamera;
use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::error::Error;
use crate::lights::{DirectionalLight, PointLight, SpotLight};
use crate::loaders::DEFAULT_MATERIAL_NAME;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::math_utils::{deg_to_rad, js_max};
use crate::math::{Color, ColorSpace};
use crate::objects::{Bone, Group, Line, Mesh, SkinnedMesh};

const DEFAULT_MESH_COLOR: u32 = 0xcccccc;
const CURVE_COLOR: u32 = 0x3300ff;
/// FBX distances to a camera are in thousandths of three's.
const CLIPPING_SCALE: f64 = 1000.0;
/// FBX intensities are percentages.
const INTENSITY_SCALE: f64 = 100.0;

/// What three keeps on the objects it makes: `ID` and
/// `userData.transformData`.
pub(super) struct Tag {
    pub id: Id,
    /// `None` for the copies of a bone that several meshes share.
    pub transform: Option<TransformData>,
}

pub(super) struct Models {
    /// `modelMap`, in the order of the file.
    pub list: Vec<(Id, ObjectRef)>,
    pub by_id: HashMap<Id, ObjectRef>,
    pub cameras: Vec<PerspectiveCamera>,
    /// By [`ObjectRef::as_ptr`].
    tags: HashMap<usize, Tag>,
    /// The `morphTargetDictionary` of each mesh with morph targets.
    pub morph_names: Vec<(ObjectRef, Vec<String>)>,
}

fn key(object: &ObjectRef) -> usize {
    object.as_ptr() as usize
}

impl Models {
    pub fn tag(&self, object: &ObjectRef) -> Option<&Tag> {
        self.tags.get(&key(object))
    }
}

/// A geometry once no mesh changes it any more.
struct Shared {
    geometry: Rc<BufferGeometry>,
    is_skinned: bool,
    morph_names: Vec<String>,
}

struct Builder<'a> {
    file: &'a File,
    loader: &'a FbxLoader,
    geometries: HashMap<Id, Shared>,
    materials: Materials,
    models: Models,
}

/// `parseModels( skeletons, geometryMap, materialMap )`.
pub(super) fn parse(
    file: &File,
    loader: &FbxLoader,
    deformers: &mut Deformers,
    mut geometries: HashMap<Id, Geometry>,
    mut materials: Materials,
) -> Result<Models, Error> {
    prepare_meshes(file, deformers, &mut geometries, &mut materials)?;
    let share = |(id, geometry): (Id, Geometry)| {
        let shared = Shared {
            geometry: Rc::new(geometry.geometry),
            is_skinned: geometry.is_skinned,
            morph_names: geometry.morph_names,
        };
        (id, shared)
    };
    let mut builder = Builder {
        file,
        loader,
        geometries: geometries.into_iter().map(share).collect(),
        materials,
        models: Models {
            list: Vec::new(),
            by_id: HashMap::new(),
            cameras: Vec::new(),
            tags: HashMap::new(),
            morph_names: Vec::new(),
        },
    };
    for (id, node) in file.class("Model") {
        let relations = file.connections.of(id)?;
        let model = match builder.bone(deformers, relations, id, node)? {
            Some(bone) => bone,
            None => {
                let model = builder.model(relations, node)?;
                name(&model, node);
                model
            }
        };
        let transform = Some(TransformData::of_model(node)?);
        let models = &mut builder.models;
        models.tags.insert(key(&model), Tag { id, transform });
        models.list.push((id, model.clone()));
        models.by_id.insert(id, model);
    }
    Ok(builder.models)
}

fn name(object: &ObjectRef, node: &Node) {
    if let Some(name) = &node.attr_name {
        let mut object = object.borrow_mut();
        object.name = sanitize_node_name(name);
        let original = name.as_str().into();
        object.user_data.insert("originalName".into(), original);
    }
}

/// The geometry and materials `createMesh()` finds in a model's connections.
fn mesh_parts(
    relations: &Relations,
    geometries: impl Fn(Id) -> bool,
    materials: &Materials,
) -> Result<(Id, Vec<Id>), Error> {
    let children = || relations.children.iter().map(|child| child.0);
    let geometry = children().rev().find(|&id| geometries(id));
    let geometry = geometry.ok_or_else(|| error("A mesh has no geometry"))?;
    let used = children().filter(|id| materials.contains_key(id)).collect();
    Ok((geometry, used))
}

/// What `createMesh()` changes in the geometries and materials that meshes
/// share. three changes them as it goes; here it has to come first.
fn prepare_meshes(
    file: &File,
    deformers: &Deformers,
    geometries: &mut HashMap<Id, Geometry>,
    materials: &mut Materials,
) -> Result<(), Error> {
    let clusters: HashSet<Id> = {
        let bones = deformers.skeletons.iter().flat_map(|s| &s.raw_bones);
        bones.map(|bone| bone.id).collect()
    };
    for (id, node) in file.class("Model") {
        let relations = file.connections.of(id)?;
        let is_bone = relations.parents.iter().any(|p| clusters.contains(&p.0));
        if is_bone || node.attr_type.as_deref() != Some("Mesh") {
            continue;
        }
        let has_geometry = |id| geometries.contains_key(&id);
        let (geometry, used) = mesh_parts(relations, has_geometry, materials)?;
        let geometry = geometries.get_mut(&geometry).expect("found above");
        if geometry.geometry.has_attribute("color") {
            for id in &used {
                let material = materials.get_mut(id).expect("found above");
                material.vertex_colors = true;
            }
        }
        // A group without a material draws with a default one, at the end.
        let count = used.len().max(1);
        for group in &mut geometry.geometry.groups {
            group.material_index = group.material_index.min(count);
        }
    }
    Ok(())
}

impl Builder<'_> {
    /// `buildSkeleton( relationships, skeletons, id, name )`.
    fn bone(
        &mut self,
        deformers: &mut Deformers,
        relations: &Relations,
        id: Id,
        node: &Node,
    ) -> Result<Option<ObjectRef>, Error> {
        let mut bone: Option<ObjectRef> = None;
        let mut copies = 0;
        for (parent, _) in &relations.parents {
            for skeleton in &mut deformers.skeletons {
                let slots = skeleton.raw_bones.iter().zip(&mut skeleton.bones);
                for (raw, slot) in slots.filter(|(raw, _)| raw.id == *parent) {
                    let next = Bone::new();
                    next.borrow_mut().matrix_world = raw.transform_link;
                    name(&next, node);
                    let transform = None;
                    self.models.tags.insert(key(&next), Tag { id, transform });
                    *slot = Some(next.clone());
                    // A bone several meshes share has a copy for each, all
                    // but the last of them below the next.
                    copies += 1;
                    if copies > MAX_NESTING {
                        return Err(error("A bone has too many skins"));
                    }
                    if let Some(copy) = &bone {
                        next.add(copy);
                    }
                    bone = Some(next);
                }
            }
        }
        Ok(bone)
    }

    fn model(&mut self, relations: &Relations, node: &Node) -> Result<ObjectRef, Error> {
        match node.attr_type.as_deref() {
            Some("Camera") => Ok(self.camera(relations)),
            Some("Light") => self.light(relations),
            Some("Mesh") => self.mesh(relations),
            Some("NurbsCurve") => self.curve(relations),
            Some("LimbNode" | "Root") => Ok(Bone::new()),
            _ => Ok(Group::new()),
        }
    }

    /// The last `NodeAttribute` connected to a model.
    fn attribute(&self, relations: &Relations) -> Option<&Node> {
        let children = relations.children.iter().rev();
        let mut attributes = children.map(|child| self.file.object("NodeAttribute", child.0));
        attributes.find_map(|attribute| attribute)
    }

    /// `createCamera( relationships )`.
    fn camera(&mut self, relations: &Relations) -> ObjectRef {
        let Some(attribute) = self.attribute(relations) else {
            return Object3D::new_node();
        };
        let number = |key: &str| attribute.property(key).map(Property::number);
        if number("CameraProjectionType") == Some(1.0) {
            // An orthographic one, which three has no camera for either.
            return Object3D::new_node();
        }
        let near = number("NearPlane").map_or(1.0, |near| near / CLIPPING_SCALE);
        let far = number("FarPlane").map_or(1000.0, |far| far / CLIPPING_SCALE);
        let aspect = match (number("AspectWidth"), number("AspectHeight")) {
            (Some(width), Some(height)) => width / height,
            _ => self.loader.default_aspect,
        };
        let fov = number("FieldOfView").unwrap_or(45.0);
        let mut camera = PerspectiveCamera::new(fov, aspect, near, far);
        if let Some(focal_length) = number("FocalLength") {
            camera.set_focal_length(focal_length);
        }
        let node = camera.node.clone();
        self.models.cameras.push(camera);
        node
    }

    /// `createLight( relationships )`.
    fn light(&self, relations: &Relations) -> Result<ObjectRef, Error> {
        const DISABLED: Option<f64> = Some(0.0);
        const POINT: f64 = 0.0;
        const DIRECTIONAL: f64 = 1.0;
        const SPOT: f64 = 2.0;
        let Some(attribute) = self.attribute(relations) else {
            return Ok(Object3D::new_node());
        };
        let number = |key: &str| attribute.property(key).map(Property::number);
        let mut color = Color::new(1.0, 1.0, 1.0);
        if let Some(property) = attribute.property("Color") {
            let [r, g, b] = property.vector()?;
            color.set_rgb(r, g, b, ColorSpace::Srgb);
        }
        let mut intensity = number("Intensity").map_or(1.0, |v| v / INTENSITY_SCALE);
        if number("CastLightOnObject") == DISABLED {
            intensity = 0.0;
        }
        let mut distance = number("FarAttenuationEnd").unwrap_or(0.0);
        if number("EnableFarAttenuation") == DISABLED {
            distance = 0.0;
        }
        // Point lights may have no type.
        let kind = number("LightType").unwrap_or(POINT);
        let model = if kind == POINT {
            PointLight::new(color, intensity, distance)
        } else if kind == DIRECTIONAL {
            DirectionalLight::new(color, intensity)
        } else if kind == SPOT {
            SpotLight::new(color, intensity)
        } else {
            PointLight::new(color, intensity, 0.0)
        };
        let mut object = model.borrow_mut();
        let cast_shadow = number("CastShadows") == Some(1.0);
        object.cast_shadow = cast_shadow;
        let light = object.light_mut().expect("every branch makes a light");
        light.cast_shadow = cast_shadow;
        if kind == POINT || kind == SPOT {
            light.decay = 1.0;
        }
        if kind == SPOT {
            light.distance = distance;
            let (outer, inner) = (number("OuterAngle"), number("InnerAngle"));
            let angle = outer.or(inner);
            light.angle = angle.map_or(std::f64::consts::PI / 3.0, deg_to_rad);
            light.penumbra = match (outer, inner) {
                (Some(outer), Some(inner)) => js_max(0.0, 1.0 - inner / outer),
                _ => 0.0,
            };
        }
        drop(object);
        Ok(model)
    }

    /// `createMesh( relationships, geometryMap, materialMap )`.
    fn mesh(&mut self, relations: &Relations) -> Result<ObjectRef, Error> {
        let has_geometry = |id| self.geometries.contains_key(&id);
        let (geometry, used) = mesh_parts(relations, has_geometry, &self.materials)?;
        let Shared {
            geometry,
            is_skinned,
            morph_names,
        } = &self.geometries[&geometry];
        let geometry = geometry.clone();
        let mut materials: Vec<_> = used.iter().map(|id| self.materials[id].clone()).collect();
        if materials.is_empty() {
            let color = Color::from_hex(DEFAULT_MESH_COLOR);
            let mut material = MeshBasicNodeMaterial::phong(color);
            material.name = DEFAULT_MATERIAL_NAME;
            material.vertex_colors = geometry.has_attribute("color");
            materials.push(material);
        }
        let single = (materials.len() == 1).then(|| materials[0].clone());
        if single.is_none() {
            let count = materials.len();
            if geometry.groups.iter().any(|g| g.material_index >= count) {
                let white = Color::new(1.0, 1.0, 1.0);
                materials.push(MeshBasicNodeMaterial::phong(white));
            }
        }
        let model = if *is_skinned {
            let model = SkinnedMesh::new(geometry, single.clone());
            let mut object = model.borrow_mut();
            let mesh = object.skinned_mesh_mut().expect("just made");
            if single.is_none() {
                mesh.mesh.materials = materials;
            }
            mesh.normalize_skin_weights();
            // `this.updateMorphTargets()`.
            mesh.morph_target_influences = Rc::new(RefCell::new(vec![0.0; morph_names.len()]));
            let names = morph_names.iter().cloned();
            mesh.morph_target_dictionary = names.zip(0..).collect();
            drop(object);
            model
        } else if single.is_some() {
            Mesh::new(geometry, single)
        } else {
            Mesh::with_materials(geometry, materials)
        };
        if !morph_names.is_empty() {
            let names = (model.clone(), morph_names.clone());
            self.models.morph_names.push(names);
        }
        Ok(model)
    }

    /// `createCurve( relationships, geometryMap )`.
    fn curve(&self, relations: &Relations) -> Result<ObjectRef, Error> {
        let children = relations.children.iter().rev();
        let mut geometries = children.map(|child| self.geometries.get(&child.0));
        let geometry = geometries.find_map(|geometry| geometry);
        let geometry = geometry.ok_or_else(|| error("A curve has no geometry"))?;
        // FBX has no materials for curves.
        let color = Color::from_hex(CURVE_COLOR);
        let mut material = MeshBasicNodeMaterial::line(color);
        material.name = DEFAULT_MATERIAL_NAME;
        Ok(Line::new(geometry.geometry.clone(), material))
    }
}
