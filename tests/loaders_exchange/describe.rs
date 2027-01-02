//! The Rust half of `tests/exchange/describe.mjs`: the same JSON, made from
//! this crate's objects.

use serde_json::{json, Map, Value};
use three_rs::animation::AnimationClip;
use three_rs::core::{BufferAttribute, BufferGeometry, Object3D, ObjectRef, TypedArray};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::ColorSpace;

/// `HEAD` in `describe.mjs`.
const HEAD: usize = 6;

// FNV-1a 64 over bytes.
fn fnv1a64(bytes: impl Iterator<Item = u8>) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// An element of a typed array: its bits, with every NaN the canonical one.
pub trait Element: Copy {
    fn word(self) -> String;
    fn bytes(self) -> impl Iterator<Item = u8>;
}

macro_rules! integer_elements {
    ($($ty:ty)*) => {
        $(impl Element for $ty {
            fn word(self) -> String {
                self.to_string()
            }
            fn bytes(self) -> impl Iterator<Item = u8> {
                self.to_le_bytes().into_iter()
            }
        })*
    };
}
integer_elements!(u8 i8 u16 i16 u32 i32 u64);

macro_rules! float_elements {
    ($($ty:ty, $nan:literal;)*) => {
        $(impl Element for $ty {
            fn word(self) -> String {
                if self.is_nan() { $nan } else { self.to_bits() }.to_string()
            }
            fn bytes(self) -> impl Iterator<Item = u8> {
                if self.is_nan() { $nan } else { self.to_bits() }.to_le_bytes().into_iter()
            }
        })*
    };
}
float_elements! {
    f32, 0x7fc0_0000;
    f64, 0x7ff8_0000_0000_0000;
}

pub fn array<T: Element>(values: &[T]) -> Value {
    json!({
        "count": values.len(),
        "hash": fnv1a64(values.iter().flat_map(|v| v.bytes())),
        "head": values.iter().take(HEAD).map(|v| v.word()).collect::<Vec<_>>(),
    })
}

/// A `Float32Array` of `values`.
fn f32_array(values: &[f64]) -> Value {
    array(&values.iter().map(|&v| v as f32).collect::<Vec<_>>())
}

pub fn number(v: f64) -> Value {
    if v.is_finite() {
        json!(v)
    } else if v.is_nan() {
        json!("NaN")
    } else if v > 0.0 {
        json!("Infinity")
    } else {
        json!("-Infinity")
    }
}

pub fn numbers(values: &[f64]) -> Value {
    values.iter().copied().map(number).collect()
}

pub fn attribute(a: &BufferAttribute) -> Value {
    let (name, array) = match &*a.data() {
        TypedArray::F32(v) => ("Float32Array", array(v)),
        TypedArray::U8(v) => ("Uint8Array", array(v)),
        TypedArray::U8Clamped(v) => ("Uint8ClampedArray", array(v)),
        TypedArray::U16(v) => ("Uint16Array", array(v)),
        TypedArray::U32(v) => ("Uint32Array", array(v)),
        TypedArray::I32(v) => ("Int32Array", array(v)),
        other => panic!("no loader here makes a {other:?}"),
    };
    json!({ "type": name, "itemSize": a.item_size, "normalized": a.normalized, "array": array })
}

pub fn geometry(g: &BufferGeometry) -> Value {
    let attributes: Map<String, Value> = g
        .attributes()
        .map(|(name, a)| (name.to_string(), attribute(a)))
        .collect();
    let morph_attributes: Map<String, Value> = g
        .morph_attributes()
        .map(|(name, list)| (name.to_string(), list.iter().map(attribute).collect()))
        .collect();
    let index = g.index.as_ref().map(|index| {
        let words: Vec<u32> = (0..index.count()).map(|i| index.get_x(i) as u32).collect();
        array(&words)
    });
    let groups = g.groups.iter();
    json!({
        "attributes": attributes,
        "index": index,
        "groups": groups.map(|g| json!([g.start, g.count, g.material_index])).collect::<Vec<_>>(),
        "morphAttributes": morph_attributes,
    })
}

fn material(m: &MeshBasicNodeMaterial) -> Value {
    json!({
        "name": m.name,
        "color": m.color.get_hex(ColorSpace::Srgb),
        "vertexColors": m.vertex_colors,
    })
}

/// `[ o.material ].flat()`.
pub fn materials(o: &Object3D) -> impl Iterator<Item = &MeshBasicNodeMaterial> {
    let list = o.mesh().map_or(&[][..], |mesh| &mesh.materials);
    let single = o.material().filter(|_| list.is_empty());
    list.iter().chain(single)
}

pub fn object(o: &ObjectRef) -> Value {
    let children: Vec<Value> = o.children().iter().map(object).collect();
    let o = o.borrow();
    let (p, q, s) = (o.position, o.quaternion, o.scale);
    let mut out = json!({
        "type": o.object_type,
        "name": o.name,
        "position": numbers(&[p.x, p.y, p.z]),
        "quaternion": numbers(&[q.x, q.y, q.z, q.w]),
        "scale": numbers(&[s.x, s.y, s.z]),
        "children": children,
    });
    if let Some(g) = o.geometry() {
        out["geometry"] = geometry(g);
        out["materials"] = materials(&o).map(material).collect();
    }
    out
}

pub fn clip(c: &AnimationClip) -> Value {
    let tracks = c.tracks.iter().map(|t| {
        json!({
            "name": t.name,
            "type": t.value_type().value_type_name(),
            "times": f32_array(&t.times),
            "values": f32_array(&t.values),
        })
    });
    json!({
        "name": c.name,
        "duration": number(c.duration),
        "tracks": tracks.collect::<Vec<_>>(),
    })
}
