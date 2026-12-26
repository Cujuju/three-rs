//! Port of `three.js/examples/jsm/utils/Reprojection.js` — what the temporal
//! nodes ([`TraaNode`](super::TraaNode), [`TaauNode`](super::TaauNode),
//! [`TemporalReprojectNode`](super::TemporalReprojectNode)) keep of the
//! previous frame: its depth and its camera matrices, with the nodes that
//! reproject into it.
//!
//! **When the previous frame is stored.** `update()` runs at the *end* of a
//! node's `updateBefore()`, after the resolve has read the previous values. The
//! previous matrices start as clones of the camera's at construction, and the
//! previous depth as a 1×1 texture that reads zero, so the first resolve sees
//! those.
//!
//! **Live matrices.** Three's `uniform( camera.matrixWorld )` holds the
//! camera's own matrix and so follows it. A settable uniform here holds a copy,
//! which [`Reprojection::sync_camera`] refreshes at the top of the owning
//! node's update — while the camera is still jittered, which is the state
//! three's draw reads too.
//!
//! Not ported: an orthographic camera (`viewZToOrthographicDepth`), and a
//! logarithmic depth buffer — without one, three's `projectionDepth()` returns
//! its argument and adds no nodes.

use std::cell::RefCell;
use std::rc::Rc;

use crate::cameras::{PerspectiveCamera, RenderCamera};
use crate::math::Matrix4;
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::{
    float, get_view_position, pass_depth_texture_uv, texture_load, uniform_settable, vec2,
    vec4_join, view_z_to_perspective_depth,
};
use crate::nodes::NodeRef;
use crate::renderer::Renderer;
use crate::textures::{DepthTexture, Texture};

/// One `uniform()` of three's: the graph's node and the value behind it.
pub(crate) struct Uniform {
    pub(crate) node: NodeRef,
    pub(crate) value: SettableValue,
}

impl Uniform {
    pub(crate) fn new(ty: Type, values: Vec<f64>) -> Self {
        let (node, value) = uniform_settable(ty, values);
        Self { node, value }
    }

    fn mat4(m: &Matrix4) -> Self {
        Self::new(Type::Mat4, m.elements.to_vec())
    }

    fn set_mat4(&self, m: &Matrix4) {
        self.value.set(m.elements.to_vec());
    }
}

/// `class Reprojection` — see the module docs.
pub(crate) struct Reprojection {
    /// `this.depthNode.value`.
    depth: DepthTexture,
    /// `this.velocityNode`'s texture.
    velocity: Texture,
    /// `this.camera`.
    camera: Rc<RefCell<PerspectiveCamera>>,
    /// `this._previousDepthRenderTarget.depthTexture`. Three wraps it in a
    /// target with no colour attachment, which is never drawn into; the
    /// texture alone is enough here.
    previous_depth: DepthTexture,
    /// `this.cameraWorldMatrix`.
    pub(crate) camera_world_matrix: Uniform,
    /// `this.cameraViewMatrix`.
    pub(crate) camera_view_matrix: Uniform,
    /// `this.cameraProjectionMatrixInverse`.
    pub(crate) camera_projection_matrix_inverse: Uniform,
    /// `this.previousCameraWorldMatrix`.
    pub(crate) previous_camera_world_matrix: Uniform,
    /// `this.previousCameraViewMatrix`.
    pub(crate) previous_camera_view_matrix: Uniform,
    /// `this.previousCameraProjectionMatrix`.
    pub(crate) previous_camera_projection_matrix: Uniform,
    /// `this.previousCameraProjectionMatrixInverse`.
    pub(crate) previous_camera_projection_matrix_inverse: Uniform,
}

impl Reprojection {
    /// `new Reprojection( depthNode, velocityNode, camera )`.
    pub(crate) fn new(
        depth: &DepthTexture,
        velocity: &Texture,
        camera: Rc<RefCell<PerspectiveCamera>>,
    ) -> Self {
        // The previous depth is written by a copy out of the scene's.
        depth.set_copyable();
        let previous_depth = DepthTexture::new();
        previous_depth.set_copyable();

        let (world, view, projection, projection_inverse) = {
            let camera = camera.borrow();
            (
                RenderCamera::matrix_world(&*camera),
                camera.matrix_world_inverse,
                camera.projection_matrix,
                camera.projection_matrix_inverse,
            )
        };
        Self {
            depth: depth.clone(),
            velocity: velocity.clone(),
            camera,
            previous_depth,
            camera_world_matrix: Uniform::mat4(&world),
            camera_view_matrix: Uniform::mat4(&view),
            camera_projection_matrix_inverse: Uniform::mat4(&projection_inverse),
            previous_camera_world_matrix: Uniform::mat4(&world),
            previous_camera_view_matrix: Uniform::mat4(&view),
            previous_camera_projection_matrix: Uniform::mat4(&projection),
            previous_camera_projection_matrix_inverse: Uniform::mat4(&projection_inverse),
        }
    }

    /// `this.previousDepthNode.value`.
    pub(crate) fn previous_depth_texture(&self) -> &DepthTexture {
        &self.previous_depth
    }

    /// `getHistoryUV( uvNode, texel )`: where `uvNode` was in the previous
    /// frame, by the velocity at an integer texel.
    pub(crate) fn get_history_uv(&self, uv: &NodeRef, texel: NodeRef) -> NodeRef {
        // Convert the NDC offset to a UV offset.
        uv.sub(
            texture_load(&self.velocity, texel)
                .xy()
                .mul(vec2(0.5, -0.5)),
        )
    }

    /// `getPreviousDepth( uvNode, cameraNearFar )`: the previous depth at a
    /// history UV, reconstructed to a world position with the previous camera
    /// and projected back to a perspective depth with the current one.
    pub(crate) fn get_previous_depth(&self, uv: &NodeRef, near_far: &NodeRef) -> NodeRef {
        let depth = pass_depth_texture_uv(&self.previous_depth, uv.clone());
        let position_view = get_view_position(
            uv.clone(),
            depth,
            self.previous_camera_projection_matrix_inverse.node.clone(),
        );
        let position_world = self
            .previous_camera_world_matrix
            .node
            .mul(vec4_join(vec![position_view, float(1.0)]))
            .xyz();
        let view_z = self
            .camera_view_matrix
            .node
            .mul(vec4_join(vec![position_world, float(1.0)]))
            .z();
        view_z_to_perspective_depth(view_z, near_far.x(), near_far.y())
    }

    /// What three gets from `uniform( camera.matrixWorld )` holding the
    /// matrix itself: the camera as it is now, before the resolve draws.
    pub(crate) fn sync_camera(&self) {
        let camera = self.camera.borrow();
        self.camera_world_matrix
            .set_mat4(&RenderCamera::matrix_world(&*camera));
        self.camera_view_matrix
            .set_mat4(&camera.matrix_world_inverse);
        self.camera_projection_matrix_inverse
            .set_mat4(&camera.projection_matrix_inverse);
    }

    /// Allocate the 1×1 previous depth for a resolve that binds it before the
    /// first [`update`](Self::update). Three's backend creates a texture when
    /// it is first bound; it reads zero either way.
    pub(crate) fn init(&self, renderer: &mut Renderer) {
        renderer.init_depth_texture(&self.previous_depth, 1, 1);
    }

    /// `needsHistoryReset()`: whether the depth's size or format differs from
    /// the previous depth's, so the history is no longer usable. (The port's
    /// depth textures have one `format` per `type`, so the type covers both.)
    pub(crate) fn needs_history_reset(&self) -> bool {
        let (depth, previous) = (self.depth.inner().borrow(), self.previous_depth.inner());
        let previous = previous.borrow();
        (previous.width, previous.height) != (depth.width, depth.height)
            || previous.texture_type != depth.texture_type
    }

    /// `update( renderer )`: store the depth and the camera matrices for the
    /// next frame. Call it after the resolve has read the previous ones.
    pub(crate) fn update(&self, renderer: &mut Renderer) {
        if self.needs_history_reset() {
            let (width, height, texture_type) = {
                let depth = self.depth.inner().borrow();
                (depth.width, depth.height, depth.texture_type)
            };
            {
                let mut previous = self.previous_depth.inner().borrow_mut();
                previous.texture_type = texture_type;
                previous.gpu = None;
            }
            renderer.init_depth_texture(&self.previous_depth, width, height);
        }
        renderer.copy_depth_texture(&self.depth, &self.previous_depth);

        let camera = self.camera.borrow();
        self.previous_camera_world_matrix
            .set_mat4(&RenderCamera::matrix_world(&*camera));
        self.previous_camera_view_matrix
            .set_mat4(&camera.matrix_world_inverse);
        self.previous_camera_projection_matrix
            .set_mat4(&camera.projection_matrix);
        self.previous_camera_projection_matrix_inverse
            .set_mat4(&camera.projection_matrix_inverse);
    }

    /// `dispose()`: drop the previous depth's GPU texture and go back to 1×1,
    /// so a node rendered again restarts its history.
    pub(crate) fn dispose(&self) {
        let mut previous = self.previous_depth.inner().borrow_mut();
        previous.gpu = None;
        (previous.width, previous.height) = (0, 0);
    }
}
