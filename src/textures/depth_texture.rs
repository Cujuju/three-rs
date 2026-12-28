//! Port of `three.js/src/textures/DepthTexture.js` (rung 1 subset).
//!
//! The handle is an `Rc` so that the JS pattern in the example — one
//! `DepthTexture` referenced both by the render target and by the quad
//! material's colour node — maps across directly.

use super::TextureId;
use crate::error::Error;
use std::cell::RefCell;
use std::rc::Rc;

/// `three.js/src/constants.js` texture types, as far as the port needs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureType {
    /// `UnsignedByteType`.
    UnsignedByte,
    /// `HalfFloatType`.
    HalfFloat,
    /// `UnsignedIntType`.
    UnsignedInt,
    /// `FloatType`.
    Float,
}

impl TextureType {
    /// Whether this type can back a render target's colour attachment.
    pub(crate) fn is_color(self) -> bool {
        matches!(
            self,
            TextureType::UnsignedByte | TextureType::HalfFloat | TextureType::Float
        )
    }

    /// Whether this type can back a depth attachment.
    pub(crate) fn is_depth(self) -> bool {
        matches!(self, TextureType::UnsignedInt | TextureType::Float)
    }

    /// `WebGPUTextureUtils.getFormat()` for a colour texture with
    /// `RGBAFormat` and `NoColorSpace`.
    ///
    /// `pub(crate)`: the type is checked where the caller supplies it
    /// (`RenderTarget::new_with_options`), which is what turns the mismatch
    /// into an [`Error`] rather than the panic below.
    pub(crate) fn color_gpu_format(self) -> wgpu::TextureFormat {
        match self {
            TextureType::UnsignedByte => wgpu::TextureFormat::Rgba8Unorm,
            TextureType::HalfFloat => wgpu::TextureFormat::Rgba16Float,
            TextureType::Float => wgpu::TextureFormat::Rgba32Float,
            other => panic!(
                "three-rs: the render target's texture type is a colour type \
                 (RenderTarget::new_with_options checks it), got {other:?}"
            ),
        }
    }
}

/// `three.js/src/constants.js` texture filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureFilter {
    /// `NearestFilter`.
    Nearest,
    /// `LinearFilter`.
    Linear,
}

/// `three.js/src/constants.js` texture compare functions, as far as the port
/// needs them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextureCompareFunction {
    /// `LessCompare`.
    Less,
    /// `LessEqualCompare`, what `ShadowNode.setupRenderTarget()` sets.
    #[default]
    LessEqual,
    /// `GreaterEqualCompare`, what it sets for a reversed depth buffer.
    GreaterEqual,
}

/// The state behind a [`DepthTexture`] handle.
#[derive(Debug)]
pub struct DepthTextureInner {
    /// `texture.type` — `UnsignedIntType` or `FloatType`.
    pub texture_type: TextureType,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.minFilter`.
    pub min_filter: TextureFilter,
    /// `texture.image.width`.
    pub width: u32,
    /// `texture.image.height`.
    pub height: u32,
    /// `texture.image.depth` of an array texture; 0 for a plain 2-D one.
    pub layers: u32,
    /// `texture.compareFunction`, for the comparison sampler. Three leaves it
    /// `null` until it is set, which is the choice between a comparison and an
    /// ordinary read; the port makes that choice where the texture is bound.
    pub compare_function: TextureCompareFunction,
    /// The GPU texture, created by the renderer when the owning render target
    /// is first used.
    pub(crate) gpu: Option<wgpu::Texture>,
    /// `depthTexture.renderTarget`, weak so the attachment cannot keep its
    /// producer alive. A second target may share this texture.
    pub(crate) render_target: Option<super::TextureOwner>,
    /// `texture.isMultisampleRenderTargetTexture` — set when the owning render
    /// target's `samples` is raised above 1, which is what makes the node
    /// builder declare the binding `texture_depth_multisampled_2d` and the
    /// bind-group layout entry `multisampled: true`.
    pub multisample: bool,
    /// Whether the GPU texture is also a copy source and destination — see
    /// `DepthTexture::set_copyable`.
    pub copyable: bool,
    /// A copy of the framebuffer's depth, not an attachment: the
    /// `DepthTexture` of `viewportDepthTexture()`, which has no
    /// `renderTarget`. `WebGPUUtils.getTextureSampleData()` gives such a
    /// texture `renderer.currentSamples`, so whether a shader binds it
    /// multisampled follows the pass being drawn, not `multisample`.
    pub(crate) framebuffer: bool,
}

/// three.js' `DepthTexture`.
#[derive(Clone)]
pub struct DepthTexture(Rc<RefCell<DepthTextureInner>>, TextureId);

/// The id is identity, not content: leaving it out keeps the `Debug` of a
/// binding description — what `examples/dump_wgsl.rs` prints beside the WGSL —
/// a function of the texture itself.
impl std::fmt::Debug for DepthTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DepthTexture").field(&self.0).finish()
    }
}

impl Default for DepthTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl DepthTexture {
    /// `depthTexture.dispose()` — drops this handle, and nothing more: a texture
    /// handle is an `Rc`, so the renderer frees the GPU side once every handle
    /// is gone, at the top of the next render (`docs/scene-graph.md`,
    /// "Identity and eviction"). Dropping the handle does the same; this
    /// exists so three.js code ports line for line.
    pub fn dispose(self) {}

    /// `new DepthTexture()`: `UnsignedIntType`, `NearestFilter`, no size yet.
    pub fn new() -> Self {
        Self(
            Rc::new(RefCell::new(DepthTextureInner {
                texture_type: TextureType::UnsignedInt,
                mag_filter: TextureFilter::Nearest,
                min_filter: TextureFilter::Nearest,
                width: 0,
                height: 0,
                layers: 0,
                compare_function: TextureCompareFunction::default(),
                gpu: None,
                render_target: None,
                multisample: false,
                copyable: false,
                framebuffer: false,
            })),
            TextureId::next(),
        )
    }

    /// The `DepthTexture` `ViewportDepthTextureNode` copies the framebuffer's
    /// depth into; see [`DepthTextureInner::framebuffer`].
    pub(crate) fn new_framebuffer() -> Self {
        let texture = Self::new();
        texture.0.borrow_mut().framebuffer = true;
        texture
    }

    /// Whether this is a [`new_framebuffer`](Self::new_framebuffer) texture.
    pub(crate) fn is_framebuffer(&self) -> bool {
        self.0.borrow().framebuffer
    }

    /// `new DepthTexture( width, height, …, depth )` with a depth: a 2-D array
    /// of `layers` layers, sized by the render target it is attached to. A
    /// shadow comparison reads one with
    /// [`shadow_map_compare_layer`](crate::nodes::tsl::shadow_map_compare_layer).
    pub fn new_array(layers: u32) -> Self {
        assert!(
            layers > 0,
            "three-rs: an array texture has at least one layer"
        );
        let texture = Self::new();
        texture.0.borrow_mut().layers = layers;
        texture
    }

    /// `texture.image.depth` for an array texture, 0 for a plain 2-D one.
    pub fn layers(&self) -> u32 {
        self.0.borrow().layers
    }

    /// `texture.isArrayTexture`.
    pub fn is_array(&self) -> bool {
        self.layers() > 0
    }

    /// `depthTexture.compareFunction = …`, what a comparison sampler on this
    /// texture tests with. `LessEqualCompare` until it is set.
    pub fn set_compare_function(&self, compare_function: TextureCompareFunction) {
        self.0.borrow_mut().compare_function = compare_function;
    }

    /// `depthTexture.minFilter = depthTexture.magFilter = LinearFilter` —
    /// what `ShadowNode.setupRenderTarget()` sets for PCF, so that the
    /// comparison sampler gives four bilinear-weighted comparisons per tap.
    pub fn set_filters(&self, min_filter: TextureFilter, mag_filter: TextureFilter) {
        let mut inner = self.0.borrow_mut();
        inner.min_filter = min_filter;
        inner.mag_filter = mag_filter;
    }

    /// `texture.isMultisampleRenderTargetTexture`, which
    /// `RenderTarget::set_samples` keeps in step with the target's sample
    /// count. A multisampled depth attachment is never resolved — the fog
    /// composite reads sample 0 of it directly.
    pub fn set_multisample(&self, multisample: bool) {
        let mut inner = self.0.borrow_mut();
        if inner.multisample != multisample {
            inner.multisample = multisample;
            inner.gpu = None;
        }
    }

    /// Let this depth texture be copied from and into
    /// (`COPY_SRC | COPY_DST`): `TRAANode` copies the scene pass's depth into
    /// its history's every frame. Off by default, so the usage of every other
    /// depth attachment is what it was. Drops the GPU texture if it was
    /// created without the flags.
    pub(crate) fn set_copyable(&self) {
        let mut inner = self.0.borrow_mut();
        if !inner.copyable {
            inner.copyable = true;
            inner.gpu = None;
        }
    }

    /// `depthTexture.clone()` for `PassNode.getPreviousTexture( 'depth' )`: a
    /// texture of its own, with this one's descriptor and no GPU object yet.
    pub(crate) fn clone_texture(&self) -> Self {
        let clone = Self::new();
        clone.follow(self);
        clone
    }

    /// Take `other`'s descriptor. The GPU texture stays only if it already is
    /// what the descriptor asks for.
    pub(crate) fn follow(&self, other: &DepthTexture) {
        if Rc::ptr_eq(&self.0, &other.0) {
            return;
        }
        let other = other.0.borrow();
        let mut inner = self.0.borrow_mut();
        if inner.texture_type != other.texture_type
            || inner.multisample != other.multisample
            || inner.layers != other.layers
            || (other.copyable && !inner.copyable)
        {
            inner.gpu = None;
        }
        inner.texture_type = other.texture_type;
        inner.multisample = other.multisample;
        inner.copyable = other.copyable;
        inner.layers = other.layers;
        inner.compare_function = other.compare_function;
        inner.min_filter = other.min_filter;
        inner.mag_filter = other.mag_filter;
    }

    /// Exchange the GPU textures behind two handles, as
    /// [`Texture::swap_gpu`](super::Texture::swap_gpu) does for a colour
    /// attachment.
    pub(crate) fn swap_gpu(&self, other: &DepthTexture) {
        if Rc::ptr_eq(&self.0, &other.0) {
            return;
        }
        let mut a = self.0.borrow_mut();
        let mut b = other.0.borrow_mut();
        std::mem::swap(&mut a.gpu, &mut b.gpu);
        std::mem::swap(&mut a.width, &mut b.width);
        std::mem::swap(&mut a.height, &mut b.height);
    }

    /// Whether this depth texture is a multisampled render-target attachment.
    pub fn is_multisample(&self) -> bool {
        self.0.borrow().multisample
    }

    /// `depthTexture.type = type`. Errors rather than deferring the failure to
    /// the pass that would have used the texture: only `UnsignedIntType` and
    /// `FloatType` have a depth format.
    pub fn set_type(&self, texture_type: TextureType) -> Result<(), Error> {
        if !texture_type.is_depth() {
            return Err(Error::UnsupportedTextureType {
                what: "depth",
                texture_type,
            });
        }

        let mut inner = self.0.borrow_mut();
        if inner.texture_type != texture_type {
            inner.texture_type = texture_type;
            inner.gpu = None;
        }

        Ok(())
    }

    /// `texture.type`.
    pub fn texture_type(&self) -> TextureType {
        self.0.borrow().texture_type
    }

    /// `WebGPUTextureUtils.getFormat()` for `DepthFormat`.
    ///
    /// `pub(crate)`: [`Self::set_type`] is the only way in and it rejects a
    /// non-depth type, so the panic below is an invariant.
    pub(crate) fn gpu_format(&self) -> wgpu::TextureFormat {
        match self.texture_type() {
            TextureType::UnsignedInt => wgpu::TextureFormat::Depth24Plus,
            TextureType::Float => wgpu::TextureFormat::Depth32Float,
            other => panic!(
                "three-rs: the depth texture's type is a depth type \
                 (DepthTexture::set_type checks it), got {other:?}"
            ),
        }
    }

    /// `texture.id` — unique per texture, stable for its lifetime.
    pub fn id(&self) -> usize {
        self.1.get()
    }

    /// The handle's liveness, without the handle; see [`TextureOwner`].
    ///
    /// [`TextureOwner`]: super::TextureOwner
    pub(crate) fn owner(&self) -> super::TextureOwner {
        Rc::downgrade(&self.0) as super::TextureOwner
    }

    pub(crate) fn inner(&self) -> &RefCell<DepthTextureInner> {
        &self.0
    }
}
