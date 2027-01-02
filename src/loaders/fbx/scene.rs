//! `parseScene()`: the models as a tree, posed and bound.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use super::deformer::{matrix, Deformers};
use super::model::Models;
use super::tree::{error, File, Id, Node, Property, Value};
use super::MAX_NESTING;
use crate::core::ObjectRef;
use crate::error::Error;
use crate::lights::AmbientLight;
use crate::math::{Color, ColorSpace, Matrix4, Vector3};
use crate::objects::{is_bone, Bone, Group, Skeleton, SkinnedMesh};

/// Everything of `parseScene()` before the animations.
pub(super) fn parse(
    file: &File,
    models: &Models,
    deformers: &Deformers,
    is_geometry: impl Fn(Id) -> bool,
) -> Result<ObjectRef, Error> {
    check_nesting(file, models)?;
    let scene = Group::new();
    for (id, model) in &models.list {
        look_at(file, &scene, *id, model)?;
        for (parent, _) in &file.connections.of(*id)?.parents {
            if let Some(parent) = models.by_id.get(parent) {
                parent.add(model);
            }
        }
        if model.parent().is_none() {
            scene.add(model);
        }
    }
    add_global_settings(file, &scene)?;
    transform(&scene, models);
    pose(file, &scene, models, deformers)?;
    bind(file, models, deformers, is_geometry)?;
    Ok(scene)
}

/// Models nested deeper than the stack is, or inside themselves, are errors.
fn check_nesting(file: &File, models: &Models) -> Result<(), Error> {
    // The last parent is the one a model ends up below.
    let parent = |id: Id| {
        let parents = file.connections.get(id)?.parents.iter().rev();
        let mut parents = parents.map(|parent| parent.0);
        parents.find(|&parent| parent != id && models.by_id.contains_key(&parent))
    };
    for &(id, _) in &models.list {
        if std::iter::successors(Some(id), |&id| parent(id))
            .nth(MAX_NESTING)
            .is_some()
        {
            return Err(error("The models are nested too deeply"));
        }
    }
    Ok(())
}

/// `setLookAtProperties( model, modelNode )`.
fn look_at(file: &File, scene: &ObjectRef, id: Id, model: &ObjectRef) -> Result<(), Error> {
    if !file.require("Model", id)?.has("LookAtProperty") {
        return Ok(());
    }
    for (child, relationship) in &file.connections.of(id)?.children {
        if relationship.as_deref() != Some("LookAtProperty") {
            continue;
        }
        let target = file.require("Model", *child)?;
        let Some(translation) = target.property("Lcl_Translation") else {
            continue;
        };
        let [x, y, z] = translation.vector()?;
        let position = Vector3::new(x, y, z);
        let light_target = {
            let model = model.borrow();
            model.light().and_then(|light| light.target.clone())
        };
        if let Some(target) = light_target {
            target.borrow_mut().position = position;
            scene.add(&target);
        } else {
            model.look_at(&position);
        }
    }
    Ok(())
}

/// `addGlobalSceneSettings()`.
fn add_global_settings(file: &File, scene: &ObjectRef) -> Result<(), Error> {
    let Some(settings) = file.tree.node("GlobalSettings") else {
        return Ok(());
    };
    if let Some(ambient) = settings.property("AmbientColor") {
        let [r, g, b] = ambient.vector()?;
        if [r, g, b] != [0.0; 3] {
            let mut color = Color::default();
            color.set_rgb(r, g, b, ColorSpace::Srgb);
            scene.add(&AmbientLight::new(color, 1.0));
        }
    }
    if let Some(scale) = settings.property("UnitScaleFactor") {
        let user_data = &mut scene.borrow_mut().user_data;
        user_data.insert("unitScaleFactor".into(), scale.number().into());
    }
    Ok(())
}

/// Every object below and including `scene`, parents first.
fn objects(scene: &ObjectRef) -> Vec<ObjectRef> {
    let mut objects = Vec::new();
    scene.traverse(&mut |object| objects.push(object.clone()));
    objects
}

/// Gives each model the transform of its FBX properties.
fn transform(scene: &ObjectRef, models: &Models) {
    for object in objects(scene) {
        let tag = models.tag(&object);
        let Some(data) = tag.and_then(|tag| tag.transform.as_ref()) else {
            continue;
        };
        let parent = object.parent().map(|parent| {
            let parent = parent.borrow();
            (parent.matrix, parent.matrix_world)
        });
        object.apply_matrix4(&data.matrix(parent));
        object.update_world_matrix(false, false);
    }
}

/// The rest pose of the bones that no cluster gives one: the file's `BindPose`.
fn pose(
    file: &File,
    scene: &ObjectRef,
    models: &Models,
    deformers: &Deformers,
) -> Result<(), Error> {
    let poses = pose_nodes(file)?;
    let bones = deformers.skeletons.iter().flat_map(|s| &s.bones);
    let tags = bones.flatten().filter_map(|bone| models.tag(bone));
    let bound: HashSet<Id> = tags.map(|tag| tag.id).collect();
    for object in objects(scene) {
        let Some(tag) = models.tag(&object) else {
            continue;
        };
        if !is_bone(&object.borrow()) || bound.contains(&tag.id) {
            continue;
        }
        let Some(pose) = poses.get(&tag.id.key()) else {
            continue;
        };
        let mut local = Matrix4::identity();
        if let Some(parent) = object.parent() {
            local = parent.borrow().matrix_world;
            local.invert();
        }
        local.multiply(pose);
        let object = &mut *object.borrow_mut();
        local.decompose(
            &mut object.position,
            &mut object.quaternion,
            &mut object.scale,
        );
        object.sync_rotation_from_quaternion();
        object.update_matrix();
        object.matrix_world = *pose;
    }
    Ok(())
}

/// `parsePoseNodes()`, by the text of the ids.
fn pose_nodes(file: &File) -> Result<HashMap<String, Matrix4>, Error> {
    let mut matrices = HashMap::new();
    for (_, pose) in file.class("Pose") {
        let count = pose.get("NbPoseNodes").map_or(f64::NAN, Value::number);
        if pose.attr_type.as_deref() != Some("BindPose") || count.is_nan() || count <= 0.0 {
            continue;
        }
        let nodes: &[Node] = match pose.get("PoseNode") {
            Some(Value::Nodes(nodes)) => nodes,
            Some(Value::Node(node)) => std::slice::from_ref(node),
            _ => return Err(error("A bind pose has no nodes")),
        };
        for node in nodes {
            let id = node.field_key("Node").unwrap_or_default();
            matrices.insert(id, matrix(node.numbers("Matrix")?)?);
        }
    }
    Ok(matrices)
}

/// `bindSkeleton( skeletons, geometryMap, modelMap )`.
fn bind(
    file: &File,
    models: &Models,
    deformers: &Deformers,
    is_geometry: impl Fn(Id) -> bool,
) -> Result<(), Error> {
    for skeleton in &deformers.skeletons {
        let last = skeleton.bones.iter().rposition(Option::is_some);
        let count = last.map_or(0, |last| last + 1);
        let mut bones = Vec::new();
        let mut inverses = Vec::new();
        for (bone, raw) in skeleton.bones.iter().zip(&skeleton.raw_bones).take(count) {
            // The pose the weights were painted in.
            let mut inverse = Matrix4::identity();
            if bone.is_some() {
                inverse = raw.transform_link;
                inverse.invert();
            }
            bones.push(bone.clone().unwrap_or_else(Bone::new));
            inverses.push(inverse);
        }
        for (geometry, _) in &file.connections.of(skeleton.id)?.parents {
            if !is_geometry(*geometry) {
                continue;
            }
            for (parent, _) in &file.connections.of(*geometry)?.parents {
                let Some(model) = models.by_id.get(parent) else {
                    continue;
                };
                if model.borrow().skinned_mesh().is_none() {
                    return Err(error("A skin is on something other than a mesh"));
                }
                model.update_matrix_world(true);
                let skeleton = Skeleton::new(bones.clone(), Some(inverses.clone()));
                let matrix_world = model.borrow().matrix_world;
                let skeleton = Rc::new(RefCell::new(skeleton));
                SkinnedMesh::bind(model, skeleton, Some(matrix_world));
            }
        }
    }
    Ok(())
}

/// The end of `parseScene()`: a lone group is the scene, and a Z-up one turns.
pub(super) fn finish(file: &File, mut scene: ObjectRef) -> ObjectRef {
    if let [child] = &*scene.children() {
        if child.borrow().is_group {
            let user_data = scene.borrow().user_data.clone();
            child.borrow_mut().user_data.extend(user_data);
            child.remove_from_parent();
            scene = child.clone();
        }
    }
    const Z_UP: f64 = 2.0;
    let settings = file.tree.node("GlobalSettings");
    let up_axis = settings.and_then(|settings| settings.property("UpAxis"));
    if up_axis.map(Property::number) == Some(Z_UP) {
        scene.borrow_mut().set_rotation(-FRAC_PI_2, 0.0, 0.0);
    }
    scene
}
