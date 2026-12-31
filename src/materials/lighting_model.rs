//! Port of `three.js/src/nodes/core/LightingModel.js` as a trait a user can
//! implement, and of the part of `LightsNode.setup()` that drives one.
//!
//! The port's built-in models (Phong, Lambert, Physical) stay the `match` on
//! [`MaterialKind`](super::MaterialKind) in `node_material.rs`, which is how
//! they were ported; this trait is the way *in* for a model the port does not
//! ship, as `webgpu_lights_custom` does:
//!
//! ```js
//! class CustomLightingModel extends THREE.LightingModel {
//!     direct( { lightColor, reflectedLight } ) {
//!         reflectedLight.directDiffuse.addAssign( lightColor );
//!     }
//! }
//! material.lightsNode = lights( [ … ] ).context( { lightingModel } );
//! ```
//!
//! three's methods append to the builder's current stack implicitly; here
//! they push onto [`LightingBuilder::stack`], the same `Vec<NodeRef>` of
//! statements the rest of the material setup writes into. See
//! `docs/nodes.md` §40.

use std::fmt::Debug;
use std::rc::Rc;

use super::phong::{self, LightDesc};
use crate::lights::LightKind;
use crate::nodes::tsl::*;
use crate::nodes::{NodeRef, RectAreaLightNode, Type};
use crate::textures::Texture;

/// `LightingContextNode.getContext().reflectedLight` — the four accumulators,
/// each `vec3().toVar( name )`, so each is declared (and zeroed) where it is
/// first read rather than up front. That is why three's dump of
/// `webgpu_lights_custom` zeroes `directDiffuse` above the first light but
/// `indirectDiffuse` only in `totalDiffuse`'s line.
#[derive(Clone, Debug)]
pub struct ReflectedLight {
    /// `directDiffuse` — the sum of every direct light's diffuse contribution.
    pub direct_diffuse: NodeRef,
    /// `directSpecular` — the sum of every direct light's specular contribution.
    pub direct_specular: NodeRef,
    /// `indirectDiffuse` — the ambient / hemisphere / environment diffuse term.
    pub indirect_diffuse: NodeRef,
    /// `indirectSpecular` — the environment's specular (reflection) term.
    pub indirect_specular: NodeRef,
}

impl ReflectedLight {
    fn new() -> Self {
        let zero = || vec3(0.0, 0.0, 0.0);
        Self {
            direct_diffuse: zero().to_var("directDiffuse"),
            direct_specular: zero().to_var("directSpecular"),
            indirect_diffuse: zero().to_var("indirectDiffuse"),
            indirect_specular: zero().to_var("indirectSpecular"),
        }
    }

    /// The built-in `LightingContextNode` property handles used by
    /// `PhysicalLightingModel`.
    pub(crate) fn properties() -> Self {
        Self {
            direct_diffuse: direct_diffuse(),
            direct_specular: direct_specular(),
            indirect_diffuse: indirect_diffuse(),
            indirect_specular: indirect_specular(),
        }
    }
}

/// `LightingModel.direct()`'s argument: `AnalyticLightNode.setupDirect()`'s
/// `{ lightDirection, lightColor }`, spread together with the context's
/// `reflectedLight` by `LightsNode.setupDirectLight()`.
#[derive(Clone, Debug)]
pub struct DirectLightData {
    /// The direction from the surface towards the light.
    pub light_direction: NodeRef,
    /// The light's colour times its intensity, shadow and distance / cone
    /// attenuation.
    pub light_color: NodeRef,
    /// The accumulators this light's contribution is added to.
    pub reflected_light: ReflectedLight,
}

/// `LightingModel.directRectArea()`'s argument:
/// `RectAreaLightNode.setupDirectRectArea()`'s data plus `reflectedLight`.
#[derive(Clone, Debug)]
pub struct DirectRectAreaLightData {
    /// The light's colour times its intensity.
    pub light_color: NodeRef,
    /// The light's position in view space.
    pub light_position: NodeRef,
    /// Half the light's width vector in view space.
    pub half_width: NodeRef,
    /// Half the light's height vector in view space.
    pub half_height: NodeRef,
    /// First LTC lookup texture (`LTC_FLOAT_1` or `LTC_HALF_1`).
    pub ltc_1: Texture,
    /// Second LTC lookup texture (`LTC_FLOAT_2` or `LTC_HALF_2`).
    pub ltc_2: Texture,
    /// The accumulators this light's contribution is added to.
    pub reflected_light: ReflectedLight,
}

/// The part of `NodeBuilder` a lighting model sees: the statement stack its
/// methods append to, the `reflectedLight` context and `builder.lightsNode`'s
/// list of lights.
#[derive(Debug)]
pub struct LightingBuilder<'a> {
    /// The statements this lighting pass appends, in order.
    pub stack: Vec<NodeRef>,
    /// The four running accumulators every light's contribution is added to.
    pub reflected_light: ReflectedLight,
    /// `context.irradiance`: what the ambient, hemisphere and probe lights
    /// add up to, for `indirect()` to read.
    pub irradiance: NodeRef,
    /// `context.ambientOcclusion`, 1 until an [`AoNode`] multiplies it.
    pub ambient_occlusion: NodeRef,
    /// `context.radiance`.
    pub radiance: NodeRef,
    /// `context.iblIrradiance`.
    pub ibl_irradiance: NodeRef,
    lights: &'a [LightDesc],
    material_lightings: &'a [Rc<dyn LightingNode>],
    received_shadow_position: Option<&'a NodeRef>,
    float32_filterable: bool,
}

impl LightingBuilder<'_> {
    /// `stack.add( node )`.
    pub fn push(&mut self, node: NodeRef) {
        self.stack.push(node);
    }

    /// `builder.lightsNode.setupLights( builder, lightNodes )`: every light
    /// is built in `LightsNode` order, punctual lights ending in
    /// `lightingModel.direct()` and rect area lights in
    /// `lightingModel.direct_rect_area()`. Ambient, hemisphere and probe
    /// lights add to `irradiance` instead. The context's `materialLightings`
    /// follow the lights.
    pub fn setup_lights<M: LightingModel + ?Sized>(&mut self, model: &M) {
        for light in self.lights {
            light.setup(self, |builder| {
                if light.kind == LightKind::RectArea {
                    let data = RectAreaLightNode::setup_direct_rect_area(
                        light.index,
                        builder.float32_filterable,
                        builder.reflected_light.clone(),
                    );
                    model.direct_rect_area(&data, builder);
                    return;
                }
                let Some((light_direction, light_color)) = phong::setup_light_into(
                    light,
                    builder.received_shadow_position,
                    &builder.irradiance,
                    &mut builder.stack,
                ) else {
                    return;
                };
                let data = DirectLightData {
                    light_direction,
                    light_color,
                    reflected_light: builder.reflected_light.clone(),
                };
                model.direct(&data, builder);
            });
        }
        for lighting in self.material_lightings {
            lighting.setup(self);
        }
    }
}

/// `LightingNode`: an entry of [`lighting_context`](crate::nodes::tsl::lighting_context)'s
/// `materialLightings`, which adds to the context's accumulators.
pub trait LightingNode: Debug {
    /// `setup( builder )`.
    fn setup(&self, builder: &mut LightingBuilder);
}

/// `IrradianceNode`: adds its node to `irradiance`.
#[derive(Clone, Debug)]
pub struct IrradianceNode(pub NodeRef);

impl LightingNode for IrradianceNode {
    fn setup(&self, builder: &mut LightingBuilder) {
        let irradiance = builder.irradiance.clone();
        builder.push(irradiance.assign(irradiance.add(self.0.clone())));
    }
}

/// `AONode`: multiplies `ambientOcclusion` by its node.
#[derive(Clone, Debug)]
pub struct AoNode(pub NodeRef);

impl LightingNode for AoNode {
    fn setup(&self, builder: &mut LightingBuilder) {
        let ao = builder.ambient_occlusion.clone();
        builder.push(ao.assign(ao.mul(self.0.clone())));
    }
}

/// `LightingModel` — the base class a custom model extends. Every method
/// defaults to three's base implementation: `start()` sets up the lights and
/// then calls `indirect()`, and the rest do nothing.
///
/// `ambientOcclusion()` is not here: nothing calls it on a model the port
/// does not ship.
pub trait LightingModel: Debug {
    /// `start( builder )`.
    fn start(&self, builder: &mut LightingBuilder) {
        builder.setup_lights(self);
        self.indirect(builder);
    }

    /// `finish( builder )`.
    fn finish(&self, _builder: &mut LightingBuilder) {}

    /// `direct( lightData, builder )`.
    fn direct(&self, _data: &DirectLightData, _builder: &mut LightingBuilder) {}

    /// `directRectArea( lightData, builder )`.
    fn direct_rect_area(&self, _data: &DirectRectAreaLightData, _builder: &mut LightingBuilder) {}

    /// `indirect( builder )`.
    fn indirect(&self, _builder: &mut LightingBuilder) {}
}

/// `LightsNode.setup()`'s backdrop: `backdrop` over `base`, mixed by `alpha`
/// when there is one. `base` unchanged without a backdrop.
///
/// A `vec4` backdrop (a viewport texture tap) makes the `mix` a `vec4` one,
/// over `vec4( base, 1 )`, as three's type promotion has it.
pub(crate) fn backdrop_blend(
    backdrop: Option<&NodeRef>,
    alpha: Option<&NodeRef>,
    base: NodeRef,
) -> NodeRef {
    let Some(backdrop) = backdrop else {
        return base;
    };
    let blended = match alpha {
        Some(alpha) if backdrop.ty().components() == 4 => mix(
            vec4_join(vec![base, float(1.0)]),
            backdrop.clone(),
            alpha.clone(),
        ),
        Some(alpha) => mix(base, backdrop.clone(), alpha.clone()),
        None => backdrop.clone(),
    };
    match blended.ty() {
        Type::Vec3 => blended,
        Type::Vec4 => blended.xyz(),
        _ => blended.to(Type::Vec3),
    }
}

/// A material's `LightsNode`, over the accumulators every built-in flow shares.
pub(crate) fn lights_node(
    model: &dyn LightingModel,
    lights: &[LightDesc],
    received_shadow_position: Option<&NodeRef>,
    float32_filterable: bool,
    backdrop: &dyn Fn(NodeRef) -> NodeRef,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    let builder = LightingBuilder {
        stack: Vec::new(),
        reflected_light: ReflectedLight::new(),
        irradiance: irradiance(),
        ambient_occlusion: ambient_occlusion(),
        radiance: radiance(),
        ibl_irradiance: ibl_irradiance(),
        lights,
        material_lightings: &[],
        received_shadow_position,
        float32_filterable,
    };
    run(model, builder, backdrop, out)
}

/// `LightingContextNode`: a `LightsNode` over accumulators of its own, so it
/// can sit inside a material that is itself lit.
pub(crate) fn lighting_context(
    model: &dyn LightingModel,
    lights: &[LightDesc],
    material_lightings: &[Rc<dyn LightingNode>],
    received_shadow_position: Option<&NodeRef>,
    float32_filterable: bool,
    backdrop: &dyn Fn(NodeRef) -> NodeRef,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    let zero = |name| vec3(0.0, 0.0, 0.0).to_var(name);
    let builder = LightingBuilder {
        stack: Vec::new(),
        reflected_light: ReflectedLight::new(),
        irradiance: zero("irradiance"),
        ambient_occlusion: float(1.0).to_var("ambientOcclusion"),
        radiance: zero("radiance"),
        ibl_irradiance: zero("iblIrradiance"),
        lights,
        material_lightings,
        received_shadow_position,
        float32_filterable,
    };
    run(model, builder, backdrop, out)
}

/// `LightsNode.setup()` with a `lightingModel` in the context: `start()`,
/// the `totalDiffuse` / `totalSpecular` / `outgoingLight` tail, `finish()`.
/// Returns the `outgoingLight` property. `backdrop` is the material's
/// `backdropNode` blend over `directDiffuse + indirectDiffuse`, the identity
/// without one.
fn run(
    model: &dyn LightingModel,
    mut builder: LightingBuilder<'_>,
    backdrop: &dyn Fn(NodeRef) -> NodeRef,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    model.start(&mut builder);

    let ReflectedLight {
        direct_diffuse,
        direct_specular,
        indirect_diffuse,
        indirect_specular,
    } = builder.reflected_light.clone();
    builder.push(total_diffuse().assign(backdrop(direct_diffuse.add(indirect_diffuse))));
    builder.push(total_specular().assign(direct_specular.add(indirect_specular)));
    builder.push(outgoing_light().assign(total_diffuse().add(total_specular())));

    model.finish(&mut builder);

    out.extend(builder.stack);
    outgoing_light()
}
