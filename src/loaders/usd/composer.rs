//! `USDComposer`: the scene out of a layer and those it refers to.

use std::collections::{HashMap, HashSet};

use super::material::Loaded;
use super::skeleton::{Joints, Skinned};
use super::stage::{name_of, root_of, Attributes, Stage};
use super::value::{Fields, Spec, Specs, Value};
use super::{directory, error, transform, Asset, Usd, UsdLoader, DEPTH_ERROR, MAX_NESTING};
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::error::Error;
use crate::loaders::loader_utils;
use crate::loaders::ordered_map::OrderedMap;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Color;
use crate::objects::{Group, Mesh, SkinnedMesh};

const DEFAULT_FPS: f64 = 24.0;

pub(super) struct Composer<'a> {
    pub loader: &'a UsdLoader,
    pub assets: &'a OrderedMap<Asset>,
    /// Layers on this reference path. Siblings may reuse a layer.
    ancestors: Vec<&'a Specs>,
    pub stage: Stage<'a>,
    /// What the layer's own paths are relative to.
    pub base_path: String,
    /// `textureCache`; `None` for a layer, which is no texture.
    pub textures: HashMap<String, Option<Loaded>>,
    /// How deep the prim is that refers to this layer.
    depth: usize,
    pub fps: f64,
    pub skinned: Vec<Skinned>,
    pub skeletons: OrderedMap<Joints>,
    pub cameras: Vec<PerspectiveCamera>,
    pub orthographic_cameras: Vec<(ObjectRef, OrthographicCamera)>,
}

/// `/@([^@]+)@(?:<([^>]+)>)?/g`: a file, and a prim in it.
fn references(text: &str) -> Vec<(&str, Option<&str>)> {
    let mut references = Vec::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('@') {
        let Some((file, after_file)) = after.split_once('@') else {
            break;
        };
        if file.is_empty() {
            rest = after;
            continue;
        }
        let prim = after_file.strip_prefix('<');
        let prim = prim.and_then(|prim| prim.split_once('>'));
        let prim = prim.filter(|(prim, _)| !prim.is_empty());
        references.push((file, prim.map(|(prim, _)| prim)));
        rest = prim.map_or(after_file, |(_, rest)| rest);
    }
    references
}

/// `_getReferences( spec )`.
fn references_of(spec: &Spec) -> Vec<(&str, Option<&str>)> {
    let first = spec.strings("references").first().copied();
    let mut found = first.map_or(Vec::new(), references);
    if found.is_empty() {
        let payload = spec.fields.get("payload").and_then(Value::text);
        found.extend(payload.and_then(|payload| references(payload).first().copied()));
    }
    found
}

/// `_findSingleMesh( group )`, which takes it out.
fn take_single_mesh(group: &ObjectRef) -> Option<ObjectRef> {
    let is_mesh = |object: &ObjectRef| object.borrow().is_mesh();
    let children = group.children();
    if let Some(mesh) = children.iter().find(|child| is_mesh(child)) {
        group.remove(mesh);
        return Some(mesh.clone());
    }
    let [child] = children.as_slice() else {
        return None;
    };
    let grandchildren = child.children();
    let [grandchild] = grandchildren.as_slice() else {
        return None;
    };
    let is_still = {
        let child = child.borrow();
        let (position, turn, scale) = (child.position, child.rotation, child.scale);
        [position.x, position.y, position.z, turn.x, turn.y, turn.z] == [0.0; 6]
            && [scale.x, scale.y, scale.z] == [1.0; 3]
    };
    if !is_mesh(grandchild) || !is_still {
        return None;
    }
    child.remove(grandchild);
    Some(grandchild.clone())
}

/// Whether a mesh has no normals, and is drawn with those of its triangles.
fn is_flat(geometry: &BufferGeometry) -> bool {
    geometry.get_attribute("normal").is_none()
}

/// `_applyDisplayPrimvars()`'s color, of a material without one of its own.
fn apply_display_color(material: &mut MeshBasicNodeMaterial, attributes: &Attributes) {
    let color = attributes.get("primvars:displayColor");
    let color = color.and_then(Value::numbers);
    let Some(&[r, g, b]) = color.as_deref().and_then(|color| color.first_chunk()) else {
        return;
    };
    let own = &material.color;
    if [own.r, own.g, own.b] == [1.0; 3] && material.map.is_none() {
        material.color = Color::new(r, g, b);
    }
}

/// Its opacity, if it is one for the whole prim.
fn apply_display_opacity(material: &mut MeshBasicNodeMaterial, attributes: &Attributes) {
    let opacity = attributes.get("primvars:displayOpacity");
    let opacity = opacity.and_then(Value::numbers);
    let Some(&[opacity]) = opacity.as_deref() else {
        return;
    };
    if opacity < 1.0 && material.opacity == 1.0 && !material.transparent {
        material.opacity = opacity;
        material.transparent = true;
    }
}

impl<'a> Composer<'a> {
    pub fn new(
        loader: &'a UsdLoader,
        layer: &'a Specs,
        assets: &'a OrderedMap<Asset>,
        base_path: &str,
    ) -> Self {
        Self::nested(loader, layer, assets, base_path, OrderedMap::default(), 0)
    }

    fn nested(
        loader: &'a UsdLoader,
        layer: &'a Specs,
        assets: &'a OrderedMap<Asset>,
        base_path: &str,
        selections: OrderedMap<String>,
        depth: usize,
    ) -> Self {
        let stage = Stage::new(layer, selections);
        let rate = |field| {
            let rate = stage.header(field).map(Value::number);
            rate.filter(|rate| *rate != 0.0 && !rate.is_nan())
        };
        let fps = rate("timeCodesPerSecond").or_else(|| rate("framesPerSecond"));
        Self {
            loader,
            assets,
            ancestors: Vec::new(),
            base_path: base_path.to_string(),
            textures: HashMap::new(),
            depth,
            fps: fps.unwrap_or(DEFAULT_FPS),
            skinned: Vec::new(),
            skeletons: OrderedMap::default(),
            cameras: Vec::new(),
            orthographic_cameras: Vec::new(),
            stage,
        }
    }

    /// `compose( parsedData, assets, variantSelections, basePath )`.
    pub fn compose(mut self) -> Result<Usd, Error> {
        let group = Group::new();
        self.build_children(&group, "/", self.depth)?;
        self.bind_skeletons();
        let mut skeletons = self.skeletons.iter().map(|(_, joints)| &joints.skeleton);
        let skeleton = skeletons.next().filter(|_| skeletons.next().is_none());
        let skeleton = skeleton.cloned();
        let animations = self.animations()?;
        if let Some(scale) = self.stage.header("metersPerUnit").map(Value::number) {
            group.borrow_mut().scale.set(scale, scale, scale);
        }
        if self.stage.header("upAxis").and_then(Value::text) == Some("Z") {
            let turn = -std::f64::consts::FRAC_PI_2;
            group.borrow_mut().set_rotation(turn, 0.0, 0.0);
        }
        // Some of what a reference has may not be used.
        let mut ids = HashSet::new();
        group.traverse(&mut |object| {
            ids.insert(object.borrow().id);
        });
        let is_used = |node: &ObjectRef| ids.contains(&node.borrow().id);
        self.cameras.retain(|camera| is_used(&camera.node));
        self.orthographic_cameras.retain(|(node, _)| is_used(node));
        Ok(Usd {
            scene: group,
            animations,
            skeleton,
            cameras: self.cameras,
            orthographic_cameras: self.orthographic_cameras,
        })
    }

    /// `_buildHierarchy( parent, parentPath )`.
    fn build_children(
        &mut self,
        parent: &ObjectRef,
        path: &str,
        depth: usize,
    ) -> Result<(), Error> {
        if depth > MAX_NESTING {
            return Err(error(DEPTH_ERROR));
        }
        for child in self.stage.children(path) {
            let Some(spec) = self.stage.specs.get(child) else {
                continue;
            };
            if let Some(object) = self.build(parent, child, spec, depth)? {
                self.build_children(&object, child, depth + 1)?;
            }
        }
        Ok(())
    }

    /// Adds a prim to its parent. Returns what its own children go in, if they
    /// are to be built.
    fn build(
        &mut self,
        parent: &ObjectRef,
        path: &'a str,
        spec: &'a Spec,
        depth: usize,
    ) -> Result<Option<ObjectRef>, Error> {
        let type_name = spec.type_name();
        if let Some(object) = self.referenced(path, spec, depth)? {
            parent.add(&object);
            return Ok(Some(object));
        }
        let object = match type_name {
            "Skeleton" => {
                if let Some(joints) = self.skeleton(path) {
                    self.skeletons.set(path, joints);
                }
                return Ok(Some(parent.clone()));
            }
            "SkelAnimation" | "Material" | "Shader" | "GeomSubset" => return Ok(None),
            "Mesh" => self.mesh(path, &spec.fields)?,
            _ => {
                let attributes = self.stage.attributes(path);
                let object = match type_name {
                    "Camera" => self.camera(&attributes),
                    "DistantLight" | "SphereLight" | "RectLight" | "DiskLight" => {
                        super::shapes::light(type_name, &attributes)
                    }
                    "Cube" | "Sphere" | "Cylinder" | "Cone" | "Capsule" => {
                        let geometry = super::shapes::geometry(type_name, &attributes);
                        let mut material = self.material(path)?;
                        apply_display_color(&mut material, &attributes);
                        apply_display_opacity(&mut material, &attributes);
                        Mesh::new(geometry.into(), material)
                    }
                    _ => Object3D::new_node(),
                };
                if type_name == "SkelRoot" {
                    let is_root = ("isSkelRoot".to_string(), true.into());
                    object.borrow_mut().user_data.extend([is_root]);
                }
                transform::apply(&object, &spec.fields, &attributes);
                object
            }
        };
        object.borrow_mut().name = name_of(path).to_string();
        parent.add(&object);
        Ok(Some(object))
    }

    /// What a prim's references hold: one mesh that takes its place, or
    /// everything in an object for it. `None` if there is nothing to refer to.
    fn referenced(
        &mut self,
        path: &str,
        spec: &Spec,
        depth: usize,
    ) -> Result<Option<ObjectRef>, Error> {
        let mut groups = Vec::new();
        for (file, prim) in references_of(spec) {
            groups.extend(self.resolve_reference(file, prim, &spec.fields, depth)?);
        }
        if groups.is_empty() {
            return Ok(None);
        }
        let attributes = self.stage.attributes(path);
        let single = match groups.as_slice() {
            // Taken out even if it is not used, as in three.
            [group] => take_single_mesh(group),
            _ => None,
        };
        let single = single.filter(|_| matches!(spec.type_name(), "Xform" | ""));
        let object = if let Some(mesh) = single {
            transform::apply(&mesh, &spec.fields, &attributes);
            if let Some(material) = self.stage.material_of(path) {
                let mut material = self.material_at(Some(material))?;
                if let Some(mesh) = mesh.borrow_mut().mesh_mut() {
                    material.flat_shading = is_flat(&mesh.geometry);
                    mesh.material = Some(material);
                    mesh.materials.clear();
                }
            }
            mesh
        } else {
            let object = Object3D::new_node();
            transform::apply(&object, &spec.fields, &attributes);
            for child in groups.iter().flat_map(ObjectRef::children) {
                object.add(&child);
            }
            object
        };
        object.borrow_mut().name = name_of(path).to_string();
        Ok(Some(object))
    }

    /// `_resolveReference( refValue, localVariants )`.
    fn resolve_reference(
        &mut self,
        file: &str,
        prim: Option<&str>,
        fields: &Fields,
        depth: usize,
    ) -> Result<Option<ObjectRef>, Error> {
        let file = self.resolve(file);
        let Some(Asset::Layer(layer)) = self.assets.get(&file) else {
            return Ok(None);
        };
        if std::ptr::eq(self.stage.specs, layer)
            || self
                .ancestors
                .iter()
                .any(|ancestor| std::ptr::eq(*ancestor, layer))
        {
            return Err(error(format!("cyclic layer reference to {file}")));
        }
        if depth >= MAX_NESTING {
            return Err(error(DEPTH_ERROR));
        }
        let local = match fields.get("variantSelection") {
            Some(Value::Dictionary(local)) => (**local).clone(),
            _ => OrderedMap::default(),
        };
        let selections = self.stage.selections_over(local);
        let base = directory(&file);
        let (loader, assets) = (self.loader, self.assets);
        let mut composer = Self::nested(loader, layer, assets, base, selections, depth + 1);
        composer.ancestors.extend_from_slice(&self.ancestors);
        composer.ancestors.push(self.stage.specs);
        let referenced = composer.compose()?;
        self.cameras.extend(referenced.cameras);
        self.orthographic_cameras
            .extend(referenced.orthographic_cameras);
        let group = referenced.scene;
        let name = prim.map(name_of);
        let mut children = group.children().into_iter();
        let target = children.find(|child| Some(&*child.borrow().name) == name);
        Ok(Some(match target {
            Some(target) => {
                group.remove(&target);
                let wrapper = Group::new();
                wrapper.add(&target);
                wrapper
            }
            None => group,
        }))
    }

    /// `_resolveFilePath( refPath )`.
    pub fn resolve(&self, path: &str) -> String {
        let path = path.strip_prefix("./").unwrap_or(path);
        if self.base_path.is_empty() {
            return path.to_string();
        }
        let slash = if self.base_path.ends_with('/') {
            ""
        } else {
            "/"
        };
        loader_utils::resolve_url(path, &format!("{}{slash}", self.base_path))
    }

    /// `_buildMesh( path, spec )`, with the transform.
    fn mesh(&mut self, path: &str, fields: &Fields) -> Result<ObjectRef, Error> {
        let attributes = self.stage.attributes(path);
        let subsets = self.subsets(path);
        let (geometry, mut materials) = if subsets.is_empty() {
            let geometry = super::geometry::build(&attributes)?;
            (geometry, vec![self.material(path)?])
        } else {
            let faces: Vec<_> = subsets.iter().map(|(faces, _)| faces.clone()).collect();
            let geometry = super::geometry::build_with_subsets(&attributes, &faces)?;
            let mesh_material = self.stage.material_of(path);
            let materials = subsets
                .iter()
                .map(|(_, material)| self.material_at(material.or(mesh_material)));
            (geometry, materials.collect::<Result<_, _>>()?)
        };
        for material in &mut materials {
            apply_display_color(material, &attributes);
            if subsets.is_empty() {
                apply_display_opacity(material, &attributes);
            }
            material.flat_shading = is_flat(&geometry);
        }
        let object = if super::geometry::is_skinned(&attributes) {
            let single = subsets.is_empty().then(|| materials.remove(0));
            let object = SkinnedMesh::new(geometry.into(), single);
            if let Some(skin) = object.borrow_mut().skinned_mesh_mut() {
                skin.mesh.materials = materials;
            }
            self.skinned
                .push(Skinned::new(&self.stage, path, &attributes, &object));
            object
        } else if subsets.is_empty() {
            Mesh::new(geometry.into(), materials.remove(0))
        } else {
            Mesh::with_materials(geometry.into(), materials)
        };
        transform::apply(&object, fields, &attributes);
        Ok(object)
    }

    /// `_getGeomSubsets( meshPath )`: the faces and the material of each.
    fn subsets(&self, path: &str) -> Vec<(std::rc::Rc<[f64]>, Option<&'a str>)> {
        let subsets = self.stage.subsets.get(path).into_iter().flatten();
        let subsets = subsets.filter_map(|subset| {
            let faces = self.stage.attributes(subset).get("indices")?.numbers()?;
            let material = self.stage.material_of(subset);
            (!faces.is_empty()).then_some((faces, material))
        });
        subsets.collect()
    }

    fn camera(&mut self, attributes: &Attributes) -> ObjectRef {
        match super::shapes::camera(attributes) {
            super::shapes::Camera::Perspective(camera) => {
                let node = camera.node.clone();
                self.cameras.push(*camera);
                node
            }
            super::shapes::Camera::Orthographic(node, camera) => {
                self.orthographic_cameras.push((node.clone(), *camera));
                node
            }
        }
    }

    /// The material `_buildMaterial()` falls back on: the first of the root
    /// prim's own.
    pub fn root_material(&self, path: &str) -> Option<&'a str> {
        let root = root_of(path);
        let materials = self.stage.materials.get(root)?;
        let below = |path: &str, scope: &str| {
            let path = path.strip_prefix(root);
            path.is_some_and(|path| path.starts_with(scope))
        };
        let mut materials = materials.iter().copied();
        materials.find(|path| below(path, "/Looks/") || below(path, "/Materials/"))
    }
}
