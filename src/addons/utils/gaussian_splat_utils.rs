//! Port of `three.js/examples/jsm/utils/GaussianSplatUtils.js` — the geometry
//! layout the Gaussian splat loaders share.
//!
//! Difference from three.js: packed spherical harmonics are handled as their
//! clamped bytes and only become `Uint32Array` words in
//! [`create_gaussian_splat_geometry`], where three writes the words through a
//! second view of the same buffer.

use crate::core::{BufferAttribute, BufferGeometry, TypedArray};
use crate::error::Error;
use crate::math::{Matrix3, Matrix4, Quaternion, Vector3};

const MODULE: &str = "GaussianSplatUtils";

/// `SH_C0`: the constant spherical harmonic.
pub const SH_C0: f64 = 0.2820947917738781;
/// The highest spherical harmonics degree a splat geometry stores.
pub const MAX_SH_DEGREE: usize = 3;
/// `SH_BAND_COMPONENTS`: coefficients per splat of each degree.
pub const SH_BAND_COMPONENTS: [usize; MAX_SH_DEGREE + 1] = [0, 9, 15, 21];
/// `SH_BAND_WORDS`: `uint32` words per splat of each degree, four coefficients
/// to a word.
pub const SH_BAND_WORDS: [usize; MAX_SH_DEGREE + 1] = [0, 3, 4, 6];

const BYTES_PER_WORD: usize = 4;
/// The clamped byte of a zero coefficient.
const ZERO_COEFFICIENT: u8 = 0x80;
const SH_ATTRIBUTES: [&str; MAX_SH_DEGREE] = [
    "sphericalHarmonics1",
    "sphericalHarmonics2",
    "sphericalHarmonics3",
];

/// `sigmoid( value )`.
pub fn sigmoid(value: f64) -> f64 {
    1.0 / (1.0 + (-value).exp())
}

/// `sh0ToLinear( coefficient )`.
pub fn sh0_to_linear(coefficient: f64) -> f64 {
    coefficient * SH_C0 + 0.5
}

/// `linearToSH0( color )`.
pub fn linear_to_sh0(color: f64) -> f64 {
    (color - 0.5) / SH_C0
}

/// What storing `value` in a `Uint8ClampedArray` leaves there: rounded half to
/// even, and 0 for NaN.
pub fn clamped_byte(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round_ties_even() as u8
}

/// `writeColorBytesFromSH0( target, offset, r, g, b, a )`.
pub fn color_bytes_from_sh0([r, g, b, a]: [f64; 4]) -> [u8; 4] {
    [
        clamped_byte(sh0_to_linear(r) * 255.0),
        clamped_byte(sh0_to_linear(g) * 255.0),
        clamped_byte(sh0_to_linear(b) * 255.0),
        clamped_byte(a * 255.0),
    ]
}

/// `writeCovariance( target, offset, …scale, …quaternion )`: the upper triangle
/// of `R S Sᵀ Rᵀ`. `rotation` is `[ x, y, z, w ]`, of any length.
pub fn covariance(scale: [f64; 3], rotation: [f64; 4]) -> [f32; 6] {
    let [x, y, z, w] = rotation;
    let mut quaternion = Quaternion::new(x, y, z, w);
    quaternion.normalize();
    let scale = Vector3::new(scale[0], scale[1], scale[2]);
    let mut rotation_scale = Matrix4::identity();
    rotation_scale.compose(&Vector3::ZERO, &quaternion, &scale);

    let mut matrix = Matrix3::identity();
    matrix.set_from_matrix4(&rotation_scale);
    let mut transpose = matrix;
    transpose.transpose();
    matrix.multiply(&transpose);
    [0, 3, 6, 4, 7, 8].map(|i| matrix.elements[i] as f32)
}

/// `createPackedSphericalHarmonicsBand( count, degree ).bytes`: every
/// coefficient zero.
pub fn create_packed_spherical_harmonics_band(count: usize, degree: usize) -> Vec<u8> {
    vec![ZERO_COEFFICIENT; count * SH_BAND_WORDS[degree] * BYTES_PER_WORD]
}

/// `createGaussianSplatGeometry( centers, covariances, colors, { sh1, sh2, sh3 } )`:
/// `position`, `covariance`, a normalized `color` and one
/// `sphericalHarmonics<degree>` per band given.
pub fn create_gaussian_splat_geometry(
    centers: Vec<f32>,
    covariances: Vec<f32>,
    colors: TypedArray,
    spherical_harmonics: [Option<Vec<u8>>; MAX_SH_DEGREE],
) -> Result<BufferGeometry, Error> {
    let count = centers.len() / 3;
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(centers, 3));
    geometry.set_attribute("covariance", BufferAttribute::new(covariances, 6));
    geometry.set_attribute("color", BufferAttribute::from_typed(colors, 4, true));

    for (i, bytes) in spherical_harmonics.into_iter().enumerate() {
        let Some(bytes) = bytes else { continue };
        let words = SH_BAND_WORDS[i + 1];
        if bytes.len() != count * words * BYTES_PER_WORD {
            return Err(Error::parse(
                MODULE,
                format!("Invalid {} packed length.", SH_ATTRIBUTES[i]),
            ));
        }
        let packed = bytes.as_chunks().0.iter().map(|&b| u32::from_le_bytes(b));
        let packed = TypedArray::U32(packed.collect());
        geometry.set_attribute(
            SH_ATTRIBUTES[i],
            BufferAttribute::from_typed(packed, words, false),
        );
    }

    get_spherical_harmonics_degree(&geometry)?;
    geometry.compute_bounding_box();
    geometry.compute_bounding_sphere();
    Ok(geometry)
}

/// `getSphericalHarmonicsDegree( geometry )`: the highest degree the geometry
/// has, or an error if its attributes are not what the splat shader reads.
pub fn get_spherical_harmonics_degree(geometry: &BufferGeometry) -> Result<usize, Error> {
    let bands = SH_ATTRIBUTES.map(|name| geometry.get_attribute(name));
    let degree = bands.iter().take_while(|band| band.is_some()).count();
    if bands[degree..].iter().any(Option::is_some) {
        return Err(Error::parse(
            MODULE,
            "Spherical harmonics attributes must be contiguous.",
        ));
    }

    let splats = geometry
        .get_attribute("position")
        .map(BufferAttribute::count);
    for (i, band) in bands.iter().flatten().enumerate() {
        let name = SH_ATTRIBUTES[i];
        if band.item_size != SH_BAND_WORDS[i + 1] {
            return Err(Error::parse(MODULE, format!("Invalid {name} itemSize.")));
        }
        if !matches!(*band.data(), TypedArray::U32(_)) {
            return Err(Error::parse(
                MODULE,
                format!("{name} must use packed uint32 words."),
            ));
        }
        if splats.is_some_and(|count| count != band.count()) {
            return Err(Error::parse(
                MODULE,
                "Spherical harmonics attribute counts must match position.",
            ));
        }
    }
    Ok(degree)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(bands: [Option<usize>; 3]) -> Result<BufferGeometry, Error> {
        let bands = std::array::from_fn(|i| {
            bands[i].map(|count| create_packed_spherical_harmonics_band(count, i + 1))
        });
        let colors = TypedArray::U8Clamped(vec![0; 8]);
        create_gaussian_splat_geometry(vec![0.0; 6], vec![0.0; 12], colors, bands)
    }

    #[test]
    fn bands_are_contiguous_and_one_per_splat() {
        let degree = |bands| geometry(bands).and_then(|g| get_spherical_harmonics_degree(&g));
        assert_eq!(degree([None; 3]).unwrap(), 0);
        assert_eq!(degree([Some(2), Some(2), None]).unwrap(), 2);
        assert!(degree([Some(2), None, Some(2)]).is_err());
        assert!(degree([Some(1), None, None]).is_err());
    }

    #[test]
    fn bytes_round_as_a_clamped_array_does() {
        let bytes = [-1.0, 0.5, 1.5, 254.5, 300.0, f64::NAN].map(clamped_byte);
        assert_eq!(bytes, [0, 0, 2, 254, 255, 0]);
        assert_eq!(
            color_bytes_from_sh0([0.0, 9.0, -9.0, 1.0]),
            [128, 255, 0, 255]
        );
        assert!((linear_to_sh0(sh0_to_linear(0.3)) - 0.3).abs() < 1e-15);
        assert_eq!(sigmoid(0.0), 0.5);
    }
}
