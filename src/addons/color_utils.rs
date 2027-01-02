//! Port of `three.js/examples/jsm/utils/ColorUtils.js`.

use crate::math::math_utils::clamp;
use crate::math::{Color, ColorSpace};

/// `setKelvin( color, kelvin )` — sets `color` to that of a black body at
/// `kelvin`, clamped to `1000..=40000`.
///
/// Tanner Helland's fit (2012), whose inputs are the temperature over 100 and
/// whose outputs are sRGB bytes.
pub fn set_kelvin(color: &mut Color, kelvin: f64) -> &mut Color {
    let temp = clamp(kelvin, 1000.0, 40000.0) / 100.0;

    let r = if temp <= 66.0 {
        255.0
    } else {
        329.698727446 * (temp - 60.0).powf(-0.1332047592)
    };

    let g = if temp <= 66.0 {
        99.4708025861 * temp.ln() - 161.1195681661
    } else {
        288.1221695283 * (temp - 60.0).powf(-0.0755148492)
    };

    let b = if temp >= 66.0 {
        255.0
    } else if temp <= 19.0 {
        0.0
    } else {
        138.5177312231 * (temp - 10.0).ln() - 305.0447927307
    };

    color.set_rgb(
        clamp(r, 0.0, 255.0) / 255.0,
        clamp(g, 0.0, 255.0) / 255.0,
        clamp(b, 0.0, 255.0) / 255.0,
        ColorSpace::Srgb,
    )
}
