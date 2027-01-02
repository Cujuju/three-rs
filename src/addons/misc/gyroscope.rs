//! Port of `three.js/examples/jsm/misc/Gyroscope.js`.

use crate::core::{Object3D, ObjectRef};
use crate::math::{Quaternion, Vector3};
use crate::objects::Payload;

/// `new Gyroscope()` — an `Object3D` that follows its parent's position and
/// scale but keeps its own orientation, whichever way the parent turns.
///
/// As in three.js, only
/// [`update_matrix_world`](ObjectRef::update_matrix_world), which rendering
/// calls, does this. [`update_world_matrix`](ObjectRef::update_world_matrix),
/// and so `get_world_position()` and its siblings, treats it as an `Object3D`.
pub struct Gyroscope;

impl Gyroscope {
    /// `new Gyroscope()`.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`.
    pub fn new() -> ObjectRef {
        Object3D {
            payload: Payload::Gyroscope,
            ..Default::default()
        }
        .into_node()
    }
}

/// `Gyroscope.updateMatrixWorld( force )` for the object alone. Returns the
/// new `force` for the children.
pub(crate) fn update_own_matrix_world(node: &ObjectRef, force: bool) -> bool {
    let parent_matrix_world = node.parent().map(|parent| parent.borrow().matrix_world);
    let mut object = node.borrow_mut();
    if object.matrix_auto_update {
        object.update_matrix();
    }
    if !object.matrix_world_needs_update && !force {
        return false;
    }

    let matrix = object.matrix;
    match parent_matrix_world {
        Some(parent) => {
            let (mut translation, mut scale) = (Vector3::ZERO, Vector3::ZERO);
            let mut quaternion = Quaternion::default();
            object.matrix_world.multiply_matrices(&parent, &matrix);
            object
                .matrix_world
                .decompose(&mut translation, &mut quaternion, &mut scale);

            // Keep the world position and scale, with the local orientation.
            let (mut local_translation, mut local_scale) = (Vector3::ZERO, Vector3::ZERO);
            matrix.decompose(&mut local_translation, &mut quaternion, &mut local_scale);
            object
                .matrix_world
                .compose(&translation, &quaternion, &scale);
        }
        None => object.matrix_world = matrix,
    }
    object.matrix_world_needs_update = false;

    true
}
