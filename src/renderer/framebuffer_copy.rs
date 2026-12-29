//! `Renderer.copyFramebufferToTexture()` between renders. The copies a
//! viewport node asks for in the middle of a pass are in `screen_reads.rs`.

use super::screen_reads::{bind_color, bind_depth, DestinationShape};
use super::{RenderTarget, Renderer};
use crate::math::{Vector2, Vector4};
use crate::textures::{DepthTexture, GpuTexture, Texture};
use crate::Error;

/// The part of the framebuffer [`Renderer::copy_framebuffer_to_texture`]
/// copies, in physical pixels from the top left. Fractions are floored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FramebufferRectangle {
    /// A `Vector2`: the texture's own size, from this corner.
    Origin(Vector2),
    /// A `Vector4`: `x`, `y`, width and height.
    Region(Vector4),
}

/// A checked copy: the source corner and the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Region {
    /// `rectangle` against a `source` it has to be inside and a `destination`
    /// it has to fit, which WebGPU's validation asks of the copy.
    fn new(
        rectangle: Option<FramebufferRectangle>,
        source: (u32, u32),
        destination: (u32, u32),
    ) -> Result<Self, Error> {
        let (width, height) = (f64::from(destination.0), f64::from(destination.1));
        let rectangle = match rectangle {
            None => Vector4::new(0.0, 0.0, width, height),
            Some(FramebufferRectangle::Origin(origin)) => {
                Vector4::new(origin.x.floor(), origin.y.floor(), width, height)
            }
            Some(FramebufferRectangle::Region(r)) => {
                Vector4::new(r.x.floor(), r.y.floor(), r.z.floor(), r.w.floor())
            }
        };
        let Vector4 { x, y, z, w } = rectangle;
        let inside = x >= 0.0
            && y >= 0.0
            && z >= 1.0
            && w >= 1.0
            && x + z <= f64::from(source.0)
            && y + w <= f64::from(source.1);
        if !inside {
            return Err(copy_error(format!(
                "{z}x{w} at ({x}, {y}) is not inside the {}x{} framebuffer",
                source.0, source.1
            )));
        }
        if z > width || w > height {
            return Err(copy_error(format!(
                "{z}x{w} does not fit the {width}x{height} texture"
            )));
        }
        Ok(Self {
            x: x as u32,
            y: y as u32,
            width: z as u32,
            height: w as u32,
        })
    }
}

fn copy_error(reason: impl Into<String>) -> Error {
    Error::FramebufferCopy {
        reason: reason.into(),
    }
}

impl Renderer {
    /// `renderer.copyFramebufferToTexture( framebufferTexture, rectangle )`:
    /// copy what the last render left in the current render target — or, with
    /// none set, in the canvas — into the top left of `texture`.
    ///
    /// Without a rectangle the copy is the texture's size, from the top left.
    /// `texture` is a `FramebufferTexture`: it has a size and no image. Its
    /// format becomes the framebuffer's, and its mip chain is rebuilt if it
    /// has one (`generateMipmaps` with `mipmapsAutoUpdate`).
    ///
    /// As in three.js, a canvas render that goes through the output pass is
    /// copied from before that pass: linear working-space colour, in the
    /// output buffer's format.
    ///
    /// Fails if the rectangle leaves the framebuffer or does not fit the
    /// texture, or if there is nothing to copy from.
    pub fn copy_framebuffer_to_texture(
        &mut self,
        texture: &Texture,
        rectangle: Option<FramebufferRectangle>,
    ) -> Result<(), Error> {
        let source = match self.framebuffer() {
            Some(target) => target.inner().borrow().color_gpu(0),
            None => self.canvas_color()?.0,
        };
        let slice = if source.dimension() == wgpu::TextureDimension::D3 {
            self.active_cube_face()
        } else {
            0
        };
        if slice >= source.depth_or_array_layers() {
            return Err(copy_error("the active slice is outside the framebuffer"));
        }
        let size = texture.size();
        let region = Region::new(rectangle, (source.width(), source.height()), size)?;
        if texture.borrow().data.is_some() || texture.is_array() {
            return Err(copy_error(
                "the texture has an image of its own; it has to be a framebuffer texture",
            ));
        }

        let destination = self.framebuffer_copy_destination(
            texture.id(),
            texture.owner(),
            None,
            DestinationShape {
                width: size.0,
                height: size.1,
                format: source.format(),
                mip_level_count: texture.mip_level_count(),
                sample_count: 1,
            },
            "three-rs FramebufferTexture",
        );
        texture.borrow_mut_inner().own_gpu = false;
        bind_color(texture, GpuTexture::Owned(destination.as_ref().clone()));

        self.submit_framebuffer_copy(&source, &destination, region, slice);
        if texture.borrow().mipmaps_auto_update {
            self.generate_mipmaps(&destination);
        }
        Ok(())
    }

    /// `renderer.copyFramebufferToTexture( depthTexture )`: the depth the last
    /// render left in the current render target, or in the canvas.
    ///
    /// WebGPU copies a depth buffer whole or not at all, so `depth` takes the
    /// framebuffer's size and type. Fails if the framebuffer has no depth buffer
    /// or a multisampled one.
    pub fn copy_framebuffer_to_depth_texture(&mut self, depth: &DepthTexture) -> Result<(), Error> {
        let source = match self.framebuffer() {
            Some(target) => {
                let inner = target.inner().borrow();
                match &inner.depth_texture {
                    Some(depth_texture) => depth_texture.inner().borrow().gpu.get(),
                    None => inner.depth.clone(),
                }
            }
            None => {
                self.sync_canvas();
                self.canvas.as_ref().and_then(|canvas| canvas.depth.clone())
            }
        }
        .ok_or_else(|| copy_error("the framebuffer has no depth buffer"))?;
        if source.sample_count() > 1 {
            return Err(copy_error("a multisampled depth buffer cannot be copied"));
        }
        let size = (source.width(), source.height());
        let region = Region::new(None, size, size)?;

        let destination = self.framebuffer_copy_destination(
            depth.id(),
            depth.owner(),
            None,
            DestinationShape {
                width: size.0,
                height: size.1,
                format: source.format(),
                mip_level_count: 1,
                sample_count: 1,
            },
            "three-rs FramebufferTexture",
        );
        bind_depth(depth, GpuTexture::Owned(destination.as_ref().clone()));
        self.submit_framebuffer_copy(&source, &destination, region, 0);
        depth.inner().borrow_mut().initialized = true;
        Ok(())
    }

    /// `this._renderTarget || this._getFrameBufferTarget()`, with its
    /// attachments allocated; `None` is the canvas itself.
    fn framebuffer(&mut self) -> Option<RenderTarget> {
        let target = match &self.render_target {
            Some(target) => target.clone(),
            None if self.needs_frame_buffer_target() => self.frame_buffer_target(),
            None => return None,
        };
        self.prepare_render_target(&target);
        Some(target)
    }

    fn submit_framebuffer_copy(
        &self,
        source: &wgpu::Texture,
        destination: &wgpu::Texture,
        region: Region,
        slice: u32,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs copyFramebufferToTexture"),
            });
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: region.x,
                    y: region.y,
                    z: slice,
                },
                ..source.as_image_copy()
            },
            destination.as_image_copy(),
            wgpu::Extent3d {
                width: region.width,
                height: region.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(rectangle: Option<FramebufferRectangle>) -> Option<[u32; 4]> {
        Region::new(rectangle, (16, 8), (4, 4))
            .ok()
            .map(|r| [r.x, r.y, r.width, r.height])
    }

    #[test]
    fn rectangles_are_floored_and_checked() {
        let origin = |x, y| Some(FramebufferRectangle::Origin(Vector2::new(x, y)));
        let rect = |x, y, z, w| Some(FramebufferRectangle::Region(Vector4::new(x, y, z, w)));
        assert_eq!(region(None), Some([0, 0, 4, 4]));
        assert_eq!(region(origin(3.9, 1.2)), Some([3, 1, 4, 4]));
        assert_eq!(region(rect(3.9, 1.2, 2.9, 1.5)), Some([3, 1, 2, 1]));
        for outside in [
            origin(-0.5, 0.0),
            origin(13.0, 0.0),
            rect(0.0, 0.0, 5.0, 1.0),
            rect(0.0, 0.0, 0.5, 1.0),
            rect(f64::NAN, 0.0, 1.0, 1.0),
        ] {
            assert_eq!(region(outside), None, "{outside:?}");
        }
    }
}
