//! `uncompressDWA()` of `EXRLoader.js`: DCT coefficients for colours, run
//! length coded planes for the rest.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::reader::Reader;
use super::{block, error, huffman, ExrChannel, ExrPixelType, LOADER};
use crate::error::Error;
use crate::extras::from_half_float;
use crate::loaders::{decoded_limit, inflate::unzlib};

/// Texels along each side of a DCT block.
const SIDE: usize = 8;
const BLOCK: usize = SIDE * SIDE;
const HALF_BYTES: usize = size_of::<u16>();
/// Codes of the AC coefficients' compression.
const STATIC_HUFFMAN: usize = 0;
const DEFLATE: usize = 1;

/// Each DCT coefficient's place in the stored order.
#[rustfmt::skip]
const ZIG_ZAG: [usize; BLOCK] = [
     0,  1,  5,  6, 14, 15, 27, 28,
     2,  4,  7, 13, 16, 26, 29, 42,
     3,  8, 12, 17, 25, 30, 41, 43,
     9, 11, 18, 24, 31, 40, 44, 53,
    10, 19, 23, 32, 39, 45, 52, 54,
    20, 22, 33, 38, 46, 51, 55, 60,
    21, 34, 37, 47, 50, 56, 59, 61,
    35, 36, 48, 49, 57, 58, 62, 63,
];

/// How a channel is stored.
#[derive(Clone, Copy, PartialEq)]
enum Scheme {
    Unknown,
    LossyDct,
    RunLength,
}

/// Which channels a scheme applies to.
struct Rule {
    suffix: String,
    pixel_type: Option<ExrPixelType>,
    scheme: Scheme,
    /// The channel's place in an RGB triple stored as luma and chroma.
    colour: Option<usize>,
}

/// The channel ruleset.
fn rules(reader: &mut Reader) -> Result<Vec<Rule>, Error> {
    let size = usize::from(reader.u16()?);
    let size = size
        .checked_sub(size_of::<u16>())
        .ok_or_else(|| error("invalid DWA channel rules"))?;
    let mut reader = Reader::new(reader.take(size, 1)?);
    let mut rules = Vec::new();
    while !reader.rest().is_empty() {
        let suffix = reader.string()?;
        let value = reader.u8()?;
        let pixel_type = ExrPixelType::from_code(i32::from(reader.u8()?));
        rules.push(Rule {
            suffix,
            pixel_type,
            scheme: match (value >> 2) & 3 {
                1 => Scheme::LossyDct,
                2 => Scheme::RunLength,
                _ => Scheme::Unknown,
            },
            colour: usize::from(value >> 4).checked_sub(1).filter(|i| *i < 3),
        });
    }
    Ok(rules)
}

/// `floatToHalfBits()`: rounds to nearest even, where `toHalfFloat` truncates.
fn to_half_rounded(value: f64) -> u16 {
    let bits = (value as f32).to_bits();
    let sign = (bits >> 16) & 0x8000;
    let magnitude = bits & 0x7fff_ffff;
    let half = if magnitude >= 0x4780_0000 {
        if magnitude > 0x7f80_0000 {
            0x7e00
        } else {
            0x7c00
        }
    } else if magnitude < 0x3880_0000 {
        // Adding a half leaves the subnormal's bits at the bottom.
        ((value.abs() + 0.5) as f32).to_bits() - 0x3f00_0000
    } else {
        let rounded = magnitude + 0xfff + ((magnitude >> 13) & 1);
        (rounded - 0x3800_0000) >> 13
    };
    (sign | half) as u16
}

/// `dwaToLinearTable`: the linear half of each perceptually coded one.
fn to_linear() -> &'static [u16] {
    static TABLE: OnceLock<Vec<u16>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const EXPONENT: u16 = 0x7c00;
        const GAMMA: f64 = 2.2;
        // Upstream's digits of e.
        #[allow(clippy::approx_constant)]
        let base = 2.7182818f64.powf(GAMMA);
        (0..=u16::MAX)
            .map(|bits| {
                if bits & EXPONENT == EXPONENT {
                    return 0;
                }
                let value = f64::from(from_half_float(bits));
                let magnitude = value.abs();
                let linear = if magnitude <= 1.0 {
                    magnitude.powf(GAMMA)
                } else {
                    base.powf(magnitude - 1.0)
                };
                to_half_rounded(if value < 0.0 { -linear } else { linear })
            })
            .collect()
    })
}

/// One pass of `dctInverse()`, over 8 values `step` apart.
fn inverse_dct_line(data: &mut [f32; BLOCK], start: usize, step: usize, cosines: &[f64; 7]) {
    let [a, b, c, d, e, f, g] = *cosines;
    let x: [f64; SIDE] = std::array::from_fn(|i| f64::from(data[start + i * step]));
    let beta = [
        b * x[1] + d * x[3] + e * x[5] + g * x[7],
        d * x[1] - g * x[3] - b * x[5] - e * x[7],
        e * x[1] - b * x[3] + g * x[5] + d * x[7],
        g * x[1] - e * x[3] + d * x[5] - b * x[7],
    ];
    let theta = [
        a * (x[0] + x[4]),
        c * x[2] + f * x[6],
        f * x[2] - c * x[6],
        a * (x[0] - x[4]),
    ];
    let gamma = [
        theta[0] + theta[1],
        theta[3] + theta[2],
        theta[3] - theta[2],
        theta[0] - theta[1],
    ];
    for i in 0..SIDE / 2 {
        data[start + i * step] = (gamma[i] + beta[i]) as f32;
        data[start + (SIDE - 1 - i) * step] = (gamma[i] - beta[i]) as f32;
    }
}

/// `dctInverse()`.
fn inverse_dct(data: &mut [f32; BLOCK]) {
    // Upstream's digits of pi.
    #[allow(clippy::approx_constant)]
    const PI: f64 = 3.14159;
    let cosines = [
        PI / 4.0,
        PI / 16.0,
        PI / 8.0,
        3.0 * PI / 16.0,
        5.0 * PI / 16.0,
        3.0 * PI / 8.0,
        7.0 * PI / 16.0,
    ]
    .map(|angle| 0.5 * angle.cos());
    for row in 0..SIDE {
        inverse_dct_line(data, row * SIDE, 1, &cosines);
    }
    for column in 0..SIDE {
        inverse_dct_line(data, column, SIDE, &cosines);
    }
}

/// `csc709Inverse()`: Y'CbCr to R'G'B'.
fn to_rgb([red, green, blue]: &mut [[f32; BLOCK]; 3]) {
    for ((red, green), blue) in red.iter_mut().zip(green).zip(blue) {
        let [y, cb, cr] = [*red, *green, *blue].map(f64::from);
        *red = (y + 1.5747 * cr) as f32;
        *green = (y - 0.1873 * cb - 0.4682 * cr) as f32;
        *blue = (y + 1.8556 * cb) as f32;
    }
}

/// `unRleAC()` and `unZigZag()`: a block's coefficients.
fn coefficients(dc: u16, ac: &mut std::slice::Iter<u16>) -> Result<[f32; BLOCK], Error> {
    const END_OF_BLOCK: u16 = 0xff00;
    let mut stored = [0u16; BLOCK];
    stored[0] = dc;
    let mut at = 1;
    while at < BLOCK {
        let value = *ac.next().ok_or_else(|| error("DWA has too few values"))?;
        if value == END_OF_BLOCK {
            break;
        }
        if value >> 8 == END_OF_BLOCK >> 8 {
            at += usize::from(value & 0xff);
        } else {
            stored[at] = value;
            at += 1;
        }
    }
    Ok(ZIG_ZAG.map(|i| from_half_float(stored[i])))
}

/// `lossyDctDecode()` for a colour's three planes, `lossyDctChannelDecode()`
/// for one: `width` by `height` halves each, taking what they use of `ac`
/// and `dc`.
fn lossy_dct<const PLANES: usize>(
    ac: &mut std::slice::Iter<u16>,
    dc: &mut &[u16],
    width: usize,
    height: usize,
    convert: impl Fn(&mut [[f32; BLOCK]; PLANES]),
) -> Result<[Vec<u16>; PLANES], Error> {
    let blocks = width.div_ceil(SIDE) * height.div_ceil(SIDE);
    let (stored_dc, rest) = dc
        .split_at_checked(PLANES * blocks)
        .ok_or_else(|| error("DWA has too few values"))?;
    *dc = rest;

    let linear = to_linear();
    let mut planes: [Vec<u16>; PLANES] = std::array::from_fn(|_| vec![0; width * height]);
    let mut block = 0;
    for block_y in (0..height).step_by(SIDE) {
        for block_x in (0..width).step_by(SIDE) {
            let mut data = [[0f32; BLOCK]; PLANES];
            for (plane, data) in data.iter_mut().enumerate() {
                *data = coefficients(stored_dc[plane * blocks + block], ac)?;
                inverse_dct(data);
            }
            convert(&mut data);
            for (plane, data) in planes.iter_mut().zip(&data) {
                for y in block_y..(block_y + SIDE).min(height) {
                    for x in block_x..(block_x + SIDE).min(width) {
                        let value = data[(y - block_y) * SIDE + x - block_x];
                        let half = to_half_rounded(f64::from(value));
                        plane[y * width + x] = linear[usize::from(half)];
                    }
                }
            }
            block += 1;
        }
    }
    Ok(planes)
}

/// The block being filled, a line of each channel after another.
struct Output<'a> {
    bytes: Vec<u8>,
    channels: &'a [ExrChannel],
    columns: usize,
    line_bytes: usize,
}

impl Output<'_> {
    /// Stores a channel's samples, given row by row.
    fn store<const N: usize>(&mut self, channel: usize, samples: impl Iterator<Item = [u8; N]>) {
        let before = self.channels[..channel].iter();
        let plane: usize = before.map(|c| c.pixel_type.bytes() * self.columns).sum();
        for (i, sample) in samples.enumerate() {
            let line = i / self.columns * self.line_bytes;
            let at = line + plane + i % self.columns * N;
            self.bytes[at..at + N].copy_from_slice(&sample);
        }
    }

    /// Stores a channel decoded to halves, as its own type.
    fn store_halves(&mut self, channel: usize, halves: &[u16]) {
        let halves = halves.iter().copied();
        if self.channels[channel].pixel_type == ExrPixelType::Half {
            self.store(channel, halves.map(u16::to_le_bytes));
        } else {
            self.store(channel, halves.map(|h| from_half_float(h).to_le_bytes()));
        }
    }
}

pub(super) fn uncompress(
    data: &[u8],
    channels: &[ExrChannel],
    columns: usize,
    lines: usize,
) -> Result<Vec<u8>, Error> {
    let mut reader = Reader::new(data);
    let version = reader.size()?;
    let _unknown_raw_size = reader.size()?;
    let unknown_size = reader.size()?;
    let ac_size = reader.size()?;
    let dc_size = reader.size()?;
    let runs_size = reader.size()?;
    let _runs_raw_size = reader.size()?;
    let runs_count = reader.size()?;
    let ac_count = reader.size()?;
    let _dc_count = reader.size()?;
    let ac_compression = reader.size()?;
    if version < 2 {
        return Err(error(format!("DWA version {version} is unsupported")));
    }
    let blocks = columns.div_ceil(SIDE) * lines.div_ceil(SIDE);
    let most_dc = blocks.saturating_mul(channels.len());
    if ac_count > decoded_limit::<u16>(most_dc.saturating_mul(BLOCK)) {
        return Err(error("DWA has too many values"));
    }
    let texel: usize = channels.iter().map(|c| c.pixel_type.bytes()).sum();
    let line_bytes = columns * texel;
    let block_bytes = line_bytes * lines;
    let rules = rules(&mut reader)?;

    // Deflated planes no rule covers come first.
    reader.skip(unknown_size)?;
    let ac = match reader.take(ac_size, 1)? {
        [] => Vec::new(),
        data => match ac_compression {
            STATIC_HUFFMAN => huffman::uncompress(data, ac_count)?,
            DEFLATE => halves(&unzlib(data, ac_count * HALF_BYTES, LOADER)?),
            _ => return Err(error("unknown DWA AC compression")),
        },
    };
    let dc = match reader.take(dc_size, 1)? {
        [] => Vec::new(),
        data => halves(&block::zip(data, most_dc.saturating_mul(HALF_BYTES))?),
    };
    let runs = match reader.take(runs_size, 1)? {
        data if runs_count > 0 => {
            // A run or literal takes at most two bytes for each it stands for.
            let runs = unzlib(data, block_bytes.saturating_mul(2), LOADER)?;
            block::decode_runs(&runs, block_bytes)?
        }
        _ => Vec::new(),
    };

    let mut schemes = vec![Scheme::Unknown; channels.len()];
    let mut colours: BTreeMap<&str, [Option<usize>; 3]> = BTreeMap::new();
    for (index, channel) in channels.iter().enumerate() {
        let (layer, suffix) = channel.name.rsplit_once('.').unwrap_or(("", &channel.name));
        for rule in &rules {
            if rule.suffix == suffix && rule.pixel_type == Some(channel.pixel_type) {
                schemes[index] = rule.scheme;
                if let Some(colour) = rule.colour {
                    colours.entry(layer).or_default()[colour] = Some(index);
                }
            }
        }
    }

    let mut out = Output {
        bytes: vec![0; block_bytes],
        channels,
        columns,
        line_bytes,
    };
    let (mut ac, mut dc) = (ac.iter(), &dc[..]);
    let mut decoded = vec![false; channels.len()];
    for colour in colours.values() {
        if let [Some(red), Some(green), Some(blue)] = *colour {
            let planes = lossy_dct::<3>(&mut ac, &mut dc, columns, lines, to_rgb)?;
            for (channel, plane) in [red, green, blue].into_iter().zip(&planes) {
                out.store_halves(channel, plane);
                decoded[channel] = true;
            }
        }
    }

    let samples = columns * lines;
    let mut runs = &runs[..];
    for (index, channel) in channels.iter().enumerate() {
        if decoded[index] {
            continue;
        }
        match schemes[index] {
            Scheme::LossyDct => {
                let [plane] = lossy_dct::<1>(&mut ac, &mut dc, columns, lines, |_| {})?;
                out.store_halves(index, &plane);
            }
            Scheme::RunLength => {
                let bytes = channel.pixel_type.bytes();
                let (planes, rest) = runs
                    .split_at_checked(samples * bytes)
                    .ok_or_else(|| error("DWA has too few values"))?;
                runs = rest;
                let byte = |sample: usize, plane: usize| planes[plane * samples + sample];
                if bytes == 2 {
                    let halves = (0..samples).map(|s| [byte(s, 0), byte(s, 1)]);
                    out.store(index, halves);
                } else {
                    let words = (0..samples).map(|s| [0, 1, 2, 3].map(|plane| byte(s, plane)));
                    out.store(index, words);
                }
            }
            Scheme::Unknown => return Err(error("unsupported channel compression")),
        }
    }
    Ok(out.bytes)
}

fn halves(bytes: &[u8]) -> Vec<u16> {
    let (halves, _) = bytes.as_chunks::<2>();
    halves.iter().map(|h| u16::from_le_bytes(*h)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loaders::MAX_DECODED_BYTES;

    #[test]
    fn padded_coefficients_must_fit_the_byte_budget() {
        let channel = ExrChannel {
            name: "R".into(),
            pixel_type: ExrPixelType::Half,
            p_linear: false,
            x_sampling: 1,
            y_sampling: 1,
        };
        // A single column pads to SIDE columns. Only the header is needed.
        let excess = MAX_DECODED_BYTES / HALF_BYTES + 1;
        let lines = excess.div_ceil(SIDE);
        let header = [2_i64, 0, 0, 0, 0, 0, 0, 0, excess as i64, 0, 0];
        let bytes = header.map(i64::to_le_bytes);
        let error = uncompress(bytes.as_flattened(), &[channel], 1, lines).unwrap_err();
        assert!(error.to_string().contains("DWA has too many values"));
    }
}
