//! Browser presentation for CSS2D labels.

use std::rc::Rc;

use js_sys::wasm_bindgen::JsCast;
use web_sys::HtmlElement;

use super::{Css2DElement, Css2DLabel, Css2DObject, Css2DRenderer};
use crate::ObjectRef;

fn div() -> HtmlElement {
    web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .create_element("div")
        .unwrap()
        .unchecked_into()
}

fn style(element: &HtmlElement, name: &str, value: &str) {
    element.style().set_property(name, value).unwrap();
}

impl Css2DRenderer {
    /// Render into a supplied container or create a detached div in the current document.
    /// Append [`Self::dom_element`] to the page and call [`Self::set_size`] before rendering.
    pub fn with_dom_element(container: Option<HtmlElement>) -> Self {
        let container = container.unwrap_or_else(div);
        style(&container, "overflow", "hidden");
        let mut renderer = Self::new();
        renderer.dom_element = Some(container);
        renderer
    }

    /// The container, absent for a projection-only renderer.
    pub fn dom_element(&self) -> Option<&HtmlElement> {
        self.dom_element.as_ref()
    }

    pub(super) fn resize_dom(&self) {
        if let Some(container) = self.dom_element() {
            let (width, height) = self.get_size();
            style(container, "width", &format!("{width}px"));
            style(container, "height", &format!("{height}px"));
        }
    }
}

impl Css2DObject {
    /// Bind an HTML element or create a div in the current document.
    pub fn with_html_element(element: Option<HtmlElement>) -> ObjectRef {
        let element = element.unwrap_or_else(div);
        style(&element, "position", "absolute");
        style(&element, "user-select", "none");
        element.set_draggable(false);
        Self::with_element(Rc::new(element))
    }

    /// The bound element, including a deep copy after cloning the node.
    pub fn html_element(node: &ObjectRef) -> Option<HtmlElement> {
        let element = super::css2d_element::element(node)?;
        (element.as_ref() as &dyn std::any::Any)
            .downcast_ref::<HtmlElement>()
            .cloned()
    }
}

impl Css2DElement for HtmlElement {
    fn set_visible(&self, visible: bool) {
        style(self, "display", if visible { "" } else { "none" });
    }

    fn present(&self, renderer: &Css2DRenderer, label: &Css2DLabel) {
        let (origin, transform) = label.css_transform();
        style(self, "transform-origin", &origin);
        style(self, "transform", &transform);
        if let Some(container) = renderer.dom_element() {
            if self.parent_element().as_ref() != Some(container.as_ref()) {
                container.append_child(self).unwrap();
            }
        }
    }

    fn set_z_index(&self, index: usize) {
        style(self, "z-index", &index.to_string());
    }

    fn detach(&self) {
        self.remove();
    }

    fn clone_element(&self) -> Rc<dyn Css2DElement> {
        Rc::new(
            self.clone_node_with_deep(true)
                .unwrap()
                .unchecked_into::<HtmlElement>(),
        )
    }
}
