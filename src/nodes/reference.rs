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

use crate::core::Object3D;
use crate::lights::LightObject;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, Matrix4, Vector2, Vector3};
use crate::textures::Texture;

/// The value at the end of a property path.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ReferenceValue {
    /// A number, boolean, vector, colour or matrix as its components.
    Components(Vec<f64>),
    /// A JavaScript array, one entry per element.
    Array(Vec<Vec<f64>>),
    /// A texture.
    Texture(Texture),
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

fn vector2(v: Vector2, rest: Option<&str>) -> Option<ReferenceValue> {
    select(vec![v.x, v.y], "xy", rest)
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
        let (name, rest) = split(path);
        match name {
            "color" => return color(self.color, rest),
            "specular" => return color(self.specular, rest),
            "emissive" => return color(self.emissive, rest),
            "sheenColor" => return color(self.sheen_color, rest),
            "specularColor" => return color(self.specular_color, rest),
            "attenuationColor" => return color(self.attenuation_color, rest),
            "normalScale" => return vector2(self.normal_scale, rest),
            "clearcoatNormalScale" => return vector2(self.clearcoat_normal_scale, rest),
            _ if rest.is_some() => return None,
            _ => {}
        }
        if let Some((_, map)) = material_textures(self).find(|(key, _)| *key == name) {
            return Some(ReferenceValue::Texture(map.clone()));
        }
        Some(match name {
            "flatShading" => flag(self.flat_shading),
            "vertexColors" => flag(self.vertex_colors),
            "transparent" => flag(self.transparent),
            "wireframe" => flag(self.wireframe),
            "premultipliedAlpha" => flag(self.premultiplied_alpha),
            "alphaHash" => flag(self.alpha_hash),
            "sizeAttenuation" => flag(self.size_attenuation),
            "worldUnits" => flag(self.world_units),
            "dashed" => flag(self.dashed),
            "iridescenceThicknessRange" => ReferenceValue::Array(
                self.iridescence_thickness_range
                    .iter()
                    .map(|&v| vec![v])
                    .collect(),
            ),
            _ => scalar(material_number(self, name)?),
        })
    }
}

fn material_number(m: &MeshBasicNodeMaterial, name: &str) -> Option<f64> {
    Some(match name {
        "opacity" => m.opacity,
        "alphaTest" => m.alpha_test,
        "reflectivity" => m.reflectivity,
        "refractionRatio" => m.refraction_ratio,
        "envMapIntensity" => m.env_map_intensity,
        "shininess" => m.shininess,
        "emissiveIntensity" => m.emissive_intensity,
        "metalness" => m.metalness,
        "roughness" => m.roughness,
        "aoMapIntensity" => m.ao_map_intensity,
        "lightMapIntensity" => m.light_map_intensity,
        "displacementScale" => m.displacement_scale,
        "displacementBias" => m.displacement_bias,
        "dispersion" => m.dispersion,
        "diffuseRoughness" => m.diffuse_roughness,
        "retroreflectivity" => m.retroreflectivity,
        "polygonOffsetFactor" => m.polygon_offset_factor,
        "polygonOffsetUnits" => m.polygon_offset_units,
        "bumpScale" => m.bump_scale,
        "clearcoat" => m.clearcoat,
        "clearcoatRoughness" => m.clearcoat_roughness,
        "sheen" => m.sheen,
        "sheenRoughness" => m.sheen_roughness,
        "ior" => m.ior,
        "specularIntensity" => m.specular_intensity,
        "anisotropy" => m.anisotropy,
        "anisotropyRotation" => m.anisotropy_rotation,
        "iridescence" => m.iridescence,
        "iridescenceIOR" => m.iridescence_ior,
        "transmission" => m.transmission,
        "thickness" => m.thickness,
        "attenuationDistance" => m.attenuation_distance,
        "size" => m.size,
        "rotation" => m.rotation,
        "linewidth" => m.linewidth,
        "scale" => m.scale,
        "dashSize" => m.dash_size,
        "gapSize" => m.gap_size,
        "dashOffset" => m.dash_offset,
        _ => return None,
    })
}

/// The 2D maps `material` has set, by three's property name — what a texture
/// `materialReference()` finds on the material being built.
pub(crate) fn material_textures(
    material: &MeshBasicNodeMaterial,
) -> impl Iterator<Item = (&'static str, &Texture)> {
    let m = material;
    [
        ("map", &m.map),
        ("alphaMap", &m.alpha_map),
        ("roughnessMap", &m.roughness_map),
        ("metalnessMap", &m.metalness_map),
        ("emissiveMap", &m.emissive_map),
        ("gradientMap", &m.gradient_map),
        ("aoMap", &m.ao_map),
        ("lightMap", &m.light_map),
        ("specularMap", &m.specular_map),
        ("displacementMap", &m.displacement_map),
        ("matcap", &m.matcap),
        ("sheenColorMap", &m.sheen_color_map),
        ("sheenRoughnessMap", &m.sheen_roughness_map),
        ("diffuseRoughnessMap", &m.diffuse_roughness_map),
        ("specularIntensityMap", &m.specular_intensity_map),
        ("bumpMap", &m.bump_map),
        ("normalMap", &m.normal_map),
        ("clearcoatMap", &m.clearcoat_map),
        ("clearcoatRoughnessMap", &m.clearcoat_roughness_map),
        ("clearcoatNormalMap", &m.clearcoat_normal_map),
        ("specularColorMap", &m.specular_color_map),
        ("anisotropyMap", &m.anisotropy_map),
        ("iridescenceMap", &m.iridescence_map),
        ("iridescenceThicknessMap", &m.iridescence_thickness_map),
        ("transmissionMap", &m.transmission_map),
        ("thicknessMap", &m.thickness_map),
    ]
    .into_iter()
    .filter_map(|(name, map)| Some((name, map.as_ref()?)))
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
    pub(crate) const COUNT: usize = Self::SortObjects as usize + 1;

    /// The property three spells `name`.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "toneMappingExposure" => Self::ToneMappingExposure,
            "autoClear" => Self::AutoClear,
            "autoClearColor" => Self::AutoClearColor,
            "autoClearDepth" => Self::AutoClearDepth,
            "opaque" => Self::Opaque,
            "transparent" => Self::Transparent,
            "sortObjects" => Self::SortObjects,
            _ => return None,
        })
    }
}

/// Every [`RendererProperty`]'s value for one draw, indexed by the property.
pub(crate) type RendererProperties = [f64; RendererProperty::COUNT];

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
        assert_eq!(components(&material, "opacity"), [0.5]);
        assert_eq!(components(&material, "normalScale.y"), [1.0]);
        assert!(material.reference_value("map").is_none());
    }
}
