//! Port of `three.js/src/nodes/display/ViewportDepthNode.js`' node: the
//! fragment's depth, linear depth, and writes to the fragment depth.
//!
//! The formulas depend on the camera, so each node picks its own while the
//! material that reads it is built, as `ViewportDepthNode.setup()` does.

use crate::nodes::builder::current_context;
use crate::nodes::node::{Builtin, CustomNode, Lazy, Node, NodeRef, Type};
use crate::nodes::tsl::{
    camera_far, camera_near, custom, perspective_depth_to_view_z, position_view,
    view_z_to_orthographic_depth, view_z_to_perspective_depth,
};
use crate::nodes::NodeBuilder;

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
pub fn depth() -> NodeRef {
    thread_local! { static CELL: Lazy<NodeRef> = const { Lazy::new() }; }
    CELL.with(|c| c.get(|| custom(ViewportDepthNode::Depth)))
}

/// `depth.assign( value )`: a statement that writes the fragment's
/// `@builtin( frag_depth )`. Three's needs `.toStack()` to take effect; here
/// it goes in a [`block`](crate::nodes::tsl::block) like any other statement.
pub fn depth_assign(value: impl Into<NodeRef>) -> NodeRef {
    NodeRef::new(Node::Builtin(Builtin::FragDepth)).assign(value)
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
