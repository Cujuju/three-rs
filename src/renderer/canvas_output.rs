//! What the canvas holds and how a surface has to show it: `outputType` and
//! `outputColorSpace`.
//!
//! **Divergence**: three's WebGPU backend never sets the canvas `colorSpace`,
//! so Display P3 output reaches the screen as if it were sRGB. Only its
//! `WebGLRenderer` sets `drawingBufferColorSpace`. The port follows the latter.

use super::Renderer;
use crate::error::Error;
use crate::math::{ColorManagement, ColorSpace, ToneMappingMode};
use crate::textures::TextureType;

/// The canvas format for the default `outputType`. Chrome's preferred format on
/// most platforms is `bgra8unorm`; `rgba8unorm` is the same 8-bit-per-channel
/// target with the channels already in readback order.
const DEFAULT_CANVAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The canvas format for `outputType: HalfFloatType`.
const HDR_CANVAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// `WebGPUUtils.getPreferredCanvasFormat()`.
///
/// # Panics
///
/// On a type other than `UnsignedByte` and `HalfFloat`, for which three throws.
pub(super) fn canvas_format(output_type: Option<TextureType>) -> wgpu::TextureFormat {
    match output_type {
        None | Some(TextureType::UnsignedByte) => DEFAULT_CANVAS_FORMAT,
        Some(TextureType::HalfFloat) => HDR_CANVAS_FORMAT,
        Some(other) => panic!("three-rs: Renderer: unsupported output buffer type {other:?}"),
    }
}

/// The surface colour space that shows `color_space` from a canvas of
/// `format`, or why no surface can.
fn surface_color_space(
    color_space: ColorSpace,
    format: wgpu::TextureFormat,
) -> Result<wgpu::SurfaceColorSpace, &'static str> {
    use wgpu::SurfaceColorSpace as Surface;
    let hdr = format == HDR_CANVAS_FORMAT;
    let mode = ColorManagement::default().get_tone_mapping_mode(color_space);
    if mode == ToneMappingMode::Extended && !hdr {
        return Err("it needs RendererParameters::output_type to be HalfFloat");
    }
    match ColorManagement::drawing_buffer_color_space(color_space) {
        Some(ColorSpace::DisplayP3) if hdr => Ok(Surface::ExtendedDisplayP3),
        Some(ColorSpace::DisplayP3) => Ok(Surface::DisplayP3),
        Some(_) if hdr => Ok(Surface::ExtendedSrgb),
        Some(_) => Ok(Surface::Srgb),
        None => Err("no canvas has this colour space"),
    }
}

/// The first format `capabilities` can show `color_space` in without encoding
/// it again or losing range.
fn surface_format(
    capabilities: &[wgpu::SurfaceFormatCapabilities],
    canvas_format: wgpu::TextureFormat,
    color_space: wgpu::SurfaceColorSpace,
) -> Option<wgpu::TextureFormat> {
    let wanted = color_space.to_color_spaces()?;
    capabilities
        .iter()
        .filter(|entry| entry.color_spaces.contains(wanted))
        .map(|entry| entry.format)
        .find(|format| can_show(canvas_format, *format))
}

/// Whether a surface of `format` keeps every value a canvas of `canvas_format`
/// holds.
pub(super) fn can_show(canvas_format: wgpu::TextureFormat, format: wgpu::TextureFormat) -> bool {
    use wgpu::TextureFormat as F;
    match canvas_format {
        HDR_CANVAS_FORMAT => format == F::Rgba16Float,
        _ => matches!(format, F::Bgra8Unorm | F::Rgba8Unorm),
    }
}

impl Renderer {
    /// `renderer.outputColorSpace`.
    pub fn output_color_space(&self) -> ColorSpace {
        self.output_color_space
    }

    /// `renderer.outputColorSpace = …`. Setting it to the working space,
    /// `LinearSRGBColorSpace`, is what `webgpu_tsl_interoperability` does:
    /// `needsFrameBufferTarget` then answers false and the scene is drawn into
    /// the canvas with no colour-transform pass behind it.
    ///
    /// A window or page must show the canvas on a surface configured with
    /// [`surface_output`](Self::surface_output).
    ///
    /// A space the canvas cannot hold is refused with a warning, and the
    /// current one stays: linear Rec. 2020, and
    /// [`ExtendedSrgb`](ColorSpace::ExtendedSrgb) unless
    /// [`RendererParameters::output_type`](super::RendererParameters::output_type)
    /// is `HalfFloat`. Three accepts the latter and clips it.
    pub fn set_output_color_space(&mut self, color_space: ColorSpace) {
        match surface_color_space(color_space, self.canvas_format) {
            Ok(_) => self.output_color_space = color_space,
            Err(reason) => eprintln!(
                "three-rs: Renderer: output colour space {color_space:?} is not supported: {reason}"
            ),
        }
    }

    /// The format and colour space to configure a surface with, so that
    /// [`present`](Self::present) shows the canvas as it is. three configures
    /// its canvas itself.
    ///
    /// # Errors
    ///
    /// [`Error::SurfaceOutput`] when the surface cannot show the output colour
    /// space. Which ones it can is up to the platform: browsers have Display
    /// P3, and extended range where they have `rgba16float` canvases; a native
    /// surface depends on the driver and the display.
    pub fn surface_output(
        &self,
        capabilities: &wgpu::SurfaceCapabilities,
    ) -> Result<(wgpu::TextureFormat, wgpu::SurfaceColorSpace), Error> {
        let error = |reason: String| Error::SurfaceOutput {
            color_space: self.output_color_space,
            reason,
        };
        let color_space = surface_color_space(self.output_color_space, self.canvas_format)
            .map_err(|reason| error(reason.to_string()))?;
        surface_format(
            &capabilities.format_capabilities,
            self.canvas_format,
            color_space,
        )
        .map(|format| (format, color_space))
        .ok_or_else(|| {
            error(format!(
                "the surface has no {color_space:?} format for a {:?} canvas",
                self.canvas_format
            ))
        })
    }

    /// Reads back the canvas of a renderer whose
    /// [`output_type`](super::RendererParameters::output_type) is `HalfFloat`,
    /// as `(width, height, rgba)`, top-down and not clamped.
    /// [`read_canvas_pixels`](Self::read_canvas_pixels) is the 8-bit one.
    ///
    /// Natively it is finished when first polled.
    pub async fn read_canvas_pixels_rgba16f_async(
        &mut self,
    ) -> Result<(u32, u32, Vec<f32>), Error> {
        let (texture, width, height) = self.canvas_color()?;
        if texture.format() != HDR_CANVAS_FORMAT {
            return Err(Error::Readback {
                reason: format!("{:?} is not rgba16float", texture.format()),
            });
        }
        let readback = self.submit_readback_at(&texture, 0, 0, width, height)?;
        let (width, height, bytes) = self.await_readback(readback).await?;
        Ok((width, height, super::decode_rgba16f(&bytes)))
    }

    /// [`read_canvas_pixels_rgba16f_async`](Self::read_canvas_pixels_rgba16f_async),
    /// blocking.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_canvas_pixels_rgba16f(&mut self) -> Result<(u32, u32, Vec<f32>), Error> {
        pollster::block_on(self.read_canvas_pixels_rgba16f_async())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::{SurfaceColorSpace as Space, SurfaceColorSpaces as Spaces, TextureFormat as F};

    #[test]
    fn each_output_space_has_one_surface_space() {
        use ColorSpace::*;
        let cases = [
            (NoColorSpace, Some(Space::Srgb), Some(Space::ExtendedSrgb)),
            (Srgb, Some(Space::Srgb), Some(Space::ExtendedSrgb)),
            (LinearSrgb, Some(Space::Srgb), Some(Space::ExtendedSrgb)),
            (ExtendedSrgb, None, Some(Space::ExtendedSrgb)),
            (
                DisplayP3,
                Some(Space::DisplayP3),
                Some(Space::ExtendedDisplayP3),
            ),
            (
                LinearDisplayP3,
                Some(Space::DisplayP3),
                Some(Space::ExtendedDisplayP3),
            ),
            (LinearRec2020, None, None),
        ];
        for (space, sdr, hdr) in cases {
            let of = |ty| surface_color_space(space, canvas_format(ty)).ok();
            assert_eq!(of(None), sdr, "{space:?}");
            assert_eq!(of(Some(TextureType::UnsignedByte)), sdr, "{space:?}");
            assert_eq!(of(Some(TextureType::HalfFloat)), hdr, "{space:?}");
        }
    }

    #[test]
    #[should_panic(expected = "unsupported output buffer type")]
    fn a_float_canvas_is_refused() {
        canvas_format(Some(TextureType::Float));
    }

    /// Not an `-srgb` format, which would encode twice, and never an 8-bit
    /// format for an HDR canvas.
    #[test]
    fn a_surface_without_the_space_has_no_format() {
        let entry = |format, color_spaces| wgpu::SurfaceFormatCapabilities {
            format,
            color_spaces,
        };
        let sdr_only = [
            entry(F::Bgra8UnormSrgb, Spaces::SRGB | Spaces::DISPLAY_P3),
            entry(F::Bgra8Unorm, Spaces::SRGB),
            entry(F::Rgba16Float, Spaces::EXTENDED_SRGB_LINEAR),
        ];
        let find = |entries: &[_], canvas, space| surface_format(entries, canvas, space);
        assert_eq!(
            find(&sdr_only, F::Rgba8Unorm, Space::Srgb),
            Some(F::Bgra8Unorm)
        );
        assert_eq!(find(&sdr_only, F::Rgba8Unorm, Space::DisplayP3), None);
        assert_eq!(find(&sdr_only, F::Rgba16Float, Space::ExtendedSrgb), None);

        let browser = [
            entry(F::Bgra8Unorm, Spaces::SRGB | Spaces::DISPLAY_P3),
            entry(F::Rgba16Float, Spaces::all()),
        ];
        assert_eq!(
            find(&browser, F::Rgba8Unorm, Space::DisplayP3),
            Some(F::Bgra8Unorm)
        );
        assert_eq!(
            find(&browser, F::Rgba16Float, Space::ExtendedDisplayP3),
            Some(F::Rgba16Float)
        );
    }
}
