//! `AnimationParser`.

use std::collections::{BTreeMap, HashMap};

use super::model::Models;
use super::rotation::{self, RotationTrack};
use super::transform::vector;
use super::tree::{error, Connections, File, Id, Node, Property, Relations};
use crate::animation::property_binding::sanitize_node_name;
use crate::animation::{AnimationClip, KeyframeTrack};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::math::{EulerOrder, Matrix4, Quaternion, Vector3};

/// `KTime` units in a second.
const TIME_SCALE: f64 = 46_186_158_000.0;

/// `animationCurve`.
#[derive(Clone, Debug, Default)]
pub(super) struct Curve {
    pub times: Vec<f64>,
    pub values: Vec<f64>,
}

/// `curveNode`: the curves of one property.
#[derive(Default)]
struct CurveNode {
    attribute: String,
    axes: [Option<Curve>; 3],
    morph: Option<Curve>,
}

impl CurveNode {
    fn has_axes(&self) -> bool {
        self.axes.iter().any(Option::is_some)
    }
}

/// What an animated model has before the animation.
struct Initial {
    matrix: Matrix4,
    euler_order: Option<EulerOrder>,
    rotation: [f64; 3],
}

pub(super) struct AnimationParser<'a> {
    file: &'a File,
    scene: &'a ObjectRef,
    initial: HashMap<Id, Initial>,
    models: &'a Models,
    trim: bool,
}

/// A track's times and values as three's `Float32Array`s keep them.
fn round(values: Vec<f64>) -> Vec<f64> {
    values.into_iter().map(|v| f64::from(v as f32)).collect()
}

fn model_name(node: &Node) -> String {
    let name = node.attr_name.as_deref();
    name.map_or_else(String::new, sanitize_node_name)
}

fn property_parent(connections: &Connections, id: Id) -> Result<Option<Id>, Error> {
    connections.of(id).map(Relations::property_parent)
}

impl<'a> AnimationParser<'a> {
    pub fn new(file: &'a File, scene: &'a ObjectRef, models: &'a Models, trim: bool) -> Self {
        let mut initial = HashMap::new();
        scene.traverse(&mut |object| {
            let Some(tag) = models.tag(object) else {
                return;
            };
            // Of a bone and its copies, the last has the matrix.
            let entry = initial.entry(tag.id).or_insert_with(|| Initial {
                matrix: Matrix4::identity(),
                euler_order: None,
                rotation: [0.0; 3],
            });
            entry.matrix = object.borrow().matrix;
            if let Some(transform) = &tag.transform {
                entry.euler_order = transform.euler_order;
                entry.rotation = transform.rotation.unwrap_or(entry.rotation);
            }
        });
        Self {
            file,
            scene,
            initial,
            models,
            trim,
        }
    }

    /// `parse()`.
    pub fn parse(&self) -> Result<Vec<AnimationClip>, Error> {
        // Without curves there is nothing animated.
        if self.file.class("AnimationCurve").next().is_none() {
            return Ok(Vec::new());
        }
        let curve_nodes = self.curve_nodes()?;
        let stacks = self.file.class("AnimationStack");
        stacks
            .map(|(id, stack)| self.clip(id, stack, &curve_nodes))
            .collect()
    }

    /// `parseAnimationCurveNodes()` and `parseAnimationCurves()`.
    fn curve_nodes(&self) -> Result<HashMap<Id, CurveNode>, Error> {
        let mut nodes = HashMap::new();
        for (id, node) in self.file.class("AnimationCurveNode") {
            let attribute = node.attr_name.as_deref();
            let attribute = attribute.ok_or_else(|| error("An animated property has no name"))?;
            if attribute.contains(['S', 'R', 'T']) || attribute.contains("DeformPercent") {
                let node = CurveNode {
                    attribute: attribute.to_string(),
                    ..CurveNode::default()
                };
                nodes.insert(id, node);
            }
        }
        for (id, node) in self.file.class("AnimationCurve") {
            let times = node.numbers("KeyTime")?;
            let curve = Curve {
                times: times.iter().map(|time| time / TIME_SCALE).collect(),
                values: node.numbers("KeyValueFloat")?.to_vec(),
            };
            let Some(relations) = self.file.connections.get(id) else {
                continue;
            };
            let Some((parent, relationship)) = relations.parents.first() else {
                return Err(error("An animation curve has no parent"));
            };
            // three throws for the curves of a property that is neither a
            // transform nor a morph target, such as a light's color.
            let Some(node) = nodes.get_mut(parent) else {
                continue;
            };
            let relationship = relationship.as_deref().unwrap_or_default();
            if let Some(axis) = ['X', 'Y', 'Z']
                .iter()
                .position(|&a| relationship.contains(a))
            {
                node.axes[axis] = Some(curve);
            } else if relationship.contains("DeformPercent") {
                node.morph = Some(curve);
            }
        }
        Ok(nodes)
    }

    /// `parseAnimStacks()` and `addClip()`, for one stack.
    fn clip(
        &self,
        id: Id,
        stack: &Node,
        curve_nodes: &HashMap<Id, CurveNode>,
    ) -> Result<AnimationClip, Error> {
        let children = &self.file.connections.of(id)?.children;
        if children.len() > 1 {
            eprintln!("THREE.FBXLoader: Encountered an animation stack with multiple layers, this is currently not supported. Ignoring subsequent layers.");
        }
        let layer = children.first().map(|child| child.0);
        let layer = layer.filter(|&id| self.file.object("AnimationLayer", id).is_some());
        let layer = layer.ok_or_else(|| error("An animation stack has no layer"))?;
        let mut tracks = Vec::new();
        for &(id, _) in &self.file.connections.of(layer)?.children {
            if let Some(node) = curve_nodes.get(&id) {
                tracks.extend(self.track(id, node)?);
            }
        }
        let time = |key: &str| {
            let property = stack.property(key);
            property.map_or(0.0, Property::number) / TIME_SCALE
        };
        let (start, stop) = (time("LocalStart"), time("LocalStop"));
        if self.trim && stop > start {
            tracks.retain_mut(|track| trim(track, start, stop));
        }
        let name = stack.attr_name.as_deref().unwrap_or_default();
        Ok(AnimationClip::from_tracks(name, tracks))
    }

    /// `parseAnimationLayers()` and `generateTracks()`, for one curve node.
    fn track(&self, id: Id, node: &CurveNode) -> Result<Option<KeyframeTrack>, Error> {
        if !node.has_axes() {
            return match &node.morph {
                Some(curve) => self.morph_track(id, node, curve),
                None => Ok(None),
            };
        }
        let Some(model_id) = property_parent(&self.file.connections, id)? else {
            return Ok(None);
        };
        let Some(model) = self.file.object("Model", model_id) else {
            eprintln!("THREE.FBXLoader: Encountered a unused curve. {}", id.key());
            return Ok(None);
        };
        let name = model_name(model);
        let initial = self.initial.get(&model_id);
        let vector_track = |of: fn(Vector3, Vector3) -> Vector3, property: &str| {
            let (mut position, mut scale) = (Vector3::default(), Vector3::default());
            let matrix = initial.map_or_else(Matrix4::identity, |initial| initial.matrix);
            matrix.decompose(&mut position, &mut Quaternion::default(), &mut scale);
            let times = merged_times(&node.axes);
            let values = track_values(&times, &node.axes, of(position, scale).to_array());
            let name = format!("{name}.{property}");
            KeyframeTrack::vector(&name, round(times), round(values), None).map(Some)
        };
        match &*node.attribute {
            "T" => vector_track(|position, _| position, "position"),
            "S" => vector_track(|_, scale| scale, "scale"),
            "R" => {
                let track = RotationTrack {
                    pre_rotation: vector(model, "PreRotation")?,
                    post_rotation: vector(model, "PostRotation")?,
                    euler_order: initial.and_then(|initial| initial.euler_order),
                    initial: initial.map_or([0.0; 3], |initial| initial.rotation),
                };
                let times = merged_times(&node.axes);
                if times.is_empty() {
                    return Ok(None);
                }
                let (times, values) = rotation::track(&track, &node.axes, times)?;
                let name = format!("{name}.quaternion");
                KeyframeTrack::quaternion(&name, round(times), round(values), None).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// `generateMorphTrack( rawTracks )`.
    fn morph_track(
        &self,
        id: Id,
        node: &CurveNode,
        curve: &Curve,
    ) -> Result<Option<KeyframeTrack>, Error> {
        let connections = &self.file.connections;
        let Some(deformer) = property_parent(connections, id)? else {
            return Ok(None);
        };
        let morpher = connections.of(deformer)?.first_parent()?;
        let geometry = connections.of(morpher)?.first_parent()?;
        let model = connections.of(geometry)?.first_parent()?;
        let model = model_name(self.file.require("Model", model)?);
        let target = &self.file.require("Deformer", deformer)?.attr_name;
        if node.attribute != "DeformPercent" {
            return Ok(None);
        }
        let object = self.scene.get_object_by_name(&model);
        let names = object.and_then(|object| {
            let mut meshes = self.models.morph_names.iter();
            meshes.find(|(mesh, _)| ObjectRef::ptr_eq(mesh, &object))
        });
        let (_, names) = names.ok_or_else(|| error("An animated mesh has no morph targets"))?;
        let index = names.iter().rposition(|name| Some(name) == target.as_ref());
        let index = index.ok_or_else(|| error("An animated morph target is missing"))?;
        let values = curve.values.iter().map(|value| value / 100.0).collect();
        let name = format!("{model}.morphTargetInfluences[{index}]");
        KeyframeTrack::number(&name, round(curve.times.clone()), round(values), None).map(Some)
    }
}

/// `trimTracks( tracks, startTime, endTime )`: whether any key is left.
fn trim(track: &mut KeyframeTrack, start: f64, end: f64) -> bool {
    // Against the track's own precision, to keep keys right on the limits.
    let (start, end) = (f64::from(start as f32), f64::from(end as f32));
    let stride = track.get_value_size();
    let (mut times, mut values) = (Vec::new(), Vec::new());
    for (i, &time) in track.times.iter().enumerate() {
        if !(time < start || time > end) {
            times.push(time - start);
            let key = track.values.iter().skip(i * stride).take(stride);
            values.extend(key.copied());
        }
    }
    if times.is_empty() {
        return false;
    }
    track.times = round(times);
    track.values = values;
    true
}

/// `getTimesForAllAxes( curves )`.
fn merged_times(axes: &[Option<Curve>; 3]) -> Vec<f64> {
    let mut times: Vec<f64> = axes
        .iter()
        .flatten()
        .flat_map(|c| &c.times)
        .copied()
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    times
}

/// `getKeyframeTrackValues( times, curves, initialValue )`: an axis without a
/// key at some time keeps its last value.
fn track_values(times: &[f64], axes: &[Option<Curve>; 3], initial: [f64; 3]) -> Vec<f64> {
    let keys = axes.each_ref().map(|curve| {
        let mut keys = BTreeMap::new();
        if let Some(curve) = curve {
            for (i, time) in curve.times.iter().enumerate() {
                let value = curve.values.get(i).copied().unwrap_or(f64::NAN);
                keys.entry(time_key(*time)).or_insert(value);
            }
        }
        keys
    });
    let mut last = initial;
    let mut values = Vec::with_capacity(times.len() * 3);
    for time in times {
        for (last, keys) in last.iter_mut().zip(&keys) {
            if let Some(&value) = keys.get(&time_key(*time)) {
                *last = value;
            }
        }
        values.extend(last);
    }
    values
}

/// Equal for the times that are `===`.
fn time_key(time: f64) -> u64 {
    (time + 0.0).to_bits()
}
