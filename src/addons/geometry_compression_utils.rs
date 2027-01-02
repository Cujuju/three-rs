//! Port of `three.js/examples/jsm/utils/GeometryCompressionUtils.js`:
//! smaller integer encodings of a geometry's normals, positions and uvs.
//!
//! Octahedron and quantization encodings based on work by
//! <https://github.com/tsherif/mesh-quantization-example>.
//!
//! three.js marks an attribute it has packed with `isPacked`, and leaves it
//! alone on a second call.
//! Reading back is up to the shader: neither three.js nor the port keeps the
//! matrix that undoes [`compress_positions`].

use std::f64::consts::PI;

use crate::core::{ArrayKind, BufferAttribute, BufferGeometry, TypedArray};
use crate::Error;

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

fn raw_component(attribute: &BufferAttribute, index: usize, component: usize) -> f64 {
    attribute
        .data()
        .get(index * attribute.item_size + component)
}

fn require_attribute<'a>(
    geometry: &'a BufferGeometry,
    name: &str,
    operation: &'static str,
) -> Result<&'a BufferAttribute, Error> {
    geometry
        .get_attribute(name)
        .ok_or_else(|| Error::InvalidGeometry {
            operation,
            reason: format!("missing '{name}' attribute"),
        })
}

/// The `encodeMethod` of [`compress_normals`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NormalEncoding {
    /// `'DEFAULT'`: three normalized `Uint8`s.
    Default,
    /// `'OCT1Byte'`: octahedral, two normalized `Int8`s.
    Oct1Byte,
    /// `'OCT2Byte'`: octahedral, two normalized `Int16`s.
    Oct2Byte,
    /// `'ANGLES'`: spherical angles, two normalized `Uint16`s.
    Angles,
}

/// The raw values of an attribute that is not packed yet.
fn unpacked_values(
    geometry: &BufferGeometry,
    name: &'static str,
    item_size: usize,
    operation: &'static str,
) -> Result<Option<Vec<f64>>, Error> {
    let attribute = require_attribute(geometry, name, operation)?;
    if attribute.packed {
        return Ok(None);
    }
    if attribute.item_size != item_size {
        return Err(Error::InvalidGeometry {
            operation,
            reason: format!("{name}.itemSize is not {item_size}, which cannot be encoded"),
        });
    }
    let values = (0..attribute.count())
        .flat_map(|i| (0..item_size).map(move |k| raw_component(attribute, i, k)))
        .collect();
    Ok(Some(values))
}

/// `compressNormals( geometry, encodeMethod )` — replaces the `normal`
/// attribute.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] without a `normal` attribute of three
/// components.
pub fn compress_normals(
    geometry: &mut BufferGeometry,
    encoding: NormalEncoding,
) -> Result<(), Error> {
    const OPERATION: &str = "GeometryCompressionUtils.compressNormals()";
    let Some(values) = unpacked_values(geometry, "normal", 3, OPERATION)? else {
        return Ok(());
    };

    let normals = values.as_chunks::<3>().0.iter().copied();
    let (kind, item_size, encoded): (_, _, Vec<f64>) = match encoding {
        NormalEncoding::Default => (
            ArrayKind::U8,
            3,
            normals
                .flatten()
                .map(|c| default_encode(c, 255.0))
                .collect(),
        ),
        NormalEncoding::Oct1Byte => (
            ArrayKind::I8,
            2,
            normals
                .flat_map(|n| oct_encode_best(n, ArrayKind::I8))
                .collect(),
        ),
        NormalEncoding::Oct2Byte => (
            ArrayKind::I16,
            2,
            normals
                .flat_map(|n| oct_encode_best(n, ArrayKind::I16))
                .collect(),
        ),
        NormalEncoding::Angles => (ArrayKind::U16, 2, normals.flat_map(angles_encode).collect()),
    };
    replace_attribute(geometry, "normal", kind, &encoded, item_size, true);
    Ok(())
}

/// `compressPositions( geometry )` — quantizes the `position` attribute to
/// `Uint16`s across its bounding box.
///
/// The bounding box and sphere retain the original object-space bounds.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] without a `position` attribute of three
/// components.
pub fn compress_positions(geometry: &mut BufferGeometry) -> Result<(), Error> {
    const OPERATION: &str = "GeometryCompressionUtils.compressPositions()";
    let Some(values) = unpacked_values(geometry, "position", 3, OPERATION)? else {
        return Ok(());
    };
    let quantized = quantized_encode::<3>(&values);

    // before the packed positions replace the ones it is measured from
    geometry.bounding_sphere = geometry.compute_bounding_sphere();
    replace_attribute(geometry, "position", ArrayKind::U16, &quantized, 3, false);
    Ok(())
}

/// `compressUvs( geometry )` — replaces the `uv` attribute with `Uint16`s:
/// normalized when every value is in `-1..=1`, else quantized across their
/// range.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] without a `uv` attribute of two components.
pub fn compress_uvs(geometry: &mut BufferGeometry) -> Result<(), Error> {
    const OPERATION: &str = "GeometryCompressionUtils.compressUvs()";
    let Some(values) = unpacked_values(geometry, "uv", 2, OPERATION)? else {
        return Ok(());
    };

    let min = values.iter().copied().fold(f64::INFINITY, js_min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, js_max);
    let default_encoding = min >= -1.0 && max <= 1.0;
    let encoded = if default_encoding {
        values.iter().map(|&c| default_encode(c, 65535.0)).collect()
    } else {
        quantized_encode::<2>(&values)
    };
    replace_attribute(
        geometry,
        "uv",
        ArrayKind::U16,
        &encoded,
        2,
        default_encoding,
    );
    Ok(())
}

fn replace_attribute(
    geometry: &mut BufferGeometry,
    name: &str,
    kind: ArrayKind,
    values: &[f64],
    item_size: usize,
    normalized: bool,
) {
    let mut attribute =
        BufferAttribute::from_typed(TypedArray::from_f64(kind, values), item_size, normalized);
    attribute.packed = true;
    attribute.set_needs_update();
    geometry.set_attribute(name, attribute);
}

/// `defaultEncode()`: `-1..=1` to `0..=max`.
fn default_encode(component: f64, max: f64) -> f64 {
    js_round((component + 1.0) * 0.5 * max)
}

/// `anglesEncode()`.
fn angles_encode([x, y, z]: [f64; 3]) -> [f64; 2] {
    [
        parse_int(0.5 * (1.0 + y.atan2(x) / PI) * 65535.0),
        parse_int(0.5 * (1.0 + z) * 65535.0),
    ]
}

/// `parseInt( value )`: it parses the number's decimal text, so a value below
/// 1e-6 gives the first digit of its exponential form.
fn parse_int(value: f64) -> f64 {
    const EXPONENTIAL_BELOW: f64 = 1e-6;
    if value != 0.0 && value.abs() < EXPONENTIAL_BELOW {
        let text = format!("{value:e}");
        let mantissa = text.split('e').next().and_then(|m| m.parse::<f64>().ok());
        return mantissa.map_or(0.0, f64::trunc);
    }
    value.trunc()
}

/// `octEncodeBest()`: the rounding of the octahedral encoding that decodes
/// closest to the normal.
fn oct_encode_best(normal: [f64; 3], kind: ArrayKind) -> [f64; 2] {
    let mut best = [0.0; 2];
    let mut best_cos = f64::NEG_INFINITY;
    for round in [
        [f64::floor as fn(f64) -> f64, f64::floor],
        [f64::ceil, f64::floor],
        [f64::floor, f64::ceil],
        [f64::ceil, f64::ceil],
    ] {
        let oct = oct_encode(normal, round, kind);
        let decoded = oct_decode(oct, kind);
        let cos = normal[0] * decoded[0] + normal[1] * decoded[1] + normal[2] * decoded[2];
        if cos > best_cos {
            best = oct;
            best_cos = cos;
        }
    }
    best
}

fn sign_not_zero(value: f64) -> f64 {
    if value >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// The largest positive value of a signed integer kind.
fn signed_max(kind: ArrayKind) -> f64 {
    if kind == ArrayKind::I8 {
        i8::MAX as f64
    } else {
        i16::MAX as f64
    }
}

/// `octEncodeVec3()`.
fn oct_encode([x0, y0, z0]: [f64; 3], round: [fn(f64) -> f64; 2], kind: ArrayKind) -> [f64; 2] {
    let mut x = x0 / (x0.abs() + y0.abs() + z0.abs());
    let mut y = y0 / (x0.abs() + y0.abs() + z0.abs());

    if z0 < 0.0 {
        (x, y) = (
            (1.0 - y.abs()) * sign_not_zero(x),
            (1.0 - x.abs()) * sign_not_zero(y),
        );

        let mut diff = 1.0 - x.abs() - y.abs();
        if diff > 0.0 {
            diff += 0.001;
            x += if x > 0.0 { diff / 2.0 } else { -diff / 2.0 };
            y += if y > 0.0 { diff / 2.0 } else { -diff / 2.0 };
        }
    }

    let scale = signed_max(kind) + 0.5;
    let offset = |c: f64| c * scale + if c < 0.0 { 1.0 } else { 0.0 };
    // through the typed array, whose store wraps: 128 becomes -128
    let stored = TypedArray::from_f64(kind, &[round[0](offset(x)), round[1](offset(y))]);
    [stored.get(0), stored.get(1)]
}

/// `octDecodeVec2()`.
fn oct_decode(oct: [f64; 2], kind: ArrayKind) -> [f64; 3] {
    let max = signed_max(kind);
    let [mut x, mut y] = oct.map(|c| c / if c < 0.0 { max } else { max + 1.0 });
    let z = 1.0 - x.abs() - y.abs();
    if z < 0.0 {
        (x, y) = (
            (1.0 - y.abs()) * sign_not_zero(x),
            (1.0 - x.abs()) * sign_not_zero(y),
        );
    }
    let length = (x * x + y * y + z * z).sqrt();
    [x / length, y / length, z / length]
}

/// `quantizedEncode()` and `quantizedEncodeUV()`, for two bytes: each
/// component across its own range. The range and scale are `f32`, as
/// three.js's are in `Float32Array`s.
fn quantized_encode<const N: usize>(values: &[f64]) -> Vec<f64> {
    const SEGMENTS: f64 = 65535.0;

    let rows = values.as_chunks::<N>().0;
    let ranges: [(f64, f64); N] = std::array::from_fn(|k| {
        let column = rows.iter().map(|row| row[k]);
        let min = column.clone().fold(f64::INFINITY, js_min) as f32 as f64;
        let max = column.fold(f64::NEG_INFINITY, js_max) as f32 as f64;
        let multiplier = if max != min {
            SEGMENTS / (max - min)
        } else {
            0.0
        };
        (min, multiplier as f32 as f64)
    });

    rows.iter()
        .flat_map(|row| {
            std::array::from_fn::<_, N, _>(|k| ((row[k] - ranges[k].0) * ranges[k].1).floor())
        })
        .collect()
}
