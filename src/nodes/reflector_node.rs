//! Port of `three.js/src/nodes/utils/ReflectorNode.js`: `reflector()`, a
//! planar mirror.
//!
//! Three splits it in two. `ReflectorNode` is a `TextureNode` whose uv is
//! `screenUV.flipX()`; `ReflectorBaseNode` holds the virtual cameras and render
//! targets and, as an `updateBefore` node of type `RENDER`, renders the scene
//! from the mirrored camera into a target before the object that carries it is
//! drawn, then points the texture node's `value` at that target.
//!
//! The port keeps the split. [`ReflectorNode`] is what the page holds: its
//! [`uv_node`](ReflectorNode::uv_node) is public to be reassigned exactly as
//! the page does (`groundReflector.uvNode = groundReflector.uvNode.add( … )`),
//! and [`ReflectorNode::node`] is the `TextureNode` a material's graph takes.
//! [`Reflector`] is `ReflectorBaseNode`; the renderer runs its
//! `updateBefore()` (`Renderer::update_reflectors`, `src/renderer/reflector.rs`),
//! because that is a nested `renderer.render()`.
//!
//! **Divergence** (`docs/nodes.md` §55): three samples one module-level
//! `_defaultRT.texture` from every reflector and rewrites `textureNode.value`
//! in place; a draw binds whatever `value` is when it is recorded. The port's
//! bindings are resolved from the program, so each reflector has its own
//! default texture, whose graph handle owns the reflector. The renderer
//! replaces it, per draw, with the `value` the reflector had when that draw's
//! object came up in the render list. The draw sees the texture three's
//! would.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::core::{Object3D, ObjectRef, WeakObjectRef};
use crate::nodes::tsl::{screen_uv, texture_uv};
use crate::nodes::NodeRef;
use crate::renderer::RenderTarget;
use crate::textures::Texture;

/// `reflector( parameters )`'s options. `generateMipmaps` and `depth` are not
/// ported: no graded page sets them.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ReflectorParameters {
    /// `target` — `new Object3D()` when `None`.
    pub target: Option<ObjectRef>,
    /// `resolutionScale`.
    pub resolution_scale: f64,
    /// `bounces` — whether this reflector renders while another one is
    /// rendering.
    pub bounces: bool,
    /// `samples` — the internal render target's MSAA sample count.
    pub samples: u32,
}

impl Default for ReflectorParameters {
    fn default() -> Self {
        Self {
            target: None,
            resolution_scale: 1.0,
            bounces: true,
            samples: 0,
        }
    }
}

/// `ReflectorBaseNode`'s state.
pub struct ReflectorBase {
    /// `target` — the object whose world transform is the mirror plane: its
    /// position is a point on the plane and its +Z the normal.
    pub target: ObjectRef,
    /// `resolutionScale`.
    pub resolution_scale: f64,
    /// `bounces`.
    pub bounces: bool,
    /// `samples`.
    pub samples: u32,
    /// `forceUpdate`.
    pub force_update: bool,
    /// `hasOutput`.
    pub has_output: bool,
    pub(crate) placeholder: Texture,
    pub(crate) value: Weak<Texture>,
    /// The object [`ReflectorNode::add_target_on_setup`] defers
    /// `object.add( target )` to, until the reflector is first set up.
    pub(crate) add_target_to: Option<WeakObjectRef>,
}

impl std::fmt::Debug for ReflectorBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReflectorBase")
            .field("resolution_scale", &self.resolution_scale)
            .field("bounces", &self.bounces)
            .field("samples", &self.samples)
            .finish_non_exhaustive()
    }
}

/// `ReflectorBaseNode` — a shared handle, as a JS object is.
#[derive(Clone, Debug)]
pub struct Reflector(Rc<RefCell<ReflectorBase>>);

impl Reflector {
    /// Borrows the shared [`ReflectorBase`].
    pub fn borrow(&self) -> std::cell::Ref<'_, ReflectorBase> {
        self.0.borrow()
    }

    /// Mutably borrows the shared [`ReflectorBase`].
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, ReflectorBase> {
        self.0.borrow_mut()
    }

    /// Identity, for the renderer's once-per-render bookkeeping.
    pub(crate) fn key(&self) -> usize {
        Rc::as_ptr(&self.0) as *const u8 as usize
    }

    /// The id of the texture the texture node was built over — the binding
    /// the renderer swaps for [`value`](Self::value).
    pub(crate) fn default_texture_id(&self) -> usize {
        self.0.borrow().placeholder.id()
    }

    /// `textureNode.value` from the last renderer, or the placeholder before
    /// rendering and after that renderer releases its targets.
    pub fn value(&self) -> Texture {
        let base = self.borrow();
        base.value
            .upgrade()
            .map_or_else(|| base.placeholder.clone(), |value| (*value).clone())
    }
}

thread_local! {
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static DEFAULT_UV: NodeRef = screen_uv().flip_x();
}

impl Drop for ReflectorBase {
    fn drop(&mut self) {
        let _ = LIVE.try_with(|count| count.set(count.get() - 1));
    }
}

pub(crate) fn any() -> bool {
    LIVE.get() != 0
}

/// `ReflectorNode` — the `TextureNode` half.
#[derive(Clone, Debug)]
pub struct ReflectorNode {
    /// `uvNode` — `screenUV.flipX()` until the page reassigns it.
    pub uv_node: NodeRef,
    reflector: Reflector,
}

impl ReflectorNode {
    /// `reflectorNode.reflector`.
    pub fn reflector(&self) -> &Reflector {
        &self.reflector
    }

    /// `reflectorNode.target` — add it to the mirror's mesh
    /// (`plane.add( groundReflector.target )`).
    pub fn target(&self) -> ObjectRef {
        self.reflector.0.borrow().target.clone()
    }

    /// `object.add( reflectorNode.target )` run when the reflector is first
    /// set up rather than now — for a mirror created inside a `colorNode`
    /// `Fn()`, whose body three runs when the material is first built
    /// (`WaterMesh`). That build is part of the first frame's render, after
    /// the scene's `updateMatrixWorld()`, so the frame's mirror is placed by
    /// the target's matrixWorld as it stands then — identity, with +Z as the
    /// normal — and only the next frame's sees the target where the object
    /// puts it. The renderer does the add in `update_reflectors`, just before
    /// the reflector's first `updateBefore()`.
    pub fn add_target_on_setup(&self, object: &ObjectRef) {
        self.reflector.0.borrow_mut().add_target_to = Some(object.downgrade());
    }

    /// The node itself, as a material graph uses it: a sample of the
    /// reflection at [`uv_node`](Self::uv_node). `setUpdateMatrix( false )`,
    /// so no uv transform.
    pub fn node(&self) -> NodeRef {
        let texture = self
            .reflector
            .borrow()
            .placeholder
            .clone()
            .with_reflector(self.reflector.clone());
        texture_uv(&texture, self.uv_node.clone())
    }
}

impl From<&ReflectorNode> for NodeRef {
    fn from(node: &ReflectorNode) -> Self {
        node.node()
    }
}

/// `reflector( parameters )`.
pub fn reflector(parameters: ReflectorParameters) -> ReflectorNode {
    // `const _defaultRT = new RenderTarget()`; `setup()` resizes it to the
    // drawing buffer before it can be sampled.
    let placeholder = RenderTarget::new(1, 1).texture();

    let base = Rc::new(RefCell::new(ReflectorBase {
        target: parameters
            .target
            .unwrap_or_else(|| Object3D::default().into_node()),
        resolution_scale: parameters.resolution_scale,
        bounces: parameters.bounces,
        samples: parameters.samples,
        force_update: false,
        has_output: false,
        placeholder,
        value: Weak::new(),
        add_target_to: None,
    }));

    LIVE.set(LIVE.get() + 1);

    ReflectorNode {
        uv_node: DEFAULT_UV.with(|uv| uv.clone()),
        reflector: Reflector(base),
    }
}
