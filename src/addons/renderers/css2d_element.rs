//! Host presentation for CSS2D labels.

use std::any::Any;
use std::rc::Rc;

use super::{Css2DLabel, Css2DObject, Css2DRenderer};
use crate::{ObjectRef, RenderCamera};

/// A retained label owned by a scene node. Use interior mutability for host state.
/// Keep node references weak to avoid cycles. Immediate-mode hosts can instead
/// paint the sorted list returned by [`Css2DRenderer::render`].
pub trait Css2DElement: Any {
    /// Show or hide without changing attachment or stacking.
    fn set_visible(&self, visible: bool);
    /// Apply the transform and attach if needed. Stacking follows traversal.
    fn present(&self, renderer: &Css2DRenderer, label: &Css2DLabel);
    /// Set stacking order, larger values on top.
    fn set_z_index(&self, index: usize);
    /// Remove from the host if attached. May be called repeatedly.
    fn detach(&self);
    /// Independent, detached copy, like DOM `cloneNode(true)`.
    fn clone_element(&self) -> Rc<dyn Css2DElement>;
}

/// The label, renderer, render root and camera passed to a CSS2D render hook.
pub type Css2DHook = Rc<dyn Fn(&ObjectRef, &Css2DRenderer, &ObjectRef, &dyn RenderCamera)>;

/// Optional presentation state alongside the copyable [`Css2DObject`] transform.
/// Cloning the node copies the element but leaves render callbacks unset.
#[derive(Default)]
pub struct Css2DBinding {
    /// The host element, if any.
    pub element: Option<Rc<dyn Css2DElement>>,
    /// Runs after display is set, before reading the pivot and rotation.
    pub on_before_render: Option<Css2DHook>,
    /// Runs after presentation, before children and stacking.
    pub on_after_render: Option<Css2DHook>,
}

impl Clone for Css2DBinding {
    fn clone(&self) -> Self {
        Self {
            element: self.element.as_ref().map(|e| e.clone_element()),
            ..Self::default()
        }
    }
}

impl Css2DObject {
    /// Create a label backed by a native host element.
    pub fn with_element(element: Rc<dyn Css2DElement>) -> ObjectRef {
        let node = Self::new();
        node.borrow_mut().css2d.as_mut().unwrap().element = Some(element);
        node
    }
}

pub(super) fn element(node: &ObjectRef) -> Option<Rc<dyn Css2DElement>> {
    node.borrow().css2d.as_ref()?.element.clone()
}

pub(crate) fn detach_subtree(root: &ObjectRef) {
    root.traverse(&mut |node| {
        if let Some(element) = element(node) {
            element.detach();
        }
    });
}
