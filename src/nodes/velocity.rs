//! Port of `three.js/src/nodes/accessors/VelocityNode.js`: `velocity`, the
//! screen-space motion of a fragment since the last frame, in NDC units.
//!
//! The node is the shader half. The bookkeeping half — three's `_cameraData`
//! `WeakMap`, which holds each camera's previous view and projection and, per
//! camera, each object's previous `matrixWorld` — is [`VelocityState`], which
//! lives in the renderer-owned
//! [`NodeFrameState`](crate::nodes::NodeFrameState) (issue #154, decision 1,
//! option C: the frame owns the history, not the node).
//!
//! # When the history moves
//!
//! Three's `VelocityNode` is an `OBJECT` node. The port runs its `update()`
//! from the renderer's draw loop, before the draw's bindings are written, and
//! only for a program that binds one of the velocity uniforms
//! ([`NodeProgram::reads_velocity`](crate::nodes::NodeProgram)), so a frame
//! that draws nothing into a `velocity` attachment never touches the store.
//!
//! Every history is the same `{ frameId, previous, current }` record. The
//! first time it is asked for, previous = current = this frame's value. After
//! that, the first ask of each new `frameId` moves current into previous and
//! records this frame's value; a second ask in the same frame changes nothing.
//! So an object drawn twice in one frame, through one camera or several, gets
//! the same previous matrix every time, and on the first frame everything is
//! at rest: velocity is zero in every pixel of a graded t = 0 frame.
//!
//! The deformations keep histories of their own, per object and not per
//! camera, read by the shader code that builds `positionPrevious`:
//!
//! * a skinned mesh's `bindMatrixInverse` — see [`crate::nodes::skinning`]
//!   (the bone matrices' previous frame is the skeleton's own
//!   [`previous_bone_texture`](crate::objects::Skeleton::previous_bone_texture));
//! * an instanced mesh's `instanceMatrix` — see `tsl::instanced_mesh`;
//! * a morphed mesh's `morphTargetInfluences`, and a morphed instanced mesh's
//!   `morphTexture` — see [`crate::nodes::morph`].

use std::collections::HashMap;
use std::rc::Rc;

use crate::core::{ObjectRef as SceneNode, WeakObjectRef};
use crate::math::Matrix4;
use crate::nodes::node::{Type, UniformGroup, UniformSource};
use crate::nodes::tsl::{
    float, model_view_matrix, position_local, position_previous, to_const, to_varying, uniform,
    vec4_join,
};
use crate::nodes::NodeRef;
use crate::objects::InstanceData;
use crate::textures::Texture;

/// `velocity` — `nodeImmutable( VelocityNode )`, a `vec2`.
///
/// `VelocityNode.setup()`:
///
/// ```js
/// const previousModelViewMatrix = this.previousCameraViewMatrix.mul( this.previousModelWorldMatrix );
/// const clipPositionCurrent = this.currentProjectionMatrix.mul( modelViewMatrix ).mul( positionLocal );
/// const clipPositionPrevious = this.previousProjectionMatrix.mul( previousModelViewMatrix ).mul( positionPrevious );
/// return ndcPositionCurrent.sub( ndcPositionPrevious );
/// ```
///
/// Built fresh per call, like the rest of the TSL: the uniforms resolve by
/// source, so two calls key the same program. Read in the fragment stage —
/// which is where an MRT member is — `positionLocal` and `positionPrevious`
/// arrive as varyings, as three's dump of `webgpu_postprocessing_motion_blur`
/// shows.
pub fn velocity() -> NodeRef {
    let current_projection = uniform(
        UniformSource::VelocityProjectionMatrix,
        Type::Mat4,
        UniformGroup::Render,
        None,
    );
    let previous_projection = uniform(
        UniformSource::PreviousProjectionMatrix,
        Type::Mat4,
        UniformGroup::Render,
        None,
    );
    let previous_model_view = previous_model_view_matrix();

    // `mat4.mul( vec3 )` is the `vec4( v, 1 )` `NodeBuilder.format()` pads
    // with; the port spells the padding. Each clip position is read twice
    // (`.xy` and `.w`), which three's `TempNode` turns into a `let`.
    let clip_current = to_const(
        None,
        current_projection
            .mul(model_view_matrix())
            .mul(vec4_join(vec![position_local(), float(1.0)])),
    );
    let clip_previous = to_const(
        None,
        previous_projection
            .mul(previous_model_view)
            .mul(vec4_join(vec![position_previous(), float(1.0)])),
    );

    let ndc_current = clip_current.xy().div(clip_current.w());
    let ndc_previous = clip_previous.xy().div(clip_previous.w());

    ndc_current.sub(ndc_previous)
}

/// `previousCameraViewMatrix.mul( previousModelWorldMatrix )`.
fn previous_model_view_matrix() -> NodeRef {
    let previous_model_world = uniform(
        UniformSource::PreviousModelWorldMatrix,
        Type::Mat4,
        UniformGroup::Object,
        None,
    );
    let previous_camera_view = uniform(
        UniformSource::PreviousCameraViewMatrix,
        Type::Mat4,
        UniformGroup::Render,
        None,
    );
    previous_camera_view.mul(previous_model_world)
}

/// `velocityViewZ` — how far the fragment moved along view space's z axis
/// since the last frame, computed in the vertex stage and interpolated.
///
/// ```js
/// modelViewMatrix.mul( positionLocal ).z.sub(
///     velocity.previousCameraViewMatrix.mul( velocity.previousModelWorldMatrix )
///         .mul( positionPrevious ).z ).toVarying();
/// ```
pub fn velocity_view_z() -> NodeRef {
    let current = model_view_matrix().mul(vec4_join(vec![position_local(), float(1.0)]));
    let previous =
        previous_model_view_matrix().mul(vec4_join(vec![position_previous(), float(1.0)]));
    to_varying(None, current.z().sub(previous.z()))
}

/// The four matrices one velocity draw binds.
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct VelocityUniforms {
    pub(crate) previous_model_world: Matrix4,
    pub(crate) current_projection: Matrix4,
    pub(crate) previous_projection: Matrix4,
    pub(crate) previous_camera_view: Matrix4,
}

/// One `{ frameId, previous, current }` record.
#[derive(Clone, Debug)]
struct History<T> {
    frame_id: u64,
    previous: T,
    current: T,
}

impl<T: Clone> History<T> {
    fn new(frame_id: u64, value: T) -> Self {
        Self {
            frame_id,
            previous: value.clone(),
            current: value,
        }
    }

    /// Move `current` into `previous` the first time a new frame asks.
    fn roll(&mut self, frame_id: u64, value: T) {
        if self.frame_id != frame_id {
            self.frame_id = frame_id;
            self.previous = std::mem::replace(&mut self.current, value);
        }
    }
}

/// A `WeakMap` keyed by scene object: by `object.id`, with the object held
/// weakly so that [`VelocityState::sweep`] can drop its entry.
type ObjectHistories<T> = HashMap<u32, (WeakObjectRef, History<T>)>;

/// This frame's previous value for `node`, seeding or rolling its record.
fn roll_object<T: Clone>(
    histories: &mut ObjectHistories<T>,
    frame_id: u64,
    node: &SceneNode,
    value: T,
) -> T {
    let id = node.borrow().id;
    let (_, history) = histories
        .entry(id)
        .or_insert_with(|| (node.downgrade(), History::new(frame_id, value.clone())));
    history.roll(frame_id, value);
    history.previous.clone()
}

/// The texels of one version of an `InstancedMesh.morphTexture`.
#[derive(Clone, Debug)]
struct MorphImage {
    /// The texture's id and version: equal ones hold equal texels.
    version: (usize, u32),
    texels: Rc<Vec<u8>>,
}

fn sweep_objects<T>(histories: &mut ObjectHistories<T>) {
    if !histories.is_empty() {
        histories.retain(|_, (node, _)| node.upgrade().is_some());
    }
}

/// `getData( camera, _cameraData )` — one camera's matrices, and the matrices
/// of every object drawn through it.
#[derive(Debug)]
struct CameraData {
    projection: History<Matrix4>,
    view: History<Matrix4>,
    /// `cameraData.objectData`.
    objects: ObjectHistories<Matrix4>,
}

/// Three's `_cameraData`, `Skinning.js`' `_bindMatrices`, and `Morph.js`' `_previousMorphInfluences`, owned by the
/// renderer's frame.
///
/// Entries are keyed by id and dropped when the object or skeleton they
/// belong to is, which is what a `WeakMap` does. Camera entries are kept by
/// recency instead (a camera is not always a scene-graph node), and dropped,
/// with the object matrices they hold, after the same grace the renderer's
/// caches use.
#[derive(Debug, Default)]
pub struct VelocityState {
    /// `_cameraData`, by camera id.
    cameras: HashMap<u32, CameraData>,
    /// `_bindMatrices`: each skinned mesh's `bindMatrixInverse`.
    bind_matrices: ObjectHistories<Matrix4>,
    /// `Instance.js`' `_previousMatrices`: each instanced mesh's matrices,
    /// under the id of a buffer of their own.
    instance_matrices: ObjectHistories<InstanceData>,
    /// `_previousMorphInfluences`: each morphed mesh's influences.
    morph_influences: ObjectHistories<Vec<f64>>,
    /// Each morphed instanced mesh's `morphTexture`, as its frames left it.
    morph_textures: ObjectHistories<MorphImage>,
    /// `InstancedMesh.previousMorphTexture`, by object id: the texture the
    /// previous image is read through, and which image it holds.
    previous_morph_textures: HashMap<u32, (MorphImage, Texture)>,
    /// `VelocityNode.projectionMatrix` — what `setProjectionMatrix()` set.
    /// Three's `velocity` is one shared node, so one override serves every
    /// draw; `TRAANode` sets it to the unjittered projection for the length of
    /// its scene pass.
    projection_override: Option<Matrix4>,
}

impl VelocityState {
    /// `velocity.setProjectionMatrix( matrix )`.
    pub(crate) fn set_projection_matrix(&mut self, matrix: Option<Matrix4>) {
        self.projection_override = matrix;
    }

    /// `VelocityNode.update( { frameId, camera, object } )`: the matrices this
    /// draw binds. `object` is `None` for a draw with no scene object, which
    /// is then treated as never having moved.
    pub(crate) fn update(
        &mut self,
        frame_id: u64,
        object: Option<&SceneNode>,
        model_world: Matrix4,
        camera_id: u32,
        projection: Matrix4,
        view: Matrix4,
    ) -> VelocityUniforms {
        let projection = self.projection_override.unwrap_or(projection);
        let camera = self.cameras.entry(camera_id).or_insert_with(|| CameraData {
            projection: History::new(frame_id, projection),
            view: History::new(frame_id, view),
            objects: HashMap::new(),
        });
        camera.projection.roll(frame_id, projection);
        camera.view.roll(frame_id, view);

        let previous_model_world = match object {
            Some(node) => roll_object(&mut camera.objects, frame_id, node, model_world),
            None => model_world,
        };

        VelocityUniforms {
            previous_model_world,
            current_projection: camera.projection.current,
            previous_projection: camera.projection.previous,
            previous_camera_view: camera.view.previous,
        }
    }

    /// `getPreviousMorphInfluences( object, frameId )`. A mesh whose number of
    /// influences changed starts over, as in three.
    pub(crate) fn previous_morph_influences(
        &mut self,
        frame_id: u64,
        object: &SceneNode,
        influences: &[f64],
    ) -> Vec<f64> {
        let id = object.borrow().id;
        if self
            .morph_influences
            .get(&id)
            .is_some_and(|(_, history)| history.previous.len() != influences.len())
        {
            self.morph_influences.remove(&id);
        }
        roll_object(
            &mut self.morph_influences,
            frame_id,
            object,
            influences.to_vec(),
        )
    }

    /// `getPreviousMorphTexture( mesh )`: `morph_texture` as last frame left
    /// it, in a texture the mesh keeps from frame to frame. A mesh whose
    /// texture changed size starts over.
    pub(crate) fn previous_morph_texture(
        &mut self,
        frame_id: u64,
        object: &SceneNode,
        morph_texture: &Texture,
    ) -> Texture {
        let id = object.borrow().id;
        let (width, height) = morph_texture.size();
        if self
            .previous_morph_textures
            .get(&id)
            .is_some_and(|(_, previous)| previous.size() != (width, height))
        {
            self.morph_textures.remove(&id);
            self.previous_morph_textures.remove(&id);
        }

        let version = (morph_texture.id(), morph_texture.version());
        let known = self
            .morph_textures
            .get(&id)
            .map(|(_, history)| &history.current)
            .filter(|image| image.version == version);
        let image = known.cloned().unwrap_or_else(|| MorphImage {
            version,
            texels: Rc::new(
                morph_texture
                    .borrow()
                    .data
                    .clone()
                    .expect("three-rs: a morphTexture holds its texels"),
            ),
        });
        let image = roll_object(&mut self.morph_textures, frame_id, object, image);

        let (held, previous) = self.previous_morph_textures.entry(id).or_insert_with(|| {
            let previous =
                Texture::data_r32float(width, height, bytemuck::cast_slice(&image.texels));
            (image.clone(), previous)
        });
        if held.version != image.version {
            previous.set_data(image.texels.to_vec());
            *held = image;
        }
        previous.clone()
    }

    /// `getPreviousMatrix( object )`: the mesh's `instanceMatrix` as last frame
    /// left it. A mesh whose number of matrices changed starts over, as in
    /// three.
    pub(crate) fn previous_instance_matrix(
        &mut self,
        frame_id: u64,
        object: &SceneNode,
        matrices: &InstanceData,
    ) -> InstanceData {
        let id = object.borrow().id;
        let buffer = match self.instance_matrices.get(&id) {
            Some((_, history)) if history.previous.count() == matrices.count() => {
                history.previous.id
            }
            _ => {
                self.instance_matrices.remove(&id);
                matrices.cloned().id
            }
        };
        roll_object(
            &mut self.instance_matrices,
            frame_id,
            object,
            InstanceData {
                id: buffer,
                // The queued ranges are what the mesh's own buffer lacks, not
                // what this one, a frame behind, does.
                update_ranges: Default::default(),
                ..matrices.clone()
            },
        )
    }

    /// `getPreviousBindMatrixInverseNode()`'s update: the mesh's
    /// `bindMatrixInverse` as last frame left it. An attached mesh's follows
    /// its `matrixWorld`, so skinning last frame's bones with this frame's
    /// would leave the mesh's own motion in `positionPrevious`.
    pub(crate) fn previous_bind_matrix_inverse(
        &mut self,
        frame_id: u64,
        object: &SceneNode,
        bind_matrix_inverse: Matrix4,
    ) -> Matrix4 {
        roll_object(
            &mut self.bind_matrices,
            frame_id,
            object,
            bind_matrix_inverse,
        )
    }

    /// Drop the history of objects that are gone, and of cameras
    /// nothing has drawn through for `grace` frames.
    pub(crate) fn sweep(&mut self, frame_id: u64, grace: u64) {
        sweep_objects(&mut self.bind_matrices);
        sweep_objects(&mut self.morph_influences);
        sweep_objects(&mut self.instance_matrices);
        sweep_objects(&mut self.morph_textures);
        self.previous_morph_textures
            .retain(|id, _| self.morph_textures.contains_key(id));
        if !self.cameras.is_empty() {
            let cutoff = frame_id.saturating_sub(grace);
            self.cameras
                .retain(|_, camera| camera.view.frame_id >= cutoff);
            for camera in self.cameras.values_mut() {
                sweep_objects(&mut camera.objects);
            }
        }
    }

    /// How many previous object matrices are stored, over all cameras — for
    /// tests.
    pub fn object_count(&self) -> usize {
        self.cameras
            .values()
            .map(|camera| camera.objects.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Object3D;

    fn translation(x: f64) -> Matrix4 {
        let mut m = Matrix4::identity();
        m.elements[12] = x;
        m
    }

    #[test]
    fn the_first_frame_is_at_rest_and_the_second_sees_the_move() {
        let mut state = VelocityState::default();
        let object = Object3D::new_node();
        let projection = translation(0.5);
        let view = Matrix4::identity();

        let first = state.update(1, Some(&object), translation(1.0), 7, projection, view);
        assert_eq!(first.previous_model_world, translation(1.0));
        assert_eq!(first.previous_projection, projection);

        let moved_view = translation(-2.0);
        let second = state.update(
            2,
            Some(&object),
            translation(3.0),
            7,
            projection,
            moved_view,
        );
        assert_eq!(second.previous_model_world, translation(1.0));
        assert_eq!(second.previous_camera_view, view);

        // A second draw through the same camera in the same frame rotates
        // neither the camera nor the object again.
        let again = state.update(
            2,
            Some(&object),
            translation(3.0),
            7,
            projection,
            moved_view,
        );
        assert_eq!(again.previous_camera_view, view);
        assert_eq!(again.previous_model_world, translation(1.0));
    }

    /// `previousMorphTexture` holds the influences of the frame before, in one
    /// texture that is only written when they moved.
    #[test]
    fn the_previous_morph_texture_trails_by_a_frame() {
        let mut state = VelocityState::default();
        let object = Object3D::new_node();
        let morph = Texture::data_r32float(2, 1, &[1.0, 0.0]);
        let values = |texture: &Texture| -> Vec<f32> {
            bytemuck::pod_collect_to_vec(texture.borrow().data.as_ref().unwrap())
        };

        let first = state.previous_morph_texture(1, &object, &morph);
        assert_ne!(first.id(), morph.id());
        assert_eq!(values(&first), [1.0, 0.0]);

        morph.set_data(bytemuck::cast_slice(&[0.25f32, 0.75]).to_vec());
        let second = state.previous_morph_texture(2, &object, &morph);
        assert_eq!(second.id(), first.id());
        assert_eq!(values(&second), [1.0, 0.0]);
        assert_eq!(second.version(), 0);

        let third = state.previous_morph_texture(3, &object, &morph);
        assert_eq!(values(&third), [0.25, 0.75]);
        assert_eq!(third.version(), 1);
        state.previous_morph_texture(4, &object, &morph);
        assert_eq!(third.version(), 1);

        drop(object);
        state.sweep(5, 10);
        assert!(state.previous_morph_textures.is_empty());
    }

    /// r188's `cameraData.objectData`: a camera that draws an object for the
    /// first time sees it at rest, and one camera's draws do not move the
    /// history another camera reads.
    #[test]
    fn each_camera_keeps_its_own_object_history() {
        let mut state = VelocityState::default();
        let object = Object3D::new_node();
        let mut previous = |frame, camera, x| {
            let i = Matrix4::identity();
            state
                .update(frame, Some(&object), translation(x), camera, i, i)
                .previous_model_world
        };
        assert_eq!(previous(1, 7, 1.0), translation(1.0));
        assert_eq!(previous(2, 7, 2.0), translation(1.0));
        assert_eq!(previous(2, 8, 2.0), translation(2.0));
        // Camera 8 skips a frame; camera 7 does not.
        assert_eq!(previous(3, 7, 3.0), translation(2.0));
        assert_eq!(previous(4, 7, 4.0), translation(3.0));
        assert_eq!(previous(4, 8, 4.0), translation(2.0));
    }

    #[test]
    fn morph_influences_roll_once_per_frame_and_reseed_on_a_new_length() {
        let mut state = VelocityState::default();
        let object = Object3D::new_node();
        let mut previous =
            |frame, influences: &[f64]| state.previous_morph_influences(frame, &object, influences);
        assert_eq!(previous(1, &[0.5]), [0.5]);
        assert_eq!(previous(2, &[0.75]), [0.5]);
        assert_eq!(previous(2, &[0.75]), [0.5]);
        assert_eq!(previous(3, &[0.75]), [0.75]);
        assert_eq!(previous(4, &[0.1, 0.2]), [0.1, 0.2]);
    }

    #[test]
    fn the_projection_override_is_what_the_camera_history_records() {
        let mut state = VelocityState::default();
        let jittered = translation(0.25);
        let unjittered = translation(0.0);
        state.set_projection_matrix(Some(unjittered));
        let uniforms = state.update(
            1,
            None,
            Matrix4::identity(),
            1,
            jittered,
            Matrix4::identity(),
        );
        assert_eq!(uniforms.current_projection, unjittered);
        assert_eq!(uniforms.previous_projection, unjittered);
    }

    #[test]
    fn a_dropped_object_loses_its_history() {
        let mut state = VelocityState::default();
        let object = Object3D::new_node();
        let i = Matrix4::identity();
        state.update(9, Some(&object), i, 1, i, i);
        state.previous_bind_matrix_inverse(9, &object, i);
        assert_eq!(state.object_count(), 1);
        drop(object);
        state.sweep(10, 4);
        assert_eq!(state.object_count(), 0);
        assert!(state.bind_matrices.is_empty());
    }
}
