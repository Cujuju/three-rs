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
//! default texture, which the renderer finds in this module's registry and
//! replaces, per draw, with the `value` the reflector had when that draw's
//! object came up in the render list. The draw sees the texture three's
//! would.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::{PerspectiveCamera, RenderCamera};
use crate::core::{Object3D, ObjectRef};
use crate::nodes::tsl::{depth_texture_sample, screen_uv, texture_bicubic, texture_uv};
use crate::nodes::{NodeRef, TextureSource};
use crate::renderer::RenderTarget;
use crate::textures::{DepthTexture, Texture};

/// `reflector( parameters )`'s options.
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
    /// `generateMipmaps` — whether the reflection gets a mip chain, for
    /// [`ReflectorNode::bicubic`].
    pub generate_mipmaps: bool,
    /// `depth` — whether the reflection's depth can be read, through
    /// [`ReflectorNode::depth_node`].
    pub depth: bool,
}

impl Default for ReflectorParameters {
    fn default() -> Self {
        Self {
            target: None,
            resolution_scale: 1.0,
            bounces: true,
            samples: 0,
            generate_mipmaps: false,
            depth: false,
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
    /// `generateMipmaps`.
    pub generate_mipmaps: bool,
    /// `depth`.
    pub depth: bool,
    /// `forceUpdate`.
    pub force_update: bool,
    /// `hasOutput`.
    pub has_output: bool,
    /// `virtualCameras`, keyed on the id of the camera being mirrored.
    pub(crate) virtual_cameras: HashMap<u32, PerspectiveCamera>,
    /// `renderTargets`, keyed on the id of the *virtual* camera.
    pub(crate) render_targets: HashMap<u32, RenderTarget>,
    /// `_defaultRT` — what the texture node samples before this reflector has
    /// rendered anything. One per reflector here; see the module docs.
    pub(crate) default_render_target: RenderTarget,
    /// `textureNode.value`.
    pub(crate) value: Texture,
    /// `textureNode.getDepthNode().value`, once a render has set it.
    pub(crate) depth_value: Option<DepthTexture>,
    /// `NodeFrame.updateBeforeMap`'s `frameId` for this node: the frame each
    /// camera's reflection was last updated in. Read only when `bounces` is
    /// `false`, which is what makes `updateBeforeType` `FRAME`.
    pub(crate) updated_frames: HashMap<u32, u64>,
}

impl std::fmt::Debug for ReflectorBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReflectorBase")
            .field("resolution_scale", &self.resolution_scale)
            .field("bounces", &self.bounces)
            .field("samples", &self.samples)
            .field("virtual_cameras", &self.virtual_cameras.len())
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

    /// `textureNode.value`.
    pub fn value(&self) -> Texture {
        self.0.borrow().value.clone()
    }

    /// `getVirtualCamera( camera )`: the camera the reflection of `camera` is
    /// drawn from, a clone of it made the first time it is asked for. Its
    /// layers are the page's to change, so that a mirror can show what the
    /// camera itself does not see
    /// (`reflection.reflector.getVirtualCamera( camera ).layers.enable( 1 )`).
    ///
    /// The layers are copied from `camera` once; the transform and the
    /// projection are overwritten every time the reflector renders.
    ///
    /// The borrow must end before the next render, which takes the camera.
    pub fn virtual_camera(
        &self,
        camera: &dyn RenderCamera,
    ) -> std::cell::RefMut<'_, PerspectiveCamera> {
        std::cell::RefMut::map(self.0.borrow_mut(), |base| {
            base.virtual_cameras
                .entry(camera.id())
                .or_insert_with(|| clone_camera(camera))
        })
    }

    /// The textures this reflector's nodes were built over, each with the
    /// one it stands for now.
    pub(crate) fn overrides(&self) -> Vec<(usize, TextureSource)> {
        let base = self.0.borrow();
        let mut overrides = vec![(
            base.default_render_target.texture().id(),
            TextureSource::Texture2D(base.value.clone()),
        )];
        if let (Some(default), Some(value)) = (
            base.default_render_target.depth_texture(),
            &base.depth_value,
        ) {
            overrides.push((default.id(), TextureSource::Depth(value.clone())));
        }
        overrides
    }
}

/// `camera.clone()`, as far as the virtual camera reads it: everything that
/// `updateBefore()` does not overwrite on every call is the layers and the
/// projection matrix's inverse.
pub(crate) fn clone_camera(camera: &dyn RenderCamera) -> PerspectiveCamera {
    let mut virtual_camera = PerspectiveCamera::new(50.0, 1.0, camera.near(), camera.far());
    virtual_camera.node.borrow_mut().layers = camera.layers();
    virtual_camera.projection_matrix = camera.projection_matrix();
    virtual_camera.projection_matrix_inverse = camera.projection_matrix_inverse();
    virtual_camera
}

thread_local! {
    /// Default texture id → reflector, so the renderer can tell a reflector's
    /// binding from any other texture's.
    ///
    /// The entries are strong. In three the material graph keeps the
    /// `ReflectorBaseNode` alive through the `ReflectorNode` it holds; here
    /// the graph holds only the texture node over the default texture, so the
    /// registry keeps the reflector until nothing but the reflector itself
    /// holds that texture any more ([`prune`]).
    static REGISTRY: RefCell<HashMap<usize, Rc<RefCell<ReflectorBase>>>> =
        RefCell::new(HashMap::new());
    /// `const _defaultUV = screenUV.flipX()` — one node for every reflector.
    static DEFAULT_UV: NodeRef = screen_uv().flip_x();
}

impl ReflectorBase {
    /// Whether anything outside this reflector — a [`ReflectorNode`], a
    /// material graph, a built program's bindings — still holds its default texture.
    fn is_sampled(&self) -> bool {
        let texture = self.default_render_target.texture();
        // This clone, the render target's own handle, and `value` when it is
        // still the default texture.
        let own = 2 + usize::from(self.value.id() == texture.id());
        // The depth texture likewise: this clone and the render target's own.
        // `depth_value` is never the default one.
        let depth = self.default_render_target.depth_texture();
        texture.handle_count() > own || depth.is_some_and(|depth| depth.owner().strong_count() > 2)
    }
}

/// Drops every reflector nothing samples any more.
fn prune(registry: &mut HashMap<usize, Rc<RefCell<ReflectorBase>>>) {
    registry.retain(|_, base| base.try_borrow().map_or(true, |base| base.is_sampled()));
}

/// The reflector whose default texture is `texture_id`, if there is one.
pub(crate) fn lookup(texture_id: usize) -> Option<Reflector> {
    REGISTRY.with(|registry| registry.borrow().get(&texture_id).cloned().map(Reflector))
}

/// Whether any reflector is still sampled — the renderer skips the per-item
/// lookup entirely on every page that has none.
pub(crate) fn any() -> bool {
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        prune(&mut registry);
        !registry.is_empty()
    })
}

/// `ReflectorNode` — the `TextureNode` half.
#[derive(Clone, Debug)]
pub struct ReflectorNode {
    /// `uvNode` — `screenUV.flipX()` until the page reassigns it.
    pub uv_node: NodeRef,
    reflector: Reflector,
    /// The default texture, held so that [`prune`] keeps the reflector while
    /// this node is only in a closure that has yet to sample it, as in
    /// `hashBlur( reflection )` before the material's first build.
    texture: Texture,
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

    /// The node itself, as a material graph uses it: a sample of the
    /// reflection at [`uv_node`](Self::uv_node). `updateMatrix` is `false`,
    /// so no uv transform.
    pub fn node(&self) -> NodeRef {
        self.sample(self.uv_node.clone())
    }

    /// `reflectorNode.sample( uv )`.
    pub fn sample(&self, uv: impl Into<NodeRef>) -> NodeRef {
        texture_uv(&self.default_texture(), uv.into())
    }

    /// `textureBicubic( reflectorNode, strength )`. A method because the port's
    /// [`texture_bicubic`] takes the map, which here is the reflector's own.
    pub fn bicubic(&self, strength: impl Into<NodeRef>) -> NodeRef {
        texture_bicubic(&self.default_texture(), self.uv_node.clone(), strength)
    }

    /// `reflectorNode.getDepthNode()`.
    ///
    /// # Panics
    ///
    /// When the reflector was made without [`ReflectorParameters::depth`],
    /// where three throws.
    pub fn depth_node(&self) -> ReflectorDepthNode {
        let depth = self
            .reflector
            .0
            .borrow()
            .default_render_target
            .depth_texture();
        ReflectorDepthNode {
            uv_node: DEFAULT_UV.with(|uv| uv.clone()),
            texture: depth.expect(
                "three-rs: ReflectorNode: Depth node can only be requested when the reflector \
                 is created with depth: true",
            ),
        }
    }

    fn default_texture(&self) -> Texture {
        self.texture.clone()
    }
}

/// `reflectorNode.getDepthNode()` — a second `ReflectorNode` over the same
/// base, whose texture is the reflection's depth. A depth texture is not
/// filterable, so each sample is a `textureLoad` and a `float`.
#[derive(Clone, Debug)]
pub struct ReflectorDepthNode {
    /// `uvNode` — `screenUV.flipX()`, whatever the colour node's became.
    pub uv_node: NodeRef,
    texture: DepthTexture,
}

impl ReflectorDepthNode {
    /// The depth at [`uv_node`](Self::uv_node).
    pub fn node(&self) -> NodeRef {
        self.sample(self.uv_node.clone())
    }

    /// `depthNode.sample( uv )`.
    pub fn sample(&self, uv: impl Into<NodeRef>) -> NodeRef {
        depth_texture_sample(&self.texture, uv.into())
    }
}

impl From<&ReflectorDepthNode> for NodeRef {
    fn from(node: &ReflectorDepthNode) -> Self {
        node.node()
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
    let default_render_target = RenderTarget::new(1, 1);
    if parameters.depth {
        default_render_target.set_samples(parameters.samples);
        default_render_target.set_depth_texture(DepthTexture::new());
    }
    let value = default_render_target.texture();
    let texture = value.clone();
    let texture_id = value.id();

    let base = Rc::new(RefCell::new(ReflectorBase {
        target: parameters
            .target
            .unwrap_or_else(|| Object3D::default().into_node()),
        resolution_scale: parameters.resolution_scale,
        bounces: parameters.bounces,
        samples: parameters.samples,
        generate_mipmaps: parameters.generate_mipmaps,
        depth: parameters.depth,
        force_update: false,
        has_output: false,
        virtual_cameras: HashMap::new(),
        render_targets: HashMap::new(),
        default_render_target,
        value,
        depth_value: None,
        updated_frames: HashMap::new(),
    }));

    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        registry.insert(texture_id, base.clone());
        if let Some(depth) = base.borrow().default_render_target.depth_texture() {
            registry.insert(depth.id(), base.clone());
        }
    });

    ReflectorNode {
        uv_node: DEFAULT_UV.with(|uv| uv.clone()),
        reflector: Reflector(base),
        texture,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `getVirtualCamera()` clones the camera once and keeps the clone, so the
    /// layers a page gives it stay, and the camera's own do not change.
    #[test]
    fn a_virtual_camera_keeps_its_own_layers() {
        let reflection = reflector(ReflectorParameters::default());
        let camera = PerspectiveCamera::new(60.0, 1.6, 0.5, 1500.0);
        camera.node.borrow_mut().layers.enable(2);
        let other = PerspectiveCamera::new(60.0, 1.6, 0.5, 1500.0);

        let virtual_layers = |camera: &PerspectiveCamera| {
            let virtual_camera = reflection.reflector().virtual_camera(camera);
            let layers = virtual_camera.node.borrow().layers.mask;
            layers
        };
        {
            let virtual_camera = reflection.reflector().virtual_camera(&camera);
            virtual_camera.node.borrow_mut().layers.enable(1);
        }
        assert_eq!(virtual_layers(&camera), 0b111);
        assert_eq!(camera.node.borrow().layers.mask, 0b101);
        assert_eq!(virtual_layers(&other), 0b1);
    }
}
