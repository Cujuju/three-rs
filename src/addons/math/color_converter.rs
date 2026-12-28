//! Port of `three.js/examples/jsm/math/ColorConverter.js`.

use crate::math::math_utils::{clamp, euclidean_modulo};
use crate::math::{Color, ColorSpace};

/// The target of [`ColorConverter::get_hsv`]: hue, saturation and value, each
/// in `0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    /// Hue.
    pub h: f64,
    /// Saturation. NaN for black, as in three.js.
    pub s: f64,
    /// Value.
    pub v: f64,
}

/// `ColorConverter` — conversions between [`Color`] and HSV, in the working
/// color space.
///
/// The formulas are <https://gist.github.com/xpansive/1337890>'s, which divide
/// zero by zero for black: [`set_hsv`](Self::set_hsv) with `v = 0` and
/// [`get_hsv`](Self::get_hsv) of black give NaN, as they do in three.js.
pub struct ColorConverter;

impl ColorConverter {
    /// `ColorConverter.setHSV( color, h, s, v )`.
    pub fn set_hsv(color: &mut Color, h: f64, s: f64, v: f64) -> &mut Color {
        let h = euclidean_modulo(h, 1.0);
        let s = clamp(s, 0.0, 1.0);
        let v = clamp(v, 0.0, 1.0);

        // twice the HSL lightness
        let l2 = (2.0 - s) * v;
        let saturation = (s * v) / if l2 < 1.0 { l2 } else { 2.0 - l2 };
        color.set_hsl(h, saturation, l2 * 0.5, ColorSpace::LinearSrgb)
    }

    /// `ColorConverter.getHSV( color, target )`.
    pub fn get_hsv(color: &Color) -> Hsv {
        let hsl = color.get_hsl(ColorSpace::LinearSrgb);
        let s = hsl.s * if hsl.l < 0.5 { hsl.l } else { 1.0 - hsl.l };
        Hsv {
            h: hsl.h,
            s: 2.0 * s / (hsl.l + s),
            v: hsl.l + s,
        }
    }
}
