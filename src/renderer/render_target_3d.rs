//! Port of `three.js/src/core/RenderTarget3D.js`.

use std::ops::Deref;

use crate::error::Error;
use crate::textures::{Data3DTexture, MinFilter, TextureFilter};

use super::render_target::{RenderTarget, RenderTargetOptions};

/// `RenderTarget3D extends RenderTarget`: a target whose attachments are 3-D
/// textures, drawn into one depth slice at a time with
/// [`Renderer::set_render_target_face`](super::Renderer::set_render_target_face).
///
/// Derefs to the [`RenderTarget`] the renderer takes:
/// `renderer.set_render_target_face(Some(RenderTarget::clone(&target)), slice, 0)`.
/// Sample [`Self::texture`]; the 2-D [`RenderTarget::texture`] of the same
/// target has no GPU texture. The depth buffer is one 2-D texture shared by
/// every slice. WebGPU cannot resolve into a 3-D texture, so `samples` must
/// stay 0.
///
/// Cloning is a handle copy, matching JS object identity.
#[derive(Clone, Debug)]
pub struct RenderTarget3D(RenderTarget);

impl RenderTarget3D {
    /// `new RenderTarget3D( width, height, depth )`: `LinearFilter`
    /// minification and `Data3DTexture`'s `NearestFilter` magnification.
    pub fn new(width: u32, height: u32, depth: u32) -> Self {
        let options = RenderTargetOptions {
            mag_filter: TextureFilter::Nearest,
            ..RenderTargetOptions::default()
        };
        Self::new_with_options(width, height, depth, options)
            .expect("three-rs: the default render target options are a colour type")
    }

    /// `new RenderTarget3D( width, height, depth, options )`. Both filters of
    /// `options` are applied, as options three was given explicitly; the wrap
    /// modes are set on [`Self::texture`].
    pub fn new_with_options(
        width: u32,
        height: u32,
        depth: u32,
        options: RenderTargetOptions,
    ) -> Result<Self, Error> {
        let target = RenderTarget::new_with_options(width, height, options)?;
        let volume = Data3DTexture::render_target(width, height, depth, target.texture().format());
        volume.set_min_filter(match options.min_filter {
            TextureFilter::Nearest => MinFilter::Nearest,
            TextureFilter::Linear => MinFilter::Linear,
        });
        volume.set_mag_filter(options.mag_filter);
        target.inner().borrow_mut().volumes = vec![volume];
        Ok(Self(target))
    }

    /// `renderTarget.depth`.
    pub fn depth(&self) -> u32 {
        self.texture().size().2
    }

    /// `renderTarget.texture`.
    pub fn texture(&self) -> Data3DTexture {
        self.0.inner().borrow().volumes[0].clone()
    }

    /// `renderTarget.textures`: one volume per
    /// [`set_count`](RenderTarget::set_count) attachment.
    pub fn textures(&self) -> Vec<Data3DTexture> {
        self.0.inner().borrow().volumes.clone()
    }

    /// `renderTarget.setSize( width, height, depth )`. The two-argument
    /// [`RenderTarget::set_size`] makes the depth 1, three's default.
    pub fn set_size(&self, width: u32, height: u32, depth: u32) {
        self.0.resize(width, height, depth, false);
    }

    /// `renderTarget.clone()`: the same descriptor with textures of its own.
    pub fn clone_target(&self) -> Self {
        Self(self.0.clone_target())
    }
}

impl Deref for RenderTarget3D {
    type Target = RenderTarget;

    fn deref(&self) -> &RenderTarget {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::{TextureType, Wrapping};

    /// `test/unit/src/core/RenderTarget3D.tests.js`.
    #[test]
    fn instancing_with_texture_options() {
        let options = RenderTargetOptions {
            mag_filter: TextureFilter::Nearest,
            ..Default::default()
        };
        let target = RenderTarget3D::new_with_options(1, 1, 1, options).unwrap();
        let clamp = Wrapping::ClampToEdge;
        target
            .texture()
            .set_wrapping(clamp, clamp, Wrapping::Repeat);
        assert_eq!((target.size(), target.depth()), ((1, 1), 1));
        assert_eq!(target.texture().borrow().mag_filter, TextureFilter::Nearest);
        assert_eq!(target.texture().borrow().wrap_r, Wrapping::Repeat);
    }

    #[test]
    fn default_filters_are_the_vendors() {
        let texture = RenderTarget3D::new(2, 2, 2).texture();
        assert_eq!(texture.borrow().min_filter, MinFilter::Linear);
        assert_eq!(texture.borrow().mag_filter, TextureFilter::Nearest);
        assert!(texture.borrow().data.is_none());
    }

    #[test]
    fn set_size_sets_the_depth_and_defaults_it_to_one() {
        let target = RenderTarget3D::new(4, 4, 8);
        target.set_size(4, 4, 6);
        assert_eq!(target.texture().size(), (4, 4, 6));
        target.set_size(8, 2, 6);
        assert_eq!(target.texture().size(), (8, 2, 6));
        assert_eq!(target.viewport().z, 8.0);
        RenderTarget::set_size(&target, 8, 2);
        assert_eq!(target.depth(), 1);
    }

    #[test]
    fn count_and_format_reach_every_volume() {
        let options = RenderTargetOptions {
            texture_type: TextureType::HalfFloat,
            ..Default::default()
        };
        let target = RenderTarget3D::new_with_options(4, 4, 2, options).unwrap();
        target.set_red_format();
        target.set_count(3);
        let textures = target.textures();
        assert_eq!(textures.len(), 3);
        for texture in &textures {
            assert_eq!(texture.format(), wgpu::TextureFormat::R16Float);
            assert_eq!(texture.size(), (4, 4, 2));
        }
        assert_ne!(textures[0].id(), textures[1].id());
        assert_eq!(target.output_types(), vec![crate::nodes::Type::F32; 3]);
    }

    #[test]
    fn clone_has_its_own_textures() {
        let target = RenderTarget3D::new(4, 4, 2);
        target.set_count(3);
        let clone = target.clone_target();
        assert_eq!(clone.textures().len(), 3);
        assert_eq!(clone.attachment_names(), target.attachment_names());
        clone.set_texture_name(2, "third");
        assert_eq!(clone.texture().size(), (4, 4, 2));
        assert_eq!(clone.texture().borrow().mag_filter, TextureFilter::Nearest);
        assert_ne!(clone.texture().id(), target.texture().id());
    }
}
