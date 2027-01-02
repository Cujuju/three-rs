//! What a `ReferenceNode` reads — `src/nodes/accessors/ReferenceNode.js`'s
//! `getValueFromReference()`, a walk down a dotted property path.
//!
//! JavaScript walks any object by name. Rust cannot, so an object a reference
//! may name implements [`ReferenceObject`], which answers a whole path in
//! three's spelling. The crate implements it for [`Object3D`] (with its light,
//! material and morph influences), for [`MeshBasicNodeMaterial`], and for
//! [`serde_json::Value`], which stands for a plain JavaScript object.

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::{Object3D, ObjectRef};
use crate::lights::LightObject;
use crate::materials::{MaterialValue, MeshBasicNodeMaterial};
use crate::math::{Color, Matrix4, Vector3};

/// The value at the end of a property path.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ReferenceValue {
    /// A number, boolean, vector, colour or matrix as its components.
    Components(Vec<f64>),
    /// A JavaScript array, one entry per element.
    Array(Vec<Vec<f64>>),
}

/// An object `reference()` can read a property of.
pub trait ReferenceObject {
    /// The value at `path` — `"position.x"`, `"userData.level"` — or `None`
    /// when there is no such property.
    fn reference_value(&self, path: &str) -> Option<ReferenceValue>;
}

impl<T: ReferenceObject + ?Sized> ReferenceObject for Rc<T> {
    fn reference_value(&self, path: &str) -> Option<ReferenceValue> {
        (**self).reference_value(path)
    }
}

impl<T: ReferenceObject + ?Sized> ReferenceObject for RefCell<T> {
    fn reference_value(&self, path: &str) -> Option<ReferenceValue> {
        self.borrow().reference_value(path)
    }
}

impl ReferenceObject for ObjectRef {
    fn reference_value(&self, path: &str) -> Option<ReferenceValue> {
        self.borrow().reference_value(path)
    }
}

/// `components`, or the one a trailing `.x` / `.r` names; `names` spells them
/// in order.
fn select(components: Vec<f64>, names: &str, rest: Option<&str>) -> Option<ReferenceValue> {
    let Some(rest) = rest else {
        return Some(ReferenceValue::Components(components));
    };
    let mut letters = rest.chars();
    let index = names.find(letters.next()?)?;
    if letters.next().is_some() {
        return None;
    }
    components.get(index).copied().map(scalar)
}

fn scalar(value: f64) -> ReferenceValue {
    ReferenceValue::Components(vec![value])
}

fn flag(value: bool) -> ReferenceValue {
    scalar(f64::from(u8::from(value)))
}

fn vector3(v: Vector3, rest: Option<&str>) -> Option<ReferenceValue> {
    select(vec![v.x, v.y, v.z], "xyz", rest)
}

fn color(c: Color, rest: Option<&str>) -> Option<ReferenceValue> {
    select(vec![c.r, c.g, c.b], "rgb", rest)
}

fn matrix4(m: &Matrix4, rest: Option<&str>) -> Option<ReferenceValue> {
    match rest {
        None | Some("elements") => Some(ReferenceValue::Components(m.elements.to_vec())),
        Some(_) => None,
    }
}

/// `path`'s first property and what follows its dot.
fn split(path: &str) -> (&str, Option<&str>) {
    match path.split_once('.') {
        Some((head, rest)) => (head, Some(rest)),
        None => (path, None),
    }
}

impl ReferenceObject for serde_json::Value {
    fn reference_value(&self, path: &str) -> Option<ReferenceValue> {
        let value = path.split('.').try_fold(self, |value, name| match value {
            serde_json::Value::Array(items) => items.get(name.parse::<usize>().ok()?),
            _ => value.get(name),
        })?;
        json_value(value)
    }
}

/// A JSON number, boolean or `{ x, y, … }` / `{ r, g, b }` object as
/// components; an array of those as an array.
fn json_value(value: &serde_json::Value) -> Option<ReferenceValue> {
    if let serde_json::Value::Array(items) = value {
        return items
            .iter()
            .map(json_components)
            .collect::<Option<Vec<_>>>()
            .map(ReferenceValue::Array);
    }
    json_components(value).map(ReferenceValue::Components)
}

fn json_components(value: &serde_json::Value) -> Option<Vec<f64>> {
    use serde_json::Value;
    match value {
        Value::Number(n) => Some(vec![n.as_f64()?]),
        Value::Bool(b) => Some(vec![f64::from(u8::from(*b))]),
        Value::Array(items) => items.iter().map(Value::as_f64).collect(),
        Value::Object(members) => {
            let names = if members.contains_key("r") {
                "rgb"
            } else {
                "xyzw"
            };
            let found: Vec<f64> = names
                .chars()
                .map_while(|name| members.get(name.encode_utf8(&mut [0; 4]))?.as_f64())
                .collect();
            (!found.is_empty()).then_some(found)
        }
        _ => None,
    }
}

impl ReferenceObject for Object3D {
    fn reference_value(&self, path: &str) -> Option<ReferenceValue> {
        let (name, rest) = split(path);
        match name {
            "position" => return vector3(self.position, rest),
            "scale" => return vector3(self.scale, rest),
            "up" => return vector3(self.up, rest),
            "rotation" => {
                let r = &self.rotation;
                return select(vec![r.x, r.y, r.z], "xyz", rest);
            }
            "quaternion" => {
                let q = &self.quaternion;
                return select(vec![q.x, q.y, q.z, q.w], "xyzw", rest);
            }
            "matrix" => return matrix4(&self.matrix, rest),
            "matrixWorld" => return matrix4(&self.matrix_world, rest),
            "userData" => {
                let (key, rest) = split(rest?);
                let value = self.user_data.get(key)?;
                return match rest {
                    Some(rest) => value.reference_value(rest),
                    None => json_value(value),
                };
            }
            "material" => return self.material()?.reference_value(rest?),
            _ => {}
        }
        if let Some(value) = self.light().and_then(|l| light_value(l, name, rest)) {
            return Some(value);
        }
        if rest.is_some() {
            return None;
        }
        Some(match name {
            "id" => scalar(f64::from(self.id)),
            "visible" => flag(self.visible),
            "renderOrder" => scalar(self.render_order),
            "frustumCulled" => flag(self.frustum_culled),
            "castShadow" => flag(self.cast_shadow),
            "receiveShadow" => flag(self.receive_shadow),
            "morphTargetInfluences" => ReferenceValue::Array(
                self.mesh()?
                    .morph_target_influences
                    .iter()
                    .map(|&influence| vec![influence])
                    .collect(),
            ),
            _ => return None,
        })
    }
}

fn light_value(light: &LightObject, name: &str, rest: Option<&str>) -> Option<ReferenceValue> {
    match name {
        "color" => return color(light.light.color, rest),
        "groundColor" => return color(light.ground_color, rest),
        _ if rest.is_some() => return None,
        _ => {}
    }
    Some(scalar(match name {
        "intensity" => light.light.intensity,
        "distance" => light.distance,
        "decay" => light.decay,
        "angle" => light.angle,
        "penumbra" => light.penumbra,
        "width" => light.width,
        "height" => light.height,
        _ => return None,
    }))
}

impl ReferenceObject for MeshBasicNodeMaterial {
    fn reference_value(&self, path: &str) -> Option<ReferenceValue> {
        if let Some(value) = self.reference(path) {
            return Some(ReferenceValue::Components(value.components()));
        }
        let (path, component) = path.rsplit_once('.')?;
        let value = self.reference(path)?;
        let names = match value {
            MaterialValue::Color(_) => "rgb",
            _ => "xyzw",
        };
        select(value.components(), names, Some(component))
    }
}

/// A numeric or boolean property of the renderer, for
/// [`renderer_reference`](crate::nodes::tsl::renderer_reference).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RendererProperty {
    /// `renderer.toneMappingExposure`.
    ToneMappingExposure,
    /// `renderer.autoClear`.
    AutoClear,
    /// `renderer.autoClearColor`.
    AutoClearColor,
    /// `renderer.autoClearDepth`.
    AutoClearDepth,
    /// `renderer.opaque`.
    Opaque,
    /// `renderer.transparent`.
    Transparent,
    /// `renderer.sortObjects`.
    SortObjects,
}

impl RendererProperty {
    /// How many properties there are.
    pub const COUNT: usize = Self::SortObjects as usize + 1;
}

/// Every [`RendererProperty`]'s value, indexed by the property.
pub type RendererProperties = [f64; RendererProperty::COUNT];

#[cfg(test)]
mod tests {
    use super::*;

    fn components(object: &dyn ReferenceObject, path: &str) -> Vec<f64> {
        match object.reference_value(path) {
            Some(ReferenceValue::Components(values)) => values,
            other => panic!("{path}: {other:?}"),
        }
    }

    #[test]
    fn object_paths() {
        let mut object = Object3D {
            position: Vector3::new(1.0, 2.0, 3.0),
            render_order: 4.0,
            ..Default::default()
        };
        object
            .user_data
            .insert("a".into(), serde_json::json!({ "b": [5, 6], "on": true }));
        assert_eq!(components(&object, "position"), [1.0, 2.0, 3.0]);
        assert_eq!(components(&object, "position.y"), [2.0]);
        assert_eq!(components(&object, "renderOrder"), [4.0]);
        assert_eq!(components(&object, "userData.a.b.1"), [6.0]);
        assert_eq!(components(&object, "userData.a.on"), [1.0]);
        assert_eq!(components(&object, "matrixWorld").len(), 16);
        for missing in [
            "nope",
            "position.w",
            "position.xy",
            "renderOrder.x",
            "userData",
        ] {
            assert!(object.reference_value(missing).is_none(), "{missing}");
        }
    }

    #[test]
    fn json_paths() {
        let value = serde_json::json!({
            "tint": { "r": 0.25, "g": 0.5, "b": 0.75 },
            "nested": { "offset": { "x": 1, "y": 2 } },
            "weights": [1, 2, 3],
        });
        assert_eq!(components(&value, "tint"), [0.25, 0.5, 0.75]);
        assert_eq!(components(&value, "nested.offset"), [1.0, 2.0]);
        let Some(ReferenceValue::Array(weights)) = value.reference_value("weights") else {
            panic!("weights is an array");
        };
        assert_eq!(weights, [[1.0], [2.0], [3.0]]);
    }

    #[test]
    fn material_paths() {
        let mut material = MeshBasicNodeMaterial::new();
        material.opacity = 0.5;
        material.color = Color::new(0.25, 0.5, 0.75);
        let offset = Vector3::new(1.0, 2.0, 3.0);
        material.properties.insert("offset".into(), offset.into());
        assert_eq!(components(&material, "opacity"), [0.5]);
        assert_eq!(components(&material, "color.g"), [0.5]);
        assert_eq!(components(&material, "offset.z"), [3.0]);
        assert_eq!(components(&material, "normalScale.y"), [1.0]);
        assert_eq!(material.reference_value("map"), None);
        assert_eq!(material.reference_value("opacity.y"), None);
    }
}
