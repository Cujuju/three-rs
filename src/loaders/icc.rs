//! The colour conversion the browser makes while it decodes an image for
//! `ImageLoader`: an `<img>` with an embedded ICC profile reaches the GPU as
//! sRGB, not as the samples in the file.
//!
//! No file of three.js corresponds to this. Chromium does it with skcms, and
//! three gets it for free, whatever `texture.colorSpace` says: the lava map of
//! `webgpu_materials_envmaps_bpcem` is an Adobe RGB JPEG read as plain data,
//! and its red channel moves by up to 59 of 255.
//!
//! Only `ImageLoader`'s images are converted. `GLTFLoader` asks
//! `ImageBitmapLoader` for `colorSpaceConversion: 'none'`, so a glTF image
//! keeps its samples.
//!
//! What is read is a matrix/TRC RGB profile (`rXYZ` and `rTRC` and their green
//! and blue siblings), which is what every RGB profile in the three.js
//! examples is. A profile of any other shape is ignored.

/// A tone curve, encoded value to linear, both in `0..=1`.
enum Curve {
    /// `curv` with no entry (1.0) or one (a `u8Fixed8` exponent).
    Gamma(f64),
    /// `curv` with a table, read with linear interpolation.
    Table(Vec<u16>),
    /// `para`: `( a x + b )^g + e` from `d` up, `c x + f` below it.
    Parametric([f64; 7]),
}

impl Curve {
    fn parse(tag: &[u8]) -> Option<Self> {
        match tag.get(..4)? {
            b"curv" => match u32_at(tag, 8)? as usize {
                0 => Some(Self::Gamma(1.0)),
                1 => Some(Self::Gamma(f64::from(u16_at(tag, 12)?) / 256.0)),
                count => {
                    let bytes = tag.get(12..count.checked_mul(2)?.checked_add(12)?)?;
                    let table = bytes.as_chunks::<2>().0;
                    Some(Self::Table(
                        table.iter().map(|b| u16::from_be_bytes(*b)).collect(),
                    ))
                }
            },
            b"para" => {
                let p = |i: usize| s15_fixed16_at(tag, 12 + 4 * i);
                let g = p(0)?;
                Some(Self::Parametric(match u16_at(tag, 8)? {
                    0 => [g, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    1 => [g, p(1)?, p(2)?, 0.0, -p(2)? / p(1)?, 0.0, 0.0],
                    2 => [g, p(1)?, p(2)?, 0.0, -p(2)? / p(1)?, p(3)?, p(3)?],
                    3 => [g, p(1)?, p(2)?, p(3)?, p(4)?, 0.0, 0.0],
                    4 => [g, p(1)?, p(2)?, p(3)?, p(4)?, p(5)?, p(6)?],
                    _ => return None,
                }))
            }
            _ => None,
        }
    }

    fn linear(&self, x: f64) -> f64 {
        match self {
            Self::Gamma(gamma) => x.powf(*gamma),
            Self::Table(table) => {
                let at = x * (table.len() - 1) as f64;
                let low = at as usize;
                let high = (low + 1).min(table.len() - 1);
                let (a, b) = (f64::from(table[low]), f64::from(table[high]));
                (a + (b - a) * at.fract()) / 65535.0
            }
            Self::Parametric([g, a, b, c, d, e, f]) => {
                if x >= *d {
                    (a * x + b).powf(*g) + e
                } else {
                    c * x + f
                }
            }
        }
    }
}

/// XYZ (D50, the profile connection space) to linear sRGB: the inverse of the
/// matrix of the sRGB profile skcms carries.
const XYZ_D50_TO_SRGB: [[f64; 3]; 3] = [
    [3.134_112_2, -1.617_392_5, -0.490_633_4],
    [-0.978_787_3, 1.916_279_6, 0.033_454_7],
    [0.071_983_0, -0.228_985_8, 1.405_385_1],
];

/// A profile's way to sRGB.
struct ToSrgb {
    /// Each channel's 256 codes, linearised.
    linear: [Vec<f64>; 3],
    /// The profile's linear RGB to linear sRGB.
    matrix: [[f64; 3]; 3],
}

impl ToSrgb {
    fn parse(profile: &[u8]) -> Option<Self> {
        if profile.get(16..24)? != b"RGB XYZ " {
            return None;
        }
        let count = u32_at(profile, 128)? as usize;
        let tag = |name: &[u8; 4]| {
            let entries = profile.get(132..)?.as_chunks::<12>().0;
            let entry = entries.iter().take(count).find(|e| e.starts_with(name))?;
            let offset = u32_at(entry, 4)? as usize;
            profile.get(offset..offset.checked_add(u32_at(entry, 8)? as usize)?)
        };

        let curve = |name| {
            let curve = Curve::parse(tag(name)?)?;
            let codes = (0..=255).map(|v| curve.linear(f64::from(v) / 255.0));
            Some(codes.collect::<Vec<_>>())
        };
        let linear = [curve(b"rTRC")?, curve(b"gTRC")?, curve(b"bTRC")?];

        let column = |name| {
            let tag = tag(name)?;
            Some([
                s15_fixed16_at(tag, 8)?,
                s15_fixed16_at(tag, 12)?,
                s15_fixed16_at(tag, 16)?,
            ])
        };
        let columns = [column(b"rXYZ")?, column(b"gXYZ")?, column(b"bXYZ")?];
        let matrix = XYZ_D50_TO_SRGB
            .map(|row| columns.map(|column| (0..3).map(|k| row[k] * column[k]).sum::<f64>()));

        Some(Self { linear, matrix })
    }

    fn convert(&self, rgb: [u8; 3]) -> [u8; 3] {
        let linear: [f64; 3] = std::array::from_fn(|k| self.linear[k][usize::from(rgb[k])]);
        self.matrix.map(|row| {
            let x: f64 = (0..3).map(|k| row[k] * linear[k]).sum();
            let x = x.clamp(0.0, 1.0);
            let encoded = if x <= 0.003_130_8 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        })
    }

    /// Chromium leaves an image alone when its profile is sRGB to within one
    /// code (`skcms_ApproximatelyEqualProfiles`), and so does this.
    fn is_srgb(&self) -> bool {
        const STEPS: [u8; 6] = [0, 51, 102, 153, 204, 255];
        STEPS.iter().all(|&r| {
            STEPS.iter().all(|&g| {
                STEPS.iter().all(|&b| {
                    let rgb = [r, g, b];
                    let converted = self.convert(rgb);
                    (0..3).all(|k| converted[k].abs_diff(rgb[k]) <= 1)
                })
            })
        })
    }
}

/// Converts RGBA8 texels from the profile's colour space to sRGB, in place.
/// The alpha is not touched.
pub(crate) fn convert_to_srgb(profile: &[u8], rgba: &mut [u8]) {
    let Some(to_srgb) = ToSrgb::parse(profile) else {
        return;
    };
    if to_srgb.is_srgb() {
        return;
    }
    for texel in rgba.as_chunks_mut::<4>().0 {
        let [r, g, b, _] = *texel;
        texel[..3].copy_from_slice(&to_srgb.convert([r, g, b]));
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn s15_fixed16_at(bytes: &[u8], at: usize) -> Option<f64> {
    Some(f64::from(u32_at(bytes, at)? as i32) / 65536.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix/TRC profile with one `curv` gamma, in the layout of a real one.
    fn profile(gamma: u16, xyz: [[u32; 3]; 3]) -> Vec<u8> {
        let mut out = vec![0; 128];
        out[16..24].copy_from_slice(b"RGB XYZ ");
        out.extend(6u32.to_be_bytes());
        let data = 132 + 6 * 12;
        for (i, name) in [b"rXYZ", b"gXYZ", b"bXYZ"].into_iter().enumerate() {
            out.extend(name);
            out.extend((data as u32 + 20 * i as u32).to_be_bytes());
            out.extend(20u32.to_be_bytes());
        }
        for name in [b"rTRC", b"gTRC", b"bTRC"] {
            out.extend(name);
            out.extend((data as u32 + 60).to_be_bytes());
            out.extend(14u32.to_be_bytes());
        }
        for column in xyz {
            out.extend(b"XYZ \0\0\0\0");
            out.extend(column.iter().flat_map(|v| v.to_be_bytes()));
        }
        out.extend(b"curv\0\0\0\0\0\0\0\x01");
        out.extend(gamma.to_be_bytes());
        out
    }

    /// The numbers of the Adobe RGB (1998) profile in `lavatile.jpg`.
    fn adobe_rgb() -> Vec<u8> {
        profile(
            0x0233,
            [
                [0x9c18, 0x4fa5, 0x04fc],
                [0x348d, 0xa02c, 0x0f95],
                [0x2631, 0x102f, 0xbe9c],
            ],
        )
    }

    /// Texels of `textures/lava/lavatile.jpg`, as Chromium's
    /// `createImageBitmap` gives them with `colorSpaceConversion: 'none'` and
    /// then with the default. skcms approximates the curves in `f32`, which
    /// costs it one code here and there.
    #[test]
    fn adobe_rgb_becomes_srgb_as_in_chromium() {
        for (samples, expected) in [
            ([201, 75, 0], [231, 74, 0]),
            ([138, 43, 0], [161, 39, 0]),
            ([253, 202, 1], [255, 203, 0]),
            ([117, 34, 4], [136, 28, 0]),
            ([72, 11, 6], [83, 3, 1]),
            ([201, 75, 1], [231, 74, 0]),
            ([39, 4, 2], [41, 0, 0]),
            ([179, 76, 1], [206, 75, 0]),
        ] {
            let [r, g, b]: [u8; 3] = samples;
            let mut rgba = [r, g, b, 7];
            convert_to_srgb(&adobe_rgb(), &mut rgba);
            for (got, want) in rgba.iter().zip::<[u8; 3]>(expected) {
                assert!(
                    got.abs_diff(want) <= 1,
                    "{samples:?}: {rgba:?}, not {expected:?}"
                );
            }
            assert_eq!(rgba[3], 7);
        }
    }

    #[test]
    fn an_srgb_profile_and_a_foreign_one_change_nothing() {
        let texels = [200, 100, 50, 255];
        // sRGB's own primaries and curve, the curve appended as a `para`.
        let mut srgb = profile(
            0,
            [
                [0x6fa2, 0x38f5, 0x0390],
                [0x6299, 0xb785, 0x18da],
                [0x24a0, 0x0f84, 0xb6cf],
            ],
        );
        for curve in 0..3 {
            let entry = 132 + 12 * (3 + curve);
            let at = srgb.len() as u32;
            srgb[entry + 4..entry + 8].copy_from_slice(&at.to_be_bytes());
            srgb[entry + 8..entry + 12].copy_from_slice(&32u32.to_be_bytes());
        }
        srgb.extend(b"para\0\0\0\0\0\x03\0\0");
        for value in [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045] {
            srgb.extend(((value * 65536.0) as i32).to_be_bytes());
        }
        assert!(ToSrgb::parse(&srgb).unwrap().is_srgb());
        assert!(!ToSrgb::parse(&adobe_rgb()).unwrap().is_srgb());

        for profile in [&srgb[..], b"not a profile", &[0; 200]] {
            let mut rgba = texels;
            convert_to_srgb(profile, &mut rgba);
            assert_eq!(rgba, texels);
        }
    }
}
