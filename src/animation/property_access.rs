//! `targetObject[ propertyName ]` for each kind of object a track can reach.
//!
//! JavaScript looks a property up by name on every bind; Rust has no such
//! lookup, so each owner type has a table from the three.js name to an
//! accessor. The accessor is a plain function, picked once per binding.

use crate::animation::property_value::PropertyValue as V;
use crate::core::Object3D;
use crate::lights::{LightKind, LightObject};
use crate::materials::MeshBasicNodeMaterial;
use crate::objects::Payload;
use crate::textures::TextureInner;

/// Borrows one property from its owner, or `None` when this owner lacks it.
pub(crate) type Accessor<T> = for<'a> fn(&'a mut T) -> Option<V<'a>>;

/// `node[ name ]`, for every `Object3D` subclass a [`Payload`] can be.
pub(crate) fn node_accessor(name: &str) -> Option<Accessor<Object3D>> {
    let accessor: Accessor<Object3D> = match name {
        "name" => |o| Some(V::Text(&mut o.name)),
        "position" => |o| Some(V::Vector3(&mut o.position)),
        "rotation" => |o| Some(V::Euler(&mut o.rotation)),
        "quaternion" => |o| Some(V::Quaternion(&mut o.quaternion)),
        "scale" => |o| Some(V::Vector3(&mut o.scale)),
        "up" => |o| Some(V::Vector3(&mut o.up)),
        "matrix" => |o| Some(V::Matrix4(&mut o.matrix)),
        "matrixWorld" => |o| Some(V::Matrix4(&mut o.matrix_world)),
        "visible" => |o| Some(V::Flag(&mut o.visible)),
        "castShadow" => |o| Some(V::Flag(&mut o.cast_shadow)),
        "receiveShadow" => |o| Some(V::Flag(&mut o.receive_shadow)),
        "frustumCulled" => |o| Some(V::Flag(&mut o.frustum_culled)),
        "renderOrder" => |o| Some(V::Number(&mut o.render_order)),
        "matrixAutoUpdate" => |o| Some(V::Flag(&mut o.matrix_auto_update)),
        "matrixWorldAutoUpdate" => |o| Some(V::Flag(&mut o.matrix_world_auto_update)),
        "count" => |o| match &mut o.payload {
            Payload::Mesh(mesh) => mesh.count.as_mut().map(V::Count),
            Payload::InstancedMesh(mesh) => Some(V::Count(&mut mesh.count)),
            Payload::Points(points) => points.count.as_mut().map(V::Count),
            Payload::Sprite(sprite) => Some(V::Count(&mut sprite.count)),
            _ => None,
        },
        "center" => |o| Some(V::Vector2(&mut o.payload.sprite_mut()?.center)),
        "bindMatrix" => |o| {
            let skin = o.payload.skinned_mesh_mut()?;
            Some(V::Matrix4(&mut skin.bind_matrix))
        },
        "bindMatrixInverse" => |o| {
            let skin = o.payload.skinned_mesh_mut()?;
            Some(V::Matrix4(&mut skin.bind_matrix_inverse))
        },
        "enabled" => |o| Some(V::Flag(&mut o.payload.clipping_group_mut()?.enabled)),
        "clipIntersection" => |o| {
            let group = o.payload.clipping_group_mut()?;
            Some(V::Flag(&mut group.clip_intersection))
        },
        "clipShadows" => |o| {
            let group = o.payload.clipping_group_mut()?;
            Some(V::Flag(&mut group.clip_shadows))
        },
        "color" => |o| Some(V::Color(&mut o.light_mut()?.light.color)),
        "intensity" => |o| Some(V::Number(&mut o.light_mut()?.light.intensity)),
        "groundColor" => |o| {
            let light = light_of(o, &[LightKind::Hemisphere])?;
            Some(V::Color(&mut light.ground_color))
        },
        "distance" => |o| {
            let light = light_of(o, &[LightKind::Point, LightKind::Spot])?;
            Some(V::Number(&mut light.distance))
        },
        "decay" => |o| {
            let light = light_of(o, &[LightKind::Point, LightKind::Spot])?;
            Some(V::Number(&mut light.decay))
        },
        "angle" => |o| Some(V::Number(&mut light_of(o, &[LightKind::Spot])?.angle)),
        "penumbra" => |o| Some(V::Number(&mut light_of(o, &[LightKind::Spot])?.penumbra)),
        "width" => |o| Some(V::Number(&mut light_of(o, &[LightKind::RectArea])?.width)),
        "height" => |o| Some(V::Number(&mut light_of(o, &[LightKind::RectArea])?.height)),
        "sh" => |o| Some(V::Harmonics(&mut light_of(o, &[LightKind::Probe])?.sh)),
        "power" => |o| {
            let kinds = [LightKind::Point, LightKind::Spot, LightKind::RectArea];
            Some(V::Power(light_of(o, &kinds)?))
        },
        _ => return None,
    };
    Some(accessor)
}

/// The node's light, when its class is one of `kinds`.
fn light_of<'a>(object: &'a mut Object3D, kinds: &[LightKind]) -> Option<&'a mut LightObject> {
    object
        .light_mut()
        .filter(|light| kinds.contains(&light.kind))
}

/// `material[ name ]`. Nullable properties (`blendSrcAlpha`, …) are absent
/// while they are `null`, which three.js cannot bind either.
pub(crate) fn material_accessor(name: &str) -> Option<Accessor<MeshBasicNodeMaterial>> {
    let accessor: Accessor<MeshBasicNodeMaterial> = match name {
        "color" => |m| Some(V::Color(&mut m.color)),
        "specular" => |m| Some(V::Color(&mut m.specular)),
        "emissive" => |m| Some(V::Color(&mut m.emissive)),
        "sheenColor" => |m| Some(V::Color(&mut m.sheen_color)),
        "specularColor" => |m| Some(V::Color(&mut m.specular_color)),
        "attenuationColor" => |m| Some(V::Color(&mut m.attenuation_color)),
        "normalScale" => |m| Some(V::Vector2(&mut m.normal_scale)),
        "clearcoatNormalScale" => |m| Some(V::Vector2(&mut m.clearcoat_normal_scale)),
        "iridescenceThicknessRange" => |m| {
            Some(V::Pair(
                &mut m.iridescence_thickness_minimum,
                &mut m.iridescence_thickness_maximum,
            ))
        },
        "opacity" => |m| Some(V::Number(&mut m.opacity)),
        "reflectivity" => |m| Some(V::Number(&mut m.reflectivity)),
        "refractionRatio" => |m| Some(V::Number(&mut m.refraction_ratio)),
        "alphaTest" => |m| Some(V::Number(&mut m.alpha_test)),
        "shininess" => |m| Some(V::Number(&mut m.shininess)),
        "emissiveIntensity" => |m| Some(V::Number(&mut m.emissive_intensity)),
        "metalness" => |m| Some(V::Number(&mut m.metalness)),
        "roughness" => |m| Some(V::Number(&mut m.roughness)),
        "aoMapIntensity" => |m| Some(V::Number(&mut m.ao_map_intensity)),
        "lightMapIntensity" => |m| Some(V::Number(&mut m.light_map_intensity)),
        "bumpScale" => |m| Some(V::Number(&mut m.bump_scale)),
        "envMapIntensity" => |m| Some(V::Number(&mut m.env_map_intensity)),
        "envMapRotation" => |m| Some(V::Euler(&mut m.env_map_rotation)),
        "clearcoat" => |m| Some(V::Number(&mut m.clearcoat)),
        "clearcoatRoughness" => |m| Some(V::Number(&mut m.clearcoat_roughness)),
        "sheen" => |m| Some(V::Number(&mut m.sheen)),
        "sheenRoughness" => |m| Some(V::Number(&mut m.sheen_roughness)),
        "diffuseRoughness" => |m| Some(V::Number(&mut m.diffuse_roughness)),
        "ior" => |m| Some(V::Number(&mut m.ior)),
        "specularIntensity" => |m| Some(V::Number(&mut m.specular_intensity)),
        "anisotropy" => |m| Some(V::Number(&mut m.anisotropy)),
        "anisotropyRotation" => |m| Some(V::Number(&mut m.anisotropy_rotation)),
        "iridescence" => |m| Some(V::Number(&mut m.iridescence)),
        "iridescenceIOR" => |m| Some(V::Number(&mut m.iridescence_ior)),
        "iridescenceThicknessMinimum" => |m| Some(V::Number(&mut m.iridescence_thickness_minimum)),
        "iridescenceThicknessMaximum" => |m| Some(V::Number(&mut m.iridescence_thickness_maximum)),
        "dispersion" => |m| Some(V::Number(&mut m.dispersion)),
        "transmission" => |m| Some(V::Number(&mut m.transmission)),
        "thickness" => |m| Some(V::Number(&mut m.thickness)),
        "attenuationDistance" => |m| Some(V::Number(&mut m.attenuation_distance)),
        "size" => |m| Some(V::Number(&mut m.size)),
        "rotation" => |m| Some(V::Number(&mut m.rotation)),
        "linewidth" => |m| Some(V::Number(&mut m.linewidth)),
        "scale" => |m| Some(V::Number(&mut m.scale)),
        "dashSize" => |m| Some(V::Number(&mut m.dash_size)),
        "gapSize" => |m| Some(V::Number(&mut m.gap_size)),
        "dashOffset" => |m| Some(V::Number(&mut m.dash_offset)),
        "dashed" => |m| Some(V::Flag(&mut m.dashed)),
        "alphaHash" => |m| Some(V::Flag(&mut m.alpha_hash)),
        "flatShading" => |m| Some(V::Flag(&mut m.flat_shading)),
        "lights" => |m| Some(V::Flag(&mut m.lights)),
        "fog" => |m| Some(V::Flag(&mut m.fog)),
        "vertexColors" => |m| Some(V::Flag(&mut m.vertex_colors)),
        "sizeAttenuation" => |m| Some(V::Flag(&mut m.size_attenuation)),
        "visible" => |m| Some(V::Flag(&mut m.visible)),
        "transparent" => |m| Some(V::Flag(&mut m.transparent)),
        "forceSinglePass" => |m| Some(V::Flag(&mut m.force_single_pass)),
        "wireframe" => |m| Some(V::Flag(&mut m.wireframe)),
        "premultipliedAlpha" => |m| Some(V::Flag(&mut m.premultiplied_alpha)),
        "alphaToCoverage" => |m| Some(V::Flag(&mut m.alpha_to_coverage)),
        "worldUnits" => |m| Some(V::Flag(&mut m.world_units)),
        "depthTest" => |m| Some(V::Flag(&mut m.depth_test)),
        "depthWrite" => |m| Some(V::Flag(&mut m.depth_write)),
        "colorWrite" => |m| Some(V::Flag(&mut m.color_write)),
        "stencilWrite" => |m| Some(V::Flag(&mut m.stencil_write)),
        "stencilWriteMask" => |m| Some(V::Unsigned(&mut m.stencil_write_mask)),
        "stencilRef" => |m| Some(V::Unsigned(&mut m.stencil_ref)),
        "stencilFuncMask" => |m| Some(V::Unsigned(&mut m.stencil_func_mask)),
        "stencilFunc" => |m| Some(V::Constant(&mut m.stencil_func)),
        "stencilFail" => |m| Some(V::Constant(&mut m.stencil_fail)),
        "stencilZFail" => |m| Some(V::Constant(&mut m.stencil_z_fail)),
        "stencilZPass" => |m| Some(V::Constant(&mut m.stencil_z_pass)),
        "side" => |m| Some(V::Constant(&mut m.side)),
        "blending" => |m| Some(V::Constant(&mut m.blending)),
        "blendSrc" => |m| Some(V::Constant(&mut m.blend_src)),
        "blendDst" => |m| Some(V::Constant(&mut m.blend_dst)),
        "blendEquation" => |m| Some(V::Constant(&mut m.blend_equation)),
        "blendSrcAlpha" => |m| Some(V::Constant(m.blend_src_alpha.as_mut()?)),
        "blendDstAlpha" => |m| Some(V::Constant(m.blend_dst_alpha.as_mut()?)),
        "blendEquationAlpha" => |m| Some(V::Constant(m.blend_equation_alpha.as_mut()?)),
        "depthFunc" => |m| Some(V::Constant(&mut m.depth_func)),
        "polygonOffset" => |m| Some(V::Flag(&mut m.polygon_offset)),
        "polygonOffsetFactor" => |m| Some(V::Number(&mut m.polygon_offset_factor)),
        "polygonOffsetUnits" => |m| Some(V::Number(&mut m.polygon_offset_units)),
        _ => return None,
    };
    Some(accessor)
}

/// `texture[ name ]`.
pub(crate) fn texture_accessor(name: &str) -> Option<Accessor<TextureInner>> {
    let accessor: Accessor<TextureInner> = match name {
        "offset" => |t| Some(V::Vector2(&mut t.offset)),
        "repeat" => |t| Some(V::Vector2(&mut t.repeat)),
        "center" => |t| Some(V::Vector2(&mut t.center)),
        "rotation" => |t| Some(V::Number(&mut t.rotation)),
        "matrix" => |t| Some(V::Matrix3(&mut t.matrix)),
        "wrapS" => |t| Some(V::Constant(&mut t.wrap_s)),
        "wrapT" => |t| Some(V::Constant(&mut t.wrap_t)),
        "magFilter" => |t| Some(V::Constant(&mut t.mag_filter)),
        "minFilter" => |t| Some(V::Constant(&mut t.min_filter)),
        "anisotropy" => |t| Some(V::Level(&mut t.anisotropy)),
        "flipY" => |t| Some(V::Flag(&mut t.flip_y)),
        "generateMipmaps" => |t| Some(V::Flag(&mut t.generate_mipmaps)),
        "premultiplyAlpha" => |t| Some(V::Flag(&mut t.premultiply_alpha)),
        _ => return None,
    };
    Some(accessor)
}
