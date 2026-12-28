//! Port of `three.js/examples/jsm/loaders/BVHLoader.js` — Biovision motion
//! capture: one skeleton and the clip that animates it.
//!
//! Differences from three.js:
//!
//! - `load()` is synchronous, as every loader here;
//! - where three logs a malformed header and carries on with NaN or throws a
//!   `TypeError` further down, [`BvhLoader::parse`] returns the logged message
//!   as an [`Error::Model`]. An unknown channel is skipped without consuming a
//!   value, as upstream, but without its warning.

use super::loader::{decode_text, LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;

use crate::animation::{AnimationClip, KeyframeTrack};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::math::{Quaternion, Vector3};
use crate::objects::{Bone, Skeleton};

use super::js_text::{is_js_whitespace, parse_float, parse_int, split_whitespace_runs};

const LOADER: &str = "BVHLoader";

/// `BVHLoader.parse()`'s return value.
pub struct Bvh {
    /// The skeleton; `bones[ 0 ]` is the root to add to the scene, and end
    /// sites are bones named `ENDSITE`.
    pub skeleton: Skeleton,
    /// A clip named `animation`, with a `.position` and a `.quaternion` track
    /// per joint.
    pub clip: AnimationClip,
}

/// `new BVHLoader()`.
#[derive(Debug, Clone)]
pub struct BvhLoader {
    /// `loader.animateBonePositions`.
    pub animate_bone_positions: bool,
    /// `loader.animateBoneRotations`.
    pub animate_bone_rotations: bool,
}

/// `readNode()`'s node, in a list ordered as the file declares them.
struct Node<'a> {
    name: &'a str,
    parent: Option<usize>,
    /// `None` for an end site, which has no motion data.
    channels: Option<Vec<&'a str>>,
    offset: Vector3,
    positions: Vec<Vector3>,
    rotations: Vec<Quaternion>,
}

/// The non-empty lines of the file, trimmed.
struct Lines<'a, I: Iterator<Item = &'a str>>(I);

impl<'a, I: Iterator<Item = &'a str>> Lines<'a, I> {
    /// `nextLine( lines )`.
    fn next(&mut self) -> Result<&'a str, Error> {
        self.0
            .by_ref()
            .map(|line| line.trim_matches(is_js_whitespace))
            .find(|line| !line.is_empty())
            .ok_or_else(|| Error::model(LOADER, "Unexpected end of file."))
    }

    fn next_tokens(&mut self) -> Result<Vec<&'a str>, Error> {
        Ok(split_whitespace_runs(self.next()?))
    }

    /// The part of `readNode()` before its children.
    fn node(&mut self, first_line: &'a str, parent: Option<usize>) -> Result<Node<'a>, Error> {
        let tokens = split_whitespace_runs(first_line);
        let is = |i: usize, word: &str| tokens.get(i).is_some_and(|t| t.to_uppercase() == word);
        let end_site = is(0, "END") && is(1, "SITE");
        // bvh end sites have no name
        let name = if end_site {
            "ENDSITE"
        } else {
            tokens.get(1).copied().unwrap_or("")
        };

        if self.next()? != "{" {
            return Err(Error::model(LOADER, "Expected opening { after type & name"));
        }

        let tokens = self.next_tokens()?;
        if tokens[0] != "OFFSET" {
            return Err(Error::model(
                LOADER,
                format!("Expected OFFSET but got: {}", tokens[0]),
            ));
        }
        if tokens.len() != 4 {
            return Err(Error::model(LOADER, "Invalid number of values for OFFSET."));
        }
        let [x, y, z] = [1, 2, 3].map(|i| parse_float(tokens[i]));
        if x.is_nan() || y.is_nan() || z.is_nan() {
            return Err(Error::model(LOADER, "Invalid values of OFFSET."));
        }

        let channels = if end_site {
            None
        } else {
            let tokens = self.next_tokens()?;
            if tokens[0] != "CHANNELS" {
                return Err(Error::model(LOADER, "Expected CHANNELS definition."));
            }
            // `tokens.splice( 2, numChannels )`: NaN and negatives take none.
            let count = tokens.get(1).map_or(f64::NAN, |t| parse_int(t)) as usize;
            Some(tokens.into_iter().skip(2).take(count).collect())
        };

        Ok(Node {
            name,
            parent,
            channels,
            offset: Vector3::new(x, y, z),
            positions: Vec::new(),
            rotations: Vec::new(),
        })
    }

    /// `readNode()` for the root and everything under it.
    fn hierarchy(&mut self) -> Result<Vec<Node<'a>>, Error> {
        let first = self.next()?;
        let mut nodes = vec![self.node(first, None)?];
        let mut open = vec![0];
        while let Some(&parent) = open.last() {
            let line = self.next()?;
            if line == "}" {
                open.pop();
                continue;
            }
            if nodes[parent].channels.is_none() {
                return Err(Error::model(LOADER, "An End Site cannot have children."));
            }
            nodes.push(self.node(line, Some(parent))?);
            open.push(nodes.len() - 1);
        }
        Ok(nodes)
    }
}

/// `readFrameData()`: one keyframe for every joint, in file order.
fn read_frame_data(tokens: &[&str], nodes: &mut [Node]) -> Result<(), Error> {
    let mut data = tokens.iter();
    for node in nodes {
        let Some(channels) = &node.channels else {
            continue;
        };
        let mut position = Vector3::ZERO;
        let mut rotation = Quaternion::default();
        for &channel in channels {
            if !matches!(channel, "Xposition" | "Yposition" | "Zposition")
                && !matches!(channel, "Xrotation" | "Yrotation" | "Zrotation")
            {
                continue;
            }
            let value = data
                .next()
                .map(|token| parse_float(token))
                .ok_or_else(|| Error::model(LOADER, "A frame has fewer values than channels."))?;
            let axis = match channel.as_bytes()[0] {
                b'X' => Vector3::new(1.0, 0.0, 0.0),
                b'Y' => Vector3::new(0.0, 1.0, 0.0),
                _ => Vector3::new(0.0, 0.0, 1.0),
            };
            if channel.ends_with("rotation") {
                let mut quat = Quaternion::default();
                quat.set_from_axis_angle(&axis, value * std::f64::consts::PI / 180.0);
                rotation.multiply(&quat);
            } else {
                match channel.as_bytes()[0] {
                    b'X' => position.x = value,
                    b'Y' => position.y = value,
                    _ => position.z = value,
                }
            }
        }
        node.positions.push(position);
        node.rotations.push(rotation);
    }
    Ok(())
}

/// `toTHREEBone()`: the `Bone` hierarchy, listed in file order.
fn to_bones(nodes: &[Node]) -> Vec<ObjectRef> {
    let mut bones: Vec<ObjectRef> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let bone = Bone::named(node.name);
        bone.borrow_mut().position = node.offset;
        if let Some(parent) = node.parent {
            bones[parent].add(&bone);
        }
        bones.push(bone);
    }
    bones
}

/// A `Float32Array` store, which is what a `KeyframeTrack` keeps its keys in.
pub(super) fn fround(value: f64) -> f64 {
    f64::from(value as f32)
}

impl Default for BvhLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigureLoader for BvhLoader {
    type Output = Bvh;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Bvh, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| {
            self.parse(&decode_text(bytes))
        })
    }
}

impl BvhLoader {
    /// `new BVHLoader()`: animates both positions and rotations.
    pub fn new() -> Self {
        Self {
            animate_bone_positions: true,
            animate_bone_rotations: true,
        }
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Bvh, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> Result<Bvh, Error> {
        let mut lines = Lines(text.split(['\r', '\n']));

        // read model structure
        if lines.next()? != "HIERARCHY" {
            return Err(Error::model(LOADER, "HIERARCHY expected."));
        }
        let mut nodes = lines.hierarchy()?;

        // read motion data
        if lines.next()? != "MOTION" {
            return Err(Error::model(LOADER, "MOTION expected."));
        }
        let number = |token: Option<&&str>, read: fn(&str) -> f64, what: &str| {
            token
                .map(|token| read(token))
                .filter(|value| !value.is_nan())
                .ok_or_else(|| Error::model(LOADER, format!("Failed to read {what}.")))
        };
        let frames = number(lines.next_tokens()?.get(1), parse_int, "number of frames")?;
        let frame_time = number(lines.next_tokens()?.get(2), parse_float, "frame time")?;

        let mut times = Vec::new();
        for i in 0..frames as usize {
            read_frame_data(&lines.next_tokens()?, &mut nodes)?;
            times.push(fround(i as f64 * frame_time));
        }

        Ok(Bvh {
            skeleton: Skeleton::new(to_bones(&nodes), None),
            clip: self.to_animation(&nodes, &times)?,
        })
    }

    /// `toTHREEAnimation( bones )`.
    fn to_animation(&self, nodes: &[Node], times: &[f64]) -> Result<AnimationClip, Error> {
        let mut tracks = Vec::new();
        for node in nodes.iter().filter(|node| node.channels.is_some()) {
            if self.animate_bone_positions {
                // the animation system animates the position property, so the
                // joint offset is added to all values
                let values = node.positions.iter().flat_map(|p| {
                    let o = &node.offset;
                    [p.x + o.x, p.y + o.y, p.z + o.z].map(fround)
                });
                tracks.push(KeyframeTrack::vector(
                    &format!("{}.position", node.name),
                    times.to_vec(),
                    values.collect(),
                    None,
                )?);
            }
            if self.animate_bone_rotations {
                let values = node.rotations.iter();
                tracks.push(KeyframeTrack::quaternion(
                    &format!("{}.quaternion", node.name),
                    times.to_vec(),
                    values
                        .flat_map(|q| [q.x, q.y, q.z, q.w].map(fround))
                        .collect(),
                    None,
                )?);
            }
        }
        Ok(AnimationClip::from_tracks("animation", tracks))
    }
}
