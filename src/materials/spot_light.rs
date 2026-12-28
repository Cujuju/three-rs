//! Ports of `three.js/src/nodes/lighting/SpotLightNode.js`,
//! `IESSpotLightNode.js` and `ProjectorLightNode.js`: the cone attenuation of
//! each spot light class and the image a spot light projects.

use std::f64::consts::PI;

use super::hash_sampler_state;
use super::phong::{distance_attenuation, LightDesc};
use crate::core::WeakObjectRef;
use crate::lights::{LightKind, SpotLightColorNode};
use crate::nodes::node::TextureSource;
use crate::nodes::tsl::*;
use crate::nodes::{NodeRef, Type};
use crate::textures::Texture;

/// The parts of a spot light that change its generated code.
#[derive(Clone, Debug, Default)]
#[doc(hidden)]
pub struct SpotLightMaps {
    /// `SpotLight.map`.
    pub map: Option<Texture>,
    /// `spotLight.colorNode`, which wins over `map`.
    pub color_node: Option<SpotLightColorNode>,
    /// `IESSpotLight.iesMap`, read only for [`LightKind::IesSpot`].
    pub ies_map: Option<Texture>,
    /// The light these came from. Not part of the cache key.
    pub light: WeakObjectRef,
}

impl SpotLightMaps {
    /// The identities of the map, colour node and profile.
    pub(crate) fn ids(&self) -> SpotLightMapIds {
        (
            self.map.as_ref().map(Texture::id),
            self.color_node.as_ref().map(SpotLightColorNode::id),
            self.ies_map.as_ref().map(Texture::id),
        )
    }
}

pub(crate) type SpotLightMapIds = (Option<usize>, Option<u64>, Option<usize>);

/// By identity, as a texture contributes its `uuid` to `Node.getCacheKey()`,
/// and by sampler state, which the generated WGSL depends on.
impl std::hash::Hash for SpotLightMaps {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.ids().hash(state);
        hash_sampler_state(self.map.as_ref(), state);
        hash_sampler_state(self.ies_map.as_ref(), state);
    }
}

/// `SpotLightNode.setupDirect()`: the `( lightDirection, lightColor )` pair,
/// from `color` (the light's colour, shadow included).
pub(crate) fn spot_light_direct(
    light: &LightDesc,
    color: NodeRef,
    out: &mut Vec<NodeRef>,
) -> (NodeRef, NodeRef) {
    let index = light.index;
    let maps = &light.spot;

    let light_vector = light_view_position(index).sub(position_view());
    let light_direction = light_vector.clone().normalize();
    let angle_cos = light_direction.clone().dot(light_target_direction(index));

    // `getLightCoord()`: one node per light, shared by the IES profile and
    // the projected map.
    let light_coord = light_projection_uv(index, position_world());

    let spot_attenuation = match (light.kind, &maps.ies_map) {
        (LightKind::Projector, _) => projector_attenuation(index, out),
        (LightKind::IesSpot, Some(ies_map)) => {
            ies_attenuation(ies_map, light_coord.clone(), angle_cos)
        }
        _ => smoothstep(light_cone_cos(index), light_penumbra_cos(index), angle_cos),
    };

    let light_attenuation = distance_attenuation(
        length(light_vector),
        light_cutoff_distance(index),
        light_decay(index),
    );
    let light_color = color.mul(spot_attenuation).mul(light_attenuation);

    let projected = match (&maps.color_node, &maps.map) {
        (Some(color_node), _) => Some(color_node.call(light_coord.clone())),
        (None, Some(map)) => Some(texture_uv(map, light_coord.xy())),
        (None, None) => None,
    };

    let light_color = match projected {
        None => light_color,
        Some(projected) => {
            // **Divergence** (`docs/nodes.md` §43): three's `lightColor` widens
            // to `vec4` with a `vec4` projection; only its `.xyz` is ever lit.
            let projected = if projected.ty() == Type::Vec4 {
                projected.xyz()
            } else {
                projected
            };
            let in_spot_light_map = light_coord.mul(2.0).sub(1.0).abs().less_than(1.0).all();
            in_spot_light_map.select(light_color.mul(projected), light_color)
        }
    };

    (light_direction, light_color)
}

/// `IESSpotLightNode.getSpotAttenuation()`: the profile at the fragment's tilt
/// off the light's axis (x, 0 to 180 degrees) and twist around it (y).
fn ies_attenuation(ies_map: &Texture, light_coord: NodeRef, angle_cos: NodeRef) -> NodeRef {
    let centered = light_coord.sub(0.5);

    // Half a texel in uv, so both ends of the tilt range sample texel centres.
    let size = texture_size(TextureSource::Texture2D(ies_map.clone()), int(0));
    let texel_inset = vec2(0.5, 0.5).div(size.to(Type::Vec2));

    let twist_angle =
        remap(centered.y().atan2(centered.x()), -PI, PI, 0.0, 1.0).add(texel_inset.y());
    let tilt_angle = remap(
        angle_cos.acos(),
        0.0,
        PI,
        texel_inset.x(),
        float(1.0).sub(texel_inset.x()),
    );

    texture_level(
        ies_map,
        vec2_join(vec![tilt_angle, twist_angle]),
        float(0.0),
    )
    .x()
}

/// `sdBox( p, b )` of `ProjectorLightNode.js`.
fn sd_box(p: NodeRef, b: NodeRef) -> NodeRef {
    let d = p.abs().sub(b);
    length(max(d.clone(), vec2(0.0, 0.0))).add(max(d.x(), d.y()).min(0.0))
}

/// `ProjectorLightNode.getSpotAttenuation()`: 1 inside the projected frame,
/// falling to 0 at its edges over the penumbra, and 0 behind the light.
fn projector_attenuation(index: usize, out: &mut Vec<NodeRef>) -> NodeRef {
    let attenuation = to_var_intent(float(0.0));

    let spot_light_coord = shadow_matrix(index).mul(vec4_join(vec![position_world(), float(1.0)]));
    let w = spot_light_coord.w();

    let projection_uv = spot_light_coord.xyz().div(w.clone());
    let box_dist = sd_box(projection_uv.xy().sub(vec2(0.5, 0.5)), vec2(0.5, 0.5));
    let angle_factor = float(-1.0).div(float(1.0).sub(light_penumbra_cos(index).acos()).sub(1.0));

    // Declared before the branch that assigns it.
    out.push(attenuation.clone());
    // A negative `w` is behind the light: without the test it projects backwards.
    out.push(if_then(
        w.greater_than(0.0),
        vec![attenuation.assign(box_dist.mul(-2.0).mul(angle_factor).saturate())],
    ));

    attenuation
}
