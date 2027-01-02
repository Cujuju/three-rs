//! Port of `three.js/src/core/RenderTarget.js` (the subset rungs 1–2 need).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::DEPTH_ATTACHMENT;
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

#[derive(Debug)]
pub(crate) struct RenderTargetInner {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub texture_type: TextureType,
    pub depth_buffer: bool,
    /// `renderTarget.stencilBuffer` — set only on the renderer's own
    /// framebuffer target, from `renderer.stencil`; the auto-allocated depth
    /// buffer then has a stencil aspect.
    pub stencil_buffer: bool,
    pub min_filter: TextureFilter,
    pub mag_filter: TextureFilter,
    /// A `DepthTexture` the application attached, which it can then sample.
    pub depth_texture: Option<DepthTexture>,
    /// `renderTarget.texture` — a real `Texture` so `texture( rt.texture )`
    /// works; the renderer owns its GPU object (`own_gpu` is false). This is
    /// `renderTarget.textures[ 0 ]`, whose `name` is `texture_name`.
    pub texture: Texture,
    /// `renderTarget.textures[ 0 ].name`, empty until something names it:
    /// `PassNode` calls its own target's [`OUTPUT_ATTACHMENT`] and
    /// `OITPassNode` its accumulation target's `accum`. It is what
    /// [`RenderTarget::attachment_names`] reports and so what an MRT output is
    /// looked up by; [`RenderTarget::add_texture`] and the previous-texture
    /// toggle answer to `output` whatever it is, being `PassNode`'s own.
    pub texture_name: String,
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
    /// `PassNode._previousTextures.depth` — the depth attachment's
    /// counterpart to `previous_textures`. See
    /// [`RenderTarget::add_previous_depth_texture`].
    pub previous_depth_texture: Option<DepthTexture>,
    /// `options.count === 0`: `renderTarget.textures` is empty and a pass into
    /// the target has its depth attachment alone. `texture` is then a handle
    /// that never gets a GPU texture. See [`RenderTarget::set_count`].
    pub depth_only: bool,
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
    /// `renderTarget.depth` — the layers of an array target
    /// ([`RenderTarget::set_depth`]) or the slices of a 3D one; 1 otherwise.
    pub depth_layers: u32,
    /// `renderTarget.resolveColorBuffer`.
    pub resolve_color_buffer: bool,
    /// `renderTarget.storeMultisampledColorBuffer`.
    pub store_multisampled_color_buffer: bool,
    /// `renderTarget.storeMultisampledDepthBuffer`.
    pub store_multisampled_depth_buffer: bool,
    /// `renderContext.clearColorValue`: what a pass that discards its colour
    /// starts from when it does not clear.
    pub clear_color_value: Rc<Cell<[f64; 4]>>,
    /// `renderTarget.texture` of a `RenderTarget3D`: the volume
    /// [`RenderTarget::texture_3d`] hands out. `texture` then stands for the
    /// attachment inside the renderer, over the same GPU texture.
    pub texture_3d: Option<Data3DTexture>,
}

impl RenderTargetInner {
    /// `discardColor`, and `useTransientColorAttachment`.
    pub fn discards_color(&self) -> bool {
        self.samples > 1 && !self.store_multisampled_color_buffer
    }

    /// `discardDepth`.
    pub fn discards_depth(&self) -> bool {
        self.samples > 1 && !self.store_multisampled_depth_buffer
    }

    /// `useTransientDepthAttachment`: the stencil shares the texture and is
    /// always stored.
    pub fn transient_depth(&self) -> bool {
        self.discards_depth() && !self.stencil_buffer
    }

    /// `Textures.getMipLevels( texture )` for attachment 0:
    /// `texture.mipmaps.length` when [`RenderTarget::set_mip_level_count`]
    /// gave one, otherwise the full chain when the texture has
    /// `generateMipmaps`, otherwise one. A 3D target has its volume's.
    pub fn color_mip_level_count(&self) -> u32 {
        if let Some(volume) = &self.texture_3d {
            volume.mip_level_count()
        } else if self.mip_level_count > 1 {
            self.mip_level_count
        } else {
            self.texture.mip_level_count()
        }
    }

    /// Whether a pass draws into one layer or slice of the colour texture.
    pub fn is_layered(&self) -> bool {
        self.depth_layers > 1 || self.texture_3d.is_some()
    }

    /// What a layered target may not have, because three gives each layer its
    /// own (`depthTexture.image.depth`, `msaaTextures[ layer ]`) and the port
    /// does not.
    pub fn assert_layered(&self) {
        assert!(
            !self.depth_buffer
                && self.depth_texture.is_none()
                && self.samples <= 1
                && self.extra_textures.is_empty()
                && !self.depth_only,
            "three-rs: an array or 3D render target needs one colour attachment, no depth \
             buffer, no depth texture and no MSAA (samples <= 1); per-layer depth and MSAA \
             textures are not ported",
        );
    }

    /// Drops the colour attachment's GPU texture, so that the next pass
    /// recreates it from the target as it is by then.
    fn clear_color_gpu(&self) {
        self.texture.clear_gpu();
        if let Some(volume) = &self.texture_3d {
            volume.reset_gpu(self.width, self.height);
            volume.set_format(self.texture.format());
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
            texture_name: String::new(),
            extra_textures: Vec::new(),
            previous_textures: Vec::new(),
            previous_depth_texture: None,
            depth_only: false,
            msaa: None,
            msaa_extra: Vec::new(),
            depth: None,
            viewport: Vector4::new(0.0, 0.0, width as f64, height as f64),
            scissor: Vector4::new(0.0, 0.0, width as f64, height as f64),
            scissor_test: false,
            depth_initialized: false,
            copy_destination: false,
            mip_level_count: 1,
            depth_layers: 1,
            resolve_color_buffer: true,
            store_multisampled_color_buffer: true,
            store_multisampled_depth_buffer: true,
            clear_color_value: Rc::new(Cell::new([0.0, 0.0, 0.0, 1.0])),
            texture_3d: None,
        }))))
    }

    /// `new RenderTarget3D( width, height, depth, options )`
    /// (`src/core/RenderTarget3D.js`): the colour attachment is a volume, read
    /// with `texture3D()` through [`texture_3d`](Self::texture_3d), and a pass
    /// draws into the one slice
    /// [`Renderer::set_render_target_layer`](super::Renderer::set_render_target_layer)
    /// names.
    ///
    /// `options.mag_filter` is applied as it stands. A page that leaves
    /// `magFilter` out gets `Data3DTexture`'s `NearestFilter` from three, where
    /// this struct's default says `Linear`.
    ///
    /// Colour only: the options must have no depth buffer and no MSAA, neither
    /// of which is ported per slice.
    pub fn new_3d(
        width: u32,
        height: u32,
        depth: u32,
        options: RenderTargetOptions,
    ) -> Result<Self, Error> {
        assert!(depth > 0, "three-rs: a RenderTarget3D needs a slice");
        let target = Self::new_with_options(width, height, options)?;
        {
            let mut inner = target.0.borrow_mut();
            inner.assert_layered();
            let format = inner.texture.format();
            let volume = Data3DTexture::render_target(width, height, depth, format);
            volume.set_min_filter(inner.texture.borrow().min_filter);
            volume.set_mag_filter(inner.mag_filter);
            inner.depth_layers = depth;
            inner.texture_3d = Some(volume);
        }
        Ok(target)
    }

    /// `renderTarget.texture` of a target made with [`new_3d`](Self::new_3d):
    /// the `Data3DTexture` its slices are drawn into. `None` for any other
    /// target.
    pub fn texture_3d(&self) -> Option<Data3DTexture> {
        self.0.borrow().texture_3d.clone()
    }

    /// `options.depth` — the colour attachment is a `texture_2d_array` of
    /// `depth` layers, read with `texture( target.texture ).depth( layer )`,
    /// and a pass draws into the one layer
    /// [`Renderer::set_render_target_layer`](super::Renderer::set_render_target_layer)
    /// names. Three takes a depth of 1 for an ordinary target.
    ///
    /// A setter rather than a [`RenderTargetOptions`] field, for the same
    /// reason as [`Self::set_rg_format`]. Colour only, with one attachment:
    /// the target must have no depth buffer, no MSAA and no other textures,
    /// none of which is ported per layer.
    pub fn set_depth(&self, depth: u32) {
        assert!(depth > 0, "three-rs: a render target needs a layer");
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.texture_3d.is_none(),
            "three-rs: the depth of a RenderTarget3D is its constructor's"
        );
        if inner.depth_layers == depth {
            return;
        }
        inner.depth_layers = depth;
        // `texture.isArrayTexture = texture.image.depth > 1`.
        let layers = if depth > 1 { depth } else { 0 };
        inner.texture.set_depth(layers);
        inner.clear_color_gpu();
        if depth > 1 {
            inner.assert_layered();
        }
    }

    /// `renderTarget.depth`.
    pub fn depth(&self) -> u32 {
        self.0.borrow().depth_layers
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
            let mut clone = clone.0.borrow_mut();
            clone.texture_name = inner.texture_name.clone();
            clone.resolve_color_buffer = inner.resolve_color_buffer;
            clone.store_multisampled_color_buffer = inner.store_multisampled_color_buffer;
            clone.store_multisampled_depth_buffer = inner.store_multisampled_depth_buffer;
        }
        if let Some(volume) = &inner.texture_3d {
            let mut clone = clone.0.borrow_mut();
            let copy = Data3DTexture::render_target(
                inner.width,
                inner.height,
                inner.depth_layers,
                inner.texture.format(),
            );
            copy.set_min_filter(volume.borrow().min_filter);
            copy.set_mag_filter(volume.borrow().mag_filter);
            clone.depth_layers = inner.depth_layers;
            clone.texture_3d = Some(copy);
        } else {
            clone.set_depth(inner.depth_layers);
        }
        if inner.depth_texture.is_some() {
            clone.set_depth_texture(DepthTexture::new());
        }
        clone.0.borrow_mut().depth_only = inner.depth_only;
        for (name, _) in &inner.extra_textures {
            clone.add_texture(name);
        }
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
        // `renderTarget.texture.clone()`: with the format and the filters the
        // output has by now, which a page may have changed.
        let (min_filter, mag_filter) = {
            let output = inner.texture.borrow();
            (output.min_filter, output.mag_filter)
        };
        let texture = color_attachment(
            inner.width,
            inner.height,
            inner.texture.format(),
            min_filter.min(),
            mag_filter,
        );
        texture.set_min_filter(min_filter);
        inner
            .extra_textures
            .push((name.to_string(), texture.clone()));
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

    /// `PassNode.getPreviousTexture( 'depth' )`: [`Self::add_previous_texture`]
    /// for the depth attachment. The clone follows the attachment's type,
    /// sample count and filters, which `PassNode._setupRenderTarget()` keeps in
    /// step (`_previousTextures[ name ].type = _textures[ name ].type`).
    ///
    /// Panics for a target without a `DepthTexture`, where three has no
    /// `_textures.depth` to clone.
    pub(crate) fn add_previous_depth_texture(&self) -> DepthTexture {
        let mut inner = self.0.borrow_mut();
        if let Some(texture) = &inner.previous_depth_texture {
            return texture.clone();
        }
        let texture = inner
            .depth_texture
            .as_ref()
            .expect("three-rs: a previous depth texture needs a target with a DepthTexture")
            .clone_texture();
        inner.previous_depth_texture = Some(texture.clone());
        texture
    }

    /// `PassNode.toggleTexture( name )` — see [`Self::add_previous_texture`].
    /// A no-op for a name that has no previous texture, exactly as three's is.
    pub(crate) fn toggle_texture(&self, name: &str) {
        let inner = self.0.borrow();
        if name == DEPTH_ATTACHMENT {
            // `if ( texture === this.renderTarget.depthTexture )`.
            if let (Some(current), Some(previous)) =
                (&inner.depth_texture, &inner.previous_depth_texture)
            {
                previous.follow(current);
                current.swap_gpu(previous);
            }
            return;
        }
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
    /// `MRTNode.setup()` looks its outputs up by, so the position of a name
    /// here is the `@location` its value is written to. An attachment nobody
    /// named is the empty string.
    #[doc(hidden)]
    pub fn attachment_names(&self) -> Vec<String> {
        let inner = self.0.borrow();
        if inner.depth_only {
            return Vec::new();
        }
        let mut names = vec![inner.texture_name.clone()];
        names.extend(inner.extra_textures.iter().map(|(n, _)| n.clone()));
        names
    }

    /// `renderTarget.textures.map( ( t, i ) => builder.getOutputType( i ) )`
    /// — the type `MRTNode.setup()` converts each member to, by
    /// [`output_type`].
    #[doc(hidden)]
    pub fn output_types(&self) -> Vec<crate::nodes::Type> {
        self.textures()
            .iter()
            .map(|texture| output_type(texture.format()))
            .collect()
    }

    /// `new RenderTarget( width, height, { count } )`: `count - 1` clones of
    /// `renderTarget.texture` pushed onto `renderTarget.textures`, each with
    /// the target's size, type and filters and an empty `name` — the page
    /// names them afterwards ([`Self::set_texture_name`]), and `MRTNode`
    /// writes zero to the ones no output is named after.
    ///
    /// A setter rather than a [`RenderTargetOptions`] field, for the same
    /// reason as [`Self::set_rg_format`]. A count of one or more only ever
    /// grows the list, and it has to run before the target is first drawn
    /// into, as three's constructor option does by construction.
    ///
    /// `count` 0 empties `renderTarget.textures`: a pass into the target then
    /// has no colour attachment, only its depth, and [`Self::texture`] is not
    /// allocated — `ShadowNode`'s shadow map. Any other count brings
    /// attachment 0 back.
    pub fn set_count(&self, count: usize) {
        let mut inner = self.0.borrow_mut();
        inner.depth_only = count == 0;
        if inner.depth_only {
            inner.clear_color_gpu();
            inner.extra_textures.clear();
            inner.msaa = None;
            inner.msaa_extra.clear();
            return;
        }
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
    }

    /// `renderTarget.textures[ index ].name = name` — what the attachment
    /// answers to in `mrt( { name: … } )` and in [`Self::add_texture`].
    ///
    /// Every attachment, the first included, is unnamed until this names it,
    /// as three's are. An unnamed first attachment takes the material's own
    /// colour whatever the MRT's `output` is, so a target rendered to with
    /// `mrt( { output: … } )` names attachment 0 `output`; `PassNode` does so
    /// for its own. The name lives on the target, not the texture.
    pub fn set_texture_name(&self, index: usize, name: &str) {
        let mut inner = self.0.borrow_mut();
        if index == 0 {
            inner.texture_name = name.to_string();
            return;
        }
        let entry = inner
            .extra_textures
            .get_mut(index - 1)
            .expect("three-rs: set_texture_name past renderTarget.textures' count");
        entry.0 = name.to_string();
    }

    /// `renderTarget.textures` — attachment 0 first, and empty after
    /// [`set_count( 0 )`](Self::set_count).
    pub fn textures(&self) -> Vec<Texture> {
        let inner = self.0.borrow();
        if inner.depth_only {
            return Vec::new();
        }
        let mut textures = vec![inner.texture.clone()];
        textures.extend(inner.extra_textures.iter().map(|(_, t)| t.clone()));
        textures
    }

    /// `renderTarget.depthTexture = texture`.
    pub fn set_depth_texture(&self, depth_texture: DepthTexture) {
        self.attach_depth_texture(depth_texture);
    }

    /// Three's setter adopts an unattached texture and leaves a shared
    /// texture with its producer. Return whether this target owns it.
    pub(crate) fn attach_depth_texture(&self, depth: DepthTexture) -> bool {
        let mut inner = self.0.borrow_mut();
        let target = Rc::downgrade(&self.0) as crate::textures::TextureOwner;
        if let Some(old) = &inner.depth_texture {
            let mut old = old.inner().borrow_mut();
            if old
                .render_target
                .as_ref()
                .is_some_and(|owner| owner.ptr_eq(&target))
            {
                old.render_target = None;
            }
        }
        let owns_depth = depth
            .inner()
            .borrow()
            .render_target
            .as_ref()
            .is_none_or(|owner| owner.strong_count() == 0);
        if owns_depth {
            depth.inner().borrow_mut().render_target = Some(target);
            depth.set_multisample(inner.samples > 1);
        }
        inner.depth_texture = Some(depth);
        owns_depth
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
            inner.clear_color_gpu();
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
            TextureType::Float => wgpu::TextureFormat::Rg32Float,
            _ => wgpu::TextureFormat::Rg8Unorm,
        };
        inner.texture.set_format(format);
        inner.clear_color_gpu();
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
            inner.clear_color_gpu();
        }
    }

    /// The colour texture's mip level count, 1 unless
    /// [`set_mip_level_count`](Self::set_mip_level_count) said otherwise.
    pub fn mip_level_count(&self) -> u32 {
        self.0.borrow().mip_level_count
    }

    /// `options.generateMipmaps` — the colour texture has a full mip chain,
    /// and every render into the target regenerates it from the level drawn
    /// (`WebGPUBackend.finishRender()`). `false` by default, as
    /// `RenderTarget`'s options have it. A mipmap filter set with
    /// [`Texture::set_min_filter`] on [`texture`](Self::texture) is what makes
    /// a sampler read it. Drops the GPU texture so it is recreated.
    ///
    /// Call it before [`set_count`](Self::set_count): the extra attachments
    /// are clones of the first.
    pub fn set_generate_mipmaps(&self, generate_mipmaps: bool) {
        let inner = self.0.borrow();
        inner.texture.set_generate_mipmaps(generate_mipmaps);
        inner.clear_color_gpu();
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
    /// `UnsignedIntType` colour targets are refused by
    /// [`RenderTarget::new_with_options`], as they are for `RGBAFormat`, so
    /// they cannot reach this setter.
    pub fn set_red_format(&self) {
        let inner = self.0.borrow();
        let format = match inner.texture_type {
            TextureType::UnsignedByte => wgpu::TextureFormat::R8Unorm,
            TextureType::HalfFloat => wgpu::TextureFormat::R16Float,
            TextureType::Float => wgpu::TextureFormat::R32Float,
            other => panic!(
                "three-rs: a RedFormat render target needs an UnsignedByteType, \
                 HalfFloatType or FloatType colour attachment, got {other:?}"
            ),
        };
        inner.texture.set_format(format);
        inner.clear_color_gpu();
    }

    /// `(renderTarget.width, renderTarget.height)`.
    pub fn size(&self) -> (u32, u32) {
        let inner = self.0.borrow();
        (inner.width, inner.height)
    }

    /// `RenderTarget.setSize()` — drops the GPU textures so they are recreated.
    pub fn set_size(&self, width: u32, height: u32) {
        self.set_size_keeping_depth(width, height, false)
    }

    /// `setSize()` for a target whose `depthTexture` belongs to *another*
    /// target — `pass( scene, camera, { depthTexture } )`. Dropping the shared
    /// texture's GPU handle here would throw away the depth the owning pass
    /// has already rendered, which is the whole point of sharing it.
    pub(crate) fn set_size_keeping_depth(&self, width: u32, height: u32, shared_depth: bool) {
        let mut inner = self.0.borrow_mut();
        if inner.width != width || inner.height != height {
            inner.width = width;
            inner.height = height;
            inner.texture.set_size(width, height);
            inner.clear_color_gpu();
            // `RenderTarget.setSize()`: the viewport and the scissor go back to
            // the whole target.
            inner.viewport = Vector4::new(0.0, 0.0, width as f64, height as f64);
            inner.scissor = Vector4::new(0.0, 0.0, width as f64, height as f64);
            inner.msaa = None;
            inner.msaa_extra.clear();
            inner.depth = None;
            // `setSize()` disposes of the target, and its data with it.
            inner.depth_initialized = false;
            if !shared_depth {
                if let Some(depth_texture) = &inner.depth_texture {
                    depth_texture.inner().borrow_mut().gpu = None;
                }
            }
            if let Some(previous) = &inner.previous_depth_texture {
                previous.inner().borrow_mut().gpu = None;
            }
            for (_, texture) in inner.extra_textures.iter().chain(&inner.previous_textures) {
                texture.set_size(width, height);
                texture.clear_gpu();
            }
        }
    }

    /// `_textures.get( renderTarget ).depthInitialized`.
    pub(crate) fn depth_initialized(&self) -> bool {
        self.0.borrow().depth_initialized
    }

    pub(crate) fn set_depth_initialized(&self, initialized: bool) {
        self.0.borrow_mut().depth_initialized = initialized;
    }

    /// `renderTarget.depthBuffer`.
    pub fn depth_buffer(&self) -> bool {
        self.0.borrow().depth_buffer
    }

    /// `renderTarget.texture`.
    pub fn texture(&self) -> Texture {
        self.0.borrow().texture.clone()
    }

    /// `renderTarget.samples`.
    pub fn samples(&self) -> u32 {
        self.0.borrow().samples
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
        self.0.borrow().store_multisampled_color_buffer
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
        let mut inner = self.0.borrow_mut();
        // A texture's usage is fixed when it is made.
        if inner.store_multisampled_color_buffer != store {
            inner.store_multisampled_color_buffer = store;
            inner.msaa = None;
            inner.msaa_extra.clear();
        }
    }

    /// `renderTarget.storeMultisampledDepthBuffer`.
    pub fn store_multisampled_depth_buffer(&self) -> bool {
        self.0.borrow().store_multisampled_depth_buffer
    }

    /// `renderTarget.storeMultisampledDepthBuffer = value`, `true` by default:
    /// [`set_store_multisampled_color_buffer`](Self::set_store_multisampled_color_buffer)
    /// for depth. Keep it `true` when a shader samples the depth texture,
    /// which reads the multisampled data directly.
    pub fn set_store_multisampled_depth_buffer(&self, store: bool) {
        let mut inner = self.0.borrow_mut();
        if inner.store_multisampled_depth_buffer != store {
            inner.store_multisampled_depth_buffer = store;
            if inner.depth.take().is_some() {
                inner.depth_initialized = false;
            }
        }
    }

    /// Update the target's sample count. A shared depth attachment follows
    /// its owner's count, as in `Textures.updateRenderTarget()`.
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
        if let Some(depth) = &inner.depth_texture {
            let target = Rc::downgrade(&self.0) as crate::textures::TextureOwner;
            let owned = depth
                .inner()
                .borrow()
                .render_target
                .as_ref()
                .is_some_and(|owner| owner.ptr_eq(&target));
            if owned {
                depth.set_multisample(samples > 1);
                if let Some(previous) = &inner.previous_depth_texture {
                    previous.set_multisample(samples > 1);
                }
            }
            if let Some(previous) = &inner.previous_depth_texture {
                previous.follow(depth);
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

#[cfg(test)]
mod tests {
    use super::{output_type, RenderTarget};
    use crate::nodes::Type;
    use wgpu::TextureFormat as F;

    /// `{ count: 0 }` has no `textures`, and a later count brings the first
    /// one back as it was.
    #[test]
    fn a_count_of_zero_is_a_depth_only_target() {
        let target = RenderTarget::new(4, 4);
        let texture = target.texture().id();
        target.set_count(0);
        assert!(target.textures().is_empty());
        assert!(target.attachment_names().is_empty());
        assert!(target.output_types().is_empty());
        assert!(target.clone_target().textures().is_empty());
        target.set_count(1);
        assert_eq!(target.textures().len(), 1);
        assert_eq!(target.texture().id(), texture);
    }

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
}
