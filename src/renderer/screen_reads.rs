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
//! `wgpu::Texture` it allocated, so a later resize of a shared texture — a
//! nested render into a target of another size — cannot redirect an earlier
//! copy into a texture the earlier draws do not read.

use super::{PassTarget, Renderer};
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
    /// The index the draw being built will have in the pass.
    pub(super) draw_index: usize,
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
pub(super) struct Destinations(HashMap<(bool, usize), (TextureOwner, wgpu::Texture)>);

impl Destinations {
    /// Whether `gpu` is the texture this renderer made for `key`.
    fn owns(&self, key: (bool, usize), gpu: &wgpu::Texture) -> bool {
        self.0.get(&key).is_some_and(|(_, made)| made == gpu)
    }

    /// Record `gpu` as this renderer's texture for `key`, and forget the
    /// textures of handles that have since been dropped.
    fn insert(&mut self, key: (bool, usize), owner: TextureOwner, gpu: wgpu::Texture) {
        self.0.retain(|_, (owner, _)| owner.strong_count() > 0);
        self.0.insert(key, (owner, gpu));
    }
}

/// One copy between two segments of a pass.
pub(super) enum FramebufferCopy {
    /// One of the transmission pass's mipped viewport textures:
    /// `viewportOpaqueMipTexture()` or `viewportBackSideTexture`.
    OpaqueFrame(Texture),
    /// The colour attachment into this texture.
    Color(wgpu::Texture),
    /// The part of the colour attachment at this origin that this texture
    /// covers: `copyFramebufferToTexture( framebufferTexture, rectangle )`.
    ColorAt(wgpu::Texture, [u32; 2]),
    /// The depth attachment into this texture.
    Depth(wgpu::Texture),
}

impl ScreenReads {
    pub(super) fn new(target: &PassTarget) -> Self {
        Self {
            width: target.width,
            height: target.height,
            color_format: target.color_format,
            depth_format: target.depth_format,
            color: target.color_texture.is_some(),
            depth: target.depth_texture.is_some(),
            sample_count: target.sample_count,
            draw_index: 0,
            copies: Vec::new(),
        }
    }
}

impl Renderer {
    /// `renderer.copyFramebufferToTexture( framebufferTexture )`: size
    /// `texture` to the pass being built and copy the colour attachment into
    /// it before the draw being built.
    ///
    /// Outside a pass — nothing to copy from — the texture still gets a GPU
    /// texture, 1×1, so that the draw that binds it has something to bind.
    pub(crate) fn request_framebuffer_copy(&mut self, texture: &Texture) {
        let (width, height, format, copy) = match &self.screen_reads {
            Some(reads) => (reads.width, reads.height, reads.color_format, reads.color),
            None => (1, 1, wgpu::TextureFormat::Rgba8Unorm, false),
        };

        let gpu = self.framebuffer_destination(texture, width, height, format, 1);
        if let Some(reads) = self.screen_reads.as_mut().filter(|_| copy) {
            reads
                .copies
                .push((reads.draw_index, FramebufferCopy::Color(gpu)));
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

    /// The GPU texture of a colour copy's destination, which is made again
    /// when the one `texture` has is of another size, format or renderer.
    pub(super) fn framebuffer_destination(
        &mut self,
        texture: &Texture,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        mip_level_count: u32,
    ) -> wgpu::Texture {
        let current = texture
            .has_gpu()
            .then(|| texture.with_gpu(|gpu| gpu.clone()))
            .filter(|gpu| gpu.width() == width && gpu.height() == height && gpu.format() == format)
            .filter(|gpu| gpu.mip_level_count() == mip_level_count)
            .filter(|gpu| self.screen_read_textures.owns((false, texture.id()), gpu));
        match current {
            Some(gpu) => gpu,
            None => {
                let gpu = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("three-rs FramebufferTexture"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    // A mip chain is rendered.
                    usage: wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | match mip_level_count {
                            1 => wgpu::TextureUsages::empty(),
                            _ => wgpu::TextureUsages::RENDER_ATTACHMENT,
                        },
                    view_formats: &[],
                });
                texture.set_size(width, height);
                texture.set_format(format);
                texture.set_gpu(gpu.clone());
                self.screen_read_textures.insert(
                    (false, texture.id()),
                    texture.owner(),
                    gpu.clone(),
                );
                gpu
            }
        }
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

        let gpu = self.depth_destination(depth, width, height, sample_count, format);
        if let Some(reads) = self.screen_reads.as_mut().filter(|_| copy) {
            reads
                .copies
                .push((reads.draw_index, FramebufferCopy::Depth(gpu)));
        }
    }

    /// The GPU texture of a depth copy's destination, as
    /// [`framebuffer_destination`](Self::framebuffer_destination).
    pub(super) fn depth_destination(
        &mut self,
        depth: &DepthTexture,
        width: u32,
        height: u32,
        sample_count: u32,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let current = depth
            .inner()
            .borrow()
            .gpu
            .clone()
            .filter(|gpu| gpu.width() == width && gpu.height() == height && gpu.format() == format)
            .filter(|gpu| gpu.sample_count() == sample_count)
            .filter(|gpu| self.screen_read_textures.owns((true, depth.id()), gpu));
        match current {
            Some(gpu) => gpu,
            None => {
                let gpu = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("three-rs viewport DepthTexture"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    // WebGPU makes a multisampled texture only with
                    // `RENDER_ATTACHMENT`, which `createTexture()` asks for
                    // whatever the texture is.
                    usage: wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                // The type follows the source, as three's `updateTexture(
                // framebufferTexture, { renderTarget } )` does.
                let texture_type = match format {
                    wgpu::TextureFormat::Depth32Float => TextureType::Float,
                    _ => TextureType::UnsignedInt,
                };
                depth
                    .set_type(texture_type)
                    .expect("three-rs: a depth format maps to a depth type");
                let mut inner = depth.inner().borrow_mut();
                inner.width = width;
                inner.height = height;
                inner.gpu = Some(gpu.clone());
                drop(inner);
                self.screen_read_textures
                    .insert((true, depth.id()), depth.owner(), gpu.clone());
                gpu
            }
        }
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
        for copy in copies {
            let (source, destination) = match copy {
                FramebufferCopy::OpaqueFrame(texture) => {
                    opaque_frames.push(texture.clone());
                    continue;
                }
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
        }
        self.queue.submit(Some(encoder.finish()));
        if !opaque_frames.is_empty() {
            let source = target.color_texture.clone().expect(
                "three-rs: a transmissive split only happens on a target with a copy source",
            );
            for texture in &opaque_frames {
                self.copy_framebuffer_to_opaque_frame(&source, texture);
            }
        }
    }
}
