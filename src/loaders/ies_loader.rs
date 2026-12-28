//! Port of `three.js/examples/jsm/loaders/IESLoader.js`: an IES photometric
//! profile (LM-63) resampled into the texture an `IESSpotLight` reads.
//!
//! As upstream, a `TILT=<file>` line is accepted and its file is not read.

use std::path::Path;

use super::loader::{decode_text, impl_loader, LoaderBase, ParseFailure};
use super::lut_text::to_uint8;
use crate::error::Error;
use crate::extras::to_half_float;
use crate::textures::{MinFilter, Texture, TextureFilter, TextureType, Wrapping};

/// The texels along the vertical angle: 0 to 180 degrees inclusive.
const VERTICAL_SAMPLES: usize = 180;
const VERTICAL_RANGE: f64 = 180.0;
/// The rows of a profile that varies with the horizontal angle, one a degree.
const HORIZONTAL_SAMPLES: usize = 360;

/// `new IESLoader()`.
#[derive(Clone, Debug)]
pub struct IesLoader {
    base: LoaderBase,
    texture_type: TextureType,
}

impl_loader!(IesLoader);

impl Default for IesLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// `new IESLamp( text )`, less the fields only the parser itself reads.
struct IesLamp {
    vertical_angles: Vec<f64>,
    horizontal_angles: Vec<f64>,
    /// One row of vertical samples per horizontal angle.
    candela_values: Vec<Vec<f64>>,
}

fn error(reason: impl Into<String>) -> Error {
    Error::TextureLoader {
        loader: "IESLoader",
        reason: reason.into(),
    }
}

/// JavaScript's `\s`, which is `char::is_whitespace` plus the byte order mark
/// and less U+0085.
fn is_js_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// `Number( token )` for a token of `textToArray()`.
fn number(token: &str) -> f64 {
    let token = token.trim_matches(is_js_space);
    match token {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        // Rust also reads `inf` and `nan`, which JavaScript does not.
        _ if token.contains(['n', 'N', 'i', 'I']) => f64::NAN,
        _ => token.parse().unwrap_or(f64::NAN),
    }
}

/// `textToArray( text )`, through `Number()`. A single tab is not a separator:
/// only a run of two or more whitespace characters becomes a space.
fn numbers(line: &str) -> Vec<f64> {
    let line = line.trim_matches(is_js_space).replace(',', " ");
    let mut spaced = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if is_js_space(c) && chars.next_if(|&next| is_js_space(next)).is_some() {
            while chars.next_if(|&next| is_js_space(next)).is_some() {}
            spaced.push(' ');
        } else {
            spaced.push(c);
        }
    }
    spaced.split(' ').map(number).collect()
}

/// `readArray( count, array )`: whole lines, until there are exactly `count`
/// numbers. Upstream runs off the end of the text when a line overshoots.
fn read_array<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    count: f64,
) -> Result<Vec<f64>, Error> {
    let mut array = Vec::new();
    for line in lines {
        array.extend(numbers(line));
        if array.len() as f64 == count {
            return Ok(array);
        }
    }
    Err(error(format!("expected {count} numbers")))
}

impl IesLamp {
    fn parse(text: &str) -> Result<Self, Error> {
        let mut lines = text.split('\n');
        let tilt = lines
            .find(|line| line.contains("TILT"))
            .ok_or_else(|| error("no TILT line"))?;
        if !tilt.contains("NONE") && tilt.contains("INCLUDE") {
            // The lamp-to-luminaire geometry, then as many angles as factors.
            lines.next();
            let count = lines.next().map_or(f64::NAN, |line| numbers(line)[0]);
            read_array(&mut lines, count)?;
            read_array(&mut lines, count)?;
        }

        let lamp = read_array(&mut lines, 10.0)?;
        let (multiplier, vertical, horizontal) = (lamp[2], lamp[3], lamp[4]);
        let factors = read_array(&mut lines, 3.0)?;
        let scale = [multiplier, factors[0], factors[1]];

        let vertical_angles = read_array(&mut lines, vertical)?;
        let mut horizontal_angles = read_array(&mut lines, horizontal)?;
        let mut candela_values = horizontal_angles
            .iter()
            .map(|_| read_array(&mut lines, vertical))
            .collect::<Result<Vec<_>, _>>()?;

        let factor = scale[0] * scale[1] * scale[2];
        let mut maximum = -1.0;
        for value in candela_values.iter_mut().flatten() {
            *value *= factor;
            if maximum < *value {
                maximum = *value;
            }
        }

        // Upstream makes a texture of NaN from these.
        let angles = vertical_angles.iter().chain(&horizontal_angles);
        if !angles
            .chain(candela_values.iter().flatten())
            .all(|n| n.is_finite())
        {
            return Err(error("a measurement is not a number"));
        }

        // Start at 0, so the range can be mirrored across the full cycle.
        let base_angle = horizontal_angles[0];
        for angle in &mut horizontal_angles {
            *angle -= base_angle;
        }
        // An asymmetric profile wraps around to its first angle, which some
        // files leave out.
        let end_angle = horizontal_angles[horizontal_angles.len() - 1];
        if end_angle > 180.0 && end_angle < 360.0 {
            horizontal_angles.push(360.0);
            candela_values.push(candela_values[0].clone());
        }

        if maximum > 0.0 {
            for value in candela_values.iter_mut().flatten() {
                *value /= maximum;
            }
        }

        Ok(Self {
            vertical_angles,
            horizontal_angles,
            candela_values,
        })
    }

    /// The interval of `angles` that `angle` falls in, the last one if none.
    fn interval(angles: &[f64], angle: f64) -> Option<(usize, f64, f64)> {
        let last = angles.len().checked_sub(2)?;
        let index = (0..last).find(|&i| angle < angles[i + 1]).unwrap_or(last);
        Some((index, angles[index], angles[index + 1]))
    }

    /// `interpolateCandelaValues( phi, theta )`.
    fn interpolate(&self, phi: f64, theta: f64) -> f64 {
        let (theta_index, start_theta, end_theta) =
            Self::interval(&self.horizontal_angles, theta).unwrap_or((0, 0.0, 0.0));
        let (phi_index, start_phi, end_phi) =
            Self::interval(&self.vertical_angles, phi).unwrap_or((0, 0.0, 0.0));

        let delta_theta = end_theta - start_theta;
        let delta_phi = end_phi - start_phi;
        if delta_phi == 0.0 {
            return 0.0;
        }
        let (t1, next_theta_index) = if delta_theta == 0.0 {
            (0.0, theta_index)
        } else {
            ((theta - start_theta) / delta_theta, theta_index + 1)
        };
        let t2 = (phi - start_phi) / delta_phi;

        let lerp = |x: f64, y: f64, t: f64| (1.0 - t) * x + t * y;
        let row = &self.candela_values[theta_index];
        let next_row = &self.candela_values[next_theta_index];
        let v1 = lerp(row[phi_index], next_row[phi_index], t1);
        let v2 = lerp(row[phi_index + 1], next_row[phi_index + 1], t1);
        lerp(v1, v2, t2)
    }

    /// `_getIESValues( iesLamp )`: rows of vertical samples, one row per
    /// horizontal degree, or a single row for a symmetric profile.
    fn resample(&self) -> Vec<f64> {
        let rows = if self.horizontal_angles.len() == 1 {
            1
        } else {
            HORIZONTAL_SAMPLES
        };
        let end_theta = self.horizontal_angles[self.horizontal_angles.len() - 1];
        let mut data = Vec::with_capacity(rows * VERTICAL_SAMPLES);
        for theta in 0..rows {
            let mut theta = theta as f64;
            // Mirror the measured range around the cycle.
            if end_theta != 0.0 && theta > end_theta {
                theta %= end_theta * 2.0;
                if theta > end_theta {
                    theta = end_theta * 2.0 - theta;
                }
            }
            for phi in 0..VERTICAL_SAMPLES {
                let phi = phi as f64 * VERTICAL_RANGE / (VERTICAL_SAMPLES - 1) as f64;
                data.push(self.interpolate(phi, theta));
            }
        }
        data
    }
}

impl IesLoader {
    /// `new IESLoader()` — `type = HalfFloatType`.
    pub fn new() -> Self {
        Self {
            base: LoaderBase::default(),
            texture_type: TextureType::HalfFloat,
        }
    }

    /// `loader.type = value`: `UnsignedByteType`, `HalfFloatType` or
    /// `FloatType`. Upstream discovers any other in `parse()`.
    pub fn set_type(&mut self, texture_type: TextureType) -> Result<&mut Self, Error> {
        if !matches!(
            texture_type,
            TextureType::UnsignedByte | TextureType::HalfFloat | TextureType::Float
        ) {
            return Err(Error::UnsupportedTextureType {
                what: "IES",
                texture_type,
            });
        }
        self.texture_type = texture_type;
        Ok(self)
    }

    /// `loader.load( url )`.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Texture, Error> {
        self.base
            .load_file(path.as_ref(), ParseFailure::ResolvedUrl, |_, bytes| {
                self.parse(&decode_text(bytes))
            })
    }

    /// `loader.parse( text )`: a red `DataTexture`, 180 texels wide along the
    /// vertical angle, with the horizontal angle wrapping along its height.
    pub fn parse(&self, text: &str) -> Result<Texture, Error> {
        let values = IesLamp::parse(text)?.resample();
        let width = VERTICAL_SAMPLES as u32;
        let height = (values.len() / VERTICAL_SAMPLES) as u32;
        let texture = match self.texture_type {
            TextureType::UnsignedByte => {
                let bytes: Vec<u8> = values
                    .iter()
                    .map(|v| to_uint8((v * 255.0).min(255.0)))
                    .collect();
                Texture::data_r8(width, height, &bytes)
            }
            TextureType::Float => {
                let floats: Vec<f32> = values.iter().map(|&v| v as f32).collect();
                Texture::data_r32float(width, height, &floats)
            }
            _ => {
                let halves: Vec<u16> = values.iter().map(|&v| to_half_float(v)).collect();
                Texture::data_r16float(width, height, &halves)
            }
        };
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        texture.set_wrapping(Wrapping::ClampToEdge, Wrapping::Repeat);
        Ok(texture)
    }
}
