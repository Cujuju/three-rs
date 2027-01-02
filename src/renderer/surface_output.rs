//! Which surface shows the canvas as it is: the `GPUCanvasContext.configure()`
//! of `WebGPUBackend.js`, for a host that owns the surface.
//!
//! **Divergence**: three's WebGPU backend never sets the canvas `colorSpace`,
//! so Display P3 output reaches the screen as if it were sRGB. Only
//! `WebGLRenderer` sets it, from `outputColorSpaceConfig`. The port follows
//! the latter.

use super::Renderer;
use crate::error::Error;
use crate::math::ColorSpace;
use wgpu::{SurfaceColorSpace, TextureFormat};

/// The surface colour space for a canvas of `canvas_format` holding
/// `color_space`, or `None` for one with no `outputColorSpaceConfig`. A
/// half-float canvas is `toneMapping: { mode: 'extended' }`.
fn surface_color_space(
    color_space: ColorSpace,
    canvas_format: TextureFormat,
) -> Option<SurfaceColorSpace> {
    let extended = canvas_format == TextureFormat::Rgba16Float;
    match color_space {
        ColorSpace::NoColorSpace
        | ColorSpace::Srgb
        | ColorSpace::LinearSrgb
        | ColorSpace::ExtendedSrgb => Some(if extended {
            SurfaceColorSpace::ExtendedSrgb
        } else {
            SurfaceColorSpace::Srgb
        }),
        ColorSpace::DisplayP3 | ColorSpace::LinearDisplayP3 => Some(if extended {
            SurfaceColorSpace::ExtendedDisplayP3
        } else {
            SurfaceColorSpace::DisplayP3
        }),
        ColorSpace::LinearRec2020 => None,
    }
}

/// The first format that takes `color_space` and keeps what a canvas of
/// `canvas_format` holds. Never an `-srgb` one, which would encode it again.
fn surface_format(
    capabilities: &[wgpu::SurfaceFormatCapabilities],
    canvas_format: TextureFormat,
    color_space: SurfaceColorSpace,
) -> Option<TextureFormat> {
    let wanted = color_space.to_color_spaces()?;
    capabilities
        .iter()
        .filter(|entry| entry.color_spaces.contains(wanted))
        .map(|entry| entry.format)
        .find(|format| match canvas_format {
            TextureFormat::Rgba16Float => *format == TextureFormat::Rgba16Float,
            _ => matches!(
                format,
                TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm
            ),
        })
}

impl Renderer {
    /// The format and colour space to configure a surface with, so that
    /// [`present`](Self::present) shows the canvas as it is. They follow
    /// [`output_color_space`](Self::output_color_space) and
    /// [`RendererParameters::output_type`](super::RendererParameters::output_type).
    ///
    /// # Errors
    ///
    /// [`Error::SurfaceOutput`] when the surface cannot show that output. A
    /// browser canvas takes Display P3 and extended range; a native surface
    /// depends on the platform. No surface takes
    /// [`LinearRec2020`](ColorSpace::LinearRec2020).
    pub fn surface_output(
        &self,
        capabilities: &wgpu::SurfaceCapabilities,
    ) -> Result<(TextureFormat, SurfaceColorSpace), Error> {
        surface_color_space(self.output_color_space, self.canvas_format)
            .and_then(|color_space| {
                let format = surface_format(
                    &capabilities.format_capabilities,
                    self.canvas_format,
                    color_space,
                )?;
                Some((format, color_space))
            })
            .ok_or(Error::SurfaceOutput {
                color_space: self.output_color_space,
                canvas_format: self.canvas_format,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::SurfaceColorSpaces as Spaces;
    use TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba16Float, Rgba8Unorm};

    #[test]
    fn each_output_space_has_one_surface_space() {
        use SurfaceColorSpace as Surface;
        let cases = [
            (ColorSpace::Srgb, Surface::Srgb, Surface::ExtendedSrgb),
            (ColorSpace::LinearSrgb, Surface::Srgb, Surface::ExtendedSrgb),
            (
                ColorSpace::ExtendedSrgb,
                Surface::Srgb,
                Surface::ExtendedSrgb,
            ),
            (
                ColorSpace::DisplayP3,
                Surface::DisplayP3,
                Surface::ExtendedDisplayP3,
            ),
            (
                ColorSpace::LinearDisplayP3,
                Surface::DisplayP3,
                Surface::ExtendedDisplayP3,
            ),
        ];
        for (space, standard, extended) in cases {
            assert_eq!(surface_color_space(space, Rgba8Unorm), Some(standard));
            assert_eq!(surface_color_space(space, Rgba16Float), Some(extended));
        }
        assert_eq!(
            surface_color_space(ColorSpace::LinearRec2020, Rgba16Float),
            None
        );
    }

    #[test]
    fn a_surface_without_the_space_has_no_format() {
        let entry = |format, color_spaces| wgpu::SurfaceFormatCapabilities {
            format,
            color_spaces,
        };
        let native = [
            entry(Bgra8UnormSrgb, Spaces::SRGB | Spaces::DISPLAY_P3),
            entry(Bgra8Unorm, Spaces::SRGB),
            entry(Rgba16Float, Spaces::EXTENDED_SRGB_LINEAR),
        ];
        let browser = [
            entry(Bgra8Unorm, Spaces::SRGB | Spaces::DISPLAY_P3),
            entry(Rgba16Float, Spaces::all()),
        ];
        use SurfaceColorSpace as Surface;
        for (entries, canvas, space, expected) in [
            (&native[..], Rgba8Unorm, Surface::Srgb, Some(Bgra8Unorm)),
            (&native[..], Rgba8Unorm, Surface::DisplayP3, None),
            (&native[..], Rgba16Float, Surface::ExtendedSrgb, None),
            (
                &browser[..],
                Rgba8Unorm,
                Surface::DisplayP3,
                Some(Bgra8Unorm),
            ),
            (
                &browser[..],
                Rgba16Float,
                Surface::ExtendedDisplayP3,
                Some(Rgba16Float),
            ),
        ] {
            assert_eq!(surface_format(entries, canvas, space), expected);
        }
    }
}
