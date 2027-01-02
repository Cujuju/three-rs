//! `ColladaComposer`: the scene out of the libraries.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::json;

use super::animation::NodeCurves;
use super::geometry::{Kind, Part};
use super::library::{Camera, Library, Light, LightType};
use super::material::{self, LoadImage};
use super::node::{Instance, Node, Transform};
use super::skin::{SkinBuild, SkinJoint};
use super::{child, error, reference, tracks, Collada, ColladaKinematics};
use crate::animation::object3d_target::node_id_key;
use crate::animation::{AnimationBlendMode, AnimationClip, KeyframeTrack};
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::error::Error;
use crate::lights::{AmbientLight, DirectionalLight, PointLight, SpotLight};
use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::xml::XmlElement;
use crate::loaders::DEFAULT_MATERIAL_NAME;
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::math::math_utils::{deg_to_rad, rad_to_deg};
use crate::math::{Color, Matrix4, Quaternion};
use crate::objects::{is_bone, Bone, Group, Line, LineSegments, Mesh, Skeleton, SkinnedMesh};

/// The most objects `<instance_node>`s may copy. Each level of them can double
/// what is below it, so a short file could ask for any number.
const MAX_COPIES: usize = 1 << 20;
/// The most levels of a tree, as building, copying and walking one recurse.
const MAX_DEPTH: usize = 256;
/// The color of a mesh whose material is not in the file.
const FALLBACK_COLOR: u32 = 0xff00ff;

pub(super) struct Composer<'a> {
    library: &'a Library,
    root: &'a XmlElement,
    load: LoadImage<'a>,
    materials: HashMap<String, MeshBasicNodeMaterial>,
    /// By controller; `None` for one without a skin.
    skins: HashMap<String, Option<Rc<SkinBuild>>>,
    /// The last skin built for each geometry.
    geometry_skins: HashMap<String, Rc<SkinBuild>>,
    geometries: HashMap<String, Vec<Part>>,
    /// With how many levels are below each; `None` while one is being built.
    nodes: HashMap<String, Option<(ObjectRef, usize)>>,
    /// How many nodes are being built, each inside the one before.
    building: usize,
    /// How many objects `<instance_node>`s have copied.
    copies: usize,
    visual_scenes: HashMap<String, ObjectRef>,
    animations: OrderedMap<Vec<KeyframeTrack>>,
    /// The curves of nodes with pivots, whose tracks wait for the nodes.
    deferred: OrderedMap<NodeCurves>,
    /// The object of each transform of a node with pivots.
    transform_nodes: HashMap<String, OrderedMap<ObjectRef>>,
    cameras: Vec<PerspectiveCamera>,
    orthographic_cameras: Vec<(ObjectRef, OrthographicCamera)>,
}

fn too_deep(id: &str) -> Error {
    error(format!("node \"{id}\" has too many levels"))
}

fn unknown(what: &str, id: &str) -> Error {
    error(format!("there is no {what} \"{id}\""))
}

/// `object.matrix.copy( matrix )`, and the transform it is made of.
pub(in crate::loaders) fn set_matrix(object: &ObjectRef, matrix: &Matrix4) {
    let object = &mut *object.borrow_mut();
    object.matrix = *matrix;
    matrix.decompose(
        &mut object.position,
        &mut object.quaternion,
        &mut object.scale,
    );
    object.sync_rotation_from_quaternion();
}

/// What a track calls its object, three's `object.uuid`.
fn track_name(object: &ObjectRef, property: &str) -> String {
    format!("{}.{property}", node_id_key(object.borrow().id))
}

fn turn(axis: &crate::math::Vector3, degrees: f64) -> Quaternion {
    let mut quaternion = Quaternion::default();
    quaternion.set_from_axis_angle(axis, deg_to_rad(degrees));
    quaternion
}

impl<'a> Composer<'a> {
    pub fn new(library: &'a Library, root: &'a XmlElement, load: LoadImage<'a>) -> Self {
        Self {
            library,
            root,
            load,
            materials: HashMap::new(),
            skins: HashMap::new(),
            geometry_skins: HashMap::new(),
            geometries: HashMap::new(),
            nodes: HashMap::new(),
            building: 0,
            copies: 0,
            visual_scenes: HashMap::new(),
            animations: OrderedMap::default(),
            deferred: OrderedMap::default(),
            transform_nodes: HashMap::new(),
            cameras: Vec::new(),
            orthographic_cameras: Vec::new(),
        }
    }

    /// `compose()`. Animations come first, and build the nodes they move.
    pub fn compose(mut self) -> Result<Collada, Error> {
        let library = self.library;
        for (id, animation) in library.animations.for_in() {
            let tracks = self.animation(animation.curves()?)?;
            self.animations.set(id, tracks);
        }
        let clips = library.clips.for_in().map(|(_, clip)| {
            let mut tracks = Vec::new();
            for id in &clip.animations {
                let animation = self.animations.get(id);
                tracks.extend_from_slice(animation.ok_or_else(|| unknown("animation", id))?);
            }
            let duration = clip.end - clip.start;
            let is_set = duration != 0.0 && !duration.is_nan();
            let duration = if is_set { duration } else { -1.0 };
            let mode = AnimationBlendMode::Normal;
            Ok(AnimationClip::new(&clip.name, duration, tracks, mode))
        });
        let mut clips = clips.collect::<Result<Vec<_>, Error>>()?;
        for (id, _) in library.controllers.for_in() {
            self.build_controller(id)?;
        }
        for (id, _) in library.materials.for_in() {
            self.material(id)?;
        }
        if library.cameras.for_in().any(|(_, c)| c.optics.is_none()) {
            return Err(error("a camera has no <optics>"));
        }
        if library.lights.for_in().any(|(_, light)| light.is_none()) {
            return Err(error("a light is of no known kind"));
        }
        // Again, for those the animations asked for: a skin may be new.
        for (id, _) in library.geometries.for_in() {
            self.build_geometry(id)?;
        }
        for (id, scene) in library.visual_scenes.for_in() {
            let group = Group::new();
            group.borrow_mut().name.clone_from(&scene.name);
            for child in &scene.children {
                group.add(&self.node(&child.id)?.0);
            }
            self.visual_scenes.insert(id.to_string(), group);
        }

        if clips.is_empty() && library.animations.for_in().next().is_some() {
            let tracks = self.animations.for_in().flat_map(|(_, tracks)| tracks);
            let mut tracks: Vec<_> = tracks.cloned().collect();
            self.deferred_tracks(&mut tracks)?;
            clips.push(AnimationClip::from_tracks("default", tracks));
        }
        let visual_scene = |id: &str| self.visual_scenes.get(id).cloned();
        let kinematics = ColladaKinematics::new(library, self.root, visual_scene)?;

        let instance = child(self.root, "scene");
        let instance = instance.and_then(|scene| child(scene, "instance_visual_scene"));
        let instance = instance.ok_or_else(|| error("the file has no scene"))?;
        let id = reference(instance, "url")?;
        let scene = self.visual_scenes.remove(&id);
        let scene = scene.ok_or_else(|| unknown("visual scene", &id))?;
        let mut ids = HashSet::new();
        scene.traverse(&mut |object| {
            ids.insert(object.borrow().id);
        });
        let is_used = |node: &ObjectRef| ids.contains(&node.borrow().id);
        self.cameras.retain(|camera| is_used(&camera.node));
        self.orthographic_cameras.retain(|(node, _)| is_used(node));
        Ok(Collada {
            scene,
            animations: clips,
            cameras: self.cameras,
            orthographic_cameras: self.orthographic_cameras,
            kinematics,
        })
    }

    /// `buildAnimation( data )`.
    fn animation(&mut self, nodes: OrderedMap<NodeCurves>) -> Result<Vec<KeyframeTrack>, Error> {
        let mut tracks = Vec::new();
        for (id, curves) in nodes.iter() {
            let Some(node) = self.library.nodes.get(id) else {
                continue;
            };
            if node.has_pivots() {
                let deferred = self.deferred.or_default(id);
                for (sid, members) in curves.iter() {
                    let deferred = deferred.or_default(sid);
                    for (member, curve) in members.for_in() {
                        deferred.set(member, curve.clone());
                    }
                }
                continue;
            }
            let object = self.node(id)?.0;
            // As in three, only the first of a node's rotations moves.
            let mut is_turned = false;
            for (sid, curves) in curves.iter() {
                match node.transforms.get(sid) {
                    Some(Transform::Matrix(_)) => {
                        let target = node_id_key(object.borrow().id);
                        tracks.extend(tracks::matrix(&target, curves, &node.matrix)?);
                    }
                    Some(Transform::Translate(position)) => {
                        let name = track_name(&object, "position");
                        tracks.extend(tracks::vector(&name, curves, *position)?);
                    }
                    Some(Transform::Rotate { .. }) if !is_turned => {
                        is_turned = true;
                        let name = track_name(&object, "quaternion");
                        let turn = |angle| turn_all(node, sid, angle);
                        tracks.extend(tracks::rotation(&name, curves, turn)?);
                    }
                    Some(Transform::Scale(scale)) => {
                        let name = track_name(&object, "scale");
                        tracks.extend(tracks::vector(&name, curves, *scale)?);
                    }
                    Some(Transform::Rotate { .. }) | None => {}
                }
            }
        }
        Ok(tracks)
    }

    /// `buildDeferredPivotAnimationTracks( tracks )`.
    fn deferred_tracks(&self, tracks: &mut Vec<KeyframeTrack>) -> Result<(), Error> {
        for (id, curves) in self.deferred.iter() {
            let node = self.library.nodes.get(id);
            let (Some(node), Some(objects)) = (node, self.transform_nodes.get(id)) else {
                continue;
            };
            for (sid, curves) in curves.iter() {
                let Some(object) = objects.get(sid) else {
                    continue;
                };
                tracks.extend(match node.transforms.get(sid) {
                    Some(Transform::Translate(position)) => {
                        tracks::vector(&track_name(object, "position"), curves, *position)?
                    }
                    Some(Transform::Rotate { axis, .. }) => {
                        let name = track_name(object, "quaternion");
                        tracks::rotation(&name, curves, |angle| turn(axis, angle))?
                    }
                    Some(Transform::Scale(scale)) => {
                        tracks::vector(&track_name(object, "scale"), curves, *scale)?
                    }
                    Some(Transform::Matrix(_)) | None => None,
                });
            }
        }
        Ok(())
    }

    /// `buildController( data )`: gives its geometry the skin too.
    fn build_controller(&mut self, id: &str) -> Result<Option<Rc<SkinBuild>>, Error> {
        let controller = self.library.controllers.get(id);
        let controller = controller.ok_or_else(|| unknown("controller", id))?;
        let skin = controller.skin.as_ref();
        let skin = skin.map(|skin| skin.build().map(Rc::new)).transpose()?;
        if let Some(skin) = &skin {
            let geometry = &controller.geometry;
            if self.library.geometries.get(geometry).is_none() {
                return Err(unknown("geometry", geometry));
            }
            self.geometry_skins.insert(geometry.clone(), skin.clone());
        }
        self.skins.insert(id.to_string(), skin.clone());
        Ok(skin)
    }

    fn build_geometry(&mut self, id: &str) -> Result<Vec<Part>, Error> {
        let mesh = self.library.geometries.get(id);
        let mesh = mesh.ok_or_else(|| unknown("geometry", id))?;
        let skin = self.geometry_skins.get(id).map(|skin| &skin.sources);
        let parts = mesh.build(skin)?;
        self.geometries.insert(id.to_string(), parts.clone());
        Ok(parts)
    }

    fn geometry(&mut self, id: &str) -> Result<Vec<Part>, Error> {
        match self.geometries.get(id) {
            Some(parts) => Ok(parts.clone()),
            None => self.build_geometry(id),
        }
    }

    fn material(&mut self, id: &str) -> Result<MeshBasicNodeMaterial, Error> {
        if let Some(material) = self.materials.get(id) {
            return Ok(material.clone());
        }
        let data = self.library.materials.get(id);
        let data = data.ok_or_else(|| unknown("material", id))?;
        let material = material::build(self.library, self.load, data)?;
        self.materials.insert(id.to_string(), material.clone());
        Ok(material)
    }

    /// `getCamera( id ).clone()`.
    fn camera(&mut self, id: &str) -> Result<Option<ObjectRef>, Error> {
        let Some(Camera { name, optics }) = self.library.cameras.get(id) else {
            return Ok(None);
        };
        let optics = optics.as_ref();
        let optics = optics.ok_or_else(|| error("a camera has no <optics>"))?;
        let value = |name: &str| optics.parameters.get(name).copied();
        let or = |name: &str, default| value(name).unwrap_or(default);
        let (near, far) = (or("znear", 0.1), or("zfar", 2000.0));
        let node = if optics.is_orthographic {
            let aspect = or("aspect_ratio", f64::NAN);
            let (x, y) = (value("xmag"), value("ymag"));
            let half_x = 0.5 * x.unwrap_or(y.unwrap_or(f64::NAN) * aspect);
            let half_y = 0.5 * y.unwrap_or(2.0 * half_x / aspect);
            let camera = OrthographicCamera::new(-half_x, half_x, half_y, -half_y, near, far);
            let node = Object3D {
                object_type: "OrthographicCamera",
                ..Default::default()
            }
            .into_node();
            self.orthographic_cameras.push((node.clone(), camera));
            node
        } else {
            let aspect = value("aspect_ratio");
            let from_xfov = || {
                let half = (deg_to_rad(value("xfov")?) / 2.0).tan() / aspect?;
                Some(rad_to_deg(2.0 * half.atan()))
            };
            let fov = value("yfov").or_else(from_xfov).unwrap_or(50.0);
            let aspect = aspect.unwrap_or(1.0);
            let camera = PerspectiveCamera::new(fov, aspect, near, far);
            let node = camera.node.clone();
            self.cameras.push(camera);
            node
        };
        node.borrow_mut().name.clone_from(name);
        Ok(Some(node))
    }

    /// `getLight( id ).clone()`.
    fn light(&self, id: &str) -> Result<Option<ObjectRef>, Error> {
        let Some(light) = self.library.lights.get(id) else {
            return Ok(None);
        };
        let light = light.as_ref();
        let light = light.ok_or_else(|| error("a light is of no known kind"))?;
        let Light {
            kind,
            color,
            distance,
            falloff_angle,
        } = light;
        let color = color.unwrap_or(Color::new(1.0, 1.0, 1.0));
        let node = match kind {
            LightType::Directional => DirectionalLight::new(color, 1.0),
            LightType::Ambient => AmbientLight::new(color, 1.0),
            LightType::Point => PointLight::new(color, 1.0, *distance),
            LightType::Spot => {
                let node = SpotLight::new(color, 1.0);
                if let Some(light) = node.borrow_mut().light_mut() {
                    light.distance = *distance;
                    if *falloff_angle != 0.0 && !falloff_angle.is_nan() {
                        light.angle = deg_to_rad(*falloff_angle);
                    }
                }
                node
            }
        };
        Ok(Some(node))
    }

    /// `getNode( id )`.
    fn node(&mut self, id: &str) -> Result<(ObjectRef, usize), Error> {
        match self.nodes.get(id) {
            Some(Some(built)) => return Ok(built.clone()),
            Some(None) => return Err(error(format!("node \"{id}\" is inside itself"))),
            None => {}
        }
        let node = self.library.nodes.get(id);
        let node = node.ok_or_else(|| unknown("node", id))?;
        self.nodes.insert(id.to_string(), None);
        self.building += 1;
        if self.building > MAX_DEPTH {
            return Err(too_deep(id));
        }
        let built = self.build_node(id, node)?;
        self.building -= 1;
        self.nodes.insert(id.to_string(), Some(built.clone()));
        Ok(built)
    }

    /// `buildNode( data )`.
    fn build_node(&mut self, id: &str, node: &Node) -> Result<(ObjectRef, usize), Error> {
        let mut objects = Vec::new();
        let mut depth = 0;
        for id in &node.nodes {
            let (object, below) = self.node(id)?;
            objects.push(object);
            depth = depth.max(below);
        }
        for id in &node.cameras {
            objects.extend(self.camera(id)?);
        }
        for instance in &node.controllers {
            objects.extend(self.skinned(instance)?);
        }
        for id in &node.lights {
            objects.extend(self.light(id)?);
        }
        for instance in &node.geometries {
            let parts = self.geometry(&instance.id)?;
            objects.extend(self.objects(&parts, instance)?);
        }
        for id in &node.instances {
            let (object, below) = self.node(id)?;
            objects.push(self.clone_tree(&object)?);
            depth = depth.max(below);
        }
        let has_pivots = !node.is_joint && node.has_pivots();
        depth += 1 + if has_pivots { node.order.len() } else { 0 };
        if depth > MAX_DEPTH {
            return Err(too_deep(id));
        }

        let object = match &*objects {
            [object] if node.nodes.is_empty() => object.clone(),
            _ => {
                let object = if node.is_joint {
                    Bone::new()
                } else {
                    Group::new()
                };
                for child in &objects {
                    object.add(child);
                }
                object
            }
        };
        let name = if node.is_joint {
            node.sid.clone().unwrap_or_default()
        } else {
            node.name.clone()
        };
        object.borrow_mut().name = name;
        if has_pivots {
            return Ok((self.transform_hierarchy(id, node, &object), depth));
        }
        set_matrix(&object, &node.matrix);
        Ok((object, depth))
    }

    /// `object.clone()`, with cameras for those below it.
    fn clone_tree(&mut self, object: &ObjectRef) -> Result<ObjectRef, Error> {
        self.copies += 1;
        if self.copies > MAX_COPIES {
            return Err(error("the file has too many instances of nodes"));
        }
        let copy = object.borrow().clone().into_node();
        let mut cameras = self.cameras.iter();
        let camera = cameras.find(|c| ObjectRef::ptr_eq(&c.node, object));
        if let Some(mut camera) = camera.cloned() {
            camera.node = copy.clone();
            self.cameras.push(camera);
        }
        let mut cameras = self.orthographic_cameras.iter();
        let camera = cameras.find(|(node, _)| ObjectRef::ptr_eq(node, object));
        if let Some((_, camera)) = camera.cloned() {
            self.orthographic_cameras.push((copy.clone(), camera));
        }
        for child in object.children() {
            copy.add(&self.clone_tree(&child)?);
        }
        Ok(copy)
    }

    /// `wrapWithTransformHierarchy()`: an object for each transform, so that
    /// each can be animated about its pivot.
    fn transform_hierarchy(&mut self, id: &str, node: &Node, content: &ObjectRef) -> ObjectRef {
        let root = Group::new();
        root.borrow_mut().name.clone_from(&node.name);
        let mut objects = OrderedMap::default();
        let mut parent = root.clone();
        for sid in &node.order {
            let object = Group::new();
            {
                let object = &mut *object.borrow_mut();
                object.name = format!("{}_{sid}", node.name);
                match node.transforms.get(sid) {
                    Some(Transform::Translate(position)) => object.position = *position,
                    Some(Transform::Rotate { axis, angle }) => {
                        object.set_rotation_from_axis_angle(axis, deg_to_rad(*angle));
                        let axis = json!({ "x": axis.x, "y": axis.y, "z": axis.z });
                        object.user_data.insert("rotationAxis".into(), axis);
                    }
                    Some(Transform::Scale(scale)) => object.scale = *scale,
                    Some(Transform::Matrix(matrix)) => {
                        matrix.decompose(
                            &mut object.position,
                            &mut object.quaternion,
                            &mut object.scale,
                        );
                        object.sync_rotation_from_quaternion();
                    }
                    None => {}
                }
            }
            parent.add(&object);
            objects.set(&**sid, object.clone());
            parent = object;
        }
        parent.add(content);
        self.transform_nodes.insert(id.to_string(), objects);
        root
    }

    /// The meshes of an `<instance_controller>`.
    fn skinned(&mut self, instance: &Instance) -> Result<Vec<ObjectRef>, Error> {
        let id = &*instance.id;
        let skin = match self.skins.get(id) {
            Some(skin) => skin.clone(),
            None => self.build_controller(id)?,
        };
        let geometry = self.library.controllers.get(id);
        let geometry = geometry.map(|controller| &*controller.geometry);
        let parts = self.geometry(geometry.unwrap_or_default())?;
        let objects = self.objects(&parts, instance)?;
        // A morph, whose targets three leaves out.
        let Some(skin) = skin else {
            return Ok(objects);
        };
        let skeleton = self.skeleton(&instance.skeletons, &skin.joints)?;
        let skeleton = Rc::new(RefCell::new(skeleton));
        for object in &objects {
            if object.borrow().skinned_mesh().is_none() {
                continue;
            }
            SkinnedMesh::bind(object, skeleton.clone(), Some(skin.bind_matrix));
            if let Some(mesh) = object.borrow_mut().skinned_mesh_mut() {
                mesh.normalize_skin_weights();
            }
        }
        Ok(objects)
    }

    /// `buildSkeleton( skeletons, joints )`: the bones in the joints' order,
    /// then those the skin does not have.
    fn skeleton(&mut self, roots: &[String], joints: &[SkinJoint]) -> Result<Skeleton, Error> {
        let mut bones = Vec::new();
        let mut add = |root: &ObjectRef| {
            root.traverse(&mut |object| {
                if is_bone(&object.borrow()) {
                    bones.push(object.clone());
                }
            });
        };
        for id in roots {
            if self.library.nodes.get(id).is_some() {
                add(&self.node(id)?.0);
            } else if let Some(scene) = self.library.visual_scenes.get(id) {
                // See #13335.
                for child in scene.children.iter().filter(|child| child.is_joint) {
                    add(&self.node(&child.id)?.0);
                }
            }
        }

        let named = |joint: &SkinJoint| bones.iter().position(|b| b.borrow().name == joint.name);
        let mut order: Vec<_> = joints.iter().map(named).collect();
        // Joints at the end that have no bone are left out.
        let count = order.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        order.truncate(count);
        let sorted: HashSet<_> = order.iter().flatten().copied().collect();
        order.extend((0..bones.len()).filter(|i| !sorted.contains(i)).map(Some));
        let order: Option<Vec<_>> = order.into_iter().collect();
        let order = order.ok_or_else(|| error("a joint of a skin has no bone"))?;

        let inverse = |&bone: &usize| {
            let name = &bones[bone].borrow().name;
            let joint = joints.iter().find(|joint| joint.name == *name);
            joint.map_or_else(Matrix4::identity, |joint| joint.inverse)
        };
        let inverses = order.iter().map(inverse).collect();
        let bones = order.iter().map(|&bone| bones[bone].clone()).collect();
        Ok(Skeleton::new(bones, Some(inverses)))
    }

    /// `resolveMaterialBinding( keys, instanceMaterials )`.
    fn bound_materials(
        &mut self,
        part: &Part,
        instance: &Instance,
    ) -> Result<Vec<MeshBasicNodeMaterial>, Error> {
        let mut materials = Vec::new();
        for symbol in &part.materials {
            if let Some(id) = instance.materials.get(symbol) {
                materials.push(self.material(id)?);
                continue;
            }
            materials.push(MeshBasicNodeMaterial {
                name: DEFAULT_MATERIAL_NAME,
                color: Color::from_hex(FALLBACK_COLOR),
                ..MeshBasicNodeMaterial::new()
            });
        }
        Ok(materials)
    }

    /// `buildObjects( geometries, instanceMaterials )`.
    fn objects(&mut self, parts: &[Part], instance: &Instance) -> Result<Vec<ObjectRef>, Error> {
        let mut objects = Vec::new();
        for part in parts {
            let white = Color::new(1.0, 1.0, 1.0);
            let is_line = matches!(part.kind, Kind::Lines | Kind::LineStrips);
            let mut materials = self.bound_materials(part, instance)?;
            if materials.is_empty() {
                materials.push(MeshBasicNodeMaterial::phong(white));
            }
            if is_line {
                // Lines are not lit, whatever their material says.
                for material in &mut materials {
                    if material.kind != MaterialKind::Basic {
                        *material = MeshBasicNodeMaterial {
                            opacity: material.opacity,
                            transparent: material.transparent,
                            ..MeshBasicNodeMaterial::line(material.color)
                        };
                    }
                }
            }
            let geometry = part.geometry.clone();
            let is_single = materials.len() == 1;
            let new_line = match part.kind {
                Kind::LineStrips => Line::new,
                _ => LineSegments::new,
            };
            if is_line && !is_single {
                for (i, material) in materials.into_iter().enumerate() {
                    objects.push(new_line(Rc::new(group_of(&geometry, i)), material));
                }
                continue;
            }
            let object = match part.kind {
                _ if is_line => new_line(geometry, materials.remove(0)),
                _ if geometry.has_attribute("skinIndex") => {
                    let single = is_single.then(|| materials.remove(0));
                    let object = SkinnedMesh::new(geometry, single);
                    if let Some(skin) = object.borrow_mut().skinned_mesh_mut() {
                        skin.mesh.materials = materials;
                    }
                    object
                }
                _ if is_single => Mesh::new(geometry, materials.remove(0)),
                _ => Mesh::with_materials(geometry, materials),
            };
            objects.push(object);
        }
        Ok(objects)
    }
}

/// All rotations of a node, with the angle of those called `sid`.
fn turn_all(node: &Node, sid: &str, animated: f64) -> Quaternion {
    let mut quaternion = Quaternion::default();
    for name in &node.order {
        if let Some(Transform::Rotate { axis, angle }) = node.transforms.get(name) {
            let angle = if name == sid { animated } else { *angle };
            quaternion.multiply(&turn(axis, angle));
        }
    }
    quaternion
}

/// The geometry with only its group of one material drawn.
fn group_of(geometry: &BufferGeometry, material: usize) -> BufferGeometry {
    let mut out = geometry.clone();
    out.groups.retain(|group| group.material_index == material);
    let range = out.groups.first().map_or((0, 0), |g| (g.start, g.count));
    out.set_draw_range(range.0, range.1);
    out
}
