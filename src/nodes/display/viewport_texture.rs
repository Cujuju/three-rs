//! Ports of `three.js/src/nodes/display/ViewportTextureNode.js`,
//! `ViewportSharedTextureNode.js` and `ViewportDepthTextureNode.js`, plus
//! `viewportLinearDepth` (`ViewportDepthNode.js`) and `viewportSafeUV`
//! (`utils/ViewportUtils.js`) — reading back what the pass has drawn so far.
//!
//! Each node is a texture read whose texture its own `updateBefore()` fills:
//! `renderer.copyFramebufferToTexture()` copies the attachment of the pass
//! being drawn into the node's texture, right before the first draw that
//! reads it (`NodeUpdateType.RENDER`, so once a render per node). The
//! renderer's half — ending the pass, copying, and going on in a pass that
//! loads — is `src/renderer/screen_reads.rs`.
//!
//! Three's three textures, and how they bind:
//!
//! * [`viewport_shared_texture`] — one `FramebufferTexture` shared by every
//!   such node, `NearestFilter` both ways, so unfilterable: no sampler, and
//!   the tap is a `textureLoad`. Each node still copies on its own guard, so
//!   `webgpu_backdrop`'s eight spheres copy eight times, each seeing the
//!   spheres drawn before it.
//! * [`viewport_texture`] — a `FramebufferTexture` of the node's own with
//!   `minFilter = LinearMipmapLinearFilter`: a sampler and `textureSample`.
//!   `generateMipmaps` stays false, so the copy has one level.
//! * [`viewport_mip_texture`] — the same with a full mip chain, made from
//!   every copy.
//! * [`viewport_opaque_mip_texture`] — one `viewport_mip_texture` that every
//!   call samples, so they share one copy a render, made before the first
//!   object that reads any of them. A transmissive material is such a reader.
//! * [`viewport_depth_texture`] — one `DepthTexture` shared by every such
//!   node (`_sharedDepthbuffer`), bound `texture_depth_2d` and read with
//!   `textureLoad`. Like the shared colour texture, each node copies on its
//!   own guard. In a multisampled pass the copy is multisampled too, bound
//!   `texture_depth_multisampled_2d`, and the read takes sample 0.
//!
//! The renderer keeps one copy of each texture per render target, as three's
//! `getTextureForReference()` does, so a render nested in another one that
//! reads the same node leaves the outer copy alone.

use std::cell::RefCell;

use crate::nodes::node::{CustomNode, Lazy, SampleMode, TextureSource, Type};
use crate::nodes::tsl::{custom, linear_depth, linear_depth_of, screen_uv, texture_node};
use crate::nodes::{NodeBuilder, NodeRef, NodeUpdateType};
use crate::renderer::Renderer;
use crate::textures::{DepthTexture, MinFilter, Texture};

thread_local! {
    /// `_sharedFramebuffer` — `ViewportSharedTextureNode`'s module-level
    /// `FramebufferTexture`, made by the first node that asks.
    static SHARED_FRAMEBUFFER: RefCell<Option<Texture>> = const { RefCell::new(None) };
    /// `_sharedDepthbuffer` — `ViewportDepthTextureNode`'s module-level
    /// `DepthTexture`, made by the first node that asks.
    static SHARED_DEPTHBUFFER: RefCell<Option<DepthTexture>> = const { RefCell::new(None) };
}

/// What a viewport node reads.
enum Framebuffer {
    /// The colour texture every shared node copies into.
    Shared(Texture),
    /// A node's own colour texture.
    Color(Texture),
    /// A node's own depth texture.
    Depth(DepthTexture),
}

/// `ViewportTextureNode` and its two subclasses: a texture tap at `uv`, and
/// the `updateBefore()` that fills the texture.
struct ViewportTextureNode {
    name: &'static str,
    framebuffer: Framebuffer,
    uv: NodeRef,
    level: Option<NodeRef>,
}

impl CustomNode for ViewportTextureNode {
    fn type_name(&self) -> &'static str {
        self.name
    }

    fn node_type(&self) -> Type {
        match self.framebuffer {
            Framebuffer::Shared(_) | Framebuffer::Color(_) => Type::Vec4,
            Framebuffer::Depth(_) => Type::F32,
        }
    }

    /// `TextureNode.setup()`: the uv the node was given is not the default
    /// `uv()`, so `updateMatrix` is off and no uv-matrix uniform appears.
    fn setup(&self, _builder: &NodeBuilder) -> NodeRef {
        match &self.framebuffer {
            Framebuffer::Shared(texture) | Framebuffer::Color(texture) => {
                let mode = match &self.level {
                    Some(level) => SampleMode::Level(level.clone()),
                    None if texture.is_unfilterable() => SampleMode::Load,
                    None => SampleMode::Sample,
                };
                texture_node(
                    TextureSource::Texture2D(texture.clone()),
                    self.uv.clone(),
                    mode,
                    Type::Vec4,
                )
            }
            Framebuffer::Depth(depth) => texture_node(
                TextureSource::Depth(depth.clone()),
                self.uv.clone(),
                SampleMode::Load,
                Type::F32,
            ),
        }
    }

    /// `this.updateBeforeType = NodeUpdateType.RENDER`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Render
    }

    /// `ViewportTextureNode.updateBefore()`: size the texture to the target
    /// and `renderer.copyFramebufferToTexture( framebufferTexture )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        match &self.framebuffer {
            // `updateReference()` returns the node, so each node copies.
            Framebuffer::Shared(texture) => renderer.request_framebuffer_copy(texture),
            // `updateReference()` returns this render target's texture.
            Framebuffer::Color(texture) => {
                renderer.request_framebuffer_copy_once(texture);
            }
            Framebuffer::Depth(depth) => renderer.request_framebuffer_depth(depth),
        }
        true
    }
}

/// `viewportSharedTexture()` — the pass so far, at `screenUV`, through the
/// one texture every shared node copies into.
pub fn viewport_shared_texture() -> NodeRef {
    viewport_shared_texture_at(screen_uv())
}

/// `viewportSharedTexture( uv )`.
pub fn viewport_shared_texture_at(uv: impl Into<NodeRef>) -> NodeRef {
    let texture = SHARED_FRAMEBUFFER.with(|shared| {
        shared
            .borrow_mut()
            .get_or_insert_with(|| Texture::framebuffer(1, 1))
            .clone()
    });
    custom(ViewportTextureNode {
        name: "ViewportSharedTextureNode",
        framebuffer: Framebuffer::Shared(texture),
        uv: uv.into(),
        level: None,
    })
}

/// `new ViewportTextureNode()`'s framebuffer: `minFilter =
/// LinearMipmapLinearFilter`, and the mag filter stays `NearestFilter`, so the
/// texture is filterable and binds a sampler.
fn viewport_framebuffer(generate_mipmaps: bool) -> Texture {
    let texture = Texture::framebuffer(1, 1);
    texture.set_min_filter(MinFilter::LinearMipmapLinear);
    texture.set_generate_mipmaps(generate_mipmaps);
    texture
}

/// `new ViewportTextureNode( uvNode, levelNode )` over `texture`.
fn viewport_node(texture: Texture, uv: NodeRef, level: Option<NodeRef>) -> NodeRef {
    custom(ViewportTextureNode {
        name: "ViewportTextureNode",
        framebuffer: Framebuffer::Color(texture),
        uv,
        level,
    })
}

/// `viewportTexture()` — the pass so far, at `screenUV`, through a texture of
/// this node's own, sampled bilinearly.
pub fn viewport_texture() -> NodeRef {
    viewport_texture_at(screen_uv())
}

/// `viewportTexture( uv )`.
pub fn viewport_texture_at(uv: impl Into<NodeRef>) -> NodeRef {
    viewport_node(viewport_framebuffer(false), uv.into(), None)
}

/// `viewportMipTexture()` — [`viewport_texture`] with a full mip chain, made
/// after the copy.
pub fn viewport_mip_texture() -> NodeRef {
    viewport_mip_texture_at(screen_uv())
}

/// `viewportMipTexture( uv )`.
pub fn viewport_mip_texture_at(uv: impl Into<NodeRef>) -> NodeRef {
    viewport_node(viewport_framebuffer(true), uv.into(), None)
}

/// `viewportMipTexture( uv, level )` — the pass so far, blurred by `level`.
pub fn viewport_mip_texture_level(uv: impl Into<NodeRef>, level: impl Into<NodeRef>) -> NodeRef {
    viewport_node(viewport_framebuffer(true), uv.into(), Some(level.into()))
}

/// The framebuffer behind every [`viewport_opaque_mip_texture`] and every
/// front-side transmissive material: `_singletonOpaqueViewportTextureNode`.
pub(crate) fn opaque_framebuffer() -> Texture {
    thread_local! { static CELL: Lazy<Texture> = const { Lazy::new() }; }
    CELL.with(|c| c.get(|| viewport_framebuffer(true)))
}

/// `PhysicalLightingModel`'s `viewportBackSideTexture`: a `viewportMipTexture()`
/// of its own, copied before the first back side and not again for the front.
pub(crate) fn back_side_framebuffer() -> Texture {
    thread_local! { static CELL: Lazy<Texture> = const { Lazy::new() }; }
    CELL.with(|c| c.get(|| viewport_framebuffer(true)))
}

/// `viewportOpaqueMipTexture()` — one mipped copy of the pass that every
/// caller samples, made before the first object that reads it.
pub fn viewport_opaque_mip_texture() -> NodeRef {
    viewport_opaque_mip_texture_at(screen_uv())
}

/// `viewportOpaqueMipTexture( uv )`.
pub fn viewport_opaque_mip_texture_at(uv: impl Into<NodeRef>) -> NodeRef {
    viewport_node(opaque_framebuffer(), uv.into(), None)
}

/// `viewportOpaqueMipTexture( uv ).level( level )`. Three also declares a
/// `level` argument, but the `sample( uv, level )` behind it drops it.
pub fn viewport_opaque_mip_texture_level(
    uv: impl Into<NodeRef>,
    level: impl Into<NodeRef>,
) -> NodeRef {
    viewport_node(opaque_framebuffer(), uv.into(), Some(level.into()))
}

/// `viewportDepthTexture()` — the depth buffer so far, at `screenUV`: the raw
/// `[0,1]` depth-buffer value.
pub fn viewport_depth_texture() -> NodeRef {
    viewport_depth_texture_at(screen_uv())
}

/// `viewportDepthTexture( uv )`.
pub fn viewport_depth_texture_at(uv: impl Into<NodeRef>) -> NodeRef {
    custom(ViewportTextureNode {
        name: "ViewportDepthTextureNode",
        framebuffer: Framebuffer::Depth(SHARED_DEPTHBUFFER.with(|shared| {
            shared
                .borrow_mut()
                .get_or_insert_with(DepthTexture::new_framebuffer)
                .clone()
        })),
        uv: uv.into(),
        level: None,
    })
}

/// `viewportLinearDepth` — `linearDepth( viewportDepthTexture() )`: the depth
/// buffer behind the fragment, linear in `[0,1]` between the clip planes.
pub fn viewport_linear_depth() -> NodeRef {
    linear_depth_of(viewport_depth_texture())
}

/// `viewportSafeUV( uv )` — `uv`, unless what the depth buffer holds there is
/// in front of this fragment, in which case `screenUV`: a refraction offset
/// never pulls in an object that stands between the camera and the surface.
pub fn viewport_safe_uv(uv: impl Into<NodeRef>) -> NodeRef {
    let uv = uv.into();
    let depth = linear_depth();
    let depth_diff = linear_depth_of(viewport_depth_texture_at(uv.clone())).sub(depth);
    depth_diff.less_than(0.0).select(screen_uv(), uv)
}
