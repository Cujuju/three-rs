//! The map-driven half of `NodeMaterial.js`: `setupPosition()`'s displacement,
//! `setupMaterialLightings()`'s light map and environment, and
//! `BasicLightingModel`, which Basic, Phong and Lambert finish with.

use super::fields::Field;
use super::phong::RECIPROCAL_PI;
use super::{Combine, MeshBasicNodeMaterial};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;
use crate::textures::{CubeTexture, Mapping};

/// `setupPosition()`'s `displacementMap` step: `positionLocal.addAssign(
/// normalLocal.normalize().mul( map.x.mul( scale ).add( bias ) ) )`.
pub(super) fn displacement(material: &MeshBasicNodeMaterial, out: &mut Vec<NodeRef>) {
    let Some(map) = &material.displacement_map else {
        return;
    };
    let height = texture(map)
        .x()
        .mul(material_displacement_scale())
        .add(material_displacement_bias());
    out.push(position_local().assign(position_local().add(normal_local().normalize().mul(height))));
}

/// `IrradianceNode( materialLightMap )` — every lit kind but Basic adds the
/// light map to `irradiance`, after the scene's lights.
pub(super) fn light_map_irradiance(material: &MeshBasicNodeMaterial, out: &mut Vec<NodeRef>) {
    if material.light_map.is_some() {
        out.push(irradiance().assign(irradiance().add(material_light_map(material))));
    }
}

/// `BasicLightingModel.indirect()`: white indirect light, or the light map
/// over π (`BasicLightMapNode`) in its place with `use_light_map`, times
/// occlusion and albedo.
pub(super) fn basic_indirect(
    material: &MeshBasicNodeMaterial,
    use_light_map: bool,
    out: &mut Vec<NodeRef>,
) {
    out.push(indirect_diffuse().assign(vec4(0.0, 0.0, 0.0, 0.0).xyz()));
    out.push(if use_light_map {
        indirect_diffuse()
            .assign(indirect_diffuse().add(material_light_map(material).mul(RECIPROCAL_PI)))
    } else {
        indirect_diffuse().assign(
            vec4_join(vec![indirect_diffuse(), float(1.0)])
                .add(vec4(1.0, 1.0, 1.0, 0.0))
                .xyz(),
        )
    });
    out.push(indirect_diffuse().assign(indirect_diffuse().mul(ambient_occlusion())));
    out.push(indirect_diffuse().assign(indirect_diffuse().mul(diffuse_color().xyz())));
}

/// The `envMap` a kind wraps in `BasicEnvironmentNode`; `None` on kinds whose
/// `setupEnvironment()` does not (#253).
pub(super) fn basic_env_map(material: &MeshBasicNodeMaterial) -> Option<&CubeTexture> {
    material
        .env_map
        .as_ref()
        .filter(|_| material.kind.table().reads(Field::EnvMap))
}

/// `BasicLightingModel.finish()`: the environment, along the vector its
/// mapping names, blended into `outgoingLight` by `material.combine`.
pub(super) fn basic_finish(
    material: &MeshBasicNodeMaterial,
    env_map: &CubeTexture,
    specular_strength: NodeRef,
    out: &mut Vec<NodeRef>,
) {
    // `CubeTextureNode.getDefaultUV()`.
    let direction = match env_map.mapping() {
        Mapping::CubeReflection => reflect_vector(),
        Mapping::CubeRefraction => refract_vector(),
    };
    let uv = material_env_rotation().mul(vec4_join(vec![direction, float(1.0)]));
    let env = cube_texture(env_map, uv).xyz();
    let strength = specular_strength.mul(material_reflectivity());
    let light = outgoing_light();
    out.push(light.assign(match material.combine {
        Combine::Multiply => mix(light.clone(), light.mul(env), strength),
        Combine::Mix => mix(light.clone(), env, strength),
        Combine::Add => light.add(env.mul(strength)),
    }));
}

/// `MeshMatcapNodeMaterial.setupVariants()`: the diffuse colour times the
/// lit-sphere image at `matcapUV`, or a grey ramp up the view without one.
pub(super) fn matcap(material: &MeshBasicNodeMaterial, out: &mut Vec<NodeRef>) {
    let uv = matcap_uv();
    let color = match &material.matcap {
        Some(map) => texture_with_uv(map, uv).xyz(),
        None => mix(float(0.2), float(0.8), uv.y()).to(crate::nodes::Type::Vec3),
    };
    out.push(diffuse_color().assign(vec4_join(vec![
        diffuse_color().xyz().mul(color),
        diffuse_color().w(),
    ])));
}
