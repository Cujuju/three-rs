//! Port of `three.js/examples/jsm/misc/MorphBlendMesh.js`.

use std::collections::HashMap;
use std::rc::Rc;

use crate::core::{BufferGeometry, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::math_utils::clamp;
use crate::objects::Mesh;

/// The animation the constructor makes: every frame, in one second.
const DEFAULT_ANIMATION: &str = "__default";

/// One entry of `MorphBlendMesh.animationsList`.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphBlendAnimation {
    /// The first morph target.
    pub start: usize,
    /// The last morph target.
    pub end: usize,
    /// How many morph targets it plays.
    pub length: usize,
    /// Frames per second.
    pub fps: f64,
    /// Seconds from the first frame to the last.
    pub duration: f64,
    /// The morph target fading out.
    pub last_frame: usize,
    /// The morph target fading in.
    pub current_frame: usize,
    /// Whether [`MorphBlendMesh::update`] advances it.
    pub active: bool,
    /// The current time in seconds.
    pub time: f64,
    /// `1` forwards, `-1` backwards.
    pub direction: f64,
    /// The influence of a fully shown frame.
    pub weight: f64,
    /// Whether frames fade in the opposite order.
    pub direction_backwards: bool,
    /// Play back and forth instead of from the start again.
    pub mirrored_loop: bool,
}

impl MorphBlendAnimation {
    /// `( end - start )` as three.js divides it.
    fn span(&self) -> f64 {
        self.end as f64 - self.start as f64
    }

    /// Moves [`time`](Self::time) by `delta`, looping.
    fn advance(&mut self, delta: f64) {
        self.time += self.direction * delta;

        if !self.mirrored_loop {
            self.time %= self.duration;
            if self.time < 0.0 {
                self.time += self.duration;
            }
        } else if self.time > self.duration || self.time < 0.0 {
            self.direction *= -1.0;
            self.direction_backwards = self.time > self.duration;
            self.time = clamp(self.time, 0.0, self.duration);
        }
    }

    /// The body of `update()`'s loop: advance, then write this animation's
    /// morph target influences.
    fn update(&mut self, delta: f64, influences: &mut [f64]) {
        let mut set = |frame: usize, value: f64| {
            if let Some(influence) = influences.get_mut(frame) {
                *influence = value;
            }
        };

        // One frame lasts no time, which three.js turns into NaN influences.
        if self.duration <= 0.0 {
            set(self.start, self.weight);
            return;
        }

        let frame_time = self.duration / self.length as f64;
        self.advance(delta);

        let last = self.length as f64 - 1.0;
        let keyframe = self.start + clamp((self.time / frame_time).floor(), 0.0, last) as usize;

        if keyframe != self.current_frame {
            set(self.last_frame, 0.0);
            set(self.current_frame, self.weight);
            set(keyframe, 0.0);
            self.last_frame = self.current_frame;
            self.current_frame = keyframe;
        }

        let mut mix = (self.time % frame_time) / frame_time;
        if self.direction_backwards {
            mix = 1.0 - mix;
        }

        if self.current_frame == self.last_frame {
            set(self.current_frame, self.weight);
        } else {
            set(self.current_frame, mix * self.weight);
            set(self.last_frame, (1.0 - mix) * self.weight);
        }
    }
}

/// A mesh that plays any number of morph animations at once, each with its
/// own weight, without fading between them.
///
/// Add [`node`](Self::node) to the scene. As in three.js, methods given an
/// animation name that does not exist do nothing.
pub struct MorphBlendMesh {
    node: ObjectRef,
    /// `animationsList`, in creation order.
    pub animations_list: Vec<MorphBlendAnimation>,
    /// `animationsMap`: a name to its index in
    /// [`animations_list`](Self::animations_list).
    pub animations_map: HashMap<String, usize>,
    /// The first animation [`auto_create_animations`](Self::auto_create_animations)
    /// found.
    pub first_animation: Option<String>,
}

impl MorphBlendMesh {
    /// `new MorphBlendMesh( geometry, material )`, with a `__default`
    /// animation of every morph target played in one second.
    pub fn new(
        geometry: Rc<BufferGeometry>,
        material: impl Into<Option<MeshBasicNodeMaterial>>,
    ) -> Self {
        let mut mesh = Self {
            node: Mesh::new(geometry, material),
            animations_list: Vec::new(),
            animations_map: HashMap::new(),
            first_animation: None,
        };

        let frames = mesh.morph_target_names().len();
        if frames > 0 {
            mesh.create_animation(DEFAULT_ANIMATION, 0, frames - 1, frames as f64);
        }
        mesh
    }

    /// The mesh itself, for the scene graph.
    pub fn node(&self) -> &ObjectRef {
        &self.node
    }

    /// `Object.keys( this.morphTargetDictionary )`: integer keys first, in
    /// ascending order, then the rest as they were added.
    fn morph_target_names(&self) -> Vec<String> {
        let node = self.node.borrow();
        let dictionary = node.mesh().map(|mesh| &mesh.morph_target_dictionary);
        let mut names: Vec<String> = Vec::new();
        for (name, _) in dictionary.into_iter().flatten() {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names.sort_by_key(|name| array_index(name).unwrap_or(u32::MAX));
        names
    }

    /// `createAnimation( name, start, end, fps )` over the morph targets
    /// `start..=end`.
    pub fn create_animation(&mut self, name: &str, start: usize, end: usize, fps: f64) {
        let mut animation = MorphBlendAnimation {
            start,
            end,
            length: (end + 1).saturating_sub(start),
            fps,
            duration: 0.0,
            last_frame: 0,
            current_frame: 0,
            active: false,
            time: 0.0,
            direction: 1.0,
            weight: 1.0,
            direction_backwards: false,
            mirrored_loop: false,
        };
        animation.duration = animation.span() / fps;
        self.animations_map
            .insert(name.to_string(), self.animations_list.len());
        self.animations_list.push(animation);
    }

    /// `autoCreateAnimations( fps )` — one animation per run of morph targets
    /// named like `walk_01`, `walk_02`, ….
    pub fn auto_create_animations(&mut self, fps: f64) {
        let mut ranges: Vec<(String, usize, usize)> = Vec::new();
        for (frame, target) in self.morph_target_names().iter().enumerate() {
            let Some(name) = sequence_name(target) else {
                continue;
            };
            match ranges.iter_mut().find(|(known, ..)| known == name) {
                Some((_, _, end)) => *end = frame,
                None => ranges.push((name.to_string(), frame, frame)),
            }
        }

        self.first_animation = ranges.first().map(|(name, ..)| name.clone());
        for (name, start, end) in ranges {
            self.create_animation(&name, start, end, fps);
        }
    }

    /// `animationsMap[ name ]`.
    pub fn animation(&self, name: &str) -> Option<&MorphBlendAnimation> {
        self.animations_list.get(*self.animations_map.get(name)?)
    }

    /// `animationsMap[ name ]`, mutably.
    pub fn animation_mut(&mut self, name: &str) -> Option<&mut MorphBlendAnimation> {
        self.animations_list
            .get_mut(*self.animations_map.get(name)?)
    }

    /// `setAnimationDirectionForward( name )`.
    pub fn set_animation_direction_forward(&mut self, name: &str) {
        if let Some(animation) = self.animation_mut(name) {
            animation.direction = 1.0;
            animation.direction_backwards = false;
        }
    }

    /// `setAnimationDirectionBackward( name )`.
    pub fn set_animation_direction_backward(&mut self, name: &str) {
        if let Some(animation) = self.animation_mut(name) {
            animation.direction = -1.0;
            animation.direction_backwards = true;
        }
    }

    /// `setAnimationFPS( name, fps )`, which also sets the duration.
    pub fn set_animation_fps(&mut self, name: &str, fps: f64) {
        if let Some(animation) = self.animation_mut(name) {
            animation.fps = fps;
            animation.duration = animation.span() / fps;
        }
    }

    /// `setAnimationDuration( name, duration )`, which also sets the fps.
    pub fn set_animation_duration(&mut self, name: &str, duration: f64) {
        if let Some(animation) = self.animation_mut(name) {
            animation.duration = duration;
            animation.fps = animation.span() / duration;
        }
    }

    /// `setAnimationWeight( name, weight )`.
    pub fn set_animation_weight(&mut self, name: &str, weight: f64) {
        if let Some(animation) = self.animation_mut(name) {
            animation.weight = weight;
        }
    }

    /// `setAnimationTime( name, time )`.
    pub fn set_animation_time(&mut self, name: &str, time: f64) {
        if let Some(animation) = self.animation_mut(name) {
            animation.time = time;
        }
    }

    /// `getAnimationTime( name )`; 0 for an unknown name.
    pub fn get_animation_time(&self, name: &str) -> f64 {
        self.animation(name).map_or(0.0, |animation| animation.time)
    }

    /// `getAnimationDuration( name )`; -1 for an unknown name.
    pub fn get_animation_duration(&self, name: &str) -> f64 {
        self.animation(name)
            .map_or(-1.0, |animation| animation.duration)
    }

    /// `playAnimation( name )` — from the start.
    pub fn play_animation(&mut self, name: &str) {
        match self.animation_mut(name) {
            Some(animation) => {
                animation.time = 0.0;
                animation.active = true;
            }
            None => {
                eprintln!("THREE.MorphBlendMesh: animation[{name}] undefined in .playAnimation()")
            }
        }
    }

    /// `stopAnimation( name )`.
    pub fn stop_animation(&mut self, name: &str) {
        if let Some(animation) = self.animation_mut(name) {
            animation.active = false;
        }
    }

    /// `update( delta )` — advances every active animation by `delta` seconds
    /// and writes the mesh's `morphTargetInfluences`.
    pub fn update(&mut self, delta: f64) {
        let mut node = self.node.borrow_mut();
        let Some(mesh) = node.mesh_mut() else {
            return;
        };
        for animation in self.animations_list.iter_mut().filter(|a| a.active) {
            animation.update(delta, &mut mesh.morph_target_influences);
        }
    }
}

/// `name` as a JavaScript array index, which orders object keys.
fn array_index(name: &str) -> Option<u32> {
    let index = name.parse::<u32>().ok()?;
    (index != u32::MAX && index.to_string() == name).then_some(index)
}

/// `name.match( /([a-z]+)_?(\d+)/i )[ 1 ]`.
fn sequence_name(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        let letters = bytes[start..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
        let end = start + letters;
        let digit = end + usize::from(bytes.get(end) == Some(&b'_'));
        if letters > 0 && bytes.get(digit).is_some_and(u8::is_ascii_digit) {
            return Some(&name[start..end]);
        }
        start = end + 1;
    }
    None
}
