//! Port of `three.js/src/loaders/MaterialLoader.js` and the
//! `Material.fromJSON()` it runs: the JSON `Material.toJSON()` writes.
//!
//! Ported: the mesh materials with a kind here, `LineBasicMaterial`,
//! `LineDashedMaterial`, `PointsMaterial`, `SpriteMaterial` and `ShadowMaterial`.
//!
//! A setting with no field here that would change what is drawn is an
//! [`Error::UnsupportedFormat`] naming it, unless it holds three's default, and
//! so is a type the port lacks, for which three warns and returns a bare
//! `Material`. `uuid`, `name` and `userData` are dropped, as nothing here holds
//! them, and so are the settings `WebGPURenderer` itself never reads
//! (`linecap`, `dithering`, …). `registerMaterial()` is left out: there are no
//! material classes to register.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::json_fields::*;
use super::loader::{parse_json, LoaderSettings};
use crate::error::Error;
use crate::materials::{
    BlendEquation, BlendFactor, Blending, DepthFunc, MaterialKind, MeshBasicNodeMaterial,
    NormalMapType, Side, StencilFunc, StencilOp,
};
use crate::math::{Color, Vector2};
use crate::textures::Texture;

/// `new MaterialLoader()`.
#[derive(Debug, Clone, Default)]
pub struct MaterialLoader {
    pub(super) settings: LoaderSettings,
    textures: HashMap<String, Texture>,
}

impl MaterialLoader {
    /// `new MaterialLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.setTextures( value )`: the textures a material's JSON names, by
    /// uuid. One it names that is not here is no texture, as in three.
    pub fn set_textures(&mut self, textures: HashMap<String, Texture>) -> &mut Self {
        self.textures = textures;
        self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<MeshBasicNodeMaterial, Error> {
        self.settings.load_with(path.as_ref(), |path, bytes| {
            self.parse(&parse_json(path, &bytes)?)
        })
    }

    /// `MaterialLoader.createMaterialFromType( type )`: the class's defaults,
    /// that `fromJSON()` then writes over.
    pub fn create_material_from_type(kind: &str) -> Result<MeshBasicNodeMaterial, Error> {
        let white = Color::from_hex(0xffffff);
        Ok(match kind {
            "MeshBasicMaterial" => MeshBasicNodeMaterial::new(),
            "MeshPhongMaterial" => MeshBasicNodeMaterial::phong(white),
            "MeshLambertMaterial" => MeshBasicNodeMaterial::lambert(white),
            "MeshToonMaterial" => MeshBasicNodeMaterial::toon(white, None),
            "MeshMatcapMaterial" => MeshBasicNodeMaterial::matcap(white, None),
            "MeshStandardMaterial" => MeshBasicNodeMaterial::standard(white, 1.0, 0.0),
            "MeshPhysicalMaterial" => MeshBasicNodeMaterial::physical(white, 1.0, 0.0),
            "MeshNormalMaterial" => MeshBasicNodeMaterial::normal(),
            "LineBasicMaterial" => MeshBasicNodeMaterial::line(white),
            "LineDashedMaterial" => MeshBasicNodeMaterial::line_dashed(white),
            // `PointsNodeMaterial` is transparent, which `PointsMaterial` is not
            // and overwrites.
            "PointsMaterial" => MeshBasicNodeMaterial {
                transparent: false,
                ..MeshBasicNodeMaterial::points()
            },
            "SpriteMaterial" => MeshBasicNodeMaterial::sprite(),
            "ShadowMaterial" => MeshBasicNodeMaterial::shadow(Color::from_hex(0x000000), 1.0),
            _ => return Err(unsupported("material type", &Value::from(kind))),
        })
    }

    /// `loader.parse( json )`: `material.fromJSON( json, textures )`, in its
    /// order.
    pub fn parse(&self, json: &Value) -> Result<MeshBasicNodeMaterial, Error> {
        let mut m = Self::create_material_from_type(json["type"].as_str().unwrap_or_default())?;

        // `if ( json.key !== undefined ) this.field = json.key`
        macro_rules! set {
        ($read:ident: $($field:ident = $key:literal),* $(,)?) => {
            $(if let Some(value) = $read(json, $key)? {
                m.$field = value;
            })*
        };
    }
        // `this.field = textures[ json.key ] || null`
        macro_rules! maps {
        ($($field:ident = $key:literal),* $(,)?) => {
            $(if let Some(uuid) = get(json, $key) {
                m.$field = uuid.as_str().and_then(|uuid| self.textures.get(uuid)).cloned();
            })*
        };
    }

        check_material_fields(json)?;

        set!(color:
            color = "color",
            sheen_color = "sheenColor",
            emissive = "emissive",
            specular = "specular",
            specular_color = "specularColor",
            attenuation_color = "attenuationColor",
        );
        set!(number:
            polygon_offset_factor = "polygonOffsetFactor",
            polygon_offset_units = "polygonOffsetUnits",
            roughness = "roughness",
            metalness = "metalness",
            sheen = "sheen",
            sheen_roughness = "sheenRoughness",
            retroreflectivity = "retroreflectivity",
            dispersion = "dispersion",
            specular_intensity = "specularIntensity",
            shininess = "shininess",
            clearcoat = "clearcoat",
            clearcoat_roughness = "clearcoatRoughness",
            diffuse_roughness = "diffuseRoughness",
            iridescence = "iridescence",
            iridescence_ior = "iridescenceIOR",
            iridescence_thickness_minimum = "iridescenceThicknessMinimum",
            iridescence_thickness_maximum = "iridescenceThicknessMaximum",
            transmission = "transmission",
            thickness = "thickness",
            attenuation_distance = "attenuationDistance",
            anisotropy = "anisotropy",
            anisotropy_rotation = "anisotropyRotation",
            opacity = "opacity",
            alpha_test = "alphaTest",
            rotation = "rotation",
            linewidth = "linewidth",
            scale = "scale",
            dash_size = "dashSize",
            gap_size = "gapSize",
            size = "size",
            bump_scale = "bumpScale",
            displacement_scale = "displacementScale",
            displacement_bias = "displacementBias",
            emissive_intensity = "emissiveIntensity",
            refraction_ratio = "refractionRatio",
            light_map_intensity = "lightMapIntensity",
            ao_map_intensity = "aoMapIntensity",
        );
        if let Some([minimum, maximum]) = array(json, "iridescenceThicknessRange")? {
            // deprecated upstream since r187
            m.iridescence_thickness_minimum = minimum;
            m.iridescence_thickness_maximum = maximum;
        }
        // An infinite distance is serialized as null.
        if json.get("attenuationDistance") == Some(&Value::Null) {
            m.attenuation_distance = f64::INFINITY;
        }

        set!(boolean:
            polygon_offset = "polygonOffset",
            fog = "fog",
            flat_shading = "flatShading",
            transparent = "transparent",
            alpha_hash = "alphaHash",
            depth_test = "depthTest",
            depth_write = "depthWrite",
            color_write = "colorWrite",
            stencil_write = "stencilWrite",
            wireframe = "wireframe",
            alpha_to_coverage = "alphaToCoverage",
            premultiplied_alpha = "premultipliedAlpha",
            force_single_pass = "forceSinglePass",
            visible = "visible",
            size_attenuation = "sizeAttenuation",
        );
        match get(json, "vertexColors") {
            None => {}
            // `NoColors`, `FaceColors` and `VertexColors`, before r114
            Some(Value::Number(n)) => m.vertex_colors = n.as_f64() > Some(0.0),
            Some(_) => m.vertex_colors = boolean(json, "vertexColors")?.unwrap_or(false),
        }

        use {
            BlendEquation as Eq, BlendFactor as F, DepthFunc as D, StencilFunc as S,
            StencilOp as Op,
        };
        const BLENDING: [(u64, Blending); 6] = [
            (0, Blending::No),
            (1, Blending::Normal),
            (2, Blending::Additive),
            (3, Blending::Subtractive),
            (4, Blending::Multiply),
            (5, Blending::Custom),
        ];
        const SIDE: [(u64, Side); 3] = [(0, Side::Front), (1, Side::Back), (2, Side::Double)];
        const NORMAL_MAP: [(u64, NormalMapType); 2] = [
            (0, NormalMapType::TangentSpace),
            (1, NormalMapType::ObjectSpace),
        ];
        const DEPTH: [(u64, DepthFunc); 8] = [
            (0, D::Never),
            (1, D::Always),
            (2, D::Less),
            (3, D::LessEqual),
            (4, D::Equal),
            (5, D::GreaterEqual),
            (6, D::Greater),
            (7, D::NotEqual),
        ];
        const FACTOR: [(u64, BlendFactor); 15] = [
            (200, F::Zero),
            (201, F::One),
            (202, F::SrcColor),
            (203, F::OneMinusSrcColor),
            (204, F::SrcAlpha),
            (205, F::OneMinusSrcAlpha),
            (206, F::DstAlpha),
            (207, F::OneMinusDstAlpha),
            (208, F::DstColor),
            (209, F::OneMinusDstColor),
            (210, F::SrcAlphaSaturate),
            (211, F::ConstantColor),
            (212, F::OneMinusConstantColor),
            (213, F::ConstantAlpha),
            (214, F::OneMinusConstantAlpha),
        ];
        const EQUATION: [(u64, BlendEquation); 5] = [
            (100, Eq::Add),
            (101, Eq::Subtract),
            (102, Eq::ReverseSubtract),
            (103, Eq::Min),
            (104, Eq::Max),
        ];
        const STENCIL_FUNC: [(u64, StencilFunc); 8] = [
            (512, S::Never),
            (513, S::Less),
            (514, S::Equal),
            (515, S::LessEqual),
            (516, S::Greater),
            (517, S::NotEqual),
            (518, S::GreaterEqual),
            (519, S::Always),
        ];
        const STENCIL_OP: [(u64, StencilOp); 8] = [
            (0, Op::Zero),
            (7680, Op::Keep),
            (7681, Op::Replace),
            (7682, Op::Increment),
            (7683, Op::Decrement),
            (34055, Op::IncrementWrap),
            (34056, Op::DecrementWrap),
            (5386, Op::Invert),
        ];
        macro_rules! constants {
        ($($field:ident = $key:literal in $table:ident),* $(,)?) => {
            $(if let Some(value) = constant(json, $key, &$table)? {
                m.$field = value.into();
            })*
        };
    }
        constants!(
            blending = "blending" in BLENDING,
            side = "side" in SIDE,
            normal_map_type = "normalMapType" in NORMAL_MAP,
            depth_func = "depthFunc" in DEPTH,
            blend_src = "blendSrc" in FACTOR,
            blend_dst = "blendDst" in FACTOR,
            blend_equation = "blendEquation" in EQUATION,
            blend_src_alpha = "blendSrcAlpha" in FACTOR,
            blend_dst_alpha = "blendDstAlpha" in FACTOR,
            blend_equation_alpha = "blendEquationAlpha" in EQUATION,
            stencil_func = "stencilFunc" in STENCIL_FUNC,
            stencil_fail = "stencilFail" in STENCIL_OP,
            stencil_z_fail = "stencilZFail" in STENCIL_OP,
            stencil_z_pass = "stencilZPass" in STENCIL_OP,
        );
        if let Some(mask) = number(json, "stencilWriteMask")? {
            m.stencil_write_mask = mask as u32;
        }
        if let Some(reference) = number(json, "stencilRef")? {
            m.stencil_ref = reference as u32;
        }
        if let Some(mask) = number(json, "stencilFuncMask")? {
            m.stencil_func_mask = mask as u32;
        }

        if let Some(reflectivity) = number(json, "reflectivity")? {
            if m.kind == MaterialKind::Physical {
                // `MeshPhysicalMaterial`'s setter: its reflectivity is its ior.
                m.ior = (1.0 + 0.4 * reflectivity) / (1.0 - 0.4 * reflectivity);
            } else {
                m.reflectivity = reflectivity;
            }
        }

        maps!(
            map = "map",
            matcap = "matcap",
            alpha_map = "alphaMap",
            bump_map = "bumpMap",
            normal_map = "normalMap",
            displacement_map = "displacementMap",
            roughness_map = "roughnessMap",
            metalness_map = "metalnessMap",
            emissive_map = "emissiveMap",
            specular_map = "specularMap",
            specular_color_map = "specularColorMap",
            specular_intensity_map = "specularIntensityMap",
            diffuse_roughness_map = "diffuseRoughnessMap",
            sheen_color_map = "sheenColorMap",
            sheen_roughness_map = "sheenRoughnessMap",
            light_map = "lightMap",
            ao_map = "aoMap",
            gradient_map = "gradientMap",
            clearcoat_map = "clearcoatMap",
            clearcoat_roughness_map = "clearcoatRoughnessMap",
            clearcoat_normal_map = "clearcoatNormalMap",
            iridescence_thickness_map = "iridescenceThicknessMap",
            transmission_map = "transmissionMap",
            thickness_map = "thicknessMap",
            anisotropy_map = "anisotropyMap",
        );
        match get(json, "normalScale") {
            None => {}
            // the Blender exporter's scalar, three.js issue 7459
            Some(Value::Number(n)) => {
                let scale = n.as_f64().unwrap_or(1.0);
                m.normal_scale = Vector2::new(scale, scale);
            }
            Some(_) => set!(vector2: normal_scale = "normalScale"),
        }
        set!(vector2: clearcoat_normal_scale = "clearcoatNormalScale");

        Ok(m)
    }
}

/// The settings `fromJSON()` reads that no field here holds: an error unless
/// they hold the default. The ones `WebGPURenderer` never reads
/// (`wireframeLinewidth`, `linecap`, `linejoin`, `dithering`, …) and the ones
/// that only qualify a rejected one (`combine`, `envMapIntensity`,
/// `clipShadows`, …) are not listed.
fn check_material_fields(json: &Value) -> Result<(), Error> {
    for key in ["envMap", "iridescenceMap", "shadowSide"] {
        if let Some(value) = get(json, key) {
            return Err(unsupported(key, value));
        }
    }
    for key in ["blendColor", "blendAlpha"] {
        if number(json, key)?.is_some_and(|value| value != 0.0) {
            return Err(unsupported(key, &json[key]));
        }
    }
    for (key, default) in [("allowOverride", true), ("toneMapped", true)] {
        if boolean(json, key)?.is_some_and(|value| value != default) {
            return Err(unsupported(key, &json[key]));
        }
    }
    if !list(json, "clippingPlanes").is_empty() {
        return Err(unsupported("clippingPlanes", &json["clippingPlanes"]));
    }
    Ok(())
}
