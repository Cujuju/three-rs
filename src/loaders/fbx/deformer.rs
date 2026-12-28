//! `parseDeformers()`: skins and blend shapes.

use std::collections::HashMap;

use super::tree::{error, File, Id, Relations};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::math::Matrix4;

/// `rawBone`: a cluster of a skin.
pub(super) struct RawBone {
    pub id: Id,
    pub indices: Vec<f64>,
    pub weights: Vec<f64>,
    pub transform_link: Matrix4,
}

/// A skin.
pub(super) struct Skeleton {
    pub id: Id,
    pub raw_bones: Vec<RawBone>,
    /// The bone made for each cluster, once the models are.
    pub bones: Vec<Option<ObjectRef>>,
}

/// `rawMorphTarget`: a channel of a blend shape.
pub(super) struct MorphTarget {
    pub name: Option<String>,
    pub geometry: Id,
}

#[derive(Default)]
pub(super) struct Deformers {
    pub skeletons: Vec<Skeleton>,
    pub morph_targets: HashMap<Id, Vec<MorphTarget>>,
}

/// `new Matrix4().fromArray( numbers )`, of an array that has to be whole.
pub(super) fn matrix(numbers: &[f64]) -> Result<Matrix4, Error> {
    let mut matrix = Matrix4::identity();
    if numbers.len() < matrix.elements.len() {
        return Err(error("A matrix has fewer than sixteen elements"));
    }
    matrix.from_array(numbers, 0);
    Ok(matrix)
}

impl Deformers {
    pub fn new(file: &File) -> Result<Self, Error> {
        let mut deformers = Self::default();
        let one_parent = |relations: &Relations, what: &str| {
            if relations.parents.len() > 1 {
                eprintln!(
                    "THREE.FBXLoader: {what} attached to more than one geometry is not supported."
                );
            }
        };
        for (id, node) in file.class("Deformer") {
            match node.attr_type.as_deref() {
                Some("Skin") => {
                    let relations = file.connections.of(id)?;
                    one_parent(relations, "skeleton");
                    let raw_bones = raw_bones(file, relations)?;
                    let bones = vec![None; raw_bones.len()];
                    deformers.skeletons.push(Skeleton {
                        id,
                        raw_bones,
                        bones,
                    });
                }
                Some("BlendShape") => {
                    let relations = file.connections.of(id)?;
                    one_parent(relations, "morph target");
                    let targets = morph_targets(file, relations)?;
                    deformers.morph_targets.insert(id, targets);
                }
                _ => {}
            }
        }
        Ok(deformers)
    }

    pub fn skeleton(&self, id: Id) -> Option<&Skeleton> {
        self.skeletons.iter().find(|skeleton| skeleton.id == id)
    }
}

/// `parseSkeleton( relationships, deformerNodes )`.
fn raw_bones(file: &File, relations: &Relations) -> Result<Vec<RawBone>, Error> {
    let mut bones = Vec::new();
    for &(id, _) in &relations.children {
        let node = file.require("Deformer", id)?;
        if node.attr_type.as_deref() != Some("Cluster") {
            continue;
        }
        let has_indices = node.has("Indexes");
        let numbers = |key: &str| {
            let numbers = if has_indices { node.numbers(key)? } else { &[] };
            Ok::<_, Error>(numbers.to_vec())
        };
        bones.push(RawBone {
            id,
            indices: numbers("Indexes")?,
            weights: numbers("Weights")?,
            transform_link: matrix(node.numbers("TransformLink")?)?,
        });
    }
    Ok(bones)
}

/// `parseMorphTargets( relationships, deformerNodes )`.
fn morph_targets(file: &File, relations: &Relations) -> Result<Vec<MorphTarget>, Error> {
    let mut targets = Vec::new();
    for &(id, _) in &relations.children {
        let node = file.require("Deformer", id)?;
        node.numbers("FullWeights")?;
        if node.attr_type.as_deref() != Some("BlendShapeChannel") {
            return Err(error("A blend shape has something other than channels"));
        }
        let children = &file.connections.of(id)?.children;
        let shape = children.iter().find(|child| child.1.is_none());
        let shape = shape.ok_or_else(|| error("A blend shape channel has no shape"))?;
        targets.push(MorphTarget {
            name: node.attr_name.clone(),
            geometry: shape.0,
        });
    }
    Ok(targets)
}
