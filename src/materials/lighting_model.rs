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

use super::phong::{self, DirectTarget, LightDesc, RayPosition, RectAreaLightData};
use crate::addons::lighting::LightDataNode;
use crate::lights::{LightKind, LtcPair};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;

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
    /// Which light this is: `lightNode.light`'s class.
    pub light_kind: LightKind,
    /// `lightNode.shadowNode` — the light's shadow factor on its own, which
    /// `light_color` already includes. `None` where the light casts no shadow
    /// or the object receives none.
    pub shadow_node: Option<NodeRef>,
    /// The accumulators this light's contribution is added to.
    pub reflected_light: ReflectedLight,
}

/// `LightingModel.directRectArea()`'s argument:
/// `RectAreaLightNode.setupDirectRectArea()`'s light, tables and half axes
/// with the context's `reflectedLight`, by
/// `LightsNode.setupDirectRectAreaLight()`.
#[derive(Clone, Debug)]
pub struct DirectRectAreaData {
    /// The light, its half axes and the two LTC tables.
    pub light: RectAreaLightData,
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
    lights: &'a [LightDesc],
    light_data: &'a [Rc<LightDataNode>],
    ltc: Option<&'a LtcPair>,
    received_shadow_position: Option<&'a NodeRef>,
    /// `builder.context`'s `positionWorld`, `positionView` and `shadowFilter`,
    /// while `VolumetricLightingModel` has them set.
    pub(crate) ray: Option<RayPosition>,
}

impl LightingBuilder<'_> {
    /// `stack.add( node )`.
    pub fn push(&mut self, node: NodeRef) {
        self.stack.push(node);
    }

    /// `builder.lightsNode.setupLights( builder, lightNodes )`: every light
    /// is built in `LightsNode` order, and each direct one ends in
    /// `lightingModel.direct()`, or `directRectArea()` for a `RectAreaLight`.
    /// Ambient and hemisphere lights add to the
    /// `irradiance` property and call `lightingModel.indirectRadiance()`
    /// instead, as their `setup()`s do.
    pub fn setup_lights<M: LightingModel + ?Sized>(&mut self, model: &M) {
        for light in self.lights {
            if let Some(rect_area) = phong::setup_rect_area_light(light, self.ltc) {
                let data = DirectRectAreaData {
                    light: rect_area,
                    reflected_light: self.reflected_light.clone(),
                };
                model.direct_rect_area(&data, self);
                continue;
            }
            let Some(direct) = phong::setup_light_at(
                light,
                self.received_shadow_position,
                self.ray.as_ref(),
                &mut self.stack,
            ) else {
                if let Some(radiance_at) = phong::radiance_at(light) {
                    model.indirect_radiance(&radiance_at, self);
                }
                continue;
            };
            let data = DirectLightData {
                light_direction: direct.direction,
                light_color: direct.color,
                reflected_light: self.reflected_light.clone(),
                light_kind: light.kind,
                shadow_node: direct.shadow,
            };
            model.direct(&data, self);
        }
        // `DynamicLightsNode.setupLightsNode()` puts the data nodes last.
        for node in self.light_data {
            let reflected_light = self.reflected_light.clone();
            let surface_position = self.ray.as_ref().map(|ray| ray.view.clone());
            let mut stack = std::mem::take(&mut self.stack);
            node.setup(
                surface_position.as_ref(),
                &DirectTarget {
                    diffuse: reflected_light.direct_diffuse.clone(),
                    specular: reflected_light.direct_specular.clone(),
                },
                &mut |light_direction, light_color, dynamic, body| {
                    let data = DirectLightData {
                        light_direction,
                        light_color,
                        reflected_light: ReflectedLight {
                            direct_diffuse: dynamic.diffuse.clone(),
                            direct_specular: dynamic.specular.clone(),
                            ..reflected_light.clone()
                        },
                        light_kind: node.kind(),
                        shadow_node: None,
                    };
                    std::mem::swap(&mut self.stack, body);
                    model.direct(&data, self);
                    std::mem::swap(&mut self.stack, body);
                },
                &mut stack,
            );
            self.stack = stack;
        }
        phong::light_probe_irradiance_add(self.lights, &mut self.stack);
    }
}

/// `LightingModel` — the base class a custom model extends. Every method
/// defaults to three's base implementation: `start()` sets up the lights and
/// then calls `indirect()`, and the rest do nothing.
///
/// `ambientOcclusion()` is not here: nothing calls it on a model the port does
/// not ship.
pub trait LightingModel: Debug {
    /// `isRequired( lightsNode )` — whether the lighting pass runs at all.
    /// `has_lights` is `lightsNode.hasLights`, three's default answer; a model
    /// that lights itself returns `true`.
    fn is_required(&self, has_lights: bool) -> bool {
        has_lights
    }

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
    fn direct_rect_area(&self, _data: &DirectRectAreaData, _builder: &mut LightingBuilder) {}

    /// `indirectRadiance( radianceAt, builder )` — an ambient or hemisphere
    /// light as a distant environment. `radiance_at( direction, roughness )`
    /// is its prefiltered radiance along a world-space direction.
    fn indirect_radiance(
        &self,
        _radiance_at: &dyn Fn(NodeRef, NodeRef) -> NodeRef,
        _builder: &mut LightingBuilder,
    ) {
    }

    /// `indirect( builder )`.
    fn indirect(&self, _builder: &mut LightingBuilder) {}

    /// Whether `finish()` leaves light that is already multiplied by the
    /// coverage, so that a material with `premultipliedAlpha` returns it as it
    /// is. three has this as `VolumeNodeMaterial.setupPremultipliedAlpha()`.
    fn returns_premultiplied_light(&self) -> bool {
        false
    }
}

/// Port of `three.js/src/nodes/functions/ShadowMaskModel.js`, the model of
/// [`ShadowNodeMaterial`](super::ShadowNodeMaterial): the product of the
/// lights' shadow factors, whatever their colour, intensity or attenuation,
/// is what the surface lets through.
#[derive(Debug)]
pub struct ShadowMaskModel {
    /// `float( 1 ).toVar( 'shadowMask' )`.
    shadow_node: NodeRef,
}

impl ShadowMaskModel {
    /// `new ShadowMaskModel()`.
    pub fn new() -> Self {
        Self {
            shadow_node: float(1.0).to_var("shadowMask"),
        }
    }
}

impl Default for ShadowMaskModel {
    fn default() -> Self {
        Self::new()
    }
}

impl LightingModel for ShadowMaskModel {
    fn direct(&self, data: &DirectLightData, builder: &mut LightingBuilder) {
        if let Some(shadow_node) = &data.shadow_node {
            builder.push(self.shadow_node.mul_assign(shadow_node.clone()));
        }
    }

    fn finish(&self, builder: &mut LightingBuilder) {
        builder.push(diffuse_color().w().mul_assign(self.shadow_node.one_minus()));
        builder.push(outgoing_light().assign(diffuse_color().xyz()));
    }
}

/// `LightsNode.setup()` with a `lightingModel` in the context: `start()`,
/// the `totalDiffuse` / `totalSpecular` / `outgoingLight` tail, `finish()`.
/// Returns the `outgoingLight` property. `backdrop` is the material's
/// `backdropNode` blend over `directDiffuse + indirectDiffuse`, the identity
/// without one.
pub(crate) fn lights_node(
    model: &dyn LightingModel,
    lights: &[LightDesc],
    light_data: &[Rc<LightDataNode>],
    ltc: Option<&LtcPair>,
    received_shadow_position: Option<&NodeRef>,
    backdrop: &dyn Fn(NodeRef) -> NodeRef,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    let mut builder = LightingBuilder {
        stack: Vec::new(),
        reflected_light: ReflectedLight::new(),
        lights,
        light_data,
        ltc,
        received_shadow_position,
        ray: None,
    };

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
