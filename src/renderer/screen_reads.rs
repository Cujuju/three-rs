//! `Renderer.copyFramebufferToTexture()` in the middle of a pass — the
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
//! `wgpu::Texture` it allocated, and each render target has its own, so a
//! nested render that reads the same node cannot redirect an earlier copy
//! into a texture the earlier draws do not read.

use super::{PassTarget, RenderTarget, Renderer};
use std::collections::HashMap;

use crate::textures::{DepthTexture, Texture, TextureOwner, TextureType};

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
    /// between textures of one sample count only, so the destination takes the
    /// pass's, and the reading draw's program was built for that kind of pass
    /// (`NodeBuilder::with_framebuffer_multisampled`).
    depth: bool,
    sample_count: u32,
    /// `renderer.getRenderTarget()`, `None` for the canvas: each has its own
    /// copy of a viewport texture.
    render_target: Option<Owned>,
    /// What each viewport texture this pass reads was pointed at. A nested
    /// render points the same handles at its own copies, so
    /// [`rebind`](Self::rebind) puts these back after it.
    bound: Vec<BoundRead>,
    /// The index the draw being built will have in the pass.
    pub(super) draw_index: usize,
    /// The requests, in the order they were made.
    pub(super) copies: Vec<(usize, FramebufferCopy)>,
}

/// A texture's id, and the handle that says whether it is still alive.
type Owned = (usize, TextureOwner);

/// The `wgpu::Texture` this renderer allocated for each copy destination:
/// the port's half of three's per-renderer `backend.get( texture )`, and of
/// `getTextureForReference()`'s texture per render target.
///
/// A texture handle carries one GPU texture, but the shared textures behind
/// `viewportSharedTexture()` and `viewportDepthTexture()` are thread-locals
/// that outlive any one renderer, and one node can be drawn into several
/// targets. So a request always points the handle at the texture made here
/// for its own renderer and target, before the reading draw binds it.
#[derive(Default)]
pub(super) struct Destinations(HashMap<DestinationKey, Destination>);

/// The copied texture's id, and the id of the texture of the render target
/// it is copied from: `None` for the canvas, and for a texture the caller
/// holds, which has one GPU texture wherever it is copied from.
type DestinationKey = (usize, Option<usize>);

struct Destination {
    texture: TextureOwner,
    render_target: Option<TextureOwner>,
    gpu: wgpu::Texture,
}

/// What a destination has to match to be used again.
#[derive(Clone, Copy, PartialEq)]
struct Shape {
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    mip_level_count: u32,
    sample_count: u32,
}

impl Destinations {
    /// The texture made for `key`, unless it is of another shape.
    fn get(&self, key: &DestinationKey, shape: Shape) -> Option<wgpu::Texture> {
        let gpu = &self.0.get(key)?.gpu;
        let made = Shape {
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
            let target = made.render_target.as_ref();
            made.texture.strong_count() > 0 && target.is_none_or(|target| target.strong_count() > 0)
        });
        self.0.insert(key, destination);
    }
}

/// A viewport texture, and the GPU texture one pass reads through it.
enum BoundRead {
    Color(Texture, wgpu::Texture),
    Depth(DepthTexture, wgpu::Texture),
}

impl BoundRead {
    /// Ids are unique across the texture classes.
    fn id(&self) -> usize {
        match self {
            Self::Color(texture, _) => texture.id(),
            Self::Depth(depth, _) => depth.id(),
        }
    }

    fn bind(&self) {
        match self {
            Self::Color(texture, gpu) => bind_color(texture, gpu),
            Self::Depth(depth, gpu) => bind_depth(depth, gpu),
        }
    }
}

/// Make `gpu` the texture behind `texture`.
fn bind_color(texture: &Texture, gpu: &wgpu::Texture) {
    texture.set_size(gpu.width(), gpu.height());
    texture.set_format(gpu.format());
    texture.set_gpu(gpu.clone());
}

/// Make `gpu` the texture behind `depth`. The type follows the source, as
/// three's `updateTexture( framebufferTexture, { renderTarget } )` does.
fn bind_depth(depth: &DepthTexture, gpu: &wgpu::Texture) {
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
    inner.gpu = Some(gpu.clone());
}

/// One copy between two segments of a pass.
pub(super) enum FramebufferCopy {
    /// The colour attachment into this texture's first level, and the levels
    /// below it made from that.
    Color(wgpu::Texture),
    /// The part of the colour attachment at this origin that this texture
    /// covers: `copyFramebufferToTexture( framebufferTexture, rectangle )`.
    ColorAt(wgpu::Texture, [u32; 2]),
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
            render_target: render_target.map(|target| {
                let texture = target.texture();
                (texture.id(), texture.owner())
            }),
            bound: Vec::new(),
            draw_index: 0,
            copies: Vec::new(),
        }
    }

    /// Point every handle this pass reads at this pass's copies again.
    pub(super) fn rebind(&self) {
        self.bound.iter().for_each(BoundRead::bind);
    }

    fn bind(&mut self, read: BoundRead) {
        self.bound.retain(|other| other.id() != read.id());
        self.bound.push(read);
    }
}

impl Renderer {
    /// Whether the pass being built has a copy in the texture `id`. A nested
    /// render of the same node takes the node's once-a-render guard with it,
    /// where three's is per render target.
    fn has_framebuffer_copy(&self, id: usize) -> bool {
        self.screen_reads
            .as_ref()
            .is_some_and(|reads| reads.bound.iter().any(|read| read.id() == id))
    }

    /// `renderer.copyFramebufferToTexture( framebufferTexture )`: size
    /// `texture` to the pass being built and copy the colour attachment into
    /// it before the draw being built. A `texture` with `generateMipmaps` set
    /// gets a full mip chain, made from the copy.
    ///
    /// Outside a pass — nothing to copy from — the texture still gets a GPU
    /// texture, 1×1, so that the draw that binds it has something to bind.
    pub(crate) fn request_framebuffer_copy(&mut self, texture: &Texture) {
        let (width, height, format, copy) = match &self.screen_reads {
            Some(reads) => (reads.width, reads.height, reads.color_format, reads.color),
            None => (1, 1, wgpu::TextureFormat::Rgba8Unorm, false),
        };

        texture.set_size(width, height);
        let shape = Shape {
            width,
            height,
            format,
            mip_level_count: texture.mip_level_count(),
            sample_count: 1,
        };
        let gpu = self.color_destination(texture, self.current_target(), shape);
        if let Some(reads) = self.screen_reads.as_mut() {
            reads.bind(BoundRead::Color(texture.clone(), gpu.clone()));
            if copy {
                reads
                    .copies
                    .push((reads.draw_index, FramebufferCopy::Color(gpu)));
            }
        }
    }

    /// [`request_framebuffer_copy`](Self::request_framebuffer_copy), unless
    /// the pass being built has asked for one into `texture` already.
    pub(crate) fn request_framebuffer_copy_once(&mut self, texture: &Texture) {
        if !self.has_framebuffer_copy(texture.id()) {
            self.request_framebuffer_copy(texture);
        }
    }

    /// `renderer.copyFramebufferToTexture( framebufferTexture, position )`:
    /// the part of the colour attachment that `texture` covers with its top
    /// left corner at `x`, `y`, copied before the draw being built. `texture`
    /// keeps its size. A copy that would leave the attachment, which WebGPU
    /// rejects, is not made.
    pub(super) fn request_framebuffer_region(&mut self, texture: &Texture, x: u32, y: u32) {
        let Some(reads) = &self.screen_reads else {
            return;
        };
        let (width, height) = texture.size();
        let inside = x + width <= reads.width && y + height <= reads.height;
        let (format, copy) = (reads.color_format, reads.color && inside);
        let gpu = self.framebuffer_destination(texture, width, height, format, 1);
        if let Some(reads) = self.screen_reads.as_mut().filter(|_| copy) {
            reads
                .copies
                .push((reads.draw_index, FramebufferCopy::ColorAt(gpu, [x, y])));
        }
    }

    /// The render target of the pass being built.
    fn current_target(&self) -> Option<Owned> {
        self.screen_reads.as_ref()?.render_target.clone()
    }

    /// The GPU texture of a copy into a `texture` the caller holds, which is
    /// made again when the one it has is of another size, format or renderer.
    pub(super) fn framebuffer_destination(
        &mut self,
        texture: &Texture,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        mip_level_count: u32,
    ) -> wgpu::Texture {
        let shape = Shape {
            width,
            height,
            format,
            mip_level_count,
            sample_count: 1,
        };
        self.color_destination(texture, None, shape)
    }

    fn color_destination(
        &mut self,
        texture: &Texture,
        render_target: Option<Owned>,
        shape: Shape,
    ) -> wgpu::Texture {
        let usage = match shape.mip_level_count {
            1 => wgpu::TextureUsages::empty(),
            // A mip chain is rendered.
            _ => wgpu::TextureUsages::RENDER_ATTACHMENT,
        };
        let gpu = self.copy_destination(
            (texture.id(), texture.owner()),
            render_target,
            shape,
            usage,
            "three-rs FramebufferTexture",
        );
        bind_color(texture, &gpu);
        gpu
    }

    /// This renderer's texture for copies of `render_target` into `texture`.
    fn copy_destination(
        &mut self,
        (id, texture): Owned,
        render_target: Option<Owned>,
        shape: Shape,
        usage: wgpu::TextureUsages,
        label: &'static str,
    ) -> wgpu::Texture {
        let key = (id, render_target.as_ref().map(|(id, _)| *id));
        if let Some(gpu) = self.screen_read_textures.get(&key, shape) {
            return gpu;
        }
        let gpu = self.device.create_texture(&wgpu::TextureDescriptor {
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
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING | usage,
            view_formats: &[],
        });
        let destination = Destination {
            texture,
            render_target: render_target.map(|(_, owner)| owner),
            gpu: gpu.clone(),
        };
        self.screen_read_textures.insert(key, destination);
        gpu
    }

    /// `renderer.copyFramebufferToTexture( depthTexture )` — the depth
    /// attachment, for `viewportDepthTexture()`. As
    /// [`request_framebuffer_copy`](Self::request_framebuffer_copy).
    pub(crate) fn request_framebuffer_depth(&mut self, depth: &DepthTexture) {
        let (width, height, sample_count, format, copy) = match &self.screen_reads {
            Some(reads) => (
                reads.width,
                reads.height,
                reads.sample_count,
                reads
                    .depth_format
                    .unwrap_or(wgpu::TextureFormat::Depth24Plus),
                reads.depth,
            ),
            None => (1, 1, 1, wgpu::TextureFormat::Depth24Plus, false),
        };

        let shape = Shape {
            width,
            height,
            format,
            mip_level_count: 1,
            sample_count,
        };
        let gpu = self.depth_copy_destination(depth, self.current_target(), shape);
        if let Some(reads) = self.screen_reads.as_mut() {
            reads.bind(BoundRead::Depth(depth.clone(), gpu.clone()));
            if copy {
                reads
                    .copies
                    .push((reads.draw_index, FramebufferCopy::Depth(gpu)));
            }
        }
    }

    /// The GPU texture of a copy into a `depth` the caller holds, as
    /// [`framebuffer_destination`](Self::framebuffer_destination).
    pub(super) fn depth_destination(
        &mut self,
        depth: &DepthTexture,
        width: u32,
        height: u32,
        sample_count: u32,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let shape = Shape {
            width,
            height,
            format,
            mip_level_count: 1,
            sample_count,
        };
        self.depth_copy_destination(depth, None, shape)
    }

    fn depth_copy_destination(
        &mut self,
        depth: &DepthTexture,
        render_target: Option<Owned>,
        shape: Shape,
    ) -> wgpu::Texture {
        let gpu = self.copy_destination(
            (depth.id(), depth.owner()),
            render_target,
            shape,
            // WebGPU makes a multisampled texture only with
            // `RENDER_ATTACHMENT`, which `createTexture()` asks for whatever
            // the texture is.
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            "three-rs viewport DepthTexture",
        );
        bind_depth(depth, &gpu);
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
        let mut mipped = Vec::new();
        for copy in copies {
            let (source, destination) = match copy {
                FramebufferCopy::ColorAt(destination, [x, y]) => {
                    if let Some(source) = target.color_texture.as_ref() {
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                origin: wgpu::Origin3d { x: *x, y: *y, z: 0 },
                                ..source.as_image_copy()
                            },
                            destination.as_image_copy(),
                            destination.size(),
                        );
                    }
                    continue;
                }
                FramebufferCopy::Color(destination) => (target.color_texture.as_ref(), destination),
                FramebufferCopy::Depth(destination) => (target.depth_texture.as_ref(), destination),
            };
            let Some(source) = source else { continue };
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
            encoder.copy_texture_to_texture(
                source.as_image_copy(),
                destination.as_image_copy(),
                wgpu::Extent3d {
                    width: source.width(),
                    height: source.height(),
                    depth_or_array_layers: 1,
                },
            );
            if destination.mip_level_count() > 1 {
                mipped.push(destination);
            }
        }
        self.queue.submit(Some(encoder.finish()));
        for texture in mipped {
            self.generate_mipmaps(texture, texture.format(), texture.mip_level_count(), 1);
        }
    }
}
