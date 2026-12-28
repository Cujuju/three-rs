//! Port of `three.js/src/loaders/BufferGeometryLoader.js`.
//!
//! Every typed array is read but `Float64Array`, and an index only as
//! `Uint16Array` or `Uint32Array`, since WebGPU has no buffers of the others.
//! As in three.js, `instanceCount` and `meshPerAttribute` are not read, though
//! `toJSON()` writes them.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use super::configured_loader::ConfigureLoader;
use super::loader::{LoaderBase, ParseFailure};
use crate::core::{
    ArrayKind, BoundingSphere, BufferAttribute, BufferGeometry, GpuType, Index, InterleavedBuffer,
    TypedArray, Usage,
};
use crate::error::Error;
use crate::math::Vector3;

/// three.js' `BufferGeometryLoader`.
#[derive(Debug, Clone, Default)]
pub struct BufferGeometryLoader;

impl ConfigureLoader for BufferGeometryLoader {
    type Output = BufferGeometry;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<BufferGeometry, Error> {
        base.load_json(url, ParseFailure::GivenUrl, |json| self.parse(&json))
    }
}

impl BufferGeometryLoader {
    /// `new BufferGeometryLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.load( url, onLoad )` — synchronous here, since the harness
    /// renders a single frame once loading has settled.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<BufferGeometry, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `BufferGeometryLoader.parse( json )`.
    pub fn parse(&self, json: &serde_json::Value) -> Result<BufferGeometry, Error> {
        let mut geometry = BufferGeometry::new();
        if is_truthy(&json["isInstancedBufferGeometry"]) {
            geometry.instance_count = Some(BufferGeometry::ALL_INSTANCES);
        }

        let data = &json["data"];

        if let Some(index) = data.get("index") {
            let array = number_array(&index["array"])?;
            geometry.set_index_attribute(match index["type"].as_str() {
                Some("Uint16Array") => Index::U16(array.iter().map(|&v| v as u16).collect()),
                Some("Uint32Array") => Index::U32(array.iter().map(|&v| v as u32).collect()),
                other => {
                    return Err(Error::UnsupportedFormat {
                        what: "index type",
                        value: format!("{other:?}"),
                    })
                }
            });
        }

        let mut interleaved = HashMap::new();

        if let Some(attributes) = data.get("attributes").and_then(|a| a.as_object()) {
            for (key, attribute) in attributes {
                let buffer_attribute = parse_attribute(data, attribute, &mut interleaved)?;
                geometry.set_attribute(key, buffer_attribute);
            }
        }

        if let Some(morph_attributes) = data.get("morphAttributes").and_then(|a| a.as_object()) {
            for (key, attribute_array) in morph_attributes {
                let array = attribute_array
                    .as_array()
                    .ok_or_else(|| Error::UnsupportedFormat {
                        what: "morphAttributes entry",
                        value: attribute_array.to_string(),
                    })?
                    .iter()
                    .map(|attribute| parse_attribute(data, attribute, &mut interleaved))
                    .collect::<Result<Vec<_>, _>>()?;
                geometry.set_morph_attribute(key, array);
            }
        }

        geometry.morph_targets_relative = is_truthy(&data["morphTargetsRelative"]);

        // `data.groups || data.drawcalls || data.offsets`.
        let groups = ["groups", "drawcalls", "offsets"]
            .into_iter()
            .map(|name| &data[name])
            .find(|groups| is_truthy(groups));
        for group in groups.and_then(|g| g.as_array()).into_iter().flatten() {
            geometry.add_group(
                usize_or_zero(group, "start")?,
                usize_or_zero(group, "count")?,
                usize_or_zero(group, "materialIndex")?,
            );
        }

        if let Some(sphere) = data.get("boundingSphere") {
            geometry.bounding_sphere = Some(bounding_sphere(sphere)?);
        }

        if let Some(name) = json["name"].as_str() {
            geometry.name = name.to_string();
        }
        if let Some(user_data) = json["userData"].as_object() {
            geometry.user_data = user_data.clone();
        }

        Ok(geometry)
    }
}

/// One entry of `data.attributes` or `data.morphAttributes`: an
/// `InterleavedBufferAttribute` over a shared [`InterleavedBuffer`], or an
/// (instanced) `BufferAttribute` over `getTypedArray( type, array )`.
fn parse_attribute(
    data: &serde_json::Value,
    attribute: &serde_json::Value,
    interleaved: &mut HashMap<String, Rc<InterleavedBuffer>>,
) -> Result<BufferAttribute, Error> {
    let item_size = usize_field(attribute, "itemSize")?;
    let normalized = attribute["normalized"].as_bool().unwrap_or(false);

    if is_truthy(&attribute["isInterleavedBufferAttribute"]) {
        let uuid = string_field(attribute, "data")?;
        let buffer = interleaved_buffer(data, uuid, interleaved)?;
        let offset = usize_field(attribute, "offset")?;
        let mut view = BufferAttribute::interleaved(buffer, item_size, offset, normalized);
        view.name = attribute_name(attribute);
        return Ok(view);
    }

    // `getTypedArray( type, array )`: each JSON number stored the way the
    // typed array's constructor stores it.
    let kind = array_kind(&attribute["type"])?;
    let array = TypedArray::from_f64(kind, &number_array(&attribute["array"])?);
    let mut parsed = if is_truthy(&attribute["isInstancedBufferAttribute"]) {
        BufferAttribute::from_typed_instanced(array, item_size, normalized)
    } else {
        BufferAttribute::from_typed(array, item_size, normalized)
    };
    parsed.name = attribute_name(attribute);
    parsed.usage = constant(attribute, "usage", Usage::from_number)?;
    parsed.gpu_type = constant(attribute, "gpuType", GpuType::from_number)?;
    Ok(parsed)
}

/// `getInterleavedBuffer( json, uuid )`: `data.interleavedBuffers[ uuid ]`,
/// a typed view of `data.arrayBuffers[ buffer ]` (stored as `Uint32Array`
/// words) with a stride, built once per uuid so every view shares it.
///
/// three also caches the `ArrayBuffer`, so two interleaved buffers over one
/// array buffer alias each other's memory; here each gets its own copy.
fn interleaved_buffer(
    data: &serde_json::Value,
    uuid: &str,
    interleaved: &mut HashMap<String, Rc<InterleavedBuffer>>,
) -> Result<Rc<InterleavedBuffer>, Error> {
    if let Some(buffer) = interleaved.get(uuid) {
        return Ok(buffer.clone());
    }
    let json = &data["interleavedBuffers"][uuid];
    if json.is_null() {
        return Err(Error::UnsupportedFormat {
            what: "interleavedBuffers uuid",
            value: uuid.to_string(),
        });
    }
    let array_buffer = &data["arrayBuffers"][string_field(json, "buffer")?];
    // `new Uint32Array( arrayBuffer ).buffer`.
    let TypedArray::U32(words) = TypedArray::from_f64(ArrayKind::U32, &number_array(array_buffer)?)
    else {
        unreachable!("from_f64(U32) is a Uint32Array")
    };
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let array = TypedArray::from_le_bytes(array_kind(&json["type"])?, &bytes);
    let mut buffer = InterleavedBuffer::new(array, usize_field(json, "stride")?);
    buffer.usage = constant(json, "usage", Usage::from_number)?;
    let buffer = Rc::new(buffer);
    interleaved.insert(uuid.to_string(), buffer.clone());
    Ok(buffer)
}

/// `TYPED_ARRAYS[ type ]` from three's `utils.js`, less `Float64Array`,
/// which no attribute kind holds.
fn array_kind(value: &serde_json::Value) -> Result<ArrayKind, Error> {
    Ok(match value.as_str() {
        Some("Float32Array") => ArrayKind::F32,
        Some("Int8Array") => ArrayKind::I8,
        Some("Uint8Array") => ArrayKind::U8,
        Some("Uint8ClampedArray") => ArrayKind::U8Clamped,
        Some("Int16Array") => ArrayKind::I16,
        Some("Uint16Array") => ArrayKind::U16,
        Some("Int32Array") => ArrayKind::I32,
        Some("Uint32Array") => ArrayKind::U32,
        _ => {
            return Err(Error::UnsupportedFormat {
                what: "attribute type",
                value: value.to_string(),
            })
        }
    })
}

/// Whether JavaScript's `if ( value )` runs; an absent field is `Null` here.
fn is_truthy(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(value) => *value,
        serde_json::Value::Number(value) => value.as_f64() != Some(0.0),
        serde_json::Value::String(value) => !value.is_empty(),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => true,
    }
}

fn attribute_name(attribute: &serde_json::Value) -> String {
    attribute["name"].as_str().unwrap_or_default().to_string()
}

/// A `constants.js` value, or its default when the field is absent.
fn constant<T: Default>(
    json: &serde_json::Value,
    what: &'static str,
    from_number: fn(u32) -> Option<T>,
) -> Result<T, Error> {
    let Some(value) = json.get(what) else {
        return Ok(T::default());
    };
    value
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
        .and_then(from_number)
        .ok_or_else(|| Error::UnsupportedFormat {
            what,
            value: value.to_string(),
        })
}

/// `new Sphere().fromJSON( json )`.
fn bounding_sphere(json: &serde_json::Value) -> Result<BoundingSphere, Error> {
    let center = number_array(&json["center"])?;
    match (center.as_slice(), json["radius"].as_f64()) {
        (&[x, y, z], Some(radius)) => Ok(BoundingSphere {
            center: Vector3::new(x, y, z),
            radius,
        }),
        _ => Err(Error::UnsupportedFormat {
            what: "boundingSphere",
            value: json.to_string(),
        }),
    }
}

/// A group's field: absent is 0, and so is `null`, which `JSON.stringify()`
/// writes for `Infinity` and three.js then draws as 0.
fn usize_or_zero(json: &serde_json::Value, what: &'static str) -> Result<usize, Error> {
    if json[what].is_null() {
        return Ok(0);
    }
    usize_field(json, what)
}

fn usize_field(json: &serde_json::Value, what: &'static str) -> Result<usize, Error> {
    json[what]
        .as_u64()
        .map(|v| v as usize)
        .ok_or_else(|| Error::UnsupportedFormat {
            what,
            value: json[what].to_string(),
        })
}

fn string_field<'a>(json: &'a serde_json::Value, what: &'static str) -> Result<&'a str, Error> {
    json[what].as_str().ok_or_else(|| Error::UnsupportedFormat {
        what,
        value: json[what].to_string(),
    })
}

fn number_array(value: &serde_json::Value) -> Result<Vec<f64>, Error> {
    value
        .as_array()
        .ok_or_else(|| Error::UnsupportedFormat {
            what: "attribute array",
            value: value.to_string(),
        })?
        .iter()
        .map(|v| {
            v.as_f64().ok_or_else(|| Error::UnsupportedFormat {
                what: "attribute value",
                value: v.to_string(),
            })
        })
        .collect()
}
