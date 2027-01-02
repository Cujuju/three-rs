//! `<skin>`: the joints of a mesh and which of them move each vertex.

use super::geometry::{Input, SkinSources, Source};
use super::{at, error, first, floats, ints, key, reference};
use crate::error::Error;
use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::xml::XmlElement;
use crate::math::Matrix4;

/// How many joints move a vertex.
pub(super) const BONE_LIMIT: usize = 4;

#[derive(Default)]
struct VertexWeights {
    inputs: OrderedMap<Input>,
    vcount: Vec<f64>,
    v: Vec<f64>,
}

pub(super) struct Skin {
    bind_shape_matrix: Option<Vec<f64>>,
    sources: OrderedMap<Source>,
    /// The source of each semantic of `<joints>`.
    joints: OrderedMap<String>,
    vertex_weights: VertexWeights,
}

/// A joint's name, and the inverse of its matrix when the skin was bound.
pub(super) struct SkinJoint {
    pub name: String,
    pub inverse: Matrix4,
}

/// `buildSkin( data )`'s result.
pub(super) struct SkinBuild {
    pub joints: Vec<SkinJoint>,
    pub bind_matrix: Matrix4,
    pub sources: SkinSources,
}

/// `new Matrix4().fromArray( values ).transpose()`.
pub(super) fn row_major(values: &[f64]) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix.from_array(&first::<16>(values), 0);
    matrix.transpose();
    matrix
}

impl Skin {
    /// `parseSkin( xml )`.
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let mut skin = Self {
            bind_shape_matrix: None,
            sources: OrderedMap::default(),
            joints: OrderedMap::default(),
            vertex_weights: VertexWeights::default(),
        };
        for child in element.elements() {
            let inputs = child.elements().filter(|input| input.name == "input");
            match &*child.name {
                "bind_shape_matrix" => skin.bind_shape_matrix = Some(floats(child)),
                "source" => skin.sources.set(key(child, "id"), Source::parse(child)),
                "joints" => {
                    skin.joints = OrderedMap::default();
                    for input in inputs {
                        let source = reference(input, "source")?;
                        skin.joints.set(key(input, "semantic"), source);
                    }
                }
                "vertex_weights" => {
                    let mut weights = VertexWeights::default();
                    for input in inputs {
                        let semantic = key(input, "semantic");
                        weights.inputs.set(semantic, Input::parse(input)?);
                    }
                    for list in child.elements() {
                        match &*list.name {
                            "vcount" => weights.vcount = ints(list),
                            "v" => weights.v = ints(list),
                            _ => {}
                        }
                    }
                    skin.vertex_weights = weights;
                }
                _ => {}
            }
        }
        Ok(skin)
    }

    fn source(&self, id: Option<&String>, semantic: &str) -> Result<&Source, Error> {
        let source = id.and_then(|id| self.sources.get(id));
        source.ok_or_else(|| error(format!("a skin has no {semantic} source")))
    }

    /// `buildSkin( data )`.
    pub fn build(&self) -> Result<SkinBuild, Error> {
        let VertexWeights { inputs, vcount, v } = &self.vertex_weights;
        let input = |semantic: &str| {
            let input = inputs.get(semantic);
            input.ok_or_else(|| error(format!("a skin's weights have no {semantic} input")))
        };
        let joint_offset = input("JOINT")?.offset;
        let weight = input("WEIGHT")?;
        let weights = self.source(Some(&weight.source), "WEIGHT")?;

        let mut indices: Vec<f64> = Vec::new();
        let mut values: Vec<f64> = Vec::new();
        let mut start = 0;
        for &count in vcount {
            let mut influences = Vec::new();
            for _ in 0..count as usize {
                let joint = at(v, (start + joint_offset) as f64);
                let value = at(&weights.array, at(v, (start + weight.offset) as f64));
                if joint.is_nan() || value.is_nan() {
                    return Err(error("a skin names a joint or weight it does not have"));
                }
                influences.push((joint, value));
                // As in three, whatever the inputs' offsets.
                start += 2;
            }
            influences.sort_by(|(_, a), (_, b)| b.total_cmp(a));
            influences.resize(BONE_LIMIT, (0.0, 0.0));
            indices.extend(influences.iter().map(|(joint, _)| joint));
            values.extend(influences.iter().map(|(_, weight)| weight));
        }

        let names = self.source(self.joints.get("JOINT"), "JOINT")?;
        let inverses = self.source(self.joints.get("INV_BIND_MATRIX"), "INV_BIND_MATRIX")?;
        let joints = names.names.iter().enumerate().map(|(i, name)| {
            let start = i as f64 * inverses.stride;
            let values: [f64; 16] = std::array::from_fn(|k| at(&inverses.array, start + k as f64));
            SkinJoint {
                name: name.clone(),
                inverse: row_major(&values),
            }
        });
        let matrix = self.bind_shape_matrix.as_deref();
        let four = |array| Source {
            array,
            names: Vec::new(),
            stride: BONE_LIMIT as f64,
        };
        Ok(SkinBuild {
            joints: joints.collect(),
            bind_matrix: matrix.map_or_else(Matrix4::identity, row_major),
            sources: SkinSources {
                indices: four(indices),
                weights: four(values),
            },
        })
    }
}
