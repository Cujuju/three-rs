//! `_buildAnimations()`: clips from time samples.

use super::composer::Composer;
use super::error;
use super::stage::name_of;
use super::transform::{components, euler, matrix4, MATRIX_VALUES};
use super::value::{at, SpecType, TimeSamples, Value};
use crate::animation::{AnimationBlendMode, AnimationClip, KeyframeTrack};
use crate::error::Error;
use crate::math::{EulerOrder, Quaternion, Vector3};

#[derive(Clone, Copy)]
enum Kind {
    Position,
    Quaternion,
    Scale,
}

/// The keys of a track.
#[derive(Default)]
struct Keys {
    times: Vec<f64>,
    values: Vec<f64>,
}

/// `new Float32Array( values )`.
fn single(values: Vec<f64>) -> Vec<f64> {
    values.into_iter().map(|v| f64::from(v as f32)).collect()
}

fn clip(name: &str, tracks: Vec<KeyframeTrack>) -> AnimationClip {
    AnimationClip::new(name, -1.0, tracks, AnimationBlendMode::Normal)
}

fn quaternion(angles: [f64; 3]) -> [f64; 4] {
    let mut turn = Quaternion::default();
    turn.set_from_euler(&euler(EulerOrder::ZYX, angles));
    [turn.x, turn.y, turn.z, turn.w]
}

impl Kind {
    fn size(self) -> usize {
        match self {
            Self::Quaternion => 4,
            Self::Position | Self::Scale => 3,
        }
    }

    /// Adds the track, unless it has no keys.
    fn track(self, object: &str, keys: Keys, to: &mut Vec<KeyframeTrack>) -> Result<(), Error> {
        if keys.times.is_empty() {
            return Ok(());
        }
        let (times, values) = (single(keys.times), single(keys.values));
        to.push(match self {
            Self::Position => {
                KeyframeTrack::vector(&format!("{object}.position"), times, values, None)?
            }
            Self::Quaternion => {
                KeyframeTrack::quaternion(&format!("{object}.quaternion"), times, values, None)?
            }
            Self::Scale => KeyframeTrack::vector(&format!("{object}.scale"), times, values, None)?,
        });
        Ok(())
    }
}

impl Composer<'_> {
    pub fn animations(&self) -> Result<Vec<AnimationClip>, Error> {
        let mut clips = Vec::new();
        let mut tracks = Vec::new();
        for (path, spec) in &self.stage.paths {
            if spec.spec_type != SpecType::Prim {
                continue;
            }
            match spec.type_name() {
                "SkelAnimation" => clips.extend(self.skeletal_clip(path)?),
                "Xform" | "Scope" | "Mesh" => {
                    let properties = spec.strings("properties");
                    self.transform_tracks(path, &properties, &mut tracks)?;
                }
                _ => {}
            }
        }
        if !tracks.is_empty() {
            clips.push(clip("TransformAnimation", tracks));
        }
        Ok(clips)
    }

    fn samples(&self, prim: &str, name: &str) -> Option<&TimeSamples> {
        let spec = self.stage.specs.get(&format!("{prim}.{name}"))?;
        spec.fields.get("timeSamples")?.samples()
    }

    /// The keys of an op, with the first values of each sample.
    fn op_keys<const N: usize>(
        &self,
        prim: &str,
        op: &str,
        values: impl Fn(&Value) -> [f64; N],
    ) -> Result<Keys, Error> {
        let mut keys = Keys::default();
        let Some(samples) = self.samples(prim, &format!("xformOp:{op}")) else {
            return Ok(keys);
        };
        for (i, time) in samples.times.iter().enumerate() {
            let value = samples.values.get(i);
            let value = value.filter(|value| !matches!(value, Value::Null));
            let value = value.ok_or_else(|| error("a time sample has no value"))?;
            keys.times.push(time / self.fps);
            keys.values.extend(values(value));
        }
        Ok(keys)
    }

    /// `_buildTransformAnimations()`, of one prim.
    fn transform_tracks(
        &self,
        path: &str,
        properties: &[&str],
        tracks: &mut Vec<KeyframeTrack>,
    ) -> Result<(), Error> {
        let name = name_of(path);
        let orient = self.op_keys::<4>(path, "orient", components)?;
        Kind::Quaternion.track(name, orient, tracks)?;
        let rotate = self.op_keys(path, "rotateXYZ", |value| quaternion(components(value)))?;
        Kind::Quaternion.track(name, rotate, tracks)?;
        let translate = self.op_keys::<3>(path, "translate", components)?;
        Kind::Position.track(name, translate, tracks)?;
        let scale = self.op_keys::<3>(path, "scale", components)?;
        Kind::Scale.track(name, scale, tracks)?;

        let mut transforms = properties.iter();
        let transform = transforms.find_map(|property| {
            let is_transform = property.starts_with("xformOp:transform");
            self.samples(path, property).filter(|_| is_transform)
        });
        let Some(samples) = transform else {
            return Ok(());
        };
        let mut keys: [Keys; 3] = Default::default();
        for (time, value) in samples.times.iter().zip(&samples.values) {
            let values = value.numbers().unwrap_or_default();
            let Some(values) = values.first_chunk::<MATRIX_VALUES>() else {
                continue;
            };
            let (mut position, mut scale) = (Vector3::default(), Vector3::default());
            let mut turn = Quaternion::default();
            matrix4(values).decompose(&mut position, &mut turn, &mut scale);
            for keys in &mut keys {
                keys.times.push(time / self.fps);
            }
            keys[0].values.extend([position.x, position.y, position.z]);
            keys[1].values.extend([turn.x, turn.y, turn.z, turn.w]);
            keys[2].values.extend([scale.x, scale.y, scale.z]);
        }
        for (kind, keys) in [Kind::Position, Kind::Quaternion, Kind::Scale]
            .into_iter()
            .zip(keys)
        {
            kind.track(name, keys, tracks)?;
        }
        Ok(())
    }

    /// `_buildAnimationClip( path )`; `None` for one that moves nothing.
    fn skeletal_clip(&self, path: &str) -> Result<Option<AnimationClip>, Error> {
        let attributes = self.stage.attributes(path);
        let joints = attributes.get("joints").map(Value::strings);
        let joints = joints.unwrap_or_default();
        let mut tracks = Vec::new();
        for (name, kind) in [
            ("rotations", Kind::Quaternion),
            ("translations", Kind::Position),
            ("scales", Kind::Scale),
        ] {
            let Some(samples) = self.samples(path, name) else {
                continue;
            };
            let samples = samples.times.iter().zip(&samples.values);
            let samples: Vec<_> = samples
                .filter_map(|(time, value)| Some((time / self.fps, value.numbers()?)))
                .collect();
            for (i, joint) in joints.iter().enumerate() {
                let end = (i + 1) * kind.size();
                let mut keys = Keys::default();
                for (time, values) in samples.iter().filter(|(_, v)| v.len() >= end) {
                    keys.times.push(*time);
                    let of_joint = (end - kind.size()..end).map(|k| at(values, k as f64));
                    keys.values.extend(of_joint);
                }
                kind.track(name_of(joint), keys, &mut tracks)?;
            }
        }
        Ok((!tracks.is_empty()).then(|| clip(name_of(path), tracks)))
    }
}
