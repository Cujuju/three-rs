//! Port of `three.js/examples/jsm/renderers/CSS2DRenderer.js` (at `5f610f5`),
//! with a host-neutral API.
//!
//! Bind a [`super::Css2DElement`] for retained presentation or paint
//! the projected labels returned by [`Css2DRenderer::render`] directly.
//!
//! # Example
//!
//! Attach labels to objects in a scene and read their projected positions,
//! visibility and draw order each frame:
//!
//! ```
//! use std::rc::Rc;
//!
//! use three_rs::addons::renderers::{Css2DObject, Css2DRenderer};
//! use three_rs::{
//!     box_geometry, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Scene, Vector2, Vector3,
//! };
//!
//! let scene = Scene::new();
//! let mesh = Mesh::new(
//!     Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
//!     MeshBasicNodeMaterial::new(),
//! );
//! mesh.borrow_mut().position.set(1.0, 0.5, 0.0);
//! scene.add(&mesh);
//!
//! // Attach a label as a child of the mesh so it inherits the mesh's transform.
//! let label = Css2DObject::new();
//! {
//!     let mut object = label.borrow_mut();
//!     object.name = "Box".into();
//!     object.position.set(0.0, 1.0, 0.0);
//!     object.css2d_object_mut().unwrap().center = Vector2::new(0.5, 1.0);
//! }
//! mesh.add(&label);
//!
//! let mut camera = PerspectiveCamera::new(45.0, 800.0 / 600.0, 0.1, 100.0);
//! camera.node.borrow_mut().position.set(0.0, 2.0, 6.0);
//! camera.look_at(&Vector3::ZERO);
//!
//! let mut label_renderer = Css2DRenderer::new();
//! label_renderer.set_size(800.0, 600.0);
//!
//! // Each frame: read projected positions in back-to-front draw order.
//! let labels = label_renderer.render(&scene, &mut camera);
//! for entry in &labels {
//!     if !entry.visible {
//!         continue;
//!     }
//!     // The host knows the label's pixel size and applies `center` via `top_left`.
//!     let top_left = entry.top_left(64.0, 20.0);
//!     assert!(top_left.x > 0.0 && top_left.y > 0.0);
//! }
//! assert_eq!(labels.len(), 1);
//! assert!(labels[0].visible);
//! assert_eq!(labels[0].z_index, Some(1));
//! ```

use super::css2d_element::element;
use crate::cameras::RenderCamera;
use crate::core::{Object3D, ObjectRef};
use crate::math::math_utils::cmp_f64;
use crate::math::{CoordinateSystem, Matrix4, Vector2, Vector3};
use crate::objects::{Payload, Scene};

/// `CSS2DObject extends Object3D`: the state a 2D label node carries in its
/// [`Payload::Css2DObject`].
///
/// Construct a scene-graph node with [`Css2DObject::new`] or
/// [`Css2DObject::of`] and attach it to any [`ObjectRef`] or [`Scene`] with
/// `.add(&label)`. The node's own `name`, `id`, `user_data`, `position`,
/// `visible`, `layers` and `render_order` live on [`Object3D`], as in three.js.
///
/// [`Object3D::css2d`] holds the element and hooks. Removing a label detaches
/// its entire label subtree, including on reparenting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Css2DObject {
    /// `CSS2DObject.center` — the label's anchor point and rotation pivot as a
    /// fraction of its own rendered size. `(0.5, 0.5)` is the midpoint;
    /// `(0.0, 0.0)` is the upper-left corner.
    pub center: Vector2,
    /// `CSS2DObject.rotation2D` — counter-clockwise rotation angle, in radians.
    pub rotation_2d: f64,
}

impl Default for Css2DObject {
    fn default() -> Self {
        Self {
            center: Vector2::new(0.5, 0.5),
            rotation_2d: 0.0,
        }
    }
}

impl Css2DObject {
    /// `new CSS2DObject()`, as a scene-graph [`ObjectRef`].
    #[allow(clippy::new_ret_no_self)] // Mirrors three.js's constructor and returns a scene-graph `ObjectRef`, as `Mesh::new`, `Sprite::new` and `ClippingGroup::new` do.
    pub fn new() -> ObjectRef {
        Self::of(Self::default())
    }

    /// A `CSS2DObject` scene-graph node holding `label`.
    pub fn of(label: Self) -> ObjectRef {
        Object3D {
            payload: Payload::Css2DObject(label),
            css2d: Some(Box::default()),
            ..Default::default()
        }
        .into_node()
    }
}

/// The projected screen position, visibility and draw order [`Css2DRenderer::render`]
/// computes for one [`Css2DObject`].
///
/// A CSS host can place the label with `transform-origin: (100 * center.x)%
/// (100 * center.y)%` and `transform: translate(-100 * center.x%, -100 *
/// center.y%) translate(position.x px, position.y px) rotate(-rotation_2d rad)`.
/// A host that measures the label's pixel `(width, height)` can call
/// [`top_left`](Self::top_left).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Css2DLabel {
    /// The [`Css2DObject`] node this entry corresponds to.
    pub object: ObjectRef,
    /// Projected anchor point in viewport pixels, top-left origin (`+x` right,
    /// `+y` down) — three.js's `(tx, ty)`. Valid when [`visible`](Self::visible)
    /// is `true`; [`Vector2::ZERO`] when hidden.
    pub position: Vector2,
    /// `CSS2DObject.center`: anchor point as a fraction of the label's own
    /// size (`(0.5, 0.5)` is centred; `(0.0, 0.0)` is top-left).
    pub center: Vector2,
    /// `CSS2DObject.rotation2D`: counter-clockwise rotation in radians.
    pub rotation_2d: f64,
    /// Whether the label should be shown. `false` if this object or any
    /// ancestor has `visible == false`, if the projected depth falls outside
    /// the camera's near/far clip planes, or if `object.layers.test(&camera.layers())`
    /// is `false`.
    pub visible: bool,
    /// Three.js's `zIndex` (`1..=n`, larger draws on top), ordered by
    /// `render_order` (higher on top) and then world distance to the camera
    /// (nearer on top). `None` when [`Css2DRenderer::sort_objects`] is `false`
    /// or when this object or an ancestor has `visible == false`.
    pub z_index: Option<usize>,
}

impl Css2DLabel {
    /// CSS `transform-origin` and `transform` for a visible label.
    pub fn css_transform(&self) -> (String, String) {
        // JavaScript stringifies negative zero as "0".
        let negate = |value: f64| if value == 0.0 { 0.0 } else { -value };
        let cx = self.center.x * 100.0;
        let cy = self.center.y * 100.0;
        (
            format!("{cx}% {cy}%"),
            format!(
                "translate({}%, {}%) translate({}px, {}px) rotate({}rad)",
                negate(cx),
                negate(cy),
                self.position.x,
                self.position.y,
                negate(self.rotation_2d)
            ),
        )
    }

    /// Top-left corner in viewport pixels for a label whose rendered size is
    /// `(width, height)`, applying [`center`](Self::center) as three.js's
    /// `translate(-100 * center.x%, -100 * center.y%) translate(tx, ty)` does.
    /// This is the unrotated box: rotate it about [`position`](Self::position)
    /// by [`rotation_2d`](Self::rotation_2d).
    pub fn top_left(&self, width: f64, height: f64) -> Vector2 {
        Vector2::new(
            self.position.x - self.center.x * width,
            self.position.y - self.center.y * height,
        )
    }
}

/// Port of `three.js/examples/jsm/renderers/CSS2DRenderer.js`.
///
/// Projects every [`Css2DObject`] in a scene into viewport pixel coordinates
/// and computes visibility and stacking order for a perspective or
/// orthographic camera. Bound elements are presented in traversal order,
/// between their before and after hooks, then stacked in a second pass.
#[derive(Clone, Debug)]
pub struct Css2DRenderer {
    #[cfg(target_arch = "wasm32")]
    pub(super) dom_element: Option<web_sys::HtmlElement>,
    width: f64,
    height: f64,
    width_half: f64,
    height_half: f64,
    /// `CSS2DRenderer.sortObjects` — when `true` (default), computes
    /// [`Css2DLabel::z_index`] from `render_order` and distance to the camera
    /// and returns labels in back-to-front draw order. When `false`,
    /// `z_index` is `None` and labels stay in scene traversal order.
    pub sort_objects: bool,
}

impl Default for Css2DRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Css2DRenderer {
    /// `new CSS2DRenderer()`.
    pub fn new() -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            dom_element: None,
            width: 0.0,
            height: 0.0,
            width_half: 0.0,
            height_half: 0.0,
            sort_objects: true,
        }
    }

    /// `renderer.setSize( width, height )`.
    pub fn set_size(&mut self, width: f64, height: f64) {
        self.width = width;
        self.height = height;
        self.width_half = width / 2.0;
        self.height_half = height / 2.0;
        #[cfg(target_arch = "wasm32")]
        self.resize_dom();
    }

    /// `renderer.getSize()` — returns `(width, height)`.
    pub fn get_size(&self) -> (f64, f64) {
        (self.width, self.height)
    }

    /// `renderer.render( scene, camera )`: updates matrices as three.js does,
    /// projects every [`Css2DObject`] in `scene`, and returns the label list.
    ///
    /// When [`sort_objects`](Self::sort_objects) is `true`, entries with a
    /// [`z_index`](Css2DLabel::z_index) are returned in back-to-front draw
    /// order (ascending `z_index`, so a painter loop draws nearer / higher
    /// `render_order` labels on top), followed by any labels under a
    /// `visible == false` ancestor (`z_index: None`, `visible: false`). When
    /// `sort_objects` is `false`, all entries stay in depth-first traversal
    /// order with `z_index: None`.
    ///
    /// Divergence from three.js at `5f610f5`: three.js hardcodes
    /// `_vector.z >= -1 && _vector.z <= 1`, which assumes
    /// `WebGLCoordinateSystem`. Because `three-rs` cameras default to
    /// [`CoordinateSystem::WebGpu`] (clip `z` in `[0, 1]`), this port uses
    /// `0.0..=1.0` for `WebGpu` and `-1.0..=1.0` for `WebGl` — matching the
    /// exact same view-space `[near, far]` frustum slab under both coordinate
    /// systems.
    pub fn render(
        &self,
        scene: &Scene,
        camera: &mut (impl RenderCamera + ?Sized),
    ) -> Vec<Css2DLabel> {
        self.render_object(&scene.node, camera)
    }

    /// `renderer.render( object, camera )` for any scene-graph [`ObjectRef`]
    /// root, not only a [`Scene`].
    pub fn render_object(
        &self,
        root: &ObjectRef,
        camera: &mut (impl RenderCamera + ?Sized),
    ) -> Vec<Css2DLabel> {
        if root.borrow().matrix_world_auto_update {
            root.update_matrix_world(false);
        }
        let parented = camera.node().and_then(ObjectRef::parent).is_some();
        if !parented && camera.matrix_world_auto_update() {
            camera.update_matrix_world();
        }

        // In three.js whatever updates a camera's `matrixWorld` also refreshes
        // `matrixWorldInverse` (excluding scale). `ObjectRef::update_matrix_world()`
        // does not reach the camera's copy, so derive the view matrix here.
        let view_matrix = crate::cameras::camera_matrix_world_inverse(&camera.matrix_world());
        let mut view_projection_matrix = Matrix4::identity();
        view_projection_matrix.multiply_matrices(&camera.projection_matrix(), &view_matrix);

        let near_z = match camera.coordinate_system() {
            CoordinateSystem::WebGl => -1.0,
            CoordinateSystem::WebGpu => 0.0,
        };

        let ctx = RenderContext {
            renderer: self,
            root,
            camera: camera.as_camera(),
            view_projection_matrix,
            near_z,
        };
        let mut records = Vec::new();
        ctx.collect(root, true, &mut records);
        if !self.sort_objects {
            return records.into_iter().map(|record| record.label).collect();
        }

        // Revisit the live tree: hooks may change visibility or render order.
        let mut indices = std::collections::HashMap::with_capacity(records.len());
        for (i, record) in records.iter().enumerate() {
            indices.insert(record.label.object.as_ptr(), i);
        }
        let mut active = Vec::new();
        root.traverse_visible(&mut |node| {
            if let Some(&i) = indices.get(&node.as_ptr()) {
                active.push((i, node.borrow().render_order));
            }
        });
        active.sort_by(|&(a, order_a), &(b, order_b)| {
            cmp_f64(order_b, order_a)
                .then_with(|| cmp_f64(records[a].distance_squared, records[b].distance_squared))
        });
        for (rank, &(i, _)) in active.iter().enumerate() {
            let label = &mut records[i].label;
            let index = active.len() - rank;
            label.z_index = Some(index);
            if let Some(element) = element(&label.object) {
                element.set_z_index(index);
            }
        }
        let mut out = Vec::with_capacity(records.len());
        for (i, _) in active.into_iter().rev() {
            out.push(records[i].label.clone());
        }
        out.extend(
            records
                .into_iter()
                .map(|r| r.label)
                .filter(|l| l.z_index.is_none()),
        );
        out
    }
}

struct RenderContext<'a> {
    renderer: &'a Css2DRenderer,
    root: &'a ObjectRef,
    camera: &'a dyn RenderCamera,
    view_projection_matrix: Matrix4,
    near_z: f64,
}

struct Record {
    label: Css2DLabel,
    distance_squared: f64,
}

impl RenderContext<'_> {
    fn collect(&self, node: &ObjectRef, parent_visible: bool, out: &mut Vec<Record>) {
        let in_tree = parent_visible && node.borrow().visible;
        let transform = node.borrow().css2d_object().copied();
        if let Some(transform) = transform {
            out.push(self.project(node, in_tree, transform));
        }
        for child in node.children() {
            self.collect(&child, in_tree, out);
        }
    }

    fn project(&self, node: &ObjectRef, in_tree: bool, initial: Css2DObject) -> Record {
        let mut projected = Vector3::ZERO;
        if in_tree {
            projected.set_from_matrix_position(&node.borrow().matrix_world);
            projected.apply_matrix4(&self.view_projection_matrix);
        }
        let visible = in_tree
            && (self.near_z..=1.0).contains(&projected.z)
            && node.borrow().layers.test(&self.camera.layers());
        let element = element(node);
        if let Some(element) = &element {
            element.set_visible(visible);
        }
        let renderer = self.renderer;
        let position = if visible {
            let before = node
                .borrow()
                .css2d
                .as_ref()
                .and_then(|b| b.on_before_render.clone());
            if let Some(before) = before {
                before(node, renderer, self.root, self.camera);
            }
            Vector2::new(
                projected.x * renderer.width_half + renderer.width_half,
                -projected.y * renderer.height_half + renderer.height_half,
            )
        } else {
            Vector2::ZERO
        };
        let css2d = node.borrow().css2d_object().copied().unwrap_or(initial);
        let label = Css2DLabel {
            object: node.clone(),
            position,
            center: css2d.center,
            rotation_2d: css2d.rotation_2d,
            visible,
            z_index: None,
        };
        if visible {
            if let Some(element) = element {
                element.present(renderer, &label);
            }
            let after = node
                .borrow()
                .css2d
                .as_ref()
                .and_then(|b| b.on_after_render.clone());
            if let Some(after) = after {
                after(node, renderer, self.root, self.camera);
            }
        }

        let mut world = Vector3::ZERO;
        world.set_from_matrix_position(&node.borrow().matrix_world);
        let mut camera = Vector3::ZERO;
        camera.set_from_matrix_position(&self.camera.matrix_world());
        Record {
            label,
            distance_squared: camera.distance_to_squared(&world),
        }
    }
}
