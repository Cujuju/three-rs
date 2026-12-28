//! Joints that move the nodes they are bound to.

use std::collections::HashMap;

use super::library::Library;
use super::node::Transform;
use super::{children, error, first, float, floats, key, reference, required};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::loaders::js_object::JsObject;
use crate::loaders::xml::XmlElement;
use crate::math::{Matrix4, Vector3};

/// How a joint moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColladaJointType {
    /// Around its axis, by degrees.
    Revolute,
    /// Along its axis.
    Prismatic,
}

/// `kinematics.joints[ index ]`.
#[derive(Clone, Debug, PartialEq)]
pub struct ColladaJoint {
    /// The scoped id of its axis.
    pub sid: Option<String>,
    /// The name of its axis.
    pub name: String,
    /// What it moves around or along.
    pub axis: Vector3,
    /// `limits.min`.
    pub min: f64,
    /// `limits.max`.
    pub max: f64,
    /// How it moves.
    pub joint_type: ColladaJointType,
    /// Whether its limits leave it no room, so that it cannot be set.
    pub is_static: bool,
    /// Its value to start with.
    pub zero_position: f64,
    /// Halfway between its limits.
    pub middle_position: f64,
}

/// `parseKinematicsJoint( xml )`.
pub(super) fn joint(element: &XmlElement) -> Result<Option<ColladaJoint>, Error> {
    let mut joint = None;
    for child in element.elements() {
        joint = Some(match &*child.name {
            "prismatic" => joint_axis(child, ColladaJointType::Prismatic)?,
            "revolute" => joint_axis(child, ColladaJointType::Revolute)?,
            _ => continue,
        });
    }
    Ok(joint)
}

/// `parseKinematicsJointParameter( xml )`.
fn joint_axis(element: &XmlElement, joint_type: ColladaJointType) -> Result<ColladaJoint, Error> {
    let mut axis = Vector3::default();
    let (mut min, mut max) = (0.0, 0.0);
    for child in element.elements() {
        match &*child.name {
            "axis" => {
                let [x, y, z] = first(&floats(child));
                axis = Vector3::new(x, y, z);
            }
            "limits" => {
                let limit = |name: &str| {
                    let descendants = child.descendants();
                    let limit = descendants.iter().find(|limit| limit.name == name);
                    let limit = limit.ok_or_else(|| error(format!("a joint has no {name}")))?;
                    Ok::<_, Error>(float(limit))
                };
                (min, max) = (limit("min")?, limit("max")?);
            }
            _ => {}
        }
    }
    Ok(ColladaJoint {
        sid: element.attribute("sid").map(str::to_string),
        name: element.attribute("name").unwrap_or_default().to_string(),
        axis,
        min,
        max,
        joint_type,
        is_static: min >= max,
        zero_position: 0.0,
        middle_position: (min + max) / 2.0,
    })
}

/// `parseKinematicsModel( xml )`: its joints. The links only end up in the
/// library three returns.
pub(super) fn model(
    element: &XmlElement,
    library: &JsObject<Option<ColladaJoint>>,
) -> Result<JsObject<Option<ColladaJoint>>, Error> {
    let mut joints = JsObject::default();
    let techniques = children(element, "technique_common");
    for child in techniques.flat_map(|technique| technique.elements()) {
        let joint = match &*child.name {
            "joint" => joint(child)?,
            "instance_joint" => library.get(&reference(child, "url")?).cloned().flatten(),
            _ => continue,
        };
        joints.set(key(child, "sid"), joint);
    }
    Ok(joints)
}

/// A `<bind_joint_axis>`: the transform a joint stands for.
struct JointBinding {
    /// The transform's `sid`.
    target: String,
    joint: String,
}

/// An `<instance_kinematics_scene>`.
pub(super) struct KinematicsScene {
    bindings: Vec<JointBinding>,
}

/// The last piece of a path.
fn last_piece<'a>(path: &'a str, separator: &str) -> &'a str {
    path.rsplit(separator).next().unwrap_or(path)
}

impl KinematicsScene {
    /// `parseKinematicsScene( xml )`.
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let bindings = children(element, "bind_joint_axis").map(|binding| {
            let mut joint = "undefined".to_string();
            for axis in children(binding, "axis") {
                let descendants = axis.descendants();
                let param = descendants.iter().find(|param| param.name == "param");
                let param = param.ok_or_else(|| error("a bound axis has no <param>"))?;
                // "…inst_⟨joint⟩_axis…"
                let axis = param.text_content();
                let axis = last_piece(&axis, "inst_");
                let mut index = axis.split("axis").next().unwrap_or(axis).to_string();
                index.pop();
                joint = index;
            }
            Ok(JointBinding {
                target: last_piece(required(binding, "target")?, "/").to_string(),
                joint,
            })
        });
        Ok(Self {
            bindings: bindings.collect::<Result<_, Error>>()?,
        })
    }
}

/// The element that has a child whose `sid` is this, the first there is.
fn parent_of<'a>(element: &'a XmlElement, sid: &str) -> Option<&'a XmlElement> {
    element.elements().find_map(|child| {
        if child.attribute("sid") == Some(sid) {
            Some(element)
        } else {
            parent_of(child, sid)
        }
    })
}

/// A node a joint moves.
struct BoundNode {
    object: ObjectRef,
    /// The node's transforms, with their `sid`s.
    transforms: Vec<(Option<String>, Transform)>,
    joint: ColladaJoint,
    position: f64,
}

/// `collada.kinematics`: the joints of the file's model.
pub struct ColladaKinematics {
    joints: Vec<(String, ColladaJoint)>,
    bound: HashMap<String, BoundNode>,
}

impl ColladaKinematics {
    /// `setupKinematics()`: the first model, in the first visual scene.
    pub(super) fn new(
        library: &Library,
        root: &XmlElement,
        visual_scene: impl FnOnce(&str) -> Option<ObjectRef>,
    ) -> Result<Option<Self>, Error> {
        let model = library.kinematics_models.iter().next();
        let scene = library.kinematics_scenes.iter().next();
        let (Some((_, model)), Some((_, scene))) = (model, scene) else {
            return Ok(None);
        };
        let visual = library.visual_scenes.iter().next();
        let visual = visual.and_then(|(id, _)| visual_scene(id));
        let visual = visual.ok_or_else(|| error("there is no visual scene"))?;

        let mut bound = HashMap::new();
        for JointBinding { target, joint: id } in &scene.bindings {
            let Some(element) = parent_of(root, target) else {
                continue;
            };
            let Some(name) = element.attribute("name") else {
                continue;
            };
            let transforms = transforms(root, element);
            let mut objects = Vec::new();
            visual.traverse(&mut |object| {
                if object.borrow().name == name {
                    objects.push(object.clone());
                }
            });
            let Some(object) = objects.pop() else {
                continue;
            };
            let joint = model.get(id).cloned().flatten();
            let joint = joint.ok_or_else(|| error(format!("there is no joint \"{id}\"")))?;
            let node = BoundNode {
                object,
                transforms,
                position: joint.zero_position,
                joint,
            };
            bound.insert(id.clone(), node);
        }
        let joints = model
            .iter()
            .filter_map(|(id, joint)| Some((id.to_string(), joint.clone()?)));
        Ok(Some(Self {
            joints: joints.collect(),
            bound,
        }))
    }

    /// `kinematics.joints`: every joint of the model and its index. Those a
    /// node is bound to have a [`joint_value`](Self::joint_value).
    pub fn joints(&self) -> impl Iterator<Item = (&str, &ColladaJoint)> {
        self.joints.iter().map(|(index, joint)| (&**index, joint))
    }

    /// `kinematics.getJointValue( jointIndex )`.
    pub fn joint_value(&self, index: &str) -> Option<f64> {
        let node = self.bound.get(index);
        if node.is_none() {
            eprintln!("THREE.ColladaLoader: Joint {index} doesn't exist.");
        }
        node.map(|node| node.position)
    }

    /// `kinematics.setJointValue( jointIndex, value )`. A value outside of the
    /// joint's limits is reported and not set.
    pub fn set_joint_value(&mut self, index: &str, value: f64) {
        let Some(node) = self.bound.get_mut(index) else {
            eprintln!("THREE.ColladaLoader: Joint {index} does not exist.");
            return;
        };
        let joint = &node.joint;
        let (min, max) = (joint.min, joint.max);
        if value > max || value < min {
            eprintln!("THREE.ColladaLoader: Joint {index} value {value} outside of limits (min: {min}, max: {max}).");
            return;
        }
        if joint.is_static {
            eprintln!("THREE.ColladaLoader: Joint {index} is static.");
            return;
        }
        let movement = match joint.joint_type {
            ColladaJointType::Revolute => Transform::Rotate {
                axis: joint.axis,
                angle: value,
            },
            ColladaJointType::Prismatic => {
                let [x, y, z] = joint.axis.to_array().map(|v| v * value);
                Transform::Translate(Vector3::new(x, y, z))
            }
        };
        let mut matrix = Matrix4::identity();
        for (sid, transform) in &node.transforms {
            let sid = sid.as_deref().unwrap_or_default();
            let is_joint = !sid.is_empty() && sid.contains(index);
            let transform = if is_joint { &movement } else { transform };
            transform.apply(&mut matrix);
        }
        super::composer::set_matrix(&node.object, &matrix);
        node.position = value;
    }
}

/// `buildTransformList( node )`, of the first element with the node's id.
fn transforms(root: &XmlElement, node: &XmlElement) -> Vec<(Option<String>, Transform)> {
    let descendants = root.descendants();
    let same = |id| descendants.iter().find(|e| e.attribute("id") == Some(id));
    let node = node.attribute("id").and_then(same).map_or(node, |e| &***e);
    let transforms = node.elements().filter_map(|child| {
        let sid = child.attribute("sid").map(str::to_string);
        Some((sid, Transform::parse(child)?))
    });
    transforms.collect()
}
