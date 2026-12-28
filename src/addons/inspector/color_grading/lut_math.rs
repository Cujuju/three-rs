//! Port of `three.js/examples/jsm/inspector/extensions/color-grading/LUTMath.js`:
//! the curve spline, HSV, the `.cube` text format and the presets.
//!
//! All of it is `f64`, as in JavaScript; a table is stored as `f32`, as in its
//! `Float32Array`. Upstream's `applyColorTransform()`, the pipeline in one
//! function from before the modules, is not ported: nothing there calls it with
//! the module's results any more. [`ColorGrading`](super::ColorGrading) is the
//! pipeline.

use std::fmt::Write;

/// `Math.max( 0, Math.min( 1, x ) )`.
pub(super) fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// One control point of a curve, both coordinates in 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    /// The channel's value going in.
    pub x: f64,
    /// And coming out.
    pub y: f64,
}

/// `evaluateSpline()`: the monotone cubic Hermite through `points`, which are
/// sorted by `x`. No points is the identity.
pub fn evaluate_spline(t: f64, points: &[CurvePoint]) -> f64 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return t;
    };
    if points.len() == 1 || t <= first.x {
        return first.y;
    }
    if t >= last.x {
        return last.y;
    }

    // Find segment
    let mut i = 0;
    while i < points.len() - 1 && points[i + 1].x < t {
        i += 1;
    }

    let p0 = points[i];
    let p1 = points[i + 1];
    let h = p1.x - p0.x;
    if h <= 0.00001 {
        return p0.y;
    }

    // Secants
    let d = (p1.y - p0.y) / h;

    // Tangents computation (Fritsch-Carlson monotone cubic Hermite)
    let mut m0 = d;
    let mut m1 = d;
    if i > 0 {
        let previous = points[i - 1];
        m0 = 0.5 * ((p0.y - previous.y) / (p0.x - previous.x) + d);
    }
    if i < points.len() - 2 {
        let next = points[i + 2];
        m1 = 0.5 * (d + (next.y - p1.y) / (next.x - p1.x));
    }

    // Hermite basis
    let local_t = (t - p0.x) / h;
    let t2 = local_t * local_t;
    let t3 = t2 * local_t;

    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + local_t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;

    clamp01(h00 * p0.y + h10 * h * m0 + h01 * p1.y + h11 * h * m1)
}

/// `rgbToHsv()`.
pub fn rgb_to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max == 0.0 { 0.0 } else { d / max };
    let mut h = 0.0;
    if max != min {
        h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h /= 6.0;
    }
    [h, s, max]
}

/// `hsvToRgb()`.
pub fn hsv_to_rgb([h, s, v]: [f64; 3]) -> [f64; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match (i % 6.0) as i32 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        5 => [v, p, q],
        // A negative hue: no `case` upstream, so black.
        _ => [0.0; 3],
    }
}

/// `sample3DLUT()`: the trilinear lookup of an imported table. A row the table
/// does not have reads as the identity.
///
/// Upstream's `c110` is read at `( x1, y0, z0 )`, not `( x1, y1, z0 )`, and so
/// it is here: a table exported by three with an imported one in it has that
/// in its numbers.
pub fn sample_3d_lut(rgb: [f64; 3], size: u32, data_lines: &[[f64; 3]]) -> [f64; 3] {
    let last = f64::from(size) - 1.0;
    let position = rgb.map(|c| clamp01(c) * last);
    let low = position.map(f64::floor);
    let high = low.map(|c| (c + 1.0).min(last));
    let [fx, fy, fz] = [0, 1, 2].map(|i| position[i] - low[i]);

    let value = |x: f64, y: f64, z: f64| {
        let side = f64::from(size);
        let index = z * side * side + y * side + x;
        data_lines
            .get(index as usize)
            .copied()
            .unwrap_or([x / last, y / last, z / last])
    };

    let [x0, y0, z0] = low;
    let [x1, y1, z1] = high;
    let c000 = value(x0, y0, z0);
    let c100 = value(x1, y0, z0);
    let c010 = value(x0, y1, z0);
    let c110 = value(x1, y0, z0);
    let c001 = value(x0, y0, z1);
    let c101 = value(x1, y0, z1);
    let c011 = value(x0, y1, z1);
    let c111 = value(x1, y1, z1);

    [0, 1, 2].map(|ch| {
        let c00 = c000[ch] * (1.0 - fx) + c100[ch] * fx;
        let c01 = c001[ch] * (1.0 - fx) + c101[ch] * fx;
        let c10 = c010[ch] * (1.0 - fx) + c110[ch] * fx;
        let c11 = c011[ch] * (1.0 - fx) + c111[ch] * fx;

        let c0 = c00 * (1.0 - fy) + c10 * fy;
        let c1 = c01 * (1.0 - fy) + c11 * fy;

        c0 * (1.0 - fz) + c1 * fz
    })
}

/// `Number.prototype.toFixed( 6 )` for a table value, in 0..1. Rust's `{:.6}`
/// rounds a tie to even where JavaScript takes the larger, and a tie is any
/// odd multiple of 1/128. An `f32` times 10⁶ is exact in `f64`.
fn write_fixed_6(output: &mut String, value: f32) {
    let millionths = (f64::from(value) * 1e6 + 0.5).floor() as u64;
    let _ = write!(
        output,
        "{}.{:06}",
        millionths / 1_000_000,
        millionths % 1_000_000
    );
}

/// `exportCubeFormat( buffer, size, title )`: the Adobe `.cube` text of an
/// RGBA table, red fastest. Upstream's default title is `LUT 3D Generator`.
///
/// The first line names three.js r188, the version whose text this is.
pub fn export_cube_format(buffer: &[f32], size: u32, title: &str) -> String {
    let mut output = format!(
        "#Created by: Three.js 188 - Color Grading\nTITLE \"{title}\"\nLUT_3D_SIZE {size}\n\n"
    );
    for texel in buffer.as_chunks::<4>().0 {
        write_fixed_6(&mut output, texel[0]);
        output.push(' ');
        write_fixed_6(&mut output, texel[1]);
        output.push(' ');
        write_fixed_6(&mut output, texel[2]);
        output.push('\n');
    }
    output
}

/// The object `createDefaultParams()` returns, less what only
/// `applyColorTransform()` reads (`gamma`, `channelMixer`).
#[derive(Debug, Clone, PartialEq)]
pub struct GradingParams {
    /// Stops, -3 to 3 in the panel.
    pub exposure: f64,
    /// Added to every channel.
    pub brightness: f64,
    /// 1 is neutral.
    pub contrast: f64,
    /// The value the contrast leaves alone.
    pub contrast_pivot: f64,
    /// 1 is neutral, 0 is grey.
    pub saturation: f64,
    /// -1 to 1: saturation, more of it for the duller colours.
    pub vibrance: f64,
    /// -100 to 100 in the panel.
    pub temperature: f64,
    /// -100 to 100 in the panel.
    pub tint: f64,
    /// Degrees.
    pub hue_shift: f64,
    /// The shadows wheel.
    pub lift: Wheel,
    /// The midtones wheel.
    pub gamma_bal: Wheel,
    /// The highlights wheel.
    pub gain: Wheel,
    /// The wheel added to every value alike.
    pub offset: Wheel,
    /// The four curves.
    pub curves: Curves,
}

impl Default for GradingParams {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            brightness: 0.0,
            contrast: 1.0,
            contrast_pivot: 0.5,
            saturation: 1.0,
            vibrance: 0.0,
            temperature: 0.0,
            tint: 0.0,
            hue_shift: 0.0,
            lift: Wheel::default(),
            gamma_bal: Wheel::default(),
            gain: Wheel::default(),
            offset: Wheel::default(),
            curves: Curves::default(),
        }
    }
}

/// A colour wheel's setting. `y`, the ring around it, is `None` where the
/// JavaScript object has no `y`, which leaves the module's own as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wheel {
    /// Red.
    pub r: f64,
    /// Green.
    pub g: f64,
    /// Blue.
    pub b: f64,
    /// All three.
    pub y: Option<f64>,
}

impl Default for Wheel {
    fn default() -> Self {
        Self {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            y: Some(0.0),
        }
    }
}

impl Wheel {
    /// `{ r, g, b }`.
    pub fn new(r: f64, g: f64, b: f64) -> Self {
        Self { r, g, b, y: None }
    }
}

/// `params.curves`: one for all three channels, then one for each.
#[derive(Debug, Clone, PartialEq)]
pub struct Curves {
    /// All three channels.
    pub rgb: Vec<CurvePoint>,
    /// Red, after `rgb`.
    pub red: Vec<CurvePoint>,
    /// Green, after `rgb`.
    pub green: Vec<CurvePoint>,
    /// Blue, after `rgb`.
    pub blue: Vec<CurvePoint>,
}

impl Default for Curves {
    fn default() -> Self {
        let line = || curve(&[(0.0, 0.0), (1.0, 1.0)]);
        Self {
            rgb: line(),
            red: line(),
            green: line(),
            blue: line(),
        }
    }
}

fn curve(points: &[(f64, f64)]) -> Vec<CurvePoint> {
    points.iter().map(|&(x, y)| CurvePoint { x, y }).collect()
}

/// The keys of `LUT_PRESETS`, in its order.
pub const LUT_PRESETS: [&str; 6] = [
    "Neutral (Default)",
    "Cinematic Teal & Orange",
    "Vintage Warm Film",
    "Cold Sci-Fi Blue",
    "Cyberpunk Neon",
    "High Contrast B&W",
];

/// `LUT_PRESETS[ name ]`.
pub fn lut_preset(name: &str) -> Option<GradingParams> {
    let params = match name {
        "Neutral (Default)" => GradingParams::default(),
        "Cinematic Teal & Orange" => GradingParams {
            contrast: 1.15,
            temperature: 15.0,
            lift: Wheel::new(-0.05, 0.02, 0.08),
            gain: Wheel::new(0.08, 0.03, -0.05),
            curves: Curves {
                rgb: curve(&[(0.0, 0.0), (0.25, 0.2), (0.75, 0.82), (1.0, 1.0)]),
                red: curve(&[(0.0, 0.0), (0.5, 0.48), (1.0, 1.0)]),
                blue: curve(&[(0.0, 0.0), (0.5, 0.54), (1.0, 1.0)]),
                ..Curves::default()
            },
            ..GradingParams::default()
        },
        "Vintage Warm Film" => GradingParams {
            exposure: 0.1,
            contrast: 0.92,
            saturation: 0.85,
            temperature: 25.0,
            tint: 5.0,
            lift: Wheel::new(0.04, 0.02, -0.02),
            gain: Wheel::new(0.06, 0.04, -0.04),
            curves: Curves {
                rgb: curve(&[(0.0, 0.05), (0.5, 0.5), (1.0, 0.95)]),
                blue: curve(&[(0.0, 0.06), (1.0, 0.9)]),
                ..Curves::default()
            },
            ..GradingParams::default()
        },
        "Cold Sci-Fi Blue" => GradingParams {
            contrast: 1.2,
            temperature: -35.0,
            tint: -10.0,
            lift: Wheel::new(-0.04, -0.01, 0.06),
            gain: Wheel::new(-0.06, 0.02, 0.1),
            curves: Curves {
                rgb: curve(&[(0.0, 0.0), (0.3, 0.22), (0.7, 0.78), (1.0, 1.0)]),
                ..Curves::default()
            },
            ..GradingParams::default()
        },
        "Cyberpunk Neon" => GradingParams {
            contrast: 1.25,
            saturation: 1.3,
            vibrance: 0.4,
            lift: Wheel::new(0.06, -0.04, 0.12),
            gain: Wheel::new(0.1, -0.02, 0.08),
            curves: Curves {
                rgb: curve(&[(0.0, 0.0), (0.2, 0.15), (0.8, 0.88), (1.0, 1.0)]),
                red: curve(&[(0.0, 0.0), (0.5, 0.55), (1.0, 1.0)]),
                blue: curve(&[(0.0, 0.05), (0.5, 0.6), (1.0, 1.0)]),
                ..Curves::default()
            },
            ..GradingParams::default()
        },
        "High Contrast B&W" => GradingParams {
            contrast: 1.35,
            saturation: 0.0,
            curves: Curves {
                rgb: curve(&[(0.0, 0.0), (0.25, 0.15), (0.75, 0.88), (1.0, 1.0)]),
                ..Curves::default()
            },
            ..GradingParams::default()
        },
        _ => return None,
    };
    Some(params)
}
