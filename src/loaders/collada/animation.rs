//! `<animation>` and `<animation_clip>`.

use super::geometry::Source;
use super::{children, error, key, parse_id, reference, required};
use crate::error::Error;
use crate::loaders::obj_loader::parse_float;
use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::pcd_loader::parse_int_auto;
use crate::loaders::xml::XmlElement;

/// A `<channel>`: what a sampler's output goes to.
struct Channel {
    node: String,
    /// Of the transform in the node.
    sid: String,
    /// One component of it: `X`, `ANGLE`.
    member: String,
    /// The column and row of a matrix's.
    indices: Option<Vec<f64>>,
    sampler: String,
}

impl Channel {
    /// `parseAnimationChannel( xml )`, after the SID addressing syntax.
    fn parse(element: &XmlElement) -> Result<Self, Error> {
        let target = required(element, "target")?;
        let mut parts = target.split('/');
        let node = parts.next().unwrap_or_default().to_string();
        let sid = parts.next();
        let sid = sid.ok_or_else(|| error(format!("nothing is at \"{target}\"")))?;
        let mut member = "";
        let mut indices = None;
        let mut name = sid;
        if sid.contains('.') {
            let mut parts = sid.split('.');
            name = parts.next().unwrap_or_default();
            member = parts.next().unwrap_or_default();
        } else if sid.contains('(') {
            let mut parts = sid.split('(');
            name = parts.next().unwrap_or_default();
            indices = Some(
                parts
                    .map(|i| parse_int_auto(&i.replacen(')', "", 1)))
                    .collect(),
            );
        }
        let member = if member.is_empty() { "default" } else { member };
        Ok(Self {
            node,
            sid: name.to_string(),
            member: member.to_string(),
            indices,
            sampler: reference(element, "source")?,
        })
    }
}

/// The keys of one component of a transform, or of all of them.
#[derive(Clone)]
pub(super) struct Curve {
    pub times: Vec<f64>,
    pub values: Vec<f64>,
    pub stride: f64,
    pub indices: Option<Vec<f64>>,
    /// `STEP`, `LINEAR` or `BEZIER` for each key.
    pub interpolation: Option<Vec<String>>,
    pub in_tangent: Option<Vec<f64>>,
    pub out_tangent: Option<Vec<f64>>,
    pub tangent_stride: f64,
}

/// The curves of a transform, by component.
pub(super) type Curves = OrderedMap<Curve>;
/// Those of a node, by the transform's `sid`.
pub(super) type NodeCurves = OrderedMap<Curves>;

pub(super) struct Animation {
    sources: OrderedMap<Source>,
    /// The source of each semantic.
    samplers: OrderedMap<OrderedMap<String>>,
    /// By target.
    channels: OrderedMap<Channel>,
}

impl Animation {
    /// `parseAnimation( xml )`, less the animations in it.
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let mut animation = Self {
            sources: OrderedMap::default(),
            samplers: OrderedMap::default(),
            channels: OrderedMap::default(),
        };
        for child in element.elements() {
            match &*child.name {
                "source" => {
                    let source = Source::parse(child);
                    animation.sources.set(key(child, "id"), source);
                }
                "sampler" => {
                    let mut inputs = OrderedMap::default();
                    for input in children(child, "input") {
                        inputs.set(key(input, "semantic"), reference(input, "source")?);
                    }
                    animation.samplers.set(key(child, "id"), inputs);
                }
                "channel" => {
                    let channel = Channel::parse(child)?;
                    animation.channels.set(key(child, "target"), channel);
                }
                _ => {}
            }
        }
        Ok(animation)
    }

    /// `aggregateAnimationChannels()`: the curves by the node they move.
    pub fn curves(&self) -> Result<OrderedMap<NodeCurves>, Error> {
        let mut nodes = OrderedMap::<NodeCurves>::default();
        for (target, channel) in self.channels.for_in() {
            let missing = |what: &str| error(format!("the channel to \"{target}\" has no {what}"));
            let sampler = self.samplers.get(&channel.sampler);
            let sampler = sampler.ok_or_else(|| missing("sampler"))?;
            let source = |semantic: &str| self.sources.get(sampler.get(semantic)?);
            let input = source("INPUT").ok_or_else(|| missing("input"))?;
            let output = source("OUTPUT").ok_or_else(|| missing("output"))?;
            let in_tangent = source("IN_TANGENT");
            let curve = Curve {
                times: input.array.clone(),
                values: output.array.clone(),
                stride: output.stride,
                indices: channel.indices.clone(),
                interpolation: source("INTERPOLATION").map(|source| source.names.clone()),
                in_tangent: in_tangent.map(|source| source.array.clone()),
                out_tangent: source("OUT_TANGENT").map(|source| source.array.clone()),
                tangent_stride: in_tangent.map_or(0.0, |source| source.stride),
            };
            let curves = nodes.or_default(&channel.node).or_default(&channel.sid);
            curves.set(&*channel.member, curve);
        }
        Ok(nodes)
    }
}

/// An `<animation_clip>`.
pub(super) struct Clip {
    pub name: String,
    pub start: f64,
    pub end: f64,
    /// The animations in it.
    pub animations: Vec<String>,
}

impl Clip {
    /// `parseAnimationClip( xml )`.
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let attribute = |name| element.attribute(name).filter(|value| !value.is_empty());
        let time = |name| attribute(name).map_or(0.0, parse_float);
        let animations = children(element, "instance_animation").map(|instance| {
            let url = required(instance, "url")?;
            Ok(parse_id(url).to_string())
        });
        Ok(Self {
            name: attribute("id").unwrap_or("default").to_string(),
            start: time("start"),
            end: time("end"),
            animations: animations.collect::<Result<_, Error>>()?,
        })
    }
}
