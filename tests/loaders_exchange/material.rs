use std::collections::HashMap;

use serde_json::{json, Value};
use three_rs::loaders::MaterialLoader;
use three_rs::materials::{
    BlendEquation, BlendFactor, Blending, DepthFunc, MeshBasicNodeMaterial, Side, StencilFunc,
    StencilOp,
};
use three_rs::math::ColorSpace;
use three_rs::textures::Texture;
use three_rs::Error;

use crate::describe::number;
use crate::{compare, input, oracle};

/// three's number for a constant, of those the cases use.
fn constant<T: PartialEq + std::fmt::Debug>(value: T, table: &[(u32, T)]) -> Value {
    let found = table.iter().find(|(_, constant)| *constant == value);
    json!(found.unwrap_or_else(|| panic!("no number for {value:?}")).0)
}

/// The material's property by three's name.
fn property(m: &MeshBasicNodeMaterial, key: &str) -> Value {
    use {BlendEquation as Eq, BlendFactor as F, StencilOp as Op};
    const FACTORS: [(u32, F); 6] = [
        (200, F::Zero),
        (201, F::One),
        (204, F::SrcAlpha),
        (205, F::OneMinusSrcAlpha),
        (208, F::DstColor),
        (209, F::OneMinusDstColor),
    ];
    const EQUATIONS: [(u32, Eq); 3] = [(100, Eq::Add), (103, Eq::Min), (104, Eq::Max)];
    const OPERATIONS: [(u32, Op); 4] = [
        (7680, Op::Keep),
        (7681, Op::Replace),
        (34055, Op::IncrementWrap),
        (5386, Op::Invert),
    ];
    let factor = |f: F| constant(f, &FACTORS);
    let equation = |e: Eq| constant(e, &EQUATIONS);
    let operation = |o: Op| constant(o, &OPERATIONS);
    match key {
        "color" => json!(m.color.get_hex(ColorSpace::Srgb)),
        "sheenColor" => json!(m.sheen_color.get_hex(ColorSpace::Srgb)),
        "emissive" => json!(m.emissive.get_hex(ColorSpace::Srgb)),
        "specular" => json!(m.specular.get_hex(ColorSpace::Srgb)),
        "specularColor" => json!(m.specular_color.get_hex(ColorSpace::Srgb)),
        "attenuationColor" => json!(m.attenuation_color.get_hex(ColorSpace::Srgb)),
        "roughness" => number(m.roughness),
        "metalness" => number(m.metalness),
        "sheen" => number(m.sheen),
        "sheenRoughness" => number(m.sheen_roughness),
        "retroreflectivity" => number(m.retroreflectivity),
        "dispersion" => number(m.dispersion),
        "specularIntensity" => number(m.specular_intensity),
        "shininess" => number(m.shininess),
        "clearcoat" => number(m.clearcoat),
        "clearcoatRoughness" => number(m.clearcoat_roughness),
        "diffuseRoughness" => number(m.diffuse_roughness),
        "iridescence" => number(m.iridescence),
        "iridescenceIOR" => number(m.iridescence_ior),
        "iridescenceThicknessMinimum" => number(m.iridescence_thickness_minimum),
        "iridescenceThicknessMaximum" => number(m.iridescence_thickness_maximum),
        "transmission" => number(m.transmission),
        "thickness" => number(m.thickness),
        "attenuationDistance" => number(m.attenuation_distance),
        "anisotropy" => number(m.anisotropy),
        "anisotropyRotation" => number(m.anisotropy_rotation),
        "ior" => number(m.ior),
        "opacity" => number(m.opacity),
        "alphaTest" => number(m.alpha_test),
        "rotation" => number(m.rotation),
        "size" => number(m.size),
        "bumpScale" => number(m.bump_scale),
        "displacementScale" => number(m.displacement_scale),
        "displacementBias" => number(m.displacement_bias),
        "emissiveIntensity" => number(m.emissive_intensity),
        "refractionRatio" => number(m.refraction_ratio),
        "lightMapIntensity" => number(m.light_map_intensity),
        "aoMapIntensity" => number(m.ao_map_intensity),
        "polygonOffsetFactor" => number(m.polygon_offset_factor),
        "polygonOffsetUnits" => number(m.polygon_offset_units),
        "linewidth" => number(m.linewidth),
        "scale" => number(m.scale),
        "dashSize" => number(m.dash_size),
        "gapSize" => number(m.gap_size),
        "reflectivity" => number(m.reflectivity),
        "fog" => json!(m.fog),
        "flatShading" => json!(m.flat_shading),
        "transparent" => json!(m.transparent),
        "alphaHash" => json!(m.alpha_hash),
        "depthTest" => json!(m.depth_test),
        "depthWrite" => json!(m.depth_write),
        "colorWrite" => json!(m.color_write),
        "stencilWrite" => json!(m.stencil_write),
        "wireframe" => json!(m.wireframe),
        "alphaToCoverage" => json!(m.alpha_to_coverage),
        "premultipliedAlpha" => json!(m.premultiplied_alpha),
        "forceSinglePass" => json!(m.force_single_pass),
        "visible" => json!(m.visible),
        "sizeAttenuation" => json!(m.size_attenuation),
        "vertexColors" => json!(m.vertex_colors),
        "polygonOffset" => json!(m.polygon_offset),
        "map" => json!(m.map.is_some()),
        "matcap" => json!(m.matcap.is_some()),
        "alphaMap" => json!(m.alpha_map.is_some()),
        "bumpMap" => json!(m.bump_map.is_some()),
        "normalMap" => json!(m.normal_map.is_some()),
        "displacementMap" => json!(m.displacement_map.is_some()),
        "roughnessMap" => json!(m.roughness_map.is_some()),
        "metalnessMap" => json!(m.metalness_map.is_some()),
        "emissiveMap" => json!(m.emissive_map.is_some()),
        "specularMap" => json!(m.specular_map.is_some()),
        "specularColorMap" => json!(m.specular_color_map.is_some()),
        "lightMap" => json!(m.light_map.is_some()),
        "aoMap" => json!(m.ao_map.is_some()),
        "gradientMap" => json!(m.gradient_map.is_some()),
        "clearcoatMap" => json!(m.clearcoat_map.is_some()),
        "clearcoatRoughnessMap" => json!(m.clearcoat_roughness_map.is_some()),
        "clearcoatNormalMap" => json!(m.clearcoat_normal_map.is_some()),
        "iridescenceThicknessMap" => json!(m.iridescence_thickness_map.is_some()),
        "transmissionMap" => json!(m.transmission_map.is_some()),
        "thicknessMap" => json!(m.thickness_map.is_some()),
        "anisotropyMap" => json!(m.anisotropy_map.is_some()),
        "normalScale" => json!([m.normal_scale.x, m.normal_scale.y]),
        "clearcoatNormalScale" => json!([m.clearcoat_normal_scale.x, m.clearcoat_normal_scale.y]),
        "blending" => constant(
            m.blending,
            &[(1, Blending::Normal), (2, Blending::Additive)],
        ),
        "side" => constant(m.side, &[(0, Side::Front), (2, Side::Double)]),
        "depthFunc" => constant(
            m.depth_func,
            &[(3, DepthFunc::LessEqual), (4, DepthFunc::Equal)],
        ),
        "blendSrc" => factor(m.blend_src),
        "blendDst" => factor(m.blend_dst),
        "blendEquation" => equation(m.blend_equation),
        "blendSrcAlpha" => m.blend_src_alpha.map_or(Value::Null, factor),
        "blendDstAlpha" => m.blend_dst_alpha.map_or(Value::Null, factor),
        "blendEquationAlpha" => m.blend_equation_alpha.map_or(Value::Null, equation),
        "stencilFunc" => constant(
            m.stencil_func,
            &[(519, StencilFunc::Always), (514, StencilFunc::Equal)],
        ),
        "stencilFail" => operation(m.stencil_fail),
        "stencilZFail" => operation(m.stencil_z_fail),
        "stencilZPass" => operation(m.stencil_z_pass),
        "stencilWriteMask" => json!(m.stencil_write_mask),
        "stencilRef" => json!(m.stencil_ref),
        "stencilFuncMask" => json!(m.stencil_func_mask),
        _ => panic!("{key} is not read here"),
    }
}

#[test]
fn material_matches_three() {
    let texture = Texture::new(1, 1, Some(vec![255; 4]));
    let mut loader = MaterialLoader::new();
    loader.set_textures(HashMap::from([("texture".to_string(), texture)]));

    for (name, case) in &oracle("material") {
        let json = serde_json::from_slice(&input(case)).unwrap();
        let material = loader
            .parse(&json)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        for (key, want) in case["want"].as_object().unwrap() {
            compare(
                &format!("material/{name}.{key}"),
                &property(&material, key),
                want,
            );
        }
    }
}

#[test]
fn a_type_the_port_lacks_is_an_error() {
    for kind in ["MeshDepthMaterial", "ShaderMaterial", ""] {
        assert!(matches!(
            MaterialLoader::new().parse(&json!({ "type": kind })),
            Err(Error::UnsupportedFormat {
                what: "material type",
                ..
            })
        ));
    }
}
