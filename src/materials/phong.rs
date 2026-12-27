//! Port of `three.js/src/nodes/functions/BSDF/BRDF_Lambert.js`,
//! `BRDF_BlinnPhong.js`, `F_Schlick.js`, `D_BlinnPhong.js` and
//! `PhongLightingModel.js`, plus the `LightsNode` per-light loop body for a
//! `PointLight`.
//!
//! Every statement here is read off the dump of `webgpu_lights_phong`'s three
//! Phong programs (`docs/rung5-progress.md` §4 quotes the WGSL); the node graph
//! below is arranged to emit exactly that.

#![allow(dead_code)] // wired into `setup()` by the next step of rung 5

use std::rc::Rc;

use crate::lights::{
    point_shadow, point_shadow_filtered, LightKind, ShadowFilter, ShadowFilterInputs,
    ShadowFilterMap,
};
use crate::nodes::node::{FnDef, Lazy};
use crate::nodes::tsl::*;
use crate::nodes::{NodeRef, Type};
use crate::textures::{CubeDepthTexture, DepthTexture};
use crate::utils::warn_once;

/// `1 / π` — three.js' `RECIPROCAL_PI`, which prints as
/// `0.3183098861837907` in the dumps.
pub(crate) const RECIPROCAL_PI: f64 = std::f64::consts::FRAC_1_PI;

/// `getDistanceAttenuation( { lightDistance, cutoffDistance, decayExponent } )`
/// — `LightUtils.js`: inverse-power falloff, times the smooth window
/// `clamp( 1 - ( d / cutoff )^4, 0, 1 )^2` when there is a cutoff. A `Fn()`
/// with a layout, so it is a WGSL function; `cutoffDistance` is a uniform, so
/// the branch stays in the shader.
pub fn distance_attenuation(
    light_distance: NodeRef,
    cutoff_distance: NodeRef,
    decay: NodeRef,
) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("lightDistance", Type::F32),
                    ("cutoffDistance", Type::F32),
                    ("decayExponent", Type::F32),
                ],
                Type::F32,
                |args| {
                    let (light_distance, cutoff_distance) = (args[0].clone(), args[1].clone());
                    let distance_falloff = light_distance
                        .pow(args[2].clone())
                        .max(float(0.01))
                        .reciprocal();

                    // `.pow4().oneMinus().clamp().pow2()`: `pow4` and `pow2` are products.
                    let t = light_distance.div(cutoff_distance.clone());
                    let window = t
                        .mul(t.clone())
                        .mul(t.clone())
                        .mul(t)
                        .one_minus()
                        .clamp(0.0, 1.0);

                    cutoff_distance.greater_than(0.0).select(
                        distance_falloff.mul(window.mul(window.clone())),
                        distance_falloff,
                    )
                },
            )
        })
    });
    call(&def, vec![light_distance, cutoff_distance, decay])
}

/// `BRDF_Lambert( { diffuseColor } )` — `RECIPROCAL_PI * diffuseColor`.
pub fn brdf_lambert(diffuse: NodeRef) -> NodeRef {
    diffuse.mul(RECIPROCAL_PI)
}

/// `F_Schlick( { f0, f90, dotVH } )` with three.js' `exp2` approximation of
/// `pow( 1 - dotVH, 5 )`.
pub fn f_schlick(f0: NodeRef, f90: NodeRef, dot_vh: NodeRef) -> NodeRef {
    let fresnel = exp2(dot_vh.clone().mul(-5.55473).sub(6.98316).mul(dot_vh));
    f0.mul(float(1.0).sub(fresnel.clone()))
        .add(f90.mul(fresnel))
}

/// `D_BlinnPhong( { shininess, dotNH } )` —
/// `RECIPROCAL_PI * ( shininess * 0.5 + 1.0 ) * pow( dotNH, shininess )`.
pub(crate) fn d_blinn_phong(shininess_value: NodeRef, dot_nh: NodeRef) -> NodeRef {
    shininess_value
        .clone()
        .mul(0.5)
        .add(1.0)
        .mul(RECIPROCAL_PI)
        .mul(dot_nh.pow(shininess_value))
}

/// `BRDF_BlinnPhong( { lightDirection, specularColor, shininess } )`.
pub(crate) fn brdf_blinn_phong(light_direction: NodeRef) -> NodeRef {
    let half_dir = light_direction.add(position_view_direction()).normalize();
    let dot_nh = normal_view().dot(half_dir.clone()).clamp(0.0, 1.0);
    let dot_vh = position_view_direction().dot(half_dir).clamp(0.0, 1.0);

    let f = f_schlick(specular_color(), float(1.0), dot_vh);
    // `G_BlinnPhong_Implicit()` is the constant 0.25.
    f.mul(0.25).mul(d_blinn_phong(shininess(), dot_nh))
}

/// One light's shadow as the material setup sees it: `ShadowNode`'s 2-D
/// depth texture for a spot or directional light, `PointShadowNode`'s cube
/// for a point light — each read through the filter
/// `renderer.shadowMap.type` (or the light's `shadow.filterNode`) picks — or
/// the light's own `shadow.shadowNode`.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum ShadowMap {
    /// A planar depth map through `PCFShadowFilter` — the default type.
    Planar(DepthTexture),
    /// A cube depth map through `PointShadowFilter` — the default type.
    Cube(CubeDepthTexture),
    /// Any map through any filter: `BasicShadowMap`, `VSMShadowMap` (whose
    /// map is the `VSMHorizontal` moments) or `shadow.filterNode`.
    Filtered {
        map: ShadowFilterMap,
        filter: ShadowFilter,
    },
    /// `light.shadow.shadowNode` — `AnalyticLightNode.setupShadow()` uses
    /// it as the shadow factor in place of a `ShadowNode`, so no shadow
    /// position is assigned and no map is rendered.
    Node(NodeRef),
    /// `renderer.shadowMap.transmitted`: a spot or directional light's
    /// depth map (`Planar` or a non-cube `Filtered`) plus the colour target
    /// the shadow pass wrote each caster's `castShadowNode` into, which
    /// tints the shadow (`ShadowNode.setupShadow()`'s `shadowColor` branch).
    Transmitted {
        map: Box<ShadowMap>,
        color: crate::textures::Texture,
    },
    /// `builtinShadowContext( shadow, light )` on the pass drawing the
    /// receiver, for this light: `getShadow` returns `shadowColorNode.mul(
    /// shadow )`, so the light's colour is multiplied by `map`'s factor and
    /// then by `shadow`. The renderer wraps only a light's own map in it,
    /// never another `Context`.
    Context {
        map: Box<ShadowMap>,
        shadow: NodeRef,
    },
}

/// By identity, as a texture contributes its `uuid` to `Node.getCacheKey()`:
/// the map's kind and which map it is are what the program depends on.
impl std::hash::Hash for ShadowMap {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            ShadowMap::Planar(texture) => texture.id().hash(state),
            ShadowMap::Cube(texture) => texture.id().hash(state),
            ShadowMap::Filtered { map, filter } => {
                map.hash(state);
                filter.hash(state);
            }
            ShadowMap::Node(node) => node.key().hash(state),
            ShadowMap::Transmitted { map, color } => {
                map.hash(state);
                color.id().hash(state);
            }
            ShadowMap::Context { map, shadow } => {
                map.hash(state);
                shadow.key().hash(state);
            }
        }
    }
}

/// `builder` as a [`LightColorNode`]'s function sees it.
#[derive(Clone, Copy, Debug)]
pub struct LightColorContext {
    /// `builder.material.isVolumeNodeMaterial`: the light is being set up for
    /// a step of a volume's ray and not for a surface.
    pub is_volume_node_material: bool,
}

/// `light.colorNode` — a light's colour as a node, evaluated for each point it
/// lights. three's is any node, often a `Fn( ( builder ) => { … } )` that
/// reads the material being built; the closure is that `Fn`, run once for
/// each material.
///
/// Hashed by identity, as the node contributes its own to the cache key.
#[derive(Clone)]
pub struct LightColorNode(Rc<dyn Fn(&LightColorContext) -> NodeRef>);

impl LightColorNode {
    /// `Fn( ( builder ) => { … } )()`.
    pub fn new(color: impl Fn(&LightColorContext) -> NodeRef + 'static) -> Self {
        Self(Rc::new(color))
    }

    fn build(&self, context: &LightColorContext) -> NodeRef {
        (self.0)(context)
    }
}

/// `light.colorNode = node`, the same for every material.
impl From<NodeRef> for LightColorNode {
    fn from(node: NodeRef) -> Self {
        Self::new(move |_| node.clone())
    }
}

impl std::fmt::Debug for LightColorNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LightColorNode")
    }
}

impl std::hash::Hash for LightColorNode {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (Rc::as_ptr(&self.0) as *const () as usize).hash(state);
    }
}

/// One entry of `LightsNode`'s light list, as the material setup sees it.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct LightDesc {
    /// The light's index in the renderer's light list, which is what every
    /// `UniformSource::Light*` / `Shadow*` variant keys on.
    pub index: usize,
    pub kind: LightKind,
    /// `light.castShadow && object.receiveShadow && renderer.shadowMap.enabled`
    /// — the shadow map, read with `textureSampleCompare`.
    pub shadow_map: Option<ShadowMap>,
    /// `light.colorNode`: `AnalyticLightNode`'s colour in place of its
    /// `color * intensity` uniform.
    pub color_node: Option<LightColorNode>,
    /// `SpotLight.map`, projected through the light's shadow camera.
    pub map: Option<crate::textures::Texture>,
}

/// The light's share of the render object's dynamic cache key
/// (`RenderObject.getDynamicCacheKey()` → `lightsNode.getCacheKey()`), which
/// takes a spot light's map by its `id`.
impl std::hash::Hash for LightDesc {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.kind.hash(state);
        self.shadow_map.hash(state);
        self.color_node.hash(state);
        self.map.as_ref().map(|map| map.id()).hash(state);
    }
}

/// What the volumetric model puts in `builder.context` before it sets up the
/// lights of one step: `positionView` and `positionWorld` (three's
/// `shadowPositionWorld` too) of the point on the ray, and a `shadowFilter`
/// of one sample.
#[derive(Clone, Debug)]
pub(crate) struct RayPosition {
    /// `builder.context.positionWorld`.
    pub world: NodeRef,
    /// `builder.context.positionView`.
    pub view: NodeRef,
}

/// `AnalyticLightNode.setupDirect()`'s `{ lightDirection, lightColor }`, and
/// the `shadowNode` the light keeps.
pub(crate) struct DirectLight {
    pub direction: NodeRef,
    pub color: NodeRef,
    /// `lightNode.shadowNode`, already a factor of `color`; `None` for a
    /// light with no shadow on this object.
    pub shadow: Option<NodeRef>,
}

/// `volumetricShadowFilter`: "a single sample is enough, the steps of the ray
/// already smooth the shadow". It replaces `shadowMap.type`'s filter and a
/// `shadow.filterNode` alike, except for VSM's moments.
fn volumetric_shadow_map(map: &ShadowMap) -> ShadowMap {
    let basic = |map: ShadowFilterMap| ShadowMap::Filtered {
        filter: match map {
            ShadowFilterMap::Moments(_) => ShadowFilter::Vsm,
            _ => ShadowFilter::Basic,
        },
        map,
    };
    match map {
        ShadowMap::Planar(depth) => basic(ShadowFilterMap::Depth(depth.clone())),
        ShadowMap::Cube(depth) => basic(ShadowFilterMap::Cube(depth.clone())),
        ShadowMap::Filtered { map, .. } => basic(map.clone()),
        ShadowMap::Node(node) => ShadowMap::Node(node.clone()),
        ShadowMap::Transmitted { map, color } => ShadowMap::Transmitted {
            map: Box::new(volumetric_shadow_map(map)),
            color: color.clone(),
        },
        ShadowMap::Context { map, shadow } => ShadowMap::Context {
            map: Box::new(volumetric_shadow_map(map)),
            shadow: shadow.clone(),
        },
    }
}

/// `ShadowBaseNode.setupShadowPosition()` (a statement, pushed here) followed
/// by the shadow node itself — `ShadowNode` or `PointShadowNode` by map.
pub(crate) fn shadow_node(
    index: usize,
    map: &ShadowMap,
    received_shadow_position: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    if let ShadowMap::Node(node) = map {
        return node.clone();
    }
    let position = match received_shadow_position {
        Some(node) => node.clone(),
        None => position_world(),
    };
    out.push(shadow_position_world().assign(position));
    match map {
        ShadowMap::Planar(map) => shadow_factor(index, map),
        ShadowMap::Cube(map) => point_shadow(index, map),
        ShadowMap::Filtered {
            map: ShadowFilterMap::Cube(map),
            filter,
        } => point_shadow_filtered(index, map, filter),
        ShadowMap::Filtered { map, filter } => shadow_factor_filtered(index, map, filter),
        ShadowMap::Transmitted { map, color } => match &**map {
            ShadowMap::Planar(depth) => shadow_factor_transmitted(
                index,
                &ShadowFilterMap::Depth(depth.clone()),
                &ShadowFilter::Pcf,
                Some(color),
            ),
            ShadowMap::Filtered { map, filter } if !matches!(map, ShadowFilterMap::Cube(_)) => {
                shadow_factor_transmitted(index, map, filter, Some(color))
            }
            _ => unreachable!("three-rs: only a planar shadow map carries a colour target"),
        },
        ShadowMap::Node(_) => unreachable!("three-rs: returned above"),
        ShadowMap::Context { .. } => {
            unreachable!("three-rs: `setup_light` unwraps the shadow context")
        }
    }
}

/// `radianceAt( direction, roughness )`, a light's prefiltered radiance along
/// a world-space direction.
pub(crate) type RadianceAt = Box<dyn Fn(NodeRef, NodeRef) -> NodeRef>;

/// What `AmbientLightNode.setup()` and `HemisphereLightNode.setup()` hand
/// `lightingModel.indirectRadiance()`; `None` for every other light.
pub(crate) fn radiance_at(light: &LightDesc) -> Option<RadianceAt> {
    let index = light.index;
    match light.kind {
        // "A uniform environment reflects its irradiance / PI at any
        // roughness."
        LightKind::Ambient => {
            let radiance = light_color_intensity(index).div(std::f64::consts::PI);
            Some(Box::new(move |_, _| radiance.clone()))
        }
        LightKind::Hemisphere => Some(Box::new(move |direction, roughness_value| {
            let light_direction = light_world_position(index).normalize();

            // GGX prefiltering of a sharp sky/ground horizon: a Student-t
            // marginal at low roughness, cosine irradiance at roughness 1.
            let alpha = roughness_value.clone().mul(roughness_value);
            let t = alpha.clone().mul(2.0).div(alpha.add(1.0));
            let dot_rl = direction.dot(light_direction);

            // Box filtered over the pixel footprint, so the horizon does not
            // alias on smooth surfaces.
            let pixel_half_width =
                length(vec2_join(vec![dpdx(dot_rl.clone()), dpdy(dot_rl.clone())])).mul(0.5);
            let lobe_width2 = t
                .clone()
                .mul(t)
                .mul(dot_rl.clone().mul(dot_rl.clone()).one_minus());
            let bound = |edge: NodeRef| edge.clone().mul(edge).add(lobe_width2.clone()).sqrt();
            let upper = bound(dot_rl.clone().add(pixel_half_width.clone()));
            let lower = bound(dot_rl.clone().sub(pixel_half_width));
            let weight = dot_rl.div(upper.add(lower).max(2e-4)).add(0.5).saturate();

            mix(
                light_ground_color(index),
                light_color_intensity(index),
                weight,
            )
            .div(std::f64::consts::PI)
        })),
        _ => None,
    }
}

/// `LightsNode.setupLightsNode()`'s per-light half that every lighting model
/// shares: an ambient or hemisphere light adds straight to `irradiance` and
/// yields nothing; a light probe yields nothing at all; an analytic light yields `LightNode.setup()`'s
/// `( lightDirection, lightColor )` pair — shadow factor included — for the
/// model's `direct()`.
pub(crate) fn setup_light(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) -> Option<(NodeRef, NodeRef)> {
    setup_light_at(light, received_shadow_position, None, out)
        .map(|light| (light.direction, light.color))
}

/// [`setup_light`] with `builder.context`'s `positionView`, `positionWorld`
/// and `shadowFilter` set, as `VolumetricLightingModel` sets them for each
/// step of its ray.
pub(crate) fn setup_light_at(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    ray: Option<&RayPosition>,
    out: &mut Vec<NodeRef>,
) -> Option<DirectLight> {
    let index = light.index;
    let light_position_view = || match ray {
        Some(ray) => ray.view.clone(),
        None => position_view(),
    };

    match light.kind {
        // `AmbientLightNode.setup()` — `irradiance += lightColor`.
        LightKind::Ambient => {
            out.push(irradiance().assign(irradiance().add(light_color_intensity(index))));
            return None;
        }
        // `HemisphereLightNode.setup()`: a sky/ground mix by the world
        // normal's hemisphere weight.
        LightKind::Hemisphere => {
            let light_direction = light_world_position(index).normalize();
            let dot_nl = normal_world().dot(light_direction);
            let hemi_diffuse_weight = dot_nl.mul(0.5).add(0.5);
            let value = mix(
                light_ground_color(index),
                light_color_intensity(index),
                hemi_diffuse_weight,
            );
            out.push(irradiance().assign(irradiance().add(value)));
            return None;
        }
        // r188's node libraries register no node for `LightProbe`, so
        // `LightsNode.setupLightsNode()` warns and moves on. three warns on
        // every build; once is enough here.
        LightKind::Probe => {
            warn_once("LightsNode.setupNodeLights: Light node not found for LightProbe");
            return None;
        }
        _ => {}
    }

    // `AnalyticLightNode.setupShadow()`'s `colorNode = colorNode.mul( shadow )`
    // — before the light's own attenuation.
    let mut color = match &light.color_node {
        Some(node) => node.build(&LightColorContext {
            is_volume_node_material: ray.is_some(),
        }),
        None => light_color_intensity(index),
    };
    let mut light_shadow = None;
    if let Some(map) = &light.shadow_map {
        let map = match ray {
            Some(_) => &volumetric_shadow_map(map),
            None => map,
        };
        let (map, context) = match map {
            ShadowMap::Context { map, shadow } => (&**map, Some(shadow)),
            map => (map, None),
        };
        let position = received_shadow_position.or(ray.map(|ray| &ray.world));
        let shadow = shadow_node(index, map, position, out);
        color = color.mul(shadow.clone());
        light_shadow = Some(shadow);
        // `builder.context.getShadow( this, builder )` —
        // `builtinShadowContext`'s `shadowColorNode.mul( shadowNode )`.
        if let Some(shadow) = context {
            color = color.mul(shadow.clone());
        }
    }

    let (direction, color) = match light.kind {
        LightKind::Ambient | LightKind::Hemisphere | LightKind::Probe => {
            unreachable!("three-rs: returned above")
        }
        LightKind::Point => {
            let l_vector = light_view_position(index).sub(light_position_view());
            let attenuation = distance_attenuation(
                length(l_vector.clone()),
                light_cutoff_distance(index),
                light_decay(index),
            );
            (l_vector.normalize(), color.mul(attenuation))
        }
        LightKind::Spot => {
            let l_vector = light_view_position(index).sub(light_position_view());
            let light_direction = l_vector.clone().normalize();
            let angle_cos = light_direction.clone().dot(light_target_direction(index));
            let spot_attenuation =
                smoothstep(light_cone_cos(index), light_penumbra_cos(index), angle_cos);
            let attenuation = distance_attenuation(
                length(l_vector),
                light_cutoff_distance(index),
                light_decay(index),
            );
            let color = color.mul(spot_attenuation).mul(attenuation);
            let color = match &light.map {
                Some(map) => {
                    let position = ray.map_or_else(position_world, |ray| ray.world.clone());
                    spot_light_map(index, map, position, color)
                }
                None => color,
            };
            (light_direction, color)
        }
        LightKind::Directional => (light_target_direction(index), color),
    };
    Some(DirectLight {
        direction,
        color,
        shadow: light_shadow,
    })
}

/// `lightProjectionUV( light, position )` and `SpotLightNode.setupDirect()`'s
/// `light.map` branch: the light's colour times the texel its shadow camera
/// projects on the point, inside the map's square.
///
/// The product is a `vec4` in three and is here too, so that the two arms of
/// the `select` print as they do there; `.xyz` narrows it at the end, where
/// three widens the direct terms and narrows their sum. The three channels are
/// the same numbers.
fn spot_light_map(
    index: usize,
    map: &crate::textures::Texture,
    position: NodeRef,
    color: NodeRef,
) -> NodeRef {
    let coord = light_projection_uv(index, position);
    let inside = all(abs(coord.mul(2.0).sub(1.0)).less_than(1.0));
    let color = vec4_join(vec![color, float(1.0)]);
    inside
        .select(color.mul(texture_uv(map, coord.xy())), color)
        .xyz()
}

/// `ShadowNode.setupShadowCoord()` + `setupShadowFilter()` + the
/// `mix( 1, shadow, intensity )` of `setupShadow()`, for the light at `index`.
///
/// `shadowPositionWorld` must already have been assigned — that is
/// `ShadowBaseNode.setupShadowPosition()`, which the caller pushes because it is
/// a statement rather than an expression.
pub(crate) fn shadow_factor(index: usize, map: &DepthTexture) -> NodeRef {
    shadow_factor_filtered(
        index,
        &ShadowFilterMap::Depth(map.clone()),
        &ShadowFilter::Pcf,
    )
}

/// [`shadow_factor`] through a given filter and the texture it reads.
pub(crate) fn shadow_factor_filtered(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
) -> NodeRef {
    shadow_factor_transmitted(index, map, filter, None)
}

/// [`shadow_factor_filtered`], and with `color` — the shadow pass's colour
/// target under `renderer.shadowMap.transmitted` — tinted by what the casters
/// wrote there:
///
/// ```js
/// shadowColor = texture( shadowMap.texture, shadowCoord );
/// shadowOutput = mix( 1, shadowNode.rgb.mix( shadowColor, 1 ), shadowIntensity.mul( shadowColor.a ) ).toVar();
/// ```
///
/// Where nothing was cast the target keeps its `( 0, 0, 0, 0 )` clear, so
/// the alpha zeroes the weight and the light is untouched; where a caster is
/// the nearest surface the depth test passes and the inner mix is 1.
///
/// **Divergence** (`docs/nodes.md` §43): the output is a `vec4` in three, and
/// `lightColor.mul( shadow )` then widens the whole direct term to `vec4`
/// (`vec4( lightColor, 1 ) * shadow`, and `( vec4( directDiffuse, 1 ) + … ).xyz`
/// in the dump). The port takes the `.xyz` here, so the light colour stays a
/// `vec3`; the three channels are the same numbers.
pub(crate) fn shadow_factor_transmitted(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    color: Option<&crate::textures::Texture>,
) -> NodeRef {
    // `shadowPosition = shadowMatrix * vec4( shadowPositionWorld +
    // normalWorld * normalBias, 1 )`.
    let position = shadow_matrix(index).mul(vec4_join(vec![
        shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
        float(1.0),
    ]));

    // `setupShadowCoord`: the perspective divide, then the Y flip WebGPU needs
    // and `bias` added to the depth. Both cameras take this branch —
    // `logarithmicDepthBuffer` is off.
    let divided = position.clone().xyz().div(position.w());
    let coord = vec3_join(vec![
        divided.clone().x(),
        float(1.0).sub(divided.clone().y()),
        divided.z().add(shadow_bias(index)),
    ]);

    // `setupShadowFilter`'s frustum test. Note there is no `z >= 0` term.
    let frustum_test = coord
        .clone()
        .x()
        .greater_than_equal(float(0.0))
        .and(coord.clone().x().less_than_equal(float(1.0)))
        .and(coord.clone().y().greater_than_equal(float(0.0)))
        .and(coord.clone().y().less_than_equal(float(1.0)))
        .and(coord.clone().z().less_than_equal(float(1.0)));

    let filtered = filter.apply(&ShadowFilterInputs {
        index,
        map: map.clone(),
        shadow_coord: coord.clone(),
        dp: None,
        distance: None,
    });
    let shadow = frustum_test.select(filtered, float(1.0));

    match color {
        None => mix(float(1.0), shadow, shadow_intensity(index)),
        Some(color) => {
            let shadow_color = texture_uv(color, coord.xy());
            let tinted = mix(
                shadow_color.clone(),
                vec4(1.0, 1.0, 1.0, 1.0),
                shadow.to(Type::Vec4),
            );
            mix(
                vec4(1.0, 1.0, 1.0, 1.0),
                tinted,
                shadow_intensity(index).mul(shadow_color.w()),
            )
            .xyz()
        }
    }
}

/// `AmbientLightNode.setup()` — `irradiance += lightColor`, no attenuation.
/// The first one's assign emits `irradiance`'s zero initialiser above it.
pub(crate) fn ambient_lights(indices: &[usize], out: &mut Vec<NodeRef>) {
    for index in indices {
        out.push(irradiance().assign(irradiance().add(light_color_intensity(*index))));
    }
}

/// One direct light's contribution: its `lightDirection` / `lightColor` pair
/// (including the shadow factor when it casts one) fed through
/// `PhongLightingModel.direct()`.
///
/// `specular` is `PhongLightingModel`'s own constructor flag:
/// `MeshLambertNodeMaterial.setupLightingModel()` returns
/// `new PhongLightingModel( false )` — "( specular ) -> force lambert" — and
/// the `if ( this.specular === true )` around the `directSpecular` accumulation
/// is the whole difference between the two materials' direct term.
pub(crate) fn direct_light(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    specular: bool,
    out: &mut Vec<NodeRef>,
) {
    let Some((light_direction, light_color)) = setup_light(light, received_shadow_position, out)
    else {
        return;
    };

    // `irradiance = dotNL * lightColor`, clamped — `getLightingIrradiance`.
    let dot_nl = normal_view().dot(light_direction.clone()).clamp(0.0, 1.0);
    let irr = dot_nl.mul(light_color);

    // `PhongLightingModel.direct()`.
    out.push(
        direct_diffuse()
            .assign(direct_diffuse().add(irr.clone().mul(brdf_lambert(diffuse_color().xyz())))),
    );
    if specular {
        out.push(
            direct_specular()
                .assign(direct_specular().add(irr.mul(brdf_blinn_phong(light_direction)).mul(1.0))),
        );
    }
}
