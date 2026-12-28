//! Port of `three.js/src/textures/FramebufferTexture.js`.

use super::{MinFilter, Texture, TextureFilter};

impl Texture {
    /// `new FramebufferTexture( width, height )`: a texture the renderer copies
    /// its framebuffer into. No image, no mipmaps and `NearestFilter` both
    /// ways.
    ///
    /// The copy allocates the GPU texture in the framebuffer's own format, so
    /// it has to come before the first draw that samples this texture.
    pub fn framebuffer(width: u32, height: u32) -> Self {
        let texture = Self::render_target(width, height, wgpu::TextureFormat::Rgba8Unorm);
        texture.set_min_filter(MinFilter::Nearest);
        texture.set_mag_filter(TextureFilter::Nearest);
        texture
    }
}
