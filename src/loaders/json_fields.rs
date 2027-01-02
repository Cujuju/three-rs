//! The fields of the JSON `toJSON()` writes, read as `fromJSON()` uses them. A
//! value of the wrong kind is an [`Error::UnsupportedFormat`] naming its field.

use serde_json::Value;

use crate::error::Error;
use crate::math::{Color, Vector2, Vector3};

pub(super) fn unsupported(what: &'static str, value: &Value) -> Error {
    Error::UnsupportedFormat {
        what,
        value: value.to_string(),
    }
}

/// `json[ key ]` as a list; absent or null is the empty one.
pub(super) fn list<'a>(json: &'a Value, key: &str) -> &'a [Value] {
    json[key].as_array().map_or(&[], Vec::as_slice)
}

/// `json[ key ] !== undefined`. A `NaN` or infinity is written as null, and no
/// setting read through these helpers can use one, so null is absent too.
pub(super) fn get<'a>(json: &'a Value, key: &str) -> Option<&'a Value> {
    json.get(key).filter(|value| !value.is_null())
}

pub(super) fn number(json: &Value, key: &'static str) -> Result<Option<f64>, Error> {
    get(json, key)
        .map(|value| value.as_f64().ok_or_else(|| unsupported(key, value)))
        .transpose()
}

pub(super) fn boolean(json: &Value, key: &'static str) -> Result<Option<bool>, Error> {
    get(json, key)
        .map(|value| value.as_bool().ok_or_else(|| unsupported(key, value)))
        .transpose()
}

pub(super) fn color(json: &Value, key: &'static str) -> Result<Option<Color>, Error> {
    get(json, key)
        .map(|value| {
            value
                .as_u64()
                .and_then(|hex| u32::try_from(hex).ok())
                .map(Color::from_hex)
                .ok_or_else(|| unsupported(key, value))
        })
        .transpose()
}

/// `vector.fromArray( json[ key ] )`: the first `N` numbers.
pub(super) fn array<const N: usize>(
    json: &Value,
    key: &'static str,
) -> Result<Option<[f64; N]>, Error> {
    get(json, key)
        .map(|value| {
            let mut out = [0.0; N];
            for (i, slot) in out.iter_mut().enumerate() {
                *slot = value[i].as_f64().ok_or_else(|| unsupported(key, value))?;
            }
            Ok(out)
        })
        .transpose()
}

pub(super) fn vector2(json: &Value, key: &'static str) -> Result<Option<Vector2>, Error> {
    Ok(array(json, key)?.map(|[x, y]| Vector2::new(x, y)))
}

pub(super) fn vector3(json: &Value, key: &'static str) -> Result<Option<Vector3>, Error> {
    Ok(array(json, key)?.map(|[x, y, z]| Vector3::new(x, y, z)))
}

/// One of three's numeric constants, looked up in `table`.
pub(super) fn constant<T: Copy>(
    json: &Value,
    key: &'static str,
    table: &[(u64, T)],
) -> Result<Option<T>, Error> {
    get(json, key)
        .map(|value| {
            value
                .as_u64()
                .and_then(|n| table.iter().find(|(constant, _)| *constant == n))
                .map(|&(_, constant)| constant)
                .ok_or_else(|| unsupported(key, value))
        })
        .transpose()
}
