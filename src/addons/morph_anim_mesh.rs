//! Port of `three.js/examples/jsm/misc/MorphAnimMesh.js`.

use std::rc::Rc;

use crate::addons::skeleton_utils::clone_subtree;
use crate::animation::{ActionHandle, AnimationClip, AnimationMixer, SceneResolver};
use crate::core::{BufferGeometry, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::objects::Mesh;
use crate::Error;

/// A mesh that plays one morph animation at a time, with no transitions.
///
/// Add [`node`](Self::node) to the scene; the clips go in
/// [`animations`](Self::animations).
pub struct MorphAnimMesh {
    node: ObjectRef,
    /// `Object3D.animations`, searched by
    /// [`play_animation`](Self::play_animation).
    pub animations: Vec<AnimationClip>,
    /// The internal animation mixer.
    pub mixer: AnimationMixer,
    /// The current active animation action.
    pub active_action: Option<ActionHandle>,
}

impl MorphAnimMesh {
    /// `new MorphAnimMesh( geometry, material )`.
    pub fn new(
        geometry: Rc<BufferGeometry>,
        material: impl Into<Option<MeshBasicNodeMaterial>>,
    ) -> Self {
        let node = Mesh::new(geometry, material);
        node.borrow_mut().object_type = "MorphAnimMesh";
        Self::from_node(node, Vec::new())
    }

    fn from_node(node: ObjectRef, animations: Vec<AnimationClip>) -> Self {
        let mixer = AnimationMixer::new(Box::new(SceneResolver::new(node.clone())));
        Self {
            node,
            animations,
            mixer,
            active_action: None,
        }
    }

    /// The mesh itself, for the scene graph.
    pub fn node(&self) -> &ObjectRef {
        &self.node
    }

    /// `setDirectionForward()`.
    pub fn set_direction_forward(&mut self) {
        self.mixer.time_scale = 1.0;
    }

    /// `setDirectionBackward()`.
    pub fn set_direction_backward(&mut self) {
        self.mixer.time_scale = -1.0;
    }

    /// `playAnimation( label, fps )` — stops the current animation and plays
    /// the clip named `label`, or fails with [`Error::UnknownAnimation`].
    pub fn play_animation(&mut self, label: &str, fps: f64) -> Result<(), Error> {
        if let Some(action) = self.active_action.take() {
            self.mixer.stop(action);
        }

        let clip = AnimationClip::find_by_name(&self.animations, label).ok_or_else(|| {
            Error::UnknownAnimation {
                label: label.to_string(),
            }
        })?;
        let action = self.mixer.clip_action(clip, None, None);
        self.mixer.action_mut(action).time_scale = (clip.tracks.len() as f64 * fps) / clip.duration;
        self.active_action = Some(self.mixer.play(action));
        Ok(())
    }

    /// `updateAnimation( delta )`, with `delta` in seconds.
    pub fn update_animation(&mut self, delta: f64) {
        self.mixer.update(delta);
    }
}

/// `MorphAnimMesh.clone()` — a new mesh and descendants with a fresh mixer
/// and nothing playing.
impl Clone for MorphAnimMesh {
    fn clone(&self) -> Self {
        let node = clone_subtree(&self.node, &mut Vec::new());
        Self::from_node(node, self.animations.clone())
    }
}
