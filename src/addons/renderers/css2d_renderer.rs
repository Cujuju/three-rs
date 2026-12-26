//! Port of `three.js/examples/jsm/renderers/CSS2DRenderer.js` (at `5f610f5`),
//! with a host-neutral API.
//!
//! three.js' `CSS2DRenderer` writes `display`, `transformOrigin`, `transform`
//! and `zIndex` onto each `CSS2DObject`'s DOM element. Here there is no DOM:
//! [`Css2DObject`] carries only the scene-graph state (`center` and
//! `rotation_2d`) in a node's [`Payload::Css2DObject`], and
//! [`Css2DRenderer::render`] returns a [`Css2DLabel`] for every label in the
//! scene so the host draws them with its own UI.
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

use std::cmp::Ordering;

use crate::cameras::RenderCamera;
use crate::core::{Layers, Object3D, ObjectRef};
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
/// `element` (DOM) and the `removed` DOM-detach listener are omitted; the host
/// owns the label's visual representation.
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
    /// Top-left corner in viewport pixels for a label whose rendered size is
    /// `(width, height)`, applying [`center`](Self::center) as three.js's
    /// `translate(-100 * center.x%, -100 * center.y%) translate(tx, ty)` does.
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
/// orthographic camera, leaving DOM or UI drawing to the host.
///
/// `domElement`, `onBeforeRender` and `onAfterRender` are omitted.
#[derive(Clone, Debug)]
pub struct Css2DRenderer {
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
        let root_auto_update = root.borrow().matrix_world_auto_update;
        if root_auto_update {
            root.update_matrix_world(false);
        }

        let camera_parent = camera.node().and_then(ObjectRef::parent);
        if camera_parent.is_none() {
            if camera.matrix_world_auto_update() {
                camera.update_matrix_world();
            }
        } else if root_auto_update
            && camera
                .node()
                .is_some_and(|node| is_descendant_of(node, root))
        {
            // In three.js, `scene.updateMatrixWorld()` walks into a parented
            // camera and runs `Camera.updateMatrixWorld()`, which refreshes
            // `matrixWorldInverse`. `ObjectRef::update_matrix_world()` only
            // updates `matrix_world`, so sync the camera's inverse here.
            camera.update_matrix_world();
        }

        let view_matrix = camera.matrix_world_inverse();
        let mut view_projection_matrix = Matrix4::identity();
        view_projection_matrix.multiply_matrices(&camera.projection_matrix(), &view_matrix);

        let mut camera_position = Vector3::ZERO;
        camera_position.set_from_matrix_position(&camera.matrix_world());

        let near_z = match camera.coordinate_system() {
            CoordinateSystem::WebGl => -1.0,
            CoordinateSystem::WebGpu => 0.0,
        };

        let ctx = RenderContext {
            view_projection_matrix,
            camera_position,
            camera_layers: camera.layers(),
            near_z,
            width_half: self.width_half,
            height_half: self.height_half,
        };

        let mut records = Vec::new();
        collect_object(root, &ctx, &mut records);

        if !self.sort_objects {
            return records.into_iter().map(|record| record.label).collect();
        }

        // Mirrors `CSS2DRenderer`'s `zOrder`: only `traverseVisible` labels
        // participate in `zIndex` assignment (`zMax = sorted.length`).
        let mut active: Vec<Record> = Vec::with_capacity(records.len());
        let mut hidden_subtree: Vec<Css2DLabel> = Vec::new();
        for record in records {
            if record.in_visible_tree {
                active.push(record);
            } else {
                hidden_subtree.push(record.label);
            }
        }

        // Stable sort matching three.js: higher `renderOrder` first, then
        // smaller `distanceToCameraSquared` first.
        active.sort_by(|a, b| {
            b.render_order
                .partial_cmp(&a.render_order)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    a.distance_squared
                        .partial_cmp(&b.distance_squared)
                        .unwrap_or(Ordering::Equal)
                })
        });

        let z_max = active.len();
        for (i, record) in active.iter_mut().enumerate() {
            record.label.z_index = Some(z_max - i);
        }

        // Reverse `active` so the returned slice is in back-to-front draw
        // order (ascending `z_index`: `1..=z_max`).
        let mut out: Vec<Css2DLabel> = active
            .into_iter()
            .rev()
            .map(|record| record.label)
            .collect();
        out.extend(hidden_subtree);
        out
    }
}

struct RenderContext {
    view_projection_matrix: Matrix4,
    camera_position: Vector3,
    camera_layers: Layers,
    near_z: f64,
    width_half: f64,
    height_half: f64,
}

struct Record {
    label: Css2DLabel,
    in_visible_tree: bool,
    render_order: f64,
    distance_squared: f64,
}

fn is_descendant_of(node: &ObjectRef, root: &ObjectRef) -> bool {
    let mut current = node.parent();
    while let Some(parent) = current {
        if ObjectRef::ptr_eq(&parent, root) {
            return true;
        }
        current = parent.parent();
    }
    false
}

/// Mirrors `hideObject`: marks every descendant `Css2DObject` hidden without
/// projecting it or adding it to `zOrder`.
fn hide_object(object: &ObjectRef, out: &mut Vec<Record>) {
    let (css2d, children) = {
        let borrowed = object.borrow();
        (borrowed.css2d_object().copied(), borrowed.children.clone())
    };

    if let Some(css2d) = css2d {
        out.push(Record {
            label: Css2DLabel {
                object: object.clone(),
                position: Vector2::ZERO,
                center: css2d.center,
                rotation_2d: css2d.rotation_2d,
                visible: false,
                z_index: None,
            },
            in_visible_tree: false,
            render_order: 0.0,
            distance_squared: 0.0,
        });
    }

    for child in children {
        hide_object(&child, out);
    }
}

/// Mirrors `renderObject`: walks visible subtrees, projects `Css2DObject`s,
/// and delegates hidden subtrees to [`hide_object`].
fn collect_object(object: &ObjectRef, ctx: &RenderContext, out: &mut Vec<Record>) {
    let (object_visible, css2d, matrix_world, layers, render_order, children) = {
        let borrowed = object.borrow();
        (
            borrowed.visible,
            borrowed.css2d_object().copied(),
            borrowed.matrix_world,
            borrowed.layers,
            borrowed.render_order,
            borrowed.children.clone(),
        )
    };

    if !object_visible {
        hide_object(object, out);
        return;
    }

    if let Some(css2d) = css2d {
        let mut world_pos = Vector3::ZERO;
        world_pos.set_from_matrix_position(&matrix_world);

        let mut projected = world_pos;
        projected.apply_matrix4(&ctx.view_projection_matrix);

        let visible =
            (projected.z >= ctx.near_z && projected.z <= 1.0) && layers.test(&ctx.camera_layers);

        let position = if visible {
            Vector2::new(
                projected.x * ctx.width_half + ctx.width_half,
                -projected.y * ctx.height_half + ctx.height_half,
            )
        } else {
            Vector2::ZERO
        };

        let distance_squared = ctx.camera_position.distance_to_squared(&world_pos);

        out.push(Record {
            label: Css2DLabel {
                object: object.clone(),
                position,
                center: css2d.center,
                rotation_2d: css2d.rotation_2d,
                visible,
                z_index: None,
            },
            in_visible_tree: true,
            render_order,
            distance_squared,
        });
    }

    for child in children {
        collect_object(&child, ctx, out);
    }
}
