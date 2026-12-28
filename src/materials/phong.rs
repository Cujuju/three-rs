//! Port of `three.js/src/nodes/functions/BSDF/BRDF_Lambert.js`,
//! `BRDF_BlinnPhong.js`, `F_Schlick.js`, `D_BlinnPhong.js` and
//! `PhongLightingModel.js`, plus the `LightsNode` per-light loop body for a
//! `PointLight`.
//!
//! Every statement here is read off the dump of `webgpu_lights_phong`'s three
//! Phong programs (`docs/rung5-progress.md` §4 quotes the WGSL); the node graph
//! below is arranged to emit exactly that.

#![allow(dead_code)] // wired into `setup()` by the next step of rung 5

use std::f64::consts::PI;
use std::rc::Rc;

use crate::lights::{
    point_shadow, point_shadow_filtered, IesMap, LightColorContext, LightColorNode, LightKind,
    LightObject, LightProbeGridNode, LtcPair, PlanarShadow, ShadowBaseNode, ShadowFilter,
    ShadowFilterInputs, ShadowFilterMap, ShadowReferences, ShadowSetup, CASCADE_COUNT,
};
use crate::nodes::builder::current_context;
use crate::nodes::node::{FnDef, Lazy};
use crate::nodes::tsl::*;
use crate::nodes::{Node, NodeRef, TextureSource, Type};
use crate::textures::{CubeDepthTexture, DepthTexture, Texture};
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

/// `sdBox( p, b )` — `ProjectorLightNode.js`: the signed distance from `p` to
/// the edge of the box of half-size `b`.
fn sd_box(p: NodeRef, b: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("p", Type::Vec2), ("b", Type::Vec2)],
                Type::F32,
                |args| {
                    let d = args[0].abs().sub(args[1].clone());
                    length(max(d.clone(), 0.0)).add(max(d.x(), d.y()).min(0.0))
                },
            )
        })
    });
    call(&def, vec![p, b])
}

/// `ProjectorLightNode.getSpotAttenuation()`: 1 inside the light's rectangle,
/// falling to 0 at its edges over the penumbra. Its statements go to `out`.
fn projector_attenuation(index: usize, position: NodeRef, out: &mut Vec<NodeRef>) -> NodeRef {
    let attenuation = to_assignable(float(0.0));
    out.push(attenuation.clone());

    // compute the fragment's position in the light's clip space
    let spot_light_coord = shadow_matrix(index).mul(vec4_join(vec![position, float(1.0)]));

    // the sign of w determines whether the current fragment is in front or
    // behind the light. to avoid a back-projection, it's important to only
    // compute an attenuation if w is positive
    let projection_uv = spot_light_coord.xyz().div(spot_light_coord.w());
    let box_dist = sd_box(projection_uv.xy().sub(vec2(0.5, 0.5)), vec2(0.5, 0.5));
    let angle_factor = float(-1.0).div(float(1.0).sub(light_penumbra_cos(index).acos()).sub(1.0));
    out.push(if_then(
        spot_light_coord.w().greater_than(0.0),
        vec![attenuation.assign(box_dist.mul(-2.0).mul(angle_factor).clamp(0.0, 1.0))],
    ));

    attenuation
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
    /// `light.shadow.shadowNode` as a `ShadowBaseNode` subclass: its own
    /// lights' maps, each under the index its uniforms are keyed on, and the
    /// node that combines them.
    Base {
        node: ShadowBaseNodeRef,
        shadows: Vec<(usize, ShadowMap)>,
    },
    /// One layer of the depth array texture a `ShadowBaseNode`'s lights share
    /// (`shadowNode.depthLayer`).
    Layer {
        map: DepthTexture,
        filter: ShadowFilter,
        layer: u32,
    },
    /// `renderer.shadowMap.transmitted`: a spot or directional light's
    /// depth map (`Planar` or a non-cube `Filtered`) plus the colour target
    /// the shadow pass wrote each caster's `castShadowNode` into, which
    /// tints the shadow (`ShadowNode.setupShadow()`'s `shadowColor` branch).
    Transmitted {
        map: Box<ShadowMap>,
        color: crate::textures::Texture,
    },
    /// `SunShadowNode`: a `SunLight`'s cascade atlas, read once per cascade
    /// through `filter`.
    Sun {
        map: DepthTexture,
        filter: ShadowFilter,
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
            ShadowMap::Base { node, shadows } => {
                node.hash(state);
                shadows.hash(state);
            }
            ShadowMap::Layer { map, filter, layer } => {
                map.id().hash(state);
                filter.hash(state);
                layer.hash(state);
            }
            ShadowMap::Transmitted { map, color } => {
                map.hash(state);
                color.id().hash(state);
            }
            ShadowMap::Sun { map, filter } => {
                map.id().hash(state);
                filter.hash(state);
            }
            ShadowMap::Context { map, shadow } => {
                map.hash(state);
                shadow.key().hash(state);
            }
        }
    }
}

/// What a [`LightKind::Spot`] or [`LightKind::Projector`] multiplies its colour by inside its frustum:
/// `SpotLightNode.setupDirect()`'s `projected`.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum LightProjection {
    /// `light.colorNode( lightCoord )`, which wins over a `map`.
    ColorNode(LightColorNode),
    /// `texture( light.map, lightCoord.xy )`.
    Map(Texture),
}

impl LightProjection {
    /// The branch `SpotLightNode.setupDirect()` takes for `light`.
    /// `None` for every light that is not a spot light.
    pub(crate) fn of(light: &LightObject) -> Option<Self> {
        if !matches!(light.kind, LightKind::Spot | LightKind::Projector) {
            return None;
        }
        match (&light.color_node, &light.map) {
            (Some(color_node), _) => Some(Self::ColorNode(color_node.clone())),
            (None, Some(map)) => Some(Self::Map(map.clone())),
            (None, None) => None,
        }
    }
}

/// By identity, as [`ShadowMap`] is.
impl std::hash::Hash for LightProjection {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::ColorNode(color_node) => color_node.hash(state),
            Self::Map(map) => map.id().hash(state),
        }
    }
}

/// `RectAreaLightNode.setupDirectRectArea()`'s result, without the
/// `reflectedLight` that `LightsNode.setupDirectRectAreaLight()` adds.
#[derive(Clone, Debug)]
pub struct RectAreaLightData {
    /// The light's colour times its intensity. Nothing attenuates it: the
    /// falloff is the solid angle's.
    pub light_color: NodeRef,
    /// The rectangle's centre, in view space.
    pub light_position: NodeRef,
    /// From the centre to the middle of its +x edge, in view space.
    pub half_width: NodeRef,
    /// From the centre to the middle of its +y edge, in view space.
    pub half_height: NodeRef,
    /// The inverse LTC matrix table.
    pub ltc_1: Texture,
    /// The LTC magnitude and Fresnel table.
    pub ltc_2: Texture,
}

/// A [`ShadowBaseNode`] by identity, plus what its `setup()` branches on.
#[derive(Clone)]
#[doc(hidden)]
pub struct ShadowBaseNodeRef(pub std::rc::Rc<dyn ShadowBaseNode>);

impl ShadowBaseNodeRef {
    fn address(&self) -> usize {
        std::rc::Rc::as_ptr(&self.0).cast::<u8>() as usize
    }
}

impl std::fmt::Debug for ShadowBaseNodeRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ShadowBaseNodeRef")
            .field(&self.address())
            .finish()
    }
}

impl std::hash::Hash for ShadowBaseNodeRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.address().hash(state);
        self.0.cache_key().hash(state);
    }
}

/// One entry of `LightsNode`'s light list, as the material setup sees it.
///
/// `Hash` is the light's share of the render object's dynamic cache key
/// (`RenderObject.getDynamicCacheKey()` → `lightsNode.getCacheKey()`).
#[derive(Clone, Debug, Hash)]
#[doc(hidden)]
pub struct LightDesc {
    /// The light's index in the renderer's light list, which is what every
    /// `UniformSource::Light*` / `Shadow*` variant keys on.
    pub index: usize,
    /// What a spot light projects through its shadow camera.
    pub projection: Option<LightProjection>,
    pub kind: LightKind,
    /// `light.iesMap` of a [`LightKind::Spot`].
    pub ies_map: Option<IesMap>,
    /// `light.castShadow && object.receiveShadow && renderer.shadowMap.enabled`
    /// — the shadow map, read with `textureSampleCompare`.
    pub shadow_map: Option<ShadowMap>,
    /// The node of a [`LightKind::ProbeGrid`].
    pub probe_grid: Option<LightProbeGridNode>,
    /// `light.colorNode`. A projecting light reads it from `projection`.
    pub color_node: Option<LightColorNode>,
}

impl LightDesc {
    /// `AnalyticLightNode.colorNode`: `( light && light.colorNode ) ||
    /// uniform( this.color )`. `SpotLightNode` puts the uniform back.
    fn color(&self, context: &LightColorContext) -> NodeRef {
        match (&self.color_node, self.kind) {
            (_, LightKind::Spot | LightKind::Projector) => light_color_intensity(self.index),
            (Some(LightColorNode::Node(node)), _) => node.clone(),
            (Some(LightColorNode::Build(build)), _) => build(context),
            _ => light_color_intensity(self.index),
        }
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
        ShadowMap::Base { node, shadows } => ShadowMap::Base {
            node: node.clone(),
            shadows: shadows
                .iter()
                .map(|(index, map)| (*index, volumetric_shadow_map(map)))
                .collect(),
        },
        ShadowMap::Layer { map, layer, .. } => ShadowMap::Layer {
            map: map.clone(),
            filter: ShadowFilter::Basic,
            layer: *layer,
        },
        ShadowMap::Sun { map, .. } => ShadowMap::Sun {
            map: map.clone(),
            filter: ShadowFilter::Basic,
        },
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
        // Each inner `ShadowNode` runs its own `setupShadowPosition()`, in the
        // block that reads it.
        ShadowMap::Base { node, shadows } => {
            let shadows = shadows
                .iter()
                .map(|(index, map)| {
                    let mut statements = Vec::new();
                    let node = shadow_node(*index, map, received_shadow_position, &mut statements);
                    ShadowSetup {
                        statements,
                        node,
                        planar: planar_shadow(*index, map),
                    }
                })
                .collect();
            node.0.setup(&ShadowReferences { index }, shadows, out)
        }
        ShadowMap::Planar(map) => shadow_factor(index, map),
        ShadowMap::Cube(map) => point_shadow(index, map),
        ShadowMap::Filtered {
            map: ShadowFilterMap::Cube(map),
            filter,
        } => point_shadow_filtered(index, map, filter),
        ShadowMap::Filtered { map, filter } => shadow_factor_filtered(index, map, filter),
        ShadowMap::Sun { map, filter } => sun_shadow(index, map, filter),
        ShadowMap::Layer { map, filter, layer } => {
            let coord = shadow_coord(index, &shadow_position(index));
            let shadow = shadow_filter(
                index,
                &ShadowFilterMap::Depth(map.clone()),
                filter,
                &coord,
                Some(int(i64::from(*layer))),
            );
            mix(float(1.0), shadow, shadow_intensity(index))
        }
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

/// The map and filter behind a spot or directional light's shadow.
fn planar_shadow(index: usize, map: &ShadowMap) -> Option<PlanarShadow> {
    let (map, filter) = match map {
        ShadowMap::Planar(depth) => (ShadowFilterMap::Depth(depth.clone()), ShadowFilter::Pcf),
        ShadowMap::Layer { map, filter, .. } => {
            (ShadowFilterMap::Depth(map.clone()), filter.clone())
        }
        ShadowMap::Filtered { map, filter } if !matches!(map, ShadowFilterMap::Cube(_)) => {
            (map.clone(), filter.clone())
        }
        ShadowMap::Transmitted { map, .. } => return planar_shadow(index, map),
        _ => return None,
    };
    Some(PlanarShadow { index, map, filter })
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
            let radiance = light
                .color(&LightColorContext::default())
                .div(std::f64::consts::PI);
            Some(Box::new(move |_, _| radiance.clone()))
        }
        LightKind::Hemisphere => {
            let sky_color = light.color(&LightColorContext::default());
            Some(Box::new(move |direction, roughness_value| {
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

                mix(light_ground_color(index), sky_color.clone(), weight).div(std::f64::consts::PI)
            }))
        }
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
    let light_position_world = || match ray {
        Some(ray) => ray.world.clone(),
        None => position_world(),
    };
    let color_context = LightColorContext {
        is_volume_node_material: ray.is_some(),
    };

    match light.kind {
        // `AmbientLightNode.setup()` — `irradiance += lightColor`.
        LightKind::Ambient => {
            out.push(irradiance().assign(irradiance().add(light.color(&color_context))));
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
                light.color(&color_context),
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
        // `LightProbeGridNode.setup()`: what it settles on reaches
        // `irradiance` in `light_probe_irradiance_add()`.
        LightKind::ProbeGrid => {
            light
                .probe_grid
                .as_ref()
                .expect("three-rs: a light probe grid carries its node")
                .setup(out);
            return None;
        }
        // `RectAreaLightNode` has `setupDirectRectArea()` in place of
        // `setupDirect()`: see `setup_rect_area_light`. The base
        // `LightingModel.directRectArea()`, which Phong, Lambert and Toon
        // keep, does nothing.
        LightKind::RectArea => return None,
        _ => {}
    }

    // `SpotLightNode.setupDirect()` asks for the spot attenuation before it
    // reads the light's colour, and with it the shadow.
    let projector_attenuation = (light.kind == LightKind::Projector)
        .then(|| projector_attenuation(index, light_position_world(), out));

    // `AnalyticLightNode.setupShadow()`'s `colorNode = colorNode.mul( shadow )`
    // — before the light's own attenuation. A projecting spot light reads its
    // colour in both arms of a `select`, so what the shadow assigns has to be
    // built inside each of them rather than ahead of the light.
    let mut shadow_statements = Vec::new();
    let mut color = light.color(&color_context);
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
        let shadow = shadow_node(index, map, position, &mut shadow_statements);
        color = color.mul(shadow.clone());
        // A projecting light keeps the shadow's statements to its own colour,
        // so the factor handed out on its own brings them along.
        light_shadow = Some(if light.projection.is_some() {
            NodeRef::new(Node::Block {
                statements: shadow_statements.clone(),
                result: shadow,
            })
        } else {
            shadow
        });
        // `builder.context.getShadow( this, builder )` —
        // `builtinShadowContext`'s `shadowColorNode.mul( shadowNode )`.
        if let Some(shadow) = context {
            color = color.mul(shadow.clone());
        }
    }
    if light.projection.is_none() {
        out.append(&mut shadow_statements);
    }

    let (light_direction, light_color) = match light.kind {
        LightKind::Ambient
        | LightKind::Hemisphere
        | LightKind::Probe
        | LightKind::ProbeGrid
        | LightKind::RectArea => {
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
        LightKind::Spot | LightKind::Projector => {
            let l_vector = light_view_position(index).sub(light_position_view());
            let light_direction = l_vector.clone().normalize();
            // `getSpotAttenuation( builder, angleCosine )`
            let spot_attenuation = projector_attenuation.unwrap_or_else(|| {
                let angle_cos = light_direction.clone().dot(light_target_direction(index));
                match &light.ies_map {
                    Some(IesMap(ies_map)) => {
                        ies_attenuation(index, ies_map, light_position_world(), angle_cos)
                    }
                    None => smoothstep(light_cone_cos(index), light_penumbra_cos(index), angle_cos),
                }
            });
            let attenuation = distance_attenuation(
                length(l_vector),
                light_cutoff_distance(index),
                light_decay(index),
            );
            let light_color = color.mul(spot_attenuation).mul(attenuation);
            let light_color = match &light.projection {
                None => light_color,
                Some(projection) => {
                    let light_color = NodeRef::new(Node::Block {
                        statements: shadow_statements,
                        result: to_const(None, light_color),
                    });
                    let light_coord = light_projection_uv(index, light_position_world());
                    let projected = match projection {
                        LightProjection::ColorNode(color_node) => {
                            color_node.call(light_coord.clone(), &color_context)
                        }
                        LightProjection::Map(map) => texture_uv(map, light_coord.xy()),
                    };
                    let in_spot_light_map = all(light_coord.mul(2.0).sub(1.0).abs().less_than(1.0));
                    in_spot_light_map.select(light_color.mul(projected), light_color)
                }
            };
            (light_direction, light_color)
        }
        LightKind::Directional => (light_target_direction(index), color),
        // `SunLightNode.setupDirect()`.
        LightKind::Sun => (
            transform_direction(camera_view_matrix(), light_world_position(index)),
            color,
        ),
    };
    Some(DirectLight {
        direction: light_direction,
        color: light_color,
        shadow: light_shadow,
    })
}

/// `LightsNode.setupLights()`'s last statement, after every light node, the
/// environment and `AONode` included: "Add light probe irradiance once to the
/// lighting context" when a grid was among them.
pub(crate) fn light_probe_irradiance_add(lights: &[LightDesc], out: &mut Vec<NodeRef>) {
    if lights
        .iter()
        .any(|light| light.kind == LightKind::ProbeGrid)
    {
        out.push(irradiance().assign(irradiance().add(light_probe_irradiance())));
    }
}

/// `IESSpotLightNode.getSpotAttenuation()`: the profile at the fragment's
/// angle off the light's forward axis and its angle around it.
fn ies_attenuation(
    index: usize,
    ies_map: &Texture,
    position: NodeRef,
    angle_cosine: NodeRef,
) -> NodeRef {
    // the light space coordinate used for projected maps, centered on the
    // forward axis twist calculation
    let light_coord = light_projection_uv(index, position).sub(0.5);

    // half a texel in uv
    let texel_inset = float(0.5)
        .div(texture_size(TextureSource::Texture2D(ies_map.clone()), int(0)).to(Type::Vec2));

    // the twist angle around the light's forward axis, mapping from [0, 359]deg
    // texels, offset by half a texel so it starts at the center of the first
    let twist_angle = light_coord
        .y()
        .atan2(light_coord.x())
        .remap(-PI, PI, 0.0, 1.0)
        .add(texel_inset.y());

    // the tilt angle off the forward axis spanning [0, 180]deg, inset by half a
    // texel on each side so it clamps to the center of the extreme texels
    let tilt_angle =
        angle_cosine
            .acos()
            .remap(0.0, PI, texel_inset.x(), float(1.0).sub(texel_inset.x()));

    texture_level(
        ies_map,
        vec2_join(vec![tilt_angle, twist_angle]),
        float(0.0),
    )
    .x()
}

/// `RectAreaLightNode.setupDirectRectArea()`: what `LightsNode` hands
/// `lightingModel.directRectArea()` for a `RectAreaLight`; `None` for every
/// other kind, and before `RectAreaLightNode::set_ltc()`.
pub(crate) fn setup_rect_area_light(
    light: &LightDesc,
    ltc: Option<&LtcPair>,
) -> Option<RectAreaLightData> {
    if light.kind != LightKind::RectArea {
        return None;
    }
    let Some(LtcPair { ltc_1, ltc_2 }) = ltc else {
        warn_once(
            "RectAreaLightNode: call `RectAreaLightNode::set_ltc( RectAreaLightTexturesLib::init() )` \
             before rendering a RectAreaLight; it is skipped",
        );
        return None;
    };
    let index = light.index;
    let to_view = |axis: NodeRef| {
        camera_view_matrix()
            .mul(vec4_join(vec![axis, float(0.0)]))
            .xyz()
    };
    Some(RectAreaLightData {
        light_color: light.color(&LightColorContext::default()),
        light_position: light_view_position(index),
        half_width: to_view(light_half_width(index)),
        half_height: to_view(light_half_height(index)),
        ltc_1: ltc_1.clone(),
        ltc_2: ltc_2.clone(),
    })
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
    let coord = shadow_coord(index, &shadow_position(index));
    let shadow = shadow_filter(index, map, filter, &coord, None);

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

/// `shadowPosition = shadowMatrix * vec4( shadowPositionWorld + normalWorld *
/// normalBias, 1 )`, for the light at `index`.
pub(crate) fn shadow_position(index: usize) -> NodeRef {
    shadow_matrix(index).mul(vec4_join(vec![
        shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
        float(1.0),
    ]))
}

/// `ShadowNode.setupShadowCoord()`: the perspective divide, then the Y flip
/// WebGPU needs and `bias` added to the depth, or taken from a reversed one.
/// With a logarithmic depth buffer
/// a perspective shadow camera's depth is not the projected one: it is worked
/// out from `w`, the distance in front of that camera.
pub(crate) fn shadow_coord(index: usize, position: &NodeRef) -> NodeRef {
    let logarithmic = current_context(|cx| {
        cx.logarithmic_depth_buffer && cx.perspective_shadows.contains(&index)
    });
    if logarithmic {
        let w = position.w();
        let divided = position.clone().xy().div(w.clone());
        let depth = view_z_to_logarithmic_depth(
            w.negate(),
            shadow_camera_near(index),
            shadow_camera_far(index),
        );
        return vec3_join(vec![
            divided.clone().x(),
            float(1.0).sub(divided.y()),
            depth.add(shadow_bias(index)),
        ]);
    }
    let divided = position.clone().xyz().div(position.w());
    vec3_join(vec![
        divided.clone().x(),
        float(1.0).sub(divided.clone().y()),
        if current_context(|cx| cx.reversed_depth_buffer) {
            divided.z().sub(shadow_bias(index))
        } else {
            divided.z().add(shadow_bias(index))
        },
    ])
}

/// `ShadowNode.setupShadowFilter()`: the filter inside the map, 1 outside.
pub(crate) fn shadow_filter(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    coord: &NodeRef,
    depth_layer: Option<NodeRef>,
) -> NodeRef {
    // Note there is no `z >= 0` term.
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
        depth_layer,
    });
    frustum_test.select(filtered, float(1.0))
}

/// `SunShadowNode._setupCascades()` — `examples/jsm/lights/SunShadowNode.js`:
/// the factor of whichever cascade of the atlas covers the fragment's view
/// depth, each fading into the one behind it over the last tenth of its range.
fn sun_shadow(index: usize, map: &DepthTexture, filter: &ShadowFilter) -> NodeRef {
    let map = ShadowFilterMap::Depth(map.clone());

    // Outside the cascade branches, so that what the rest of the shader also
    // reads, like the world normal, is not declared inside one.
    let shadow_position = to_var(
        None,
        vec4_join(vec![
            shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
            float(1.0),
        ]),
    );
    let view_depth = to_var(None, position_view().z().negate());
    let shadow_value = to_var(Some("shadowValue"), float(1.0));

    let mut statements = vec![
        shadow_position.clone(),
        view_depth.clone(),
        shadow_value.clone(),
    ];
    // Back to front, so each fade band can blend with the shadow behind it.
    for i in (0..CASCADE_COUNT).rev() {
        let cascade = shadow_cascade_data(index, i);
        let covered = view_depth
            .greater_than_equal(cascade.x())
            .and(view_depth.less_than(cascade.y()));
        let coord = shadow_coord(
            index,
            &shadow_cascade_matrix(index, i).mul(shadow_position.clone()),
        );
        let cascade_shadow = shadow_filter(index, &map, filter, &coord, None);
        statements.push(if_then(
            covered,
            vec![shadow_value.assign(mix(
                cascade_shadow,
                shadow_value.clone(),
                smoothstep(cascade.z(), cascade.y(), view_depth.clone()),
            ))],
        ));
    }

    to_var(
        None,
        block(
            statements,
            mix(float(1.0), shadow_value, shadow_intensity(index)),
        ),
    )
}

/// `AmbientLightNode.setup()` — `irradiance += lightColor`, no attenuation.
/// The first one's assign emits `irradiance`'s zero initialiser above it.
pub(crate) fn ambient_lights(lights: &[LightDesc], out: &mut Vec<NodeRef>) {
    for light in lights
        .iter()
        .filter(|light| light.kind == LightKind::Ambient)
    {
        out.push(irradiance().assign(irradiance().add(light.color(&LightColorContext::default()))));
    }
}

/// `reflectedLight`'s `directDiffuse` and `directSpecular`, which
/// `LightingModel.direct()` adds to.
#[derive(Clone, Debug)]
pub(crate) struct DirectTarget {
    pub diffuse: NodeRef,
    pub specular: NodeRef,
}

/// The lighting context's own.
impl Default for DirectTarget {
    fn default() -> Self {
        Self {
            diffuse: direct_diffuse(),
            specular: direct_specular(),
        }
    }
}

/// One direct light's contribution: its `lightDirection` / `lightColor` pair
/// (including the shadow factor when it casts one) fed through
/// `PhongLightingModel.direct()`.
///
/// `specular` is `PhongLightingModel`'s own constructor flag, `Some` with the
/// `materialSpecularStrength` the lobe is scaled by:
/// `MeshLambertNodeMaterial.setupLightingModel()` returns
/// `new PhongLightingModel( false )` — "( specular ) -> force lambert" — and
/// the `if ( this.specular === true )` around the `directSpecular` accumulation
/// is the whole difference between the two materials' direct term.
pub(crate) fn direct_light(
    light: &LightDesc,
    received_shadow_position: Option<&NodeRef>,
    specular: Option<NodeRef>,
    out: &mut Vec<NodeRef>,
) {
    let Some((light_direction, light_color)) = setup_light(light, received_shadow_position, out)
    else {
        return;
    };

    direct(
        light_direction,
        light_color,
        specular,
        &DirectTarget::default(),
        out,
    );
}

/// `PhongLightingModel.direct( { lightDirection, lightColor, reflectedLight } )`.
pub(crate) fn direct(
    light_direction: NodeRef,
    light_color: NodeRef,
    specular: Option<NodeRef>,
    reflected_light: &DirectTarget,
    out: &mut Vec<NodeRef>,
) {
    let DirectTarget {
        diffuse: direct_diffuse,
        specular: direct_specular,
    } = reflected_light;

    // `irradiance = dotNL * lightColor`, clamped — `getLightingIrradiance`.
    let dot_nl = normal_view().dot(light_direction.clone()).clamp(0.0, 1.0);
    let irr = dot_nl.mul(light_color);

    out.push(
        direct_diffuse
            .assign(direct_diffuse.add(irr.clone().mul(brdf_lambert(diffuse_color().xyz())))),
    );
    if let Some(specular_strength) = specular {
        out.push(
            direct_specular.assign(
                direct_specular.add(
                    irr.mul(brdf_blinn_phong(light_direction))
                        .mul(specular_strength),
                ),
            ),
        );
    }
}
