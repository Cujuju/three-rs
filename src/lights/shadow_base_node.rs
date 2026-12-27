//! `three.js/src/nodes/lighting/ShadowBaseNode.js`, as the hook an addon's
//! shadow node needs: a class that takes over a light's shadow but builds it
//! from ordinary `ShadowNode`s of its own.

use crate::cameras::RenderCamera;
use crate::core::ObjectRef;
use crate::nodes::NodeRef;

/// One `ShadowNode` a [`ShadowBaseNode`] owns, set up and ready to be read:
/// the statements `shadowNode.setup()` leaves in the enclosing stack (its
/// `shadowPositionWorld` assignment) and the `float` factor it returns.
///
/// Three builds the node where it is first read, so inside an `If()` its
/// statements land in that block. Push `statements` into the block that reads
/// `node`.
pub struct ShadowSetup {
    /// What the shadow node assigns before its factor is read.
    pub statements: Vec<NodeRef>,
    /// The shadow factor, 1 where the light reaches.
    pub node: NodeRef,
}

/// A class extending three's `ShadowBaseNode`, assigned to
/// [`LightShadow::shadow_base_node`](super::LightShadow::shadow_base_node)
/// (three's `light.shadow.shadowNode`) to replace the light's own shadow.
///
/// Three's subclasses create `ShadowNode`s inside `setup()`, and each of those
/// renders its map from its own `updateBefore()`. The port renders every
/// shadow map before any material is built, so the two halves are asked for
/// separately: [`update_before`](Self::update_before) answers with the lights
/// to render, and [`setup`](Self::setup) receives a [`ShadowSetup`] for each,
/// in the same order.
pub trait ShadowBaseNode {
    /// `updateBefore( frame )`: places the lights whose shadow maps are
    /// rendered in place of the owning light's, and returns them. Called once
    /// per render that draws the light, with the camera of that render, before
    /// the maps are.
    ///
    /// The lights are the `LwLight`s of three's subclasses. Each must be a
    /// light object with `cast_shadow` set, a shadow of its own and a current
    /// world matrix, and none may be in the scene, where it would shine.
    fn update_before(&self, camera: &dyn RenderCamera) -> Vec<ObjectRef>;

    /// `setup( builder )`: the light's shadow factor, a `float` or `vec3`,
    /// from the factors of the lights [`update_before`](Self::update_before)
    /// returned. `setupShadowPosition()` has already run; other statements go
    /// to `out`.
    fn setup(&self, shadows: Vec<ShadowSetup>, out: &mut Vec<NodeRef>) -> NodeRef;

    /// What [`setup`](Self::setup) branches on, for the program key. A node
    /// that always builds the same graph can leave it at 0.
    fn cache_key(&self) -> u64 {
        0
    }
}
