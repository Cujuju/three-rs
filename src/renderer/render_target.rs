//! Port of `three.js/src/core/RenderTarget.js` (the subset rungs 1–2 need).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::error::Error;
use crate::math::Vector4;
use crate::textures::{
    Data3DTexture, DepthTexture, MinFilter, Texture, TextureFilter, TextureType,
};

/// `getTextureType( texture )` (`src/nodes/core/NodeUtils.js`), which
/// `NodeBuilder.getOutputType( index )` returns for a target's attachment:
/// the channel count picks the length and `texture.type` the component —
/// `uint` for `UnsignedIntType`, `int` for `IntType`, `float` otherwise.
/// The port's texture carries its GPU format alone, which says both.
///
/// Three's `RGBFormat` length 3 has no counterpart: there is no
/// three-channel colour format to render into.
pub(crate) fn output_type(format: wgpu::TextureFormat) -> crate::nodes::Type {
    use crate::nodes::Type;
    // `texture.type === UnsignedIntType` / `IntType`. A depth format (three
    // checks `isDepthTexture` first) samples as depth, i.e. `float`.
    let integer = match format.sample_type(None, None) {
        Some(wgpu::TextureSampleType::Uint) => Some(false),
        Some(wgpu::TextureSampleType::Sint) => Some(true),
        _ => None,
    };
    match (format.components(), integer) {
        (1, None) => Type::F32,
        (1, Some(false)) => Type::U32,
        (1, Some(true)) => Type::I32,
        (2, None) => Type::Vec2,
        (2, Some(false)) => Type::UVec2,
        (2, Some(true)) => Type::IVec2,
        (_, None) => Type::Vec4,
        (_, Some(false)) => Type::UVec4,
        (_, Some(true)) => Type::IVec4,
    }
}

/// `renderTarget.texture` and each `getTexture( name )` clone of it: a colour
/// attachment carrying the target's filter pair, which is what
/// `pass( scene, camera, { minFilter, magFilter } )` sets and what decides
/// whether the shader that samples it gets a sampler at all
/// ([`Texture::is_unfilterable`]).
fn color_attachment(
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    min_filter: TextureFilter,
    mag_filter: TextureFilter,
) -> Texture {
    let texture = Texture::render_target(width, height, format);
    texture.set_min_filter(match min_filter {
        TextureFilter::Nearest => MinFilter::Nearest,
        TextureFilter::Linear => MinFilter::Linear,
    });
    texture.set_mag_filter(mag_filter);
    texture
}

/// The name three.js gives `renderTarget.textures[ 0 ]` through
/// `PassNode`: `getTextureNode()`'s default argument, and the key the scene
/// pass's own colour lands on in `mrt( { output, … } )`.
pub const OUTPUT_ATTACHMENT: &str = "output";

/// `new RenderTarget( width, height, options )` — the options the port reads.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct RenderTargetOptions {
    /// `options.type` — the colour attachment's pixel format.
    pub texture_type: TextureType,
    /// `RenderTarget`'s default `samples` is 0; the renderer's `antialias`
    /// option does **not** propagate to user render targets, only to the
    /// internal framebuffer target.
    pub samples: u32,
    /// `options.depthBuffer` — whether the target gets a depth attachment.
    pub depth_buffer: bool,
    /// `options.minFilter` — the colour attachment's minification filter.
    pub min_filter: TextureFilter,
    /// `options.magFilter` — the colour attachment's magnification filter.
    pub mag_filter: TextureFilter,
}

impl Default for RenderTargetOptions {
    fn default() -> Self {
        Self {
            texture_type: TextureType::UnsignedByte,
            samples: 0,
            depth_buffer: true,
            min_filter: TextureFilter::Linear,
            mag_filter: TextureFilter::Linear,
        }
    }
}

/// `storeMultisampledColorBuffer` and its depth and stencil siblings: which
/// multisampled attachments outlive the pass that drew them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StoreMultisampled {
    pub color: bool,
    pub depth: bool,
    pub stencil: bool,
}

impl StoreMultisampled {
    /// Every aspect kept, `RenderTarget`'s default.
    pub(crate) const ALL: Self = Self {
        color: true,
        depth: true,
        stencil: true,
    };
}

/// `RenderContext.clearColorValue` before any auto-clear has set it.
pub(crate) const INITIAL_CLEAR_COLOR: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

#[derive(Debug)]
pub(crate) struct RenderTargetInner {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub texture_type: TextureType,
    pub depth_buffer: bool,
    /// `renderTarget.stencilBuffer` — the auto-allocated depth buffer has a
    /// stencil aspect. The renderer's own framebuffer target takes it from
    /// `renderer.stencil`.
    pub stencil_buffer: bool,
    /// `renderTarget.resolveColorBuffer`.
    pub resolve_color_buffer: bool,
    /// `renderTarget.storeMultisampled{Color,Depth,Stencil}Buffer`.
    pub store: StoreMultisampled,
    /// `renderContext.clearColorValue` — what a discarded colour attachment
    /// is cleared to by a pass that does not auto-clear.
    pub clear_color_value: Rc<Cell<[f64; 4]>>,
    pub min_filter: TextureFilter,
    pub mag_filter: TextureFilter,
    /// A `DepthTexture` the application attached, which it can then sample.
    pub depth_texture: Option<DepthTexture>,
    /// `renderTarget.texture` — a real `Texture` so `texture( rt.texture )`
    /// works; the renderer owns its GPU object (`own_gpu` is false). This is
    /// `renderTarget.textures[ 0 ]`, whose `name` three.js leaves empty and
    /// `PassNode` treats as [`OUTPUT_ATTACHMENT`].
    pub texture: Texture,
    /// `renderTarget.textures[ 0 ].name` when something other than
    /// [`OUTPUT_ATTACHMENT`] — `OITPassNode` names its accumulation target's
    /// first attachment `accum`. `None` everywhere else. It is what
    /// [`RenderTarget::attachment_names`] reports and so what an MRT output
    /// resolves against; [`RenderTarget::add_texture`] and the previous-texture
    /// toggle still answer to `output`, which is the only name a `PassNode`'s
    /// own target ever gives attachment 0.
    pub texture_name: Option<String>,
    /// `renderTarget.textures` past the first: the extra MRT colour
    /// attachments, in the order `PassNode.getTexture( name )` pushed them,
    /// which is the order their `@location`s are assigned in.
    ///
    /// Three clones `renderTarget.texture` for each, so every attachment shares
    /// the target's size, type and filters; only the name differs.
    pub extra_textures: Vec<(String, Texture)>,
    /// `PassNode._previousTextures` — a second texture per output name, sized
    /// and allocated with the target but **never** a colour attachment. See
    /// [`RenderTarget::add_previous_texture`].
    pub previous_textures: Vec<(String, Texture)>,
    /// The MSAA colour texture `samples > 1` asks for; the single-sample
    /// `color` texture is then its resolve target.
    pub msaa: Option<wgpu::Texture>,
    /// The same, one per entry of `extra_textures`: a multisampled target
    /// whose resolve is that attachment. `webgpu_mrt` is `antialias: true`
    /// with four attachments, and WebGPU requires every colour attachment of a
    /// pass to have the same sample count.
    pub msaa_extra: Vec<wgpu::Texture>,
    /// The depth buffer auto-allocated when `depth_buffer` is set and no
    /// `DepthTexture` was attached.
    pub depth: Option<wgpu::Texture>,
    /// `renderTarget.viewport` — `new Vector4( 0, 0, width, height )`, in the
    /// target's own pixels (a render target has no pixel ratio). A pass into
    /// this target restricts itself to this rectangle; see
    /// [`Renderer::set_viewport`](super::Renderer::set_viewport) for the origin
    /// convention, which is the same one.
    pub viewport: Vector4,
    /// `renderTarget.scissor`, applied only when `scissor_test` is set.
    pub scissor: Vector4,
    /// `renderTarget.scissorTest`.
    pub scissor_test: bool,
    /// `_textures.get( renderTarget ).depthInitialized` — whether anything has
    /// yet rendered into this target's depth attachment. See
    /// `Renderer::render`'s manual first clear.
    pub depth_initialized: bool,
    /// Whether the colour texture is also a copy destination
    /// (`COPY_DST`) — see [`RenderTarget::set_copy_destination`].
    pub copy_destination: bool,
    /// The colour texture's mip level count — see
    /// [`RenderTarget::set_mip_level_count`].
    pub mip_level_count: u32,
    /// `renderTarget.textures` of a [`RenderTarget3D`](super::RenderTarget3D),
    /// one per attachment; they replace `texture` and `extra_textures`, which
    /// then only count and name the attachments. Empty for a 2-D target.
    pub volumes: Vec<Data3DTexture>,
}

impl RenderTargetInner {
    /// The GPU format of `renderTarget.textures[ index ]`.
    pub(crate) fn color_format(&self, index: usize) -> wgpu::TextureFormat {
        match (self.volumes.get(index), index.checked_sub(1)) {
            (Some(volume), _) => volume.format(),
            (None, None) => self.texture.format(),
            (None, Some(extra)) => self.extra_textures[extra].1.format(),
        }
    }

    /// The GPU texture of `renderTarget.textures[ index ]`.
    pub(crate) fn color_gpu(&self, index: usize) -> wgpu::Texture {
        match (self.volumes.get(index), index.checked_sub(1)) {
            (Some(volume), _) => volume.with_gpu(|gpu| gpu.clone()),
            (None, None) => self.texture.with_gpu(|gpu| gpu.clone()),
            (None, Some(extra)) => self.extra_textures[extra].1.with_gpu(|gpu| gpu.clone()),
        }
    }

    /// `renderTarget.textures.length`.
    pub(crate) fn color_count(&self) -> usize {
        1 + self.extra_textures.len()
    }

    /// Attachment 0's format, before the first pass.
    fn set_color_format(&self, format: wgpu::TextureFormat) {
        self.texture.set_format(format);
        self.texture.clear_gpu();
        if let Some(volume) = self.volumes.first() {
            volume.clear_gpu();
            volume.set_format(format);
        }
    }

    /// Gives a 3-D target one volume per attachment after the count grew.
    fn grow_volumes(&mut self) {
        while !self.volumes.is_empty() && self.volumes.len() < self.color_count() {
            let volume = self.volumes[0].clone_render_target();
            self.volumes.push(volume);
        }
    }
}

/// Cloning is a handle copy, matching JS object identity.
#[derive(Clone, Debug)]
pub struct RenderTarget(Rc<RefCell<RenderTargetInner>>);

impl RenderTarget {
    /// `renderTarget.dispose()` — drops this handle, and nothing more: the
    /// attachments live on the target, so they go with its last handle, and
    /// the renderer lets go of the views it cached for them at the top of the
    /// next render (`docs/scene-graph.md`, "Identity and eviction"). Dropping
    /// the handle does the same; this exists so three.js code ports line for
    /// line.
    pub fn dispose(self) {}

    /// `new RenderTarget( width, height )` — the default options' texture type
    /// is `UnsignedByteType`, so this one cannot fail.
    pub fn new(width: u32, height: u32) -> Self {
        Self::new_with_options(width, height, RenderTargetOptions::default())
            .expect("three-rs: the default render target options are a colour type")
    }

    /// Errors when `options.texture_type` has no colour format — three.js
    /// would have produced a target that fails at the first pass instead.
    pub fn new_with_options(
        width: u32,
        height: u32,
        options: RenderTargetOptions,
    ) -> Result<Self, Error> {
        if !options.texture_type.is_color() {
            return Err(Error::UnsupportedTextureType {
                what: "colour",
                texture_type: options.texture_type,
            });
        }

        Ok(Self(Rc::new(RefCell::new(RenderTargetInner {
            width,
            height,
            samples: options.samples,
            texture_type: options.texture_type,
            depth_buffer: options.depth_buffer,
            stencil_buffer: false,
            resolve_color_buffer: true,
            store: StoreMultisampled::ALL,
            clear_color_value: Rc::new(Cell::new(INITIAL_CLEAR_COLOR)),
            min_filter: options.min_filter,
            mag_filter: options.mag_filter,
            depth_texture: None,
            texture: color_attachment(
                width,
                height,
                options.texture_type.color_gpu_format(),
                options.min_filter,
                options.mag_filter,
            ),
            texture_name: None,
            extra_textures: Vec::new(),
            previous_textures: Vec::new(),
            msaa: None,
            msaa_extra: Vec::new(),
            depth: None,
            viewport: Vector4::new(0.0, 0.0, width as f64, height as f64),
            scissor: Vector4::new(0.0, 0.0, width as f64, height as f64),
            scissor_test: false,
            depth_initialized: false,
            copy_destination: false,
            mip_level_count: 1,
            volumes: Vec::new(),
        }))))
    }

    /// `renderTarget.clone()` — a second target with the same descriptor and
    /// its **own** textures, which is what `SSAAPassNode.setup()` builds its
    /// `_sampleRenderTarget` from.
    ///
    /// Not `Clone::clone`: that is the handle copy, and it has to stay one,
    /// because a `RenderTarget` is a JS object identity everywhere else in the
    /// port. `RenderTarget.copy()` copies the depth texture *reference*; this
    /// gives the copy a fresh `DepthTexture` instead, because `RenderTarget`'s
    /// constructor is what attached the original's and three.js' own
    /// `_sampleRenderTarget` ends up with a depth texture of its own (the
    /// dump's textures 5 and 28, one per target).
    pub fn clone_target(&self) -> Self {
        let inner = self.0.borrow();
        let clone = Self::new_with_options(
            inner.width,
            inner.height,
            RenderTargetOptions {
                texture_type: inner.texture_type,
                samples: inner.samples,
                depth_buffer: inner.depth_buffer,
                min_filter: inner.min_filter,
                mag_filter: inner.mag_filter,
            },
        )
        .expect("three-rs: the source target's texture type is already a colour type");
        clone.0.borrow().texture.set_format(inner.texture.format());
        {
            let mut cloned = clone.0.borrow_mut();
            cloned.texture_name = inner.texture_name.clone();
            cloned.stencil_buffer = inner.stencil_buffer;
            cloned.resolve_color_buffer = inner.resolve_color_buffer;
            cloned.store = inner.store;
        }
        if inner.depth_texture.is_some() {
            clone.set_depth_texture(DepthTexture::new());
        }
        // Attachment names need not be unique, especially before a pass names them.
        clone.set_count(inner.color_count());
        for (index, (name, texture)) in inner.extra_textures.iter().enumerate() {
            let mut target = clone.0.borrow_mut();
            let (target_name, target_texture) = &mut target.extra_textures[index];
            target_name.clone_from(name);
            target_texture.set_format(texture.format());
        }
        clone.0.borrow_mut().volumes = inner
            .volumes
            .iter()
            .map(Data3DTexture::clone_render_target)
            .collect();
        clone
    }

    /// `PassNode.getTexture( name )`'s second half: `renderTarget.texture`
    /// cloned, named, and pushed onto `renderTarget.textures`. Idempotent, as
    /// three.js's own `_textures[ name ]` memo makes it.
    ///
    /// The clone is a *fresh* texture, not a handle copy: each attachment needs
    /// its own GPU object, and its own identity so that `texture( … )` on it
    /// binds the right one.
    #[doc(hidden)]
    pub fn add_texture(&self, name: &str) -> Texture {
        if name == OUTPUT_ATTACHMENT {
            return self.texture();
        }
        let mut inner = self.0.borrow_mut();
        if let Some((_, texture)) = inner.extra_textures.iter().find(|(n, _)| n == name) {
            return texture.clone();
        }
        let texture = color_attachment(
            inner.width,
            inner.height,
            inner.texture.format(),
            inner.min_filter,
            inner.mag_filter,
        );
        inner
            .extra_textures
            .push((name.to_string(), texture.clone()));
        inner.grow_volumes();
        texture
    }

    /// `PassNode.getPreviousTexture( name )`: a second texture behind one
    /// output name, holding the frame before this one. It shares the target's
    /// descriptor and is allocated and resized with it, but it is never a
    /// colour attachment — nothing is ever rendered into it directly.
    ///
    /// **How the toggle is modelled.** `PassNode.toggleTexture()` swaps the
    /// two `Texture` objects — the one in `renderTarget.textures` and the one
    /// held aside — and then calls `updateTexture()` on the two `TextureNode`s
    /// so that "current" and "previous" follow them. A `NodeRef` in this port
    /// is immutable, so the port alternates the other end:
    /// `getTextureNode()`'s node always samples the attachment's texture,
    /// `getPreviousTextureNode()`'s always samples this one, and
    /// [`Self::toggle_texture`] exchanges the **GPU textures** behind the two
    /// handles. The GPU sees the same two allocations alternating in the same
    /// order; what differs is that the port's bind groups keep their texture
    /// ids across the swap, where three.js' change every frame.
    ///
    /// Idempotent, as `_previousTextures[ name ]` makes it.
    pub(crate) fn add_previous_texture(&self, name: &str) -> Texture {
        let mut inner = self.0.borrow_mut();
        if let Some((_, texture)) = inner.previous_textures.iter().find(|(n, _)| n == name) {
            return texture.clone();
        }
        let texture = color_attachment(
            inner.width,
            inner.height,
            inner.texture.format(),
            inner.min_filter,
            inner.mag_filter,
        );
        inner
            .previous_textures
            .push((name.to_string(), texture.clone()));
        texture
    }

    /// `PassNode.toggleTexture( name )` — see [`Self::add_previous_texture`].
    /// A no-op for a name that has no previous texture, exactly as three's is.
    pub(crate) fn toggle_texture(&self, name: &str) {
        let inner = self.0.borrow();
        let Some((_, previous)) = inner.previous_textures.iter().find(|(n, _)| n == name) else {
            return;
        };
        let current = if name == OUTPUT_ATTACHMENT {
            inner.texture.clone()
        } else {
            match inner.extra_textures.iter().find(|(n, _)| n == name) {
                Some((_, texture)) => texture.clone(),
                None => return,
            }
        };
        current.swap_gpu(previous);
    }

    /// `renderTarget.textures.map( texture => texture.name )` — what
    /// `MRTNode.setup()` resolves its output names against, so the position of
    /// a name here is the `@location` its value is written to.
    #[doc(hidden)]
    pub fn attachment_names(&self) -> Vec<String> {
        let inner = self.0.borrow();
        let mut names = vec![inner
            .texture_name
            .clone()
            .unwrap_or_else(|| OUTPUT_ATTACHMENT.to_string())];
        names.extend(inner.extra_textures.iter().map(|(n, _)| n.clone()));
        names
    }

    /// `renderTarget.textures.map( ( t, i ) => builder.getOutputType( i ) )`
    /// — the type `MRTNode.setup()` converts each member to, by
    /// [`output_type`].
    #[doc(hidden)]
    pub fn output_types(&self) -> Vec<crate::nodes::Type> {
        let inner = self.0.borrow();
        (0..inner.color_count())
            .map(|index| output_type(inner.color_format(index)))
            .collect()
    }

    /// `new RenderTarget( width, height, { count } )`: `count - 1` clones of
    /// `renderTarget.texture` pushed onto `renderTarget.textures`, each with
    /// the target's size, type and filters and an empty `name` — the page
    /// names them afterwards ([`Self::set_texture_name`]), and `MRTNode`
    /// writes only the ones whose name its outputs carry.
    ///
    /// A setter rather than a [`RenderTargetOptions`] field, for the same
    /// reason as [`Self::set_rg_format`]. It only ever grows the list, and it
    /// has to run before the target is first drawn into, as three's
    /// constructor option does by construction.
    pub fn set_count(&self, count: usize) {
        let mut inner = self.0.borrow_mut();
        while inner.extra_textures.len() + 1 < count {
            let texture = color_attachment(
                inner.width,
                inner.height,
                inner.texture.format(),
                inner.min_filter,
                inner.mag_filter,
            );
            inner.extra_textures.push((String::new(), texture));
        }
        inner.grow_volumes();
    }

    /// `renderTarget.textures[ index ].name = name` — what the attachment
    /// answers to in `mrt( { name: … } )` and in [`Self::add_texture`].
    ///
    /// Attachment 0 answers to [`OUTPUT_ATTACHMENT`] until it is named
    /// otherwise — three leaves `textures[ 0 ].name` empty and `PassNode`
    /// treats it as `output`, while `OITPassNode` names its accumulation
    /// target's first attachment `accum`. The name lives on the target, not
    /// the texture.
    pub fn set_texture_name(&self, index: usize, name: &str) {
        let mut inner = self.0.borrow_mut();
        if index == 0 {
            inner.texture_name = (name != OUTPUT_ATTACHMENT).then(|| name.to_string());
            return;
        }
        let entry = inner
            .extra_textures
            .get_mut(index - 1)
            .expect("three-rs: set_texture_name past renderTarget.textures' count");
        entry.0 = name.to_string();
    }

    /// `renderTarget.textures` — attachment 0 first.
    pub fn textures(&self) -> Vec<Texture> {
        let inner = self.0.borrow();
        let mut textures = vec![inner.texture.clone()];
        textures.extend(inner.extra_textures.iter().map(|(_, t)| t.clone()));
        textures
    }

    /// `renderTarget.depthTexture = texture`.
    pub fn set_depth_texture(&self, depth_texture: DepthTexture) {
        let mut inner = self.0.borrow_mut();
        if let Some(previous) = inner.depth_texture.take() {
            if self.owns_depth_texture(&previous) {
                previous.inner().borrow_mut().owner = Default::default();
            }
        }
        if depth_texture.inner().borrow().owner.upgrade().is_none() {
            depth_texture.inner().borrow_mut().owner = Rc::downgrade(&self.0);
            depth_texture.set_multisample(inner.samples > 1);
        }
        inner.depth_texture = Some(depth_texture);
    }

    pub(crate) fn owns_depth_texture(&self, depth: &DepthTexture) -> bool {
        depth.inner().borrow().owner.ptr_eq(&Rc::downgrade(&self.0))
    }

    /// Let the colour texture be the destination of a texture copy —
    /// `renderer.copyTextureToTexture( …, renderTarget.texture )`, which
    /// `TRAANode` updates its history with. WebGPU fixes a texture's usage at
    /// creation, and three's backend gives every render target `COPY_DST`;
    /// the port asks only where a copy lands, so no other target's texture
    /// changes. Drops the GPU texture if it was created without the flag.
    pub(crate) fn set_copy_destination(&self) {
        let mut inner = self.0.borrow_mut();
        if !inner.copy_destination {
            inner.copy_destination = true;
            inner.texture.clear_gpu();
        }
    }

    /// `renderTarget.depthTexture`.
    pub fn depth_texture(&self) -> Option<DepthTexture> {
        self.0.borrow().depth_texture.clone()
    }

    /// `options.format = RGFormat` — a two-channel colour attachment, which
    /// is what `ShadowNode` asks for its VSM blur targets
    /// (`{ format: RGFormat, type: HalfFloatType }`). The fragment programs
    /// drawn into it then write a `vec2` (`NodeBuilder.getOutputType()`).
    ///
    /// A setter rather than a [`RenderTargetOptions`] field, so that adding
    /// the one format the ladder needs does not break every literal
    /// construction of the options.
    pub fn set_rg_format(&self) {
        let inner = self.0.borrow();
        let format = match inner.texture_type {
            TextureType::HalfFloat => wgpu::TextureFormat::Rg16Float,
            _ => wgpu::TextureFormat::Rg8Unorm,
        };
        inner.set_color_format(format);
    }

    /// `renderTarget.texture.mipmaps.push( {}, … )` — `count` levels in the
    /// colour texture instead of one, each to be drawn into on its own with
    /// [`Renderer::set_render_target_level`](super::Renderer::set_render_target_level).
    ///
    /// `Textures.getMipLevels()` takes `texture.mipmaps.length` as the level
    /// count whenever it is non-zero, which is how `SSRNode` gives its blur
    /// target five levels without generating any: nothing fills them but the
    /// node's own passes. Drops the GPU texture so it is recreated.
    pub fn set_mip_level_count(&self, count: u32) {
        let mut inner = self.0.borrow_mut();
        let count = count.max(1);
        if inner.mip_level_count != count {
            inner.mip_level_count = count;
            inner.texture.clear_gpu();
        }
    }

    /// The colour texture's mip level count, 1 unless
    /// [`set_mip_level_count`](Self::set_mip_level_count) said otherwise.
    pub fn mip_level_count(&self) -> u32 {
        self.0.borrow().mip_level_count
    }

    /// `options.format = RedFormat` — a one-channel colour attachment:
    /// `DepthOfFieldNode`'s CoC targets (`{ format: RedFormat, type:
    /// HalfFloatType }`). The fragment programs drawn into it write an `f32`
    /// (`NodeBuilder.getOutputType()`), and a texture node sampling it is a
    /// `float` node, so every tap reads `.x`.
    ///
    /// Call it before [`set_count`](Self::set_count): the extra attachments
    /// take the first one's format when they are made.
    ///
    /// The match is spelled out rather than defaulting to `R8Unorm`, so a
    /// type with no red format here can never be quantised to eight bits:
    /// `FloatType` / `UnsignedIntType` colour targets are refused by
    /// [`RenderTarget::new_with_options`], as they are for `RGBAFormat`, so
    /// they cannot reach this setter.
    pub fn set_red_format(&self) {
        let inner = self.0.borrow();
        let format = match inner.texture_type {
            TextureType::UnsignedByte => wgpu::TextureFormat::R8Unorm,
            TextureType::HalfFloat => wgpu::TextureFormat::R16Float,
            other => panic!(
                "three-rs: a RedFormat render target needs an UnsignedByteType \
                 or HalfFloatType colour attachment, got {other:?}"
            ),
        };
        inner.set_color_format(format);
    }

    /// `(renderTarget.width, renderTarget.height)`.
    pub fn size(&self) -> (u32, u32) {
        let inner = self.0.borrow();
        (inner.width, inner.height)
    }

    /// `RenderTarget.setSize()` — drops the GPU textures so they are recreated.
    pub fn set_size(&self, width: u32, height: u32) {
        self.resize(width, height, 1);
    }

    /// Only a 3-D target has a volume depth to change.
    pub(crate) fn resize(&self, width: u32, height: u32, depth: u32) {
        let mut inner = self.0.borrow_mut();
        let volume_depth = inner.volumes.first().map(|volume| volume.size().2);
        if inner.width != width
            || inner.height != height
            || volume_depth.is_some_and(|current| current != depth)
        {
            for volume in &inner.volumes {
                volume.resize(width, height, depth);
            }
            inner.width = width;
            inner.height = height;
            inner.texture.set_size(width, height);
            inner.texture.clear_gpu();
            // `RenderTarget.setSize()`: the viewport and the scissor go back to
            // the whole target.
            inner.viewport = Vector4::new(0.0, 0.0, width as f64, height as f64);
            inner.scissor = Vector4::new(0.0, 0.0, width as f64, height as f64);
            inner.msaa = None;
            inner.msaa_extra.clear();
            self.invalidate_owned_depth(&mut inner);
            for (_, texture) in inner.extra_textures.iter().chain(&inner.previous_textures) {
                texture.set_size(width, height);
                texture.clear_gpu();
            }
        }
    }

    /// `renderTarget.depthBuffer`.
    pub fn depth_buffer(&self) -> bool {
        self.0.borrow().depth_buffer
    }

    /// `renderTarget.stencilBuffer`.
    pub fn stencil_buffer(&self) -> bool {
        self.0.borrow().stencil_buffer
    }

    /// `renderTarget.stencilBuffer = value`, `false` by default: whether the
    /// depth buffer the renderer allocates for this target has a stencil
    /// aspect. An attached [`DepthTexture`]'s own format decides instead.
    pub fn set_stencil_buffer(&self, stencil_buffer: bool) {
        if self.stencil_buffer() != stencil_buffer {
            self.update_attachments(|inner| {
                inner.stencil_buffer = stencil_buffer;
                if inner.depth.take().is_some() && inner.depth_texture.is_none() {
                    inner.depth_initialized = false;
                }
            });
        }
    }

    /// `renderTarget.resolveColorBuffer`.
    pub fn resolve_color_buffer(&self) -> bool {
        self.0.borrow().resolve_color_buffer
    }

    /// `renderTarget.resolveColorBuffer = value`, `true` by default. With
    /// `false` a multisampled pass leaves the sampleable textures untouched.
    pub fn set_resolve_color_buffer(&self, resolve: bool) {
        self.0.borrow_mut().resolve_color_buffer = resolve;
    }

    /// `renderTarget.storeMultisampledColorBuffer`.
    pub fn store_multisampled_color_buffer(&self) -> bool {
        self.0.borrow().store.color
    }

    /// `renderTarget.storeMultisampledColorBuffer = value`, `true` by default.
    ///
    /// `false` discards the multisampled colour once it is resolved, and lets
    /// the GPU keep it in tile memory only. Every pass into the target then
    /// starts from a clear, whatever `auto_clear` says. Keep it `true` when a
    /// pass must add to earlier contents or reads the framebuffer midway.
    ///
    /// No effect on a target with `samples <= 1`.
    pub fn set_store_multisampled_color_buffer(&self, store: bool) {
        self.update_attachments(|inner| inner.store.color = store);
    }

    /// `renderTarget.storeMultisampledDepthBuffer`.
    pub fn store_multisampled_depth_buffer(&self) -> bool {
        self.0.borrow().store.depth
    }

    /// `renderTarget.storeMultisampledDepthBuffer = value`, `true` by default:
    /// [`set_store_multisampled_color_buffer`](Self::set_store_multisampled_color_buffer)
    /// for depth. Keep it `true` when a shader samples the depth texture,
    /// which reads the multisampled data directly.
    pub fn set_store_multisampled_depth_buffer(&self, store: bool) {
        self.update_attachments(|inner| inner.store.depth = store);
    }

    /// `renderTarget.storeMultisampledStencilBuffer`.
    pub fn store_multisampled_stencil_buffer(&self) -> bool {
        self.0.borrow().store.stencil
    }

    /// `renderTarget.storeMultisampledStencilBuffer = value`, `true` by
    /// default: the stencil aspect's
    /// [`set_store_multisampled_depth_buffer`](Self::set_store_multisampled_depth_buffer).
    pub fn set_store_multisampled_stencil_buffer(&self, store: bool) {
        self.update_attachments(|inner| inner.store.stencil = store);
    }

    /// A texture's usage is fixed at creation, so drop the attachments that
    /// `edit` turns transient or back. The others keep their contents.
    fn update_attachments(&self, edit: impl FnOnce(&mut RenderTargetInner)) {
        let mut inner = self.0.borrow_mut();
        let (color, depth) = (inner.transient_color(), inner.transient_depth());
        edit(&mut inner);
        if inner.transient_color() != color {
            inner.msaa = None;
            inner.msaa_extra.clear();
        }
        if inner.transient_depth() != depth {
            self.invalidate_owned_depth(&mut inner);
        }
    }

    fn invalidate_owned_depth(&self, inner: &mut RenderTargetInner) {
        inner.depth = None;
        if let Some(depth) = &inner.depth_texture {
            if self.owns_depth_texture(depth) {
                depth.inner().borrow_mut().gpu = Default::default();
            }
        } else {
            inner.depth_initialized = false;
        }
    }

    /// `renderTarget.texture`.
    pub fn texture(&self) -> Texture {
        self.0.borrow().texture.clone()
    }

    /// `renderTarget.samples`.
    pub fn samples(&self) -> u32 {
        self.0.borrow().samples
    }

    /// `renderTarget.samples = renderer.samples`, which is what
    /// `PassNode.setup()` does before the first nested render.
    pub fn set_samples(&self, samples: u32) {
        let mut inner = self.0.borrow_mut();
        if inner.samples == samples {
            return;
        }
        inner.samples = samples;
        inner.msaa = None;
        inner.msaa_extra.clear();
        inner.depth = None;
        // An attached `DepthTexture` is allocated with the target's sample
        // count, so the flag the node builder reads has to move with it —
        // `pass( scene, camera )` under `antialias: true` binds
        // `texture_depth_multisampled_2d`.
        if let Some(depth_texture) = &inner.depth_texture {
            if self.owns_depth_texture(depth_texture) {
                depth_texture.set_multisample(samples > 1);
            }
        }
    }

    /// `renderTarget.viewport`.
    pub fn viewport(&self) -> Vector4 {
        self.0.borrow().viewport
    }

    /// `renderTarget.viewport.set( x, y, width, height )` — the rectangle of
    /// *this* target a render into it is confined to, and what
    /// `PMREMGenerator._setViewport()` sets before each tile of the cubeUV
    /// atlas is rendered, so that 21 passes share two textures. Origin
    /// top-left, in the target's own pixels; see
    /// [`Renderer::set_viewport`](super::Renderer::set_viewport).
    ///
    /// `( 0, 0, width, height )` — the default, and what [`Self::set_size`]
    /// restores — is the whole target, which is the rectangle wgpu would use
    /// anyway.
    pub fn set_viewport(&self, x: f64, y: f64, width: f64, height: f64) {
        self.0.borrow_mut().viewport = Vector4::new(x, y, width, height);
    }

    /// `renderTarget.scissor`.
    pub fn scissor(&self) -> Vector4 {
        self.0.borrow().scissor
    }

    /// `renderTarget.scissor.set( x, y, width, height )`.
    pub fn set_scissor(&self, x: f64, y: f64, width: f64, height: f64) {
        self.0.borrow_mut().scissor = Vector4::new(x, y, width, height);
    }

    /// `renderTarget.scissorTest`.
    pub fn scissor_test(&self) -> bool {
        self.0.borrow().scissor_test
    }

    /// `renderTarget.scissorTest = value`.
    pub fn set_scissor_test(&self, scissor_test: bool) {
        self.0.borrow_mut().scissor_test = scissor_test;
    }

    pub(crate) fn inner(&self) -> &RefCell<RenderTargetInner> {
        &self.0
    }
}

impl RenderTargetInner {
    /// `useTransientColorAttachment` for the multisampled colour textures.
    pub(crate) fn transient_color(&self) -> bool {
        self.samples > 1 && !self.store.color
    }

    /// `useTransientDepthAttachment`: one texture holds both aspects, so a
    /// stored stencil keeps the depth in memory too.
    pub(crate) fn transient_depth(&self) -> bool {
        self.samples > 1 && !self.store.depth && (!self.stencil_buffer || !self.store.stencil)
    }
}

#[cfg(test)]
mod tests {
    use super::{output_type, RenderTarget, RenderTargetOptions};
    use crate::nodes::Type;
    use wgpu::TextureFormat as F;

    /// `getTextureType()`: the channel count picks the length, an integer
    /// format the `u` / `i` component — `OITPassNode`'s `r8unorm`
    /// `revealage` is an `f32`, its `rgba16float` `accum` a `vec4`.
    #[test]
    fn output_type_follows_channels_and_component_type() {
        for (format, ty) in [
            (F::R8Unorm, Type::F32),
            (F::R16Float, Type::F32),
            (F::Rg8Unorm, Type::Vec2),
            (F::Rg16Float, Type::Vec2),
            (F::Rgba8Unorm, Type::Vec4),
            (F::Rgba16Float, Type::Vec4),
            (F::Bgra8UnormSrgb, Type::Vec4),
            (F::R32Uint, Type::U32),
            (F::R32Sint, Type::I32),
            (F::Rg32Uint, Type::UVec2),
            (F::Rg16Sint, Type::IVec2),
            (F::Rgba8Uint, Type::UVec4),
            (F::Rgba32Sint, Type::IVec4),
            (F::Depth32Float, Type::F32),
        ] {
            assert_eq!(output_type(format), ty, "{format:?}");
        }
    }

    fn target(samples: u32) -> RenderTarget {
        RenderTarget::new_with_options(
            4,
            4,
            RenderTargetOptions {
                samples,
                ..Default::default()
            },
        )
        .unwrap()
    }

    /// `WebGPUTextureUtils.createTexture()`'s `useTransientColorAttachment`
    /// and `useTransientDepthAttachment`, over every flag combination.
    #[test]
    fn transient_attachments_follow_the_store_flags() {
        for bits in 0..16u32 {
            let [color, depth, stencil, stencil_buffer] = [0, 1, 2, 3].map(|i| bits >> i & 1 == 1);
            for samples in [0, 1, 4] {
                let target = target(samples);
                target.set_stencil_buffer(stencil_buffer);
                target.set_store_multisampled_color_buffer(color);
                target.set_store_multisampled_depth_buffer(depth);
                target.set_store_multisampled_stencil_buffer(stencil);
                let inner = target.inner().borrow();
                assert_eq!(inner.transient_color(), samples == 4 && !color);
                assert_eq!(
                    inner.transient_depth(),
                    samples == 4 && !depth && !(stencil_buffer && stencil),
                );
            }
        }
    }

    /// The constructor's defaults, and `copy()` carrying each flag.
    #[test]
    fn store_flags_default_on_and_are_cloned() {
        let source = target(4);
        assert!(source.store_multisampled_color_buffer());
        assert!(source.store_multisampled_depth_buffer());
        assert!(source.store_multisampled_stencil_buffer());
        assert!(source.resolve_color_buffer());
        assert!(!source.stencil_buffer());

        source.set_store_multisampled_depth_buffer(false);
        source.set_resolve_color_buffer(false);
        source.set_stencil_buffer(true);
        let clone = source.clone_target();
        assert!(clone.store_multisampled_color_buffer());
        assert!(!clone.store_multisampled_depth_buffer());
        assert!(clone.store_multisampled_stencil_buffer());
        assert!(!clone.resolve_color_buffer());
        assert!(clone.stencil_buffer());
    }
}
