//! `<node>`: its transforms, and what is in it.

use super::skin::row_major;
use super::{first, floats, key, parse_id, reference, required};
use crate::error::Error;
use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::xml::XmlElement;
use crate::math::math_utils::deg_to_rad;
use crate::math::{Matrix4, Vector3};

/// The `sid`s of transforms that make a node a hierarchy, as Maya has them.
const PIVOTS: [&str; 6] = [
    "rotatePivot",
    "rotatePivotInverse",
    "rotatePivotTranslation",
    "scalePivot",
    "scalePivotInverse",
    "scalePivotTranslation",
];

/// One of a node's transforms.
#[derive(Clone)]
pub(super) enum Transform {
    Matrix(Matrix4),
    Translate(Vector3),
    /// The angle is in degrees.
    Rotate {
        axis: Vector3,
        angle: f64,
    },
    Scale(Vector3),
}

impl Transform {
    pub fn parse(element: &XmlElement) -> Option<Self> {
        let vector = || {
            let [x, y, z] = first(&floats(element));
            Vector3::new(x, y, z)
        };
        Some(match &*element.name {
            "matrix" => Self::Matrix(row_major(&floats(element))),
            "translate" => Self::Translate(vector()),
            "rotate" => Self::Rotate {
                axis: vector(),
                angle: first::<4>(&floats(element))[3],
            },
            "scale" => Self::Scale(vector()),
            _ => return None,
        })
    }

    /// Multiplies `matrix` by it.
    pub fn apply(&self, matrix: &mut Matrix4) {
        let mut step = Matrix4::identity();
        match self {
            Self::Matrix(transform) => step = *transform,
            Self::Translate(v) => {
                step.make_translation(v.x, v.y, v.z);
            }
            Self::Rotate { axis, angle } => {
                step.make_rotation_axis(axis, deg_to_rad(*angle));
            }
            Self::Scale(scale) => {
                matrix.scale(scale);
                return;
            }
        }
        matrix.multiply(&step);
    }
}

/// `<instance_geometry>` or `<instance_controller>`.
pub(super) struct Instance {
    pub id: String,
    /// The material of each symbol.
    pub materials: OrderedMap<String>,
    pub skeletons: Vec<String>,
}

impl Instance {
    /// `parseNodeInstance( xml )`.
    fn parse(element: &XmlElement) -> Result<Self, Error> {
        let mut instance = Self {
            id: reference(element, "url")?,
            materials: OrderedMap::default(),
            skeletons: Vec::new(),
        };
        for child in element.elements() {
            match &*child.name {
                "bind_material" => {
                    for material in child.descendants() {
                        if material.name == "instance_material" {
                            let target = parse_id(required(material, "target")?);
                            let symbol = key(material, "symbol");
                            instance.materials.set(symbol, target.to_string());
                        }
                    }
                }
                "skeleton" => {
                    let id = parse_id(&child.text_content()).to_string();
                    instance.skeletons.push(id);
                }
                _ => {}
            }
        }
        Ok(instance)
    }
}

pub(super) struct Node {
    pub name: String,
    pub sid: Option<String>,
    pub is_joint: bool,
    /// All its transforms.
    pub matrix: Matrix4,
    pub nodes: Vec<String>,
    pub cameras: Vec<String>,
    pub controllers: Vec<Instance>,
    pub lights: Vec<String>,
    pub geometries: Vec<Instance>,
    pub instances: Vec<String>,
    /// By `sid`.
    pub transforms: OrderedMap<Transform>,
    /// Their `sid`s in the order they apply.
    pub order: Vec<String>,
}

impl Node {
    /// `parseNode( xml )`, less the nodes in it.
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let mut node = Self {
            name: element.attribute("name").unwrap_or_default().to_string(),
            sid: element.attribute("sid").map(str::to_string),
            is_joint: element.attribute("type") == Some("JOINT"),
            matrix: Matrix4::identity(),
            nodes: Vec::new(),
            cameras: Vec::new(),
            controllers: Vec::new(),
            lights: Vec::new(),
            geometries: Vec::new(),
            instances: Vec::new(),
            transforms: OrderedMap::default(),
            order: Vec::new(),
        };
        for child in element.elements() {
            match &*child.name {
                "instance_camera" => node.cameras.push(reference(child, "url")?),
                "instance_controller" => node.controllers.push(Instance::parse(child)?),
                "instance_light" => node.lights.push(reference(child, "url")?),
                "instance_geometry" => node.geometries.push(Instance::parse(child)?),
                "instance_node" => node.instances.push(reference(child, "url")?),
                _ => {
                    if let Some(transform) = Transform::parse(child) {
                        transform.apply(&mut node.matrix);
                        let sid = key(child, "sid").to_string();
                        node.transforms.set(&*sid, transform);
                        node.order.push(sid);
                    }
                }
            }
        }
        Ok(node)
    }

    /// `hasPivotTransforms( nodeData )`.
    pub fn has_pivots(&self) -> bool {
        PIVOTS.iter().any(|sid| self.transforms.get(sid).is_some())
    }
}
