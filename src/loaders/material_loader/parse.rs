//! Material.fromJSON field conversions.

use super::{constants, LoadedMaterial, MaterialLoader};
use crate::materials::MaterialKind;
use crate::math::{Color, Euler, EulerOrder, Vector2};
use crate::nodes::TextureSource;
use crate::Error;
use serde_json::Value;

fn invalid(field: &str) -> Error {
    Error::Material {
        reason: format!("invalid or unsupported field {field}"),
    }
}

impl MaterialLoader {
    /// Parse one material. Missing UUID references resolve to None. Invalid
    /// values and unrepresentable settings return a field-specific error.
    pub fn parse(&self, json: &Value) -> Result<LoadedMaterial, Error> {
        let kind = json["type"].as_str().ok_or_else(|| invalid("type"))?;
        let mut m = Self::create_material_from_type(kind)?;
        let mut uuid = None;
        let mut user_data = serde_json::json!({});
        for (key, v) in json.as_object().ok_or_else(|| invalid("material"))? {
            let bad = || invalid(key);
            let number = || v.as_f64().ok_or_else(bad);
            let boolean = || v.as_bool().ok_or_else(bad);
            let integer = || {
                v.as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(bad)
            };
            let string = || v.as_str().ok_or_else(bad);
            let pair = || serde_json::from_value::<[f64; 2]>(v.clone()).map_err(|_| bad());
            let source = || -> Result<_, Error> {
                if v.is_null() {
                    Ok(None)
                } else {
                    Ok(self.textures.get(string()?))
                }
            };
            let texture = || match source()? {
                None => Ok(None),
                Some(TextureSource::Texture2D(t)) => Ok(Some(t.clone())),
                _ => Err(bad()),
            };
            match key.as_str() {
                "metadata" | "type" | "images" | "textures" => (),
                "uuid" => uuid = Some(string()?.to_owned()),
                "name" => m.name = string()?.to_owned().into(),
                "userData" => user_data = v.clone(),
                "vertexColors" => {
                    m.vertex_colors = match v.as_f64() {
                        Some(n) => n > 0.0,
                        None => boolean()?,
                    }
                }
                "reflectivity" => {
                    m.reflectivity = number()?;
                    if m.kind == MaterialKind::Physical {
                        // MeshPhysicalMaterial.reflectivity setter.
                        let ratio = 0.4 * m.reflectivity;
                        m.ior = (1.0 + ratio) / (1.0 - ratio);
                        m.reflectivity = m.reflectivity.clamp(0.0, 1.0);
                    }
                }
                // JSON.stringify turns the unbounded default into null.
                "attenuationDistance" if v.is_null() => (),
                "normalScale" if v.is_number() => {
                    m.normal_scale = Vector2::new(number()?, number()?)
                }
                "normalScale" => {
                    let [x, y] = pair()?;
                    m.normal_scale = Vector2::new(x, y);
                }
                "clearcoatNormalScale" => {
                    let [x, y] = pair()?;
                    m.clearcoat_normal_scale = Vector2::new(x, y);
                }
                "iridescenceThicknessRange" => m.iridescence_thickness_range = pair()?,
                "envMap" => {
                    m.env_map = match source()? {
                        None => None,
                        Some(TextureSource::Cube(t)) => Some(t.clone()),
                        Some(TextureSource::Texture2D(t))
                            if matches!(
                                m.kind,
                                MaterialKind::Standard | MaterialKind::Physical
                            ) =>
                        {
                            m.equirect_env_map = Some(t.clone());
                            None
                        }
                        _ => return Err(bad()),
                    }
                }
                "envMapRotation" => m.env_map_rotation = rotation(v).ok_or_else(bad)?,
                "color" => m.color = Color::from_hex(integer()?),
                "roughness" => m.roughness = number()?,
                "metalness" => m.metalness = number()?,
                "sheen" => m.sheen = number()?,
                "sheenColor" => m.sheen_color = Color::from_hex(integer()?),
                "sheenRoughness" => m.sheen_roughness = number()?,
                "emissive" => m.emissive = Color::from_hex(integer()?),
                "specular" => m.specular = Color::from_hex(integer()?),
                "specularIntensity" => m.specular_intensity = number()?,
                "specularColor" => m.specular_color = Color::from_hex(integer()?),
                "shininess" => m.shininess = number()?,
                "clearcoat" => m.clearcoat = number()?,
                "clearcoatRoughness" => m.clearcoat_roughness = number()?,
                "diffuseRoughness" => m.diffuse_roughness = number()?,
                "dispersion" => m.dispersion = number()?,
                "retroreflectivity" => m.retroreflectivity = number()?,
                "iridescence" => m.iridescence = number()?,
                "iridescenceIOR" => m.iridescence_ior = number()?,
                "transmission" => m.transmission = number()?,
                "thickness" => m.thickness = number()?,
                "attenuationDistance" => m.attenuation_distance = number()?,
                "attenuationColor" => m.attenuation_color = Color::from_hex(integer()?),
                "anisotropy" => m.anisotropy = number()?,
                "anisotropyRotation" => m.anisotropy_rotation = number()?,
                "fog" => m.fog = boolean()?,
                "flatShading" => m.flat_shading = boolean()?,
                "blending" => m.blending = constants::blending(integer()?).ok_or_else(bad)?,
                "combine" => m.combine = constants::combine(integer()?).ok_or_else(bad)?,
                "side" => m.side = constants::side(integer()?).ok_or_else(bad)?,
                "shadowSide" => {
                    m.shadow_side = if v.is_null() {
                        None
                    } else {
                        Some(constants::side(integer()?).ok_or_else(bad)?)
                    }
                }
                "opacity" => m.opacity = number()?,
                "transparent" => m.transparent = boolean()?,
                "alphaTest" => m.alpha_test = number()?,
                "alphaHash" => m.alpha_hash = boolean()?,
                "depthFunc" => m.depth_func = constants::depth_func(integer()?).ok_or_else(bad)?,
                "depthTest" => m.depth_test = boolean()?,
                "depthWrite" => m.depth_write = boolean()?,
                "colorWrite" => m.color_write = boolean()?,
                "blendSrc" => m.blend_src = constants::blend_factor(integer()?).ok_or_else(bad)?,
                "blendDst" => m.blend_dst = constants::blend_factor(integer()?).ok_or_else(bad)?,
                "blendEquation" => {
                    m.blend_equation = constants::blend_equation(integer()?).ok_or_else(bad)?
                }
                "blendSrcAlpha" => {
                    m.blend_src_alpha = if v.is_null() {
                        None
                    } else {
                        Some(constants::blend_factor(integer()?).ok_or_else(bad)?)
                    }
                }
                "blendDstAlpha" => {
                    m.blend_dst_alpha = if v.is_null() {
                        None
                    } else {
                        Some(constants::blend_factor(integer()?).ok_or_else(bad)?)
                    }
                }
                "blendEquationAlpha" => {
                    m.blend_equation_alpha = if v.is_null() {
                        None
                    } else {
                        Some(constants::blend_equation(integer()?).ok_or_else(bad)?)
                    }
                }
                "stencilWriteMask" => m.stencil_write_mask = integer()?,
                "stencilFunc" => {
                    m.stencil_func = constants::stencil_func(integer()?).ok_or_else(bad)?
                }
                "stencilRef" => m.stencil_ref = integer()?,
                "stencilFuncMask" => m.stencil_func_mask = integer()?,
                "stencilFail" => {
                    m.stencil_fail = constants::stencil_op(integer()?).ok_or_else(bad)?
                }
                "stencilZFail" => {
                    m.stencil_z_fail = constants::stencil_op(integer()?).ok_or_else(bad)?
                }
                "stencilZPass" => {
                    m.stencil_z_pass = constants::stencil_op(integer()?).ok_or_else(bad)?
                }
                "stencilWrite" => m.stencil_write = boolean()?,
                "wireframe" => m.wireframe = boolean()?,
                "rotation" => m.rotation = number()?,
                "linewidth" => m.linewidth = number()?,
                "dashSize" => m.dash_size = number()?,
                "gapSize" => m.gap_size = number()?,
                "scale" => m.scale = number()?,
                "polygonOffset" => m.polygon_offset = boolean()?,
                "polygonOffsetFactor" => m.polygon_offset_factor = number()?,
                "polygonOffsetUnits" => m.polygon_offset_units = number()?,
                "alphaToCoverage" => m.alpha_to_coverage = boolean()?,
                "premultipliedAlpha" => m.premultiplied_alpha = boolean()?,
                "forceSinglePass" => m.force_single_pass = boolean()?,
                "visible" => m.visible = boolean()?,
                "size" => m.size = number()?,
                "sizeAttenuation" => m.size_attenuation = boolean()?,
                "map" => m.map = texture()?,
                "matcap" => m.matcap = texture()?,
                "alphaMap" => m.alpha_map = texture()?,
                "bumpMap" => m.bump_map = texture()?,
                "bumpScale" => m.bump_scale = number()?,
                "normalMap" => m.normal_map = texture()?,
                "normalMapType" => {
                    m.normal_map_type = constants::normal_map_type(integer()?).ok_or_else(bad)?
                }
                "displacementMap" => m.displacement_map = texture()?,
                "displacementScale" => m.displacement_scale = number()?,
                "displacementBias" => m.displacement_bias = number()?,
                "roughnessMap" => m.roughness_map = texture()?,
                "metalnessMap" => m.metalness_map = texture()?,
                "emissiveMap" => m.emissive_map = texture()?,
                "emissiveIntensity" => m.emissive_intensity = number()?,
                "specularMap" => m.specular_map = texture()?,
                "specularIntensityMap" => m.specular_intensity_map = texture()?,
                "specularColorMap" => m.specular_color_map = texture()?,
                "envMapIntensity" => m.env_map_intensity = number()?,
                "refractionRatio" => m.refraction_ratio = number()?,
                "lightMap" => m.light_map = texture()?,
                "lightMapIntensity" => m.light_map_intensity = number()?,
                "aoMap" => m.ao_map = texture()?,
                "aoMapIntensity" => m.ao_map_intensity = number()?,
                "gradientMap" => m.gradient_map = texture()?,
                "clearcoatMap" => m.clearcoat_map = texture()?,
                "clearcoatRoughnessMap" => m.clearcoat_roughness_map = texture()?,
                "clearcoatNormalMap" => m.clearcoat_normal_map = texture()?,
                "diffuseRoughnessMap" => m.diffuse_roughness_map = texture()?,
                "iridescenceThicknessMap" => m.iridescence_thickness_map = texture()?,
                "transmissionMap" => m.transmission_map = texture()?,
                "thicknessMap" => m.thickness_map = texture()?,
                "anisotropyMap" => m.anisotropy_map = texture()?,
                "sheenColorMap" => m.sheen_color_map = texture()?,
                "sheenRoughnessMap" => m.sheen_roughness_map = texture()?,
                // Material.toJSON writes these even at their default values.
                "dithering" => m.dithering = boolean()?,
                "clipIntersection" => m.clip_intersection = boolean()?,
                "clipShadows" => m.clip_shadows = boolean()?,
                "allowOverride" => m.allow_override = boolean()?,
                "toneMapped" => m.tone_mapped = boolean()?,
                "blendColor" => m.blend_color = Color::from_hex(integer()?),
                "blendAlpha" => m.blend_alpha = number()?,
                "wireframeLinewidth" if number()? == 1.0 => (),
                "linecap" | "linejoin" | "wireframeLinecap" | "wireframeLinejoin"
                    if string()? == "round" => {}
                "depthPacking" if integer()? == BASIC_DEPTH_PACKING => (),
                _ => return Err(bad()),
            }
        }
        if let Some(value) = &uuid {
            m.object.set_uuid(value.clone());
        }
        m.user_data = std::rc::Rc::new(user_data.clone());
        Ok(LoadedMaterial {
            material_type: kind.to_owned(),
            uuid,
            user_data,
            material: m,
        })
    }
}

const BASIC_DEPTH_PACKING: u32 = 3200;

pub(in crate::loaders) fn rotation(v: &Value) -> Option<Euler> {
    let values = v.as_array()?;
    let order = match values.as_slice() {
        [_, _, _] => EulerOrder::XYZ,
        [_, _, _, order] => match order.as_str()? {
            "XYZ" => EulerOrder::XYZ,
            "XZY" => EulerOrder::XZY,
            "YXZ" => EulerOrder::YXZ,
            "YZX" => EulerOrder::YZX,
            "ZXY" => EulerOrder::ZXY,
            "ZYX" => EulerOrder::ZYX,
            _ => return None,
        },
        _ => return None,
    };
    Some(Euler::new_with_order(
        values[0].as_f64()?,
        values[1].as_f64()?,
        values[2].as_f64()?,
        order,
    ))
}
