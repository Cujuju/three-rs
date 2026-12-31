//! `Renderer.copyFramebufferToTexture()` for the viewport nodes — the
//! framebuffer copy behind `viewportSharedTexture()`, `viewportTexture()` and
//! `viewportDepthTexture()` (`src/nodes/display/viewport_texture.rs`).
//!
//! Three copies from inside `renderObject()`: the node's `updateBefore()` runs
//! just before the draw of the first object that reads it, and
//! `WebGPUBackend.copyFramebufferToTexture()` ends the open pass, copies, and
//! begins a new one that loads what is there. The port builds every draw of a
//! pass before it records any of them, so a copy is a *request* made while the
//! draws are being built — "copy before draw `n`" — and [`Renderer::draw`]
//! records the pass in segments with the copies between them. The copy lands
//! where three's does: after everything ahead of the reading object in the
//! opaque-then-transparent list, before the object itself.
//!
//! A pass that no material reads from is recorded exactly as before, in one
//! segment: nothing here runs unless a viewport node's `updateBefore()` does.
//!
//! The destination is (re)allocated by the request, not by the copy, because
//! the reading draw's bind group is made right after the request returns and
//! has to name the texture the copy will fill. The request also keeps the
//! `wgpu::Texture` it allocated, so a later resize of a shared texture — a
//! nested render into a target of another size — cannot redirect an earlier
//! copy into a texture the earlier draws do not read.

use super::gpu::Allocate;
use super::{PassTarget, RenderTarget, Renderer};
use std::collections::HashMap;
use std::rc::Rc;

use crate::textures::{DepthTexture, GpuTexture, Texture, TextureOwner, TextureType};

/// What [`Renderer::draw`] knows about the pass it is building, for the copy
/// requests made while it builds.
pub(super) struct ScreenReads {
    width: u32,
    height: u32,
    color_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
    /// A colour copy is possible: the pass has a single-sampled colour
    /// texture to copy from (every pass but a cube shadow face).
    color: bool,
    /// A depth copy is possible: the pass has a depth texture. WebGPU copies
    /// between textures of one sample count only and never resolves depth, so
    /// under MSAA the destination is multisampled too.
    depth: bool,
    sample_count: u32,
    /// The pass's render target, `None` for the canvas. Each target keeps its
    /// own copy of a texture, as `getTextureForReference()`'s do.
    target: Option<(usize, TextureOwner)>,
    /// The index the draw being built will have in the pass.
    pub(super) draw_index: usize,
    /// What each viewport texture this pass reads was pointed at. A nested
    /// render points the same handles at its own copies, so
    /// [`rebind`](Self::rebind) puts these back after it.
    bound: Vec<BoundRead>,
    /// The requests, in the order they were made.
    pub(super) copies: Vec<(usize, FramebufferCopy)>,
}

/// The `wgpu::Texture` this renderer allocated for each copy destination,
/// by texture id: the port's half of three's per-renderer `backend.get(
/// texture )`.
///
/// A texture handle carries one GPU texture, but the shared textures behind
/// `viewportSharedTexture()` and `viewportDepthTexture()` are thread-locals
/// that outlive any one renderer. The texture a handle carries may have been
/// made on another renderer's device, so it is reused only when it is the
/// one this renderer made. Otherwise the request makes a new one. Two live
/// renderers that read the same shared texture each re-point the handle at
/// their own before they bind it.
#[derive(Default)]
pub(super) struct Destinations(HashMap<DestinationKey, Destination>);

/// The copied texture's id, and the id of the render target's texture it is
/// copied from (`None` for the canvas). Ids are unique across texture classes.
type DestinationKey = (usize, Option<usize>);

struct Destination {
    texture: TextureOwner,
    target: Option<TextureOwner>,
    gpu: Rc<wgpu::Texture>,
}

enum BoundRead {
    Color(Texture, Rc<wgpu::Texture>),
    Depth(DepthTexture, Rc<wgpu::Texture>),
}

impl BoundRead {
    fn id(&self) -> usize {
        match self {
            Self::Color(texture, _) => texture.id(),
            Self::Depth(depth, _) => depth.id(),
        }
    }

    fn bind(&self) {
        match self {
            Self::Color(texture, gpu) => {
                bind_color(texture, GpuTexture::Cached(Rc::downgrade(gpu)))
            }
            Self::Depth(depth, gpu) => bind_depth(depth, GpuTexture::Cached(Rc::downgrade(gpu))),
        }
    }
}

/// Make `gpu` the texture behind `texture`.
pub(super) fn bind_color(texture: &Texture, binding: GpuTexture) {
    let gpu = binding.get().expect("live framebuffer destination");
    texture.set_size(gpu.width(), gpu.height());
    texture.set_format(gpu.format());
    texture.borrow_mut_inner().gpu = binding;
}

/// Make `gpu` the texture behind `depth`. The type follows the source, as
/// three's `updateTexture( framebufferTexture, { renderTarget } )` does.
pub(super) fn bind_depth(depth: &DepthTexture, binding: GpuTexture) {
    let gpu = binding.get().expect("live depth destination");
    let texture_type = match gpu.format() {
        wgpu::TextureFormat::Depth32Float => TextureType::Float,
        _ => TextureType::UnsignedInt,
    };
    depth
        .set_type(texture_type)
        .expect("three-rs: a depth format maps to a depth type");
    let mut inner = depth.inner().borrow_mut();
    inner.width = gpu.width();
    inner.height = gpu.height();
    inner.gpu = binding;
}

/// What a destination has to match to be used again.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct DestinationShape {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) format: wgpu::TextureFormat,
    pub(super) mip_level_count: u32,
    pub(super) sample_count: u32,
}

impl Destinations {
    /// The texture made for `key`, unless the pass has changed shape since.
    fn get(&self, key: &DestinationKey, shape: DestinationShape) -> Option<Rc<wgpu::Texture>> {
        let gpu = &self.0.get(key)?.gpu;
        let made = DestinationShape {
            width: gpu.width(),
            height: gpu.height(),
            format: gpu.format(),
            mip_level_count: gpu.mip_level_count(),
            sample_count: gpu.sample_count(),
        };
        (made == shape).then(|| gpu.clone())
    }

    /// Record a texture, and forget those whose handle or render target has
    /// since been dropped.
    fn insert(&mut self, key: DestinationKey, destination: Destination) {
        self.0.retain(|_, made| {
            let target_alive = made
                .target
                .as_ref()
                .is_none_or(|target| target.strong_count() > 0);
            made.texture.strong_count() > 0 && target_alive
        });
        self.0.insert(key, destination);
    }
}

/// One copy between two segments of a pass.
pub(super) enum FramebufferCopy {
    /// One of the transmission pass's mipped viewport textures:
    /// `viewportOpaqueMipTexture()` or `viewportBackSideTexture`.
    OpaqueFrame(Texture),
    /// The colour attachment into this texture's first level, and the levels
    /// below it made from that.
    Color(wgpu::Texture),
    /// The depth attachment into this texture.
    Depth(wgpu::Texture),
}

impl ScreenReads {
    pub(super) fn new(target: &PassTarget, render_target: Option<&RenderTarget>) -> Self {
        Self {
            width: target.width,
            height: target.height,
            color_format: target.color_format,
            depth_format: target.depth_format,
            color: target.color_texture.is_some(),
            depth: target.depth_texture.is_some(),
            sample_count: target.sample_count,
            target: render_target.map(|target| {
                let texture = target.texture();
                (texture.id(), texture.owner())
            }),
            draw_index: 0,
            bound: Vec::new(),
            copies: Vec::new(),
        }
    }

    /// Point every handle this pass reads at this pass's copies again.
    pub(super) fn rebind(&self) {
        self.bound.iter().for_each(BoundRead::bind);
    }

    fn bind(&mut self, read: BoundRead) {
        read.bind();
        self.bound.retain(|other| other.id() != read.id());
        self.bound.push(read);
    }
}

impl Renderer {
    /// Whether the pass being built has asked for a copy into the texture `id`.
    /// The update guard alone misses it when a nested render of the same node
    /// overwrote its stamp.
    pub(crate) fn screen_read_requested(&self, id: usize) -> bool {
        self.screen_reads
            .as_ref()
            .is_some_and(|reads| reads.bound.iter().any(|read| read.id() == id))
    }

    /// `renderer.copyFramebufferToTexture( framebufferTexture )`: size
    /// `texture` to the pass being built and copy the colour attachment into
    /// it before the draw being built. With `generate_mipmaps` it gets a full
    /// mip chain, made from the copy.
    ///
    /// Outside a pass — nothing to copy from — the texture still gets a GPU
    /// texture, 1×1, so that the draw that binds it has something to bind.
    pub(crate) fn request_framebuffer_copy(&mut self, texture: &Texture, generate_mipmaps: bool) {
        let (width, height, format, copy) = match &self.screen_reads {
            Some(reads) => (reads.width, reads.height, reads.color_format, reads.color),
            None => (1, 1, wgpu::TextureFormat::Rgba8Unorm, false),
        };
        let shape = DestinationShape {
            width,
            height,
            format,
            mip_level_count: if generate_mipmaps {
                width.max(height).ilog2() + 1
            } else {
                1
            },
            sample_count: 1,
        };
        let gpu = self.screen_read_destination(
            texture.id(),
            texture.owner(),
            shape,
            "three-rs FramebufferTexture",
        );
        let Some(reads) = self.screen_reads.as_mut() else {
            bind_color(texture, GpuTexture::Cached(Rc::downgrade(&gpu)));
            return;
        };
        reads.bind(BoundRead::Color(texture.clone(), gpu.clone()));
        if copy {
            reads.copies.push((
                reads.draw_index,
                FramebufferCopy::Color(gpu.as_ref().clone()),
            ));
        }
    }

    /// `renderer.copyFramebufferToTexture( depthTexture )` — the depth
    /// attachment, for `viewportDepthTexture()`. As
    /// [`request_framebuffer_copy`](Self::request_framebuffer_copy),
    /// into `multisampled` when the pass is.
    pub(crate) fn request_framebuffer_depth_copy(
        &mut self,
        single: &DepthTexture,
        multisampled: &DepthTexture,
    ) {
        let (width, height, format, sample_count, copy) = match &self.screen_reads {
            Some(reads) => (
                reads.width,
                reads.height,
                reads
                    .depth_format
                    .unwrap_or(wgpu::TextureFormat::Depth24Plus),
                reads.sample_count,
                reads.depth,
            ),
            None => (1, 1, wgpu::TextureFormat::Depth24Plus, 1, false),
        };
        let depth = if sample_count > 1 {
            multisampled
        } else {
            single
        };
        let shape = DestinationShape {
            width,
            height,
            format,
            mip_level_count: 1,
            sample_count,
        };
        let gpu = self.screen_read_destination(
            depth.id(),
            depth.owner(),
            shape,
            "three-rs viewport DepthTexture",
        );
        let Some(reads) = self.screen_reads.as_mut() else {
            bind_depth(depth, GpuTexture::Cached(Rc::downgrade(&gpu)));
            return;
        };
        reads.bind(BoundRead::Depth(depth.clone(), gpu.clone()));
        if copy {
            reads.copies.push((
                reads.draw_index,
                FramebufferCopy::Depth(gpu.as_ref().clone()),
            ));
        }
    }

    /// `getTextureForReference( renderTarget )`: this renderer's texture for
    /// copies of the current target into the texture `id`.
    fn screen_read_destination(
        &mut self,
        id: usize,
        owner: TextureOwner,
        shape: DestinationShape,
        label: &'static str,
    ) -> Rc<wgpu::Texture> {
        let target = self
            .screen_reads
            .as_ref()
            .and_then(|reads| reads.target.clone());
        self.framebuffer_copy_destination(id, owner, target, shape, label)
    }

    /// This renderer's texture for framebuffer copies into the texture `id`,
    /// one for each `target` it is given.
    pub(super) fn framebuffer_copy_destination(
        &mut self,
        id: usize,
        owner: TextureOwner,
        target: Option<(usize, TextureOwner)>,
        shape: DestinationShape,
        label: &'static str,
    ) -> Rc<wgpu::Texture> {
        let key = (id, target.as_ref().map(|(id, _)| *id));
        if let Some(gpu) = self.screen_read_textures.get(&key, shape) {
            return gpu;
        }
        let gpu = Rc::new(self.device.allocate_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: shape.width,
                height: shape.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: shape.mip_level_count,
            sample_count: shape.sample_count,
            dimension: wgpu::TextureDimension::D2,
            format: shape.format,
            // `WebGPUTextureUtils.createTexture()`: a copy can be drawn into.
            usage: wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        }));
        self.screen_read_textures.insert(
            key,
            Destination {
                texture: owner,
                target: target.map(|(_, owner)| owner),
                gpu: gpu.clone(),
            },
        );
        gpu
    }

    /// Run the copies queued for one segment boundary, after the segment
    /// before it was submitted.
    pub(super) fn run_framebuffer_copies<'a>(
        &mut self,
        target: &PassTarget,
        copies: impl Iterator<Item = &'a FramebufferCopy>,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs copyFramebufferToTexture"),
            });
        let mut opaque_frames = Vec::new();
        let mut mipmapped = Vec::new();
        for copy in copies {
            let (source, destination) = match copy {
                FramebufferCopy::OpaqueFrame(texture) => {
                    opaque_frames.push(texture.clone());
                    continue;
                }
                FramebufferCopy::Color(destination) => (
                    target
                        .color_texture
                        .as_ref()
                        .map(|texture| target.color_copy_source(texture)),
                    destination,
                ),
                FramebufferCopy::Depth(destination) => (
                    target
                        .depth_texture
                        .as_ref()
                        .map(wgpu::Texture::as_image_copy),
                    destination,
                ),
            };
            let Some(origin) = source else { continue };
            let source = origin.texture;
            // The destination was sized to this pass; a depth copy has to
            // cover the whole subresource, so a mismatch is skipped rather
            // than clipped.
            if source.width() != destination.width()
                || source.height() != destination.height()
                || source.format() != destination.format()
                || source.sample_count() != destination.sample_count()
            {
                continue;
            }
            if destination.mip_level_count() > 1 {
                mipmapped.push(destination.clone());
            }
            encoder.copy_texture_to_texture(
                origin,
                destination.as_image_copy(),
                wgpu::Extent3d {
                    width: source.width(),
                    height: source.height(),
                    depth_or_array_layers: 1,
                },
            );
        }
        self.queue.submit(Some(encoder.finish()));
        for texture in &mipmapped {
            self.generate_mipmaps(texture);
        }
        if !opaque_frames.is_empty() {
            let source = target.color_texture.clone().expect(
                "three-rs: a transmissive split only happens on a target with a copy source",
            );
            for texture in &opaque_frames {
                self.copy_framebuffer_to_opaque_frame(target.color_copy_source(&source), texture);
            }
        }
    }
}
