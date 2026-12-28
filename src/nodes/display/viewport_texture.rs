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
//! Three's textures, and how they bind:
//!
//! * [`viewport_shared_texture`] — one `FramebufferTexture` shared by every
//!   such node, `NearestFilter` both ways, so unfilterable: no sampler, and
//!   the tap is a `textureLoad`. Each node still copies on its own guard, so
//!   `webgpu_backdrop`'s eight spheres copy eight times, each seeing the
//!   spheres drawn before it.
//! * [`viewport_texture`] — a `FramebufferTexture` of the node's own with
//!   `minFilter = LinearMipmapLinearFilter`: a sampler and `textureSample`.
//!   One level, unless it is a [`viewport_mip_texture`], which gets a full
//!   chain after every copy.
//! * [`viewport_opaque_mip_texture`] — one `viewport_mip_texture` that every
//!   call samples, so they share one copy a render, made before the first
//!   object that reads any of them.
//! * [`viewport_depth_texture`] — a `DepthTexture` of the node's own, read
//!   with `textureLoad`. In a multisampled pass it is multisampled too, bound
//!   `texture_depth_multisampled_2d`, and the read takes sample 0.
//!
//! The renderer keeps one copy per render target of each texture, as three's
//! `getTextureForReference()` does (`src/renderer/screen_reads.rs`).

use std::rc::Rc;

use crate::nodes::node::{CustomNode, Lazy, SampleMode, TextureSource, Type};
use crate::nodes::tsl::{custom, linear_depth, linear_depth_of, screen_uv, texture_node};
use crate::nodes::{NodeBuilder, NodeRef, NodeUpdateType};
use crate::renderer::Renderer;
use crate::textures::{DepthTexture, MinFilter, Texture, TextureFilter};

/// `new FramebufferTexture()`: no image, no mipmaps, `NearestFilter` both
/// ways, and the renderer owns the GPU texture.
fn framebuffer_texture() -> Texture {
    let texture = Texture::render_target(1, 1, wgpu::TextureFormat::Rgba8Unorm);
    texture.set_min_filter(MinFilter::Nearest);
    texture.set_mag_filter(TextureFilter::Nearest);
    texture
}

/// What a viewport node reads, and its `updateBefore()` fills.
enum Framebuffer {
    /// The shared colour texture, or a node's own.
    Color {
        texture: Texture,
        generate_mipmaps: bool,
    },
    /// A node's own depth texture, for a single-sampled pass and for a
    /// multisampled one: the two bind as different WGSL types.
    Depth {
        single: DepthTexture,
        multisampled: DepthTexture,
    },
}

/// `ViewportTextureNode` and its two subclasses: a texture tap at `uv`, and
/// the `updateBefore()` that fills the texture.
struct ViewportTextureNode {
    name: &'static str,
    framebuffer: Rc<Framebuffer>,
    uv: NodeRef,
    level: Option<NodeRef>,
}

/// `new ViewportTextureNode( uvNode, levelNode )`.
fn viewport_node(framebuffer: Rc<Framebuffer>, uv: NodeRef, level: Option<NodeRef>) -> NodeRef {
    custom(ViewportTextureNode {
        name: VIEWPORT_TEXTURE_NODE,
        framebuffer,
        uv,
        level,
    })
}

const VIEWPORT_TEXTURE_NODE: &str = "ViewportTextureNode";
const VIEWPORT_SHARED_TEXTURE_NODE: &str = "ViewportSharedTextureNode";
const VIEWPORT_DEPTH_TEXTURE_NODE: &str = "ViewportDepthTextureNode";

impl CustomNode for ViewportTextureNode {
    fn type_name(&self) -> &'static str {
        self.name
    }

    fn node_type(&self) -> Type {
        match *self.framebuffer {
            Framebuffer::Color { .. } => Type::Vec4,
            Framebuffer::Depth { .. } => Type::F32,
        }
    }

    /// `TextureNode.setup()`: the uv the node was given is not the default
    /// `uv()`, so `updateMatrix` is off and no uv-matrix uniform appears.
    fn setup(&self, builder: &NodeBuilder) -> NodeRef {
        let (source, unfilterable) = match &*self.framebuffer {
            Framebuffer::Color { texture, .. } => (
                TextureSource::Texture2D(texture.clone()),
                texture.is_unfilterable(),
            ),
            Framebuffer::Depth {
                single,
                multisampled,
            } => {
                let depth = if builder.multisampled_target() {
                    multisampled
                } else {
                    single
                };
                (TextureSource::Depth(depth.clone()), true)
            }
        };
        let mode = match &self.level {
            Some(level) => SampleMode::Level(level.clone()),
            None if unfilterable => SampleMode::Load,
            None => SampleMode::Sample,
        };
        texture_node(source, self.uv.clone(), mode, self.node_type())
    }

    /// `ViewportTextureNode.updateReference()` answers the texture, so nodes
    /// that sample one framebuffer copy it once a render.
    /// `ViewportSharedTextureNode`'s answers the node.
    fn update_reference(&self) -> Option<usize> {
        (self.name != VIEWPORT_SHARED_TEXTURE_NODE)
            .then_some(Rc::as_ptr(&self.framebuffer) as usize)
    }

    /// `this.updateBeforeType = NodeUpdateType.RENDER`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Render
    }

    /// `ViewportTextureNode.updateBefore()`: size the texture to the target
    /// and `renderer.copyFramebufferToTexture( framebufferTexture )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        match &*self.framebuffer {
            Framebuffer::Color {
                texture,
                generate_mipmaps,
            } => {
                let shared = self.name == VIEWPORT_SHARED_TEXTURE_NODE;
                if shared || !renderer.screen_read_requested(texture.id()) {
                    renderer.copy_framebuffer_to_texture(texture, *generate_mipmaps);
                }
            }
            Framebuffer::Depth {
                single,
                multisampled,
            } => {
                if ![single, multisampled]
                    .iter()
                    .any(|depth| renderer.screen_read_requested(depth.id()))
                {
                    renderer.copy_framebuffer_to_depth_texture(single, multisampled);
                }
            }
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
    thread_local! { static CELL: Lazy<Rc<Framebuffer>> = const { Lazy::new() }; }
    let framebuffer = CELL.with(|c| {
        c.get(|| {
            Rc::new(Framebuffer::Color {
                texture: framebuffer_texture(),
                generate_mipmaps: false,
            })
        })
    });
    custom(ViewportTextureNode {
        name: VIEWPORT_SHARED_TEXTURE_NODE,
        framebuffer,
        uv: uv.into(),
        level: None,
    })
}

/// `new ViewportTextureNode()`'s framebuffer: `minFilter =
/// LinearMipmapLinearFilter`, and the mag filter stays `NearestFilter`, so the
/// texture is filterable and binds a sampler.
fn viewport_framebuffer(generate_mipmaps: bool) -> Rc<Framebuffer> {
    let texture = framebuffer_texture();
    texture.set_min_filter(MinFilter::LinearMipmapLinear);
    Rc::new(Framebuffer::Color {
        texture,
        generate_mipmaps,
    })
}

/// `viewportTexture()` — the pass so far, at `screenUV`, through a texture of
/// this node's own.
pub fn viewport_texture() -> NodeRef {
    viewport_texture_at(screen_uv())
}

/// `viewportTexture( uv )`.
pub fn viewport_texture_at(uv: impl Into<NodeRef>) -> NodeRef {
    viewport_node(viewport_framebuffer(false), uv.into(), None)
}

/// `viewportTexture( uv, level )`. The copy has one level, so this is only
/// useful to read it outside the fragment stage.
pub fn viewport_texture_level(uv: impl Into<NodeRef>, level: impl Into<NodeRef>) -> NodeRef {
    viewport_node(viewport_framebuffer(false), uv.into(), Some(level.into()))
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

/// The one framebuffer behind every [`viewport_opaque_mip_texture`]:
/// `_singletonOpaqueViewportTextureNode`.
fn opaque_framebuffer() -> Rc<Framebuffer> {
    thread_local! { static CELL: Lazy<Rc<Framebuffer>> = const { Lazy::new() }; }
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
/// `level` argument, but its `sample( uv, level )` drops it.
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
    let multisampled = DepthTexture::new();
    multisampled.set_multisample(true);
    custom(ViewportTextureNode {
        name: VIEWPORT_DEPTH_TEXTURE_NODE,
        framebuffer: Rc::new(Framebuffer::Depth {
            single: DepthTexture::new(),
            multisampled,
        }),
        uv: uv.into(),
        level: None,
    })
}

/// `viewportLinearDepth` — `linearDepth( viewportDepthTexture() )`: the depth
/// buffer behind the fragment, linear in `[0,1]` between the clip planes. One
/// node, so every reader shares its copy, made before the first of them.
pub fn viewport_linear_depth() -> NodeRef {
    thread_local! { static CELL: Lazy<NodeRef> = const { Lazy::new() }; }
    CELL.with(|c| c.get(|| linear_depth_of(viewport_depth_texture())))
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
