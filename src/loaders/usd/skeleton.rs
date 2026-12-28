//! Skeletons, and the meshes they move.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::composer::Composer;
use super::stage::{clean, name_of, Attributes, Stage};
use super::transform::{sized, MATRIX_VALUES};
use super::value::Value;
use crate::core::ObjectRef;
use crate::loaders::collada::{row_major, set_matrix};
use crate::math::Matrix4;
use crate::objects::{Bone, Skeleton, SkinnedMesh};

/// `_buildSkeleton( path )`'s result.
pub(super) struct Joints {
    pub skeleton: Rc<RefCell<Skeleton>>,
    names: Vec<String>,
    /// The bones without a parent.
    roots: Vec<ObjectRef>,
}

/// A mesh to bind once all the skeletons are there.
pub(super) struct Skinned {
    mesh: ObjectRef,
    skeleton: Option<String>,
    /// The joints its own indices are of, if not the skeleton's.
    joints: Vec<String>,
    bind_matrix: Matrix4,
}

impl Skinned {
    pub fn new(stage: &Stage, path: &str, attributes: &Attributes, mesh: &ObjectRef) -> Self {
        let relationship = format!("{path}.skel:skeleton");
        let skeleton = stage.target(&relationship).map(str::to_string);
        let skeleton = skeleton.or_else(|| {
            let path = stage.specs.get(&relationship)?.fields.get("default")?;
            Some(clean(path.text()?).into_owned())
        });
        let joints = attributes.get("skel:joints").map(Value::strings);
        let matrix = attributes.get("primvars:skel:geomBindTransform");
        let matrix: Option<[f64; MATRIX_VALUES]> = matrix.and_then(sized);
        Self {
            mesh: mesh.clone(),
            skeleton: skeleton.filter(|path| !path.is_empty()),
            joints: joints.into_iter().flatten().map(str::to_string).collect(),
            bind_matrix: matrix.map_or_else(Matrix4::identity, |matrix| row_major(&matrix)),
        }
    }
}

/// `_flattenMatrixArray( matrices, numMatrices )`: a layer in text has the rows
/// of all the matrices in one list.
fn matrices(value: Option<&Value>, count: usize) -> Option<Vec<f64>> {
    const SIDE: usize = 4;
    match value? {
        Value::Numbers(numbers) if !numbers.values.is_empty() => Some(numbers.values.to_vec()),
        Value::List(rows) if !rows.is_empty() => {
            let row = |i: usize| {
                let unit: [f64; SIDE] = std::array::from_fn(|k| f64::from(u8::from(k == i % SIDE)));
                rows.get(i).and_then(sized).unwrap_or(unit)
            };
            Some((0..count * SIDE).flat_map(row).collect())
        }
        _ => None,
    }
}

impl Composer<'_> {
    /// `_buildSkeleton( path )`; `None` for one without joints.
    pub fn skeleton(&self, path: &str) -> Option<Joints> {
        let attributes = self.stage.attributes(path);
        let names = attributes.get("joints")?.strings();
        if names.is_empty() {
            return None;
        }
        let matrices = |name| matrices(attributes.get(name), names.len()).unwrap_or_default();
        let bind = matrices("bindTransforms");
        let (bind, _) = bind.as_chunks::<MATRIX_VALUES>();
        let rest = matrices("restTransforms");
        let (rest, _) = rest.as_chunks::<MATRIX_VALUES>();

        let bones: Vec<_> = names
            .iter()
            .map(|name| Bone::named(name_of(name)))
            .collect();
        let by_name: HashMap<_, _> = names.iter().copied().zip(&bones).collect();
        let inverses = (0..names.len()).map(|i| {
            let mut matrix = bind.get(i).map_or_else(Matrix4::identity, |m| row_major(m));
            matrix.invert();
            matrix
        });
        let inverses = inverses.collect();
        for (name, bone) in names.iter().zip(&bones) {
            let parent = name
                .rsplit_once('/')
                .and_then(|(parent, _)| by_name.get(parent));
            if let Some(parent) = parent {
                parent.add(bone);
            }
        }
        if rest.len() >= names.len() {
            for (bone, matrix) in bones.iter().zip(rest) {
                set_matrix(bone, &row_major(matrix));
            }
        }
        let is_root = |bone: &&ObjectRef| bone.parent().is_none();
        let roots = bones.iter().filter(is_root).cloned().collect();
        Some(Joints {
            skeleton: Rc::new(RefCell::new(Skeleton::new(bones, Some(inverses)))),
            names: names.into_iter().map(str::to_string).collect(),
            roots,
        })
    }

    /// `_bindSkeletons()`.
    pub fn bind_skeletons(&self) {
        for skinned in &self.skinned {
            let path = skinned.skeleton.as_deref();
            let exact = path.and_then(|path| self.skeletons.get(path));
            let similar = || {
                let path = path?;
                let is_similar = |other: &str| path.contains(other) || other.contains(path);
                let mut skeletons = self.skeletons.iter();
                skeletons.find(|(other, _)| is_similar(other))
            };
            let first = || self.skeletons.iter().next();
            let joints = exact.or_else(|| Some(similar().or_else(first)?.1));
            let Some(joints) = joints else {
                let name = &skinned.mesh.borrow().name;
                eprintln!("THREE.USDLoader: No skeleton found for skinned mesh {name}");
                continue;
            };
            skinned.use_joints(&joints.names);
            for root in &joints.roots {
                skinned.mesh.add(root);
            }
            let skeleton = joints.skeleton.clone();
            SkinnedMesh::bind(&skinned.mesh, skeleton, Some(skinned.bind_matrix));
        }
    }
}

impl Skinned {
    /// Turns the mesh's own joint indices into the skeleton's.
    fn use_joints(&self, names: &[String]) {
        let index = |joint: &String| names.iter().position(|name| name == joint).unwrap_or(0);
        let indices: Vec<_> = self.joints.iter().map(index).collect();
        let object = self.mesh.borrow();
        let geometry = object.skinned_mesh().map(SkinnedMesh::geometry);
        let Some(attribute) = geometry.and_then(|geometry| geometry.get_attribute("skinIndex"))
        else {
            return;
        };
        let mut array = attribute.data_mut();
        for i in 0..array.len() {
            if let Some(&joint) = indices.get(array.get(i) as usize) {
                array.set(i, joint as f64);
            }
        }
    }
}
