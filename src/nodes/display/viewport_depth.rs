//! Port of `three.js/src/nodes/display/ViewportDepthNode.js`' node: the
//! fragment's depth, linear depth, and writes to the fragment depth.
//!
//! The formulas depend on the camera, so each node picks its own while the
//! material that reads it is built, as `ViewportDepthNode.setup()` does.

use crate::nodes::builder::current_context;
use crate::nodes::node::{Builtin, CustomNode, Lazy, Node, NodeRef, Type};
use crate::nodes::tsl::{
    call, camera_far, camera_near, custom, inline_fn, logarithmic_depth_to_view_z,
    pass_depth_texture_uv, perspective_depth_to_view_z, position_view,
    view_z_to_orthographic_depth, view_z_to_perspective_depth,
};
use crate::nodes::NodeBuilder;
use crate::textures::DepthTexture;

/// Godrays and SSS `sampleDepth`. The scene's clip planes belong to the
/// input pass, not the fullscreen camera. Choose the encoding at build time.
pub(super) fn sample_scene_depth(
    map: &DepthTexture,
    uv: NodeRef,
    near: NodeRef,
    far: NodeRef,
) -> NodeRef {
    let depth = pass_depth_texture_uv(map, uv);
    let sample = inline_fn(0, Type::F32, move |_| {
        if current_context(|cx| cx.logarithmic_depth_buffer) {
            let z = logarithmic_depth_to_view_z(depth.clone(), near.clone(), far.clone());
            view_z_to_perspective_depth(z, near.clone(), far.clone())
        } else {
            depth.clone()
        }
    });
    call(&sample, vec![])
}

/// `ViewportDepthNode`, by scope.
enum ViewportDepthNode {
    /// `ViewportDepthNode.DEPTH`.
    Depth,
    /// `ViewportDepthNode.LINEAR_DEPTH`, with or without a `valueNode`.
    LinearDepth(Option<NodeRef>),
}

impl CustomNode for ViewportDepthNode {
    fn type_name(&self) -> &'static str {
        "ViewportDepthNode"
    }

    fn node_type(&self) -> Type {
        Type::F32
    }

    fn is_cacheable(&self) -> bool {
        false
    }

    /// `ViewportDepthNode.assign()`: `builtin( frag_depth )`.
    fn assign_target(&self) -> Option<NodeRef> {
        matches!(self, Self::Depth).then(|| NodeRef::new(Node::Builtin(Builtin::FragDepth)))
    }

    fn setup(&self, _builder: &NodeBuilder) -> NodeRef {
        let orthographic = current_context(|cx| cx.orthographic_camera);
        let fragment_depth =
            || view_z_to_orthographic_depth(position_view().z(), camera_near(), camera_far());
        match self {
            Self::Depth if orthographic => fragment_depth(),
            Self::Depth => {
                view_z_to_perspective_depth(position_view().z(), camera_near(), camera_far())
            }
            Self::LinearDepth(None) => fragment_depth(),
            // An orthographic depth buffer is linear already.
            Self::LinearDepth(Some(value)) if orthographic => value.clone(),
            Self::LinearDepth(Some(value)) => {
                let view_z =
                    perspective_depth_to_view_z(value.clone(), camera_near(), camera_far());
                view_z_to_orthographic_depth(view_z, camera_near(), camera_far())
            }
        }
    }
}

/// `depth`: the depth-buffer value of the fragment being shaded.
///
/// `depth().assign( value )` is a statement that writes the fragment's
/// `@builtin( frag_depth )`, for a [`block`](crate::nodes::tsl::block).
pub fn depth() -> NodeRef {
    thread_local! { static CELL: Lazy<NodeRef> = const { Lazy::new() }; }
    CELL.with(|c| c.get(|| custom(ViewportDepthNode::Depth)))
}

/// `linearDepth()`: the fragment's own depth, linear in `[0,1]` between the
/// camera's clip planes.
pub fn linear_depth() -> NodeRef {
    custom(ViewportDepthNode::LinearDepth(None))
}

/// `linearDepth( value )`: a depth-buffer value made linear. Under an
/// orthographic camera it is linear already and is returned as it is.
pub fn linear_depth_of(value: impl Into<NodeRef>) -> NodeRef {
    custom(ViewportDepthNode::LinearDepth(Some(value.into())))
}
