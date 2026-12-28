//! Port of `three.js/examples/jsm/tsl/lighting/data/`: `AmbientLightDataNode`,
//! `DirectionalLightDataNode`, `PointLightDataNode`, `SpotLightDataNode` and
//! `HemisphereLightDataNode`, each a scene's lights of one kind in uniform
//! arrays and the loop over them.

use crate::lights::LightKind;
use crate::materials::phong::{distance_attenuation, DirectTarget};
use crate::math::{Matrix4, Vector3};
use crate::nodes::tsl::*;
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};
use crate::renderer::LightState;

/// Which of a [`LightDataNode`]'s uniform arrays a buffer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[doc(hidden)]
pub enum LightDataField {
    /// `colorsNode` / `skyColorsNode`.
    Colors,
    /// `groundColorsNode`.
    GroundColors,
    /// `directionsNode`: in view space for a directional light, in world
    /// space for a hemisphere light.
    Directions,
    /// `positionsAndCutoffNode`.
    PositionsAndCutoff,
    /// `decaysNode`.
    Decays,
    /// `directionsAndDecayNode`.
    DirectionsAndDecay,
    /// `conesNode`.
    Cones,
}

impl LightDataField {
    /// One light's element, as the data nodes' `update()`s fill it in.
    fn element(self, kind: LightKind, light: &LightState, camera_view: &Matrix4) -> [f64; 4] {
        let view_direction = || {
            let mut direction = Vector3::ZERO;
            direction
                .sub_vectors(&light.world_position, &light.target_position)
                .transform_direction(camera_view);
            direction
        };
        match self {
            Self::Colors => [light.color.r, light.color.g, light.color.b, 0.0],
            Self::GroundColors => {
                let color = light.ground_color;
                [color.r, color.g, color.b, 0.0]
            }
            Self::Directions => {
                let v = if kind == LightKind::Hemisphere {
                    let mut position = light.world_position;
                    *position.normalize()
                } else {
                    view_direction()
                };
                [v.x, v.y, v.z, 0.0]
            }
            Self::PositionsAndCutoff => {
                let p = light.view_position;
                [p.x, p.y, p.z, light.distance]
            }
            Self::Decays => [light.decay, 0.0, 0.0, 0.0],
            Self::DirectionsAndDecay => {
                let v = view_direction();
                [v.x, v.y, v.z, light.decay]
            }
            Self::Cones => [light.cone_cos, light.penumbra_cos, 0.0, 0.0],
        }
    }

    /// The whole array, `max_count` elements of four floats.
    pub(crate) fn elements(
        self,
        kind: LightKind,
        max_count: usize,
        lights: &[LightState],
        camera_view: &Matrix4,
    ) -> Vec<f32> {
        let mut data = vec![0.0; max_count * 4];
        for (out, light) in data
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(batch(kind, lights))
        {
            for (out, v) in out.iter_mut().zip(self.element(kind, light, camera_view)) {
                *out = v as f32;
            }
        }
        data
    }
}

/// The lights of a pass that a data node of `kind` holds, in its order.
fn batch(kind: LightKind, lights: &[LightState]) -> impl Iterator<Item = &LightState> {
    lights
        .iter()
        .filter(move |light| light.batched == Some(kind))
}

/// `countNode.value`.
pub(crate) fn batch_count(kind: LightKind, max_count: usize, lights: &[LightState]) -> usize {
    batch(kind, lights).count().min(max_count)
}

/// `AmbientLightDataNode.update()`: the lights' colours, summed.
pub(crate) fn batch_color(lights: &[LightState]) -> [f64; 3] {
    batch(LightKind::Ambient, lights).fold([0.0; 3], |[r, g, b], light| {
        [r + light.color.r, g + light.color.g, b + light.color.b]
    })
}

/// What `LightingModel.direct()` is given for the light of one iteration: the
/// direction to it, its colour, the accumulators and the loop's body.
pub(crate) type Direct<'a> = dyn FnMut(NodeRef, NodeRef, &DirectTarget, &mut Vec<NodeRef>) + 'a;

/// A scene's lights of one kind, read from uniform arrays in a loop as long as
/// the number of lights there are.
#[derive(Debug)]
#[doc(hidden)]
pub struct LightDataNode {
    kind: LightKind,
    max_count: usize,
    arrays: Vec<(LightDataField, UniformArray)>,
}

/// The values are the pass's own, so the generated code depends on no more
/// than this: `customCacheKey()` hashes the type names.
impl std::hash::Hash for LightDataNode {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.kind, self.max_count).hash(state);
    }
}

impl LightDataNode {
    /// `new PointLightDataNode( maxCount )` and its four siblings, by `kind`.
    pub fn new(kind: LightKind, max_count: usize) -> Self {
        use LightDataField::*;
        let fields: &[LightDataField] = match kind {
            LightKind::Directional => &[Colors, Directions],
            LightKind::Point => &[Colors, PositionsAndCutoff, Decays],
            LightKind::Spot => &[Colors, PositionsAndCutoff, DirectionsAndDecay, Cones],
            LightKind::Hemisphere => &[Colors, GroundColors, Directions],
            _ => &[],
        };
        // An array of no elements is not valid WGSL. The count is still 0.
        let length = max_count.max(1);
        Self {
            kind,
            max_count,
            arrays: fields
                .iter()
                .map(|&field| (field, uniform_array_light_data(kind, field, length)))
                .collect(),
        }
    }

    /// Which lights these are.
    pub fn kind(&self) -> LightKind {
        self.kind
    }

    fn array(&self, field: LightDataField) -> &UniformArray {
        let (_, array) = self
            .arrays
            .iter()
            .find(|(f, _)| *f == field)
            .expect("three-rs: the light kind has this array");
        array
    }

    /// `setup( builder )`: the statements that add these lights to
    /// `irradiance`, or to `reflected_light` through the lighting model's
    /// `direct`. `surface_position` is `builder.context.positionView`.
    pub(crate) fn setup(
        &self,
        surface_position: Option<&NodeRef>,
        reflected_light: &DirectTarget,
        direct: &mut Direct,
        out: &mut Vec<NodeRef>,
    ) {
        use LightDataField::*;
        let render_uniform =
            |source: UniformSource, ty: Type| uniform(source, ty, UniformGroup::Render, None);

        if self.kind == LightKind::Ambient {
            let color = render_uniform(UniformSource::LightDataColor, Type::Vec3);
            out.push(irradiance().assign(irradiance().add(color)));
            return;
        }

        let count = render_uniform(
            UniformSource::LightDataCount(self.kind, self.max_count),
            Type::I32,
        );

        if self.kind == LightKind::Hemisphere {
            out.push(loop_n("i", count, |i| {
                let sky_color = self.array(Colors).element_xyz(i.clone());
                let ground_color = self.array(GroundColors).element_xyz(i.clone());
                let light_direction = self.array(Directions).element_xyz(i.clone());

                let hemi_diffuse_weight = normal_world().dot(light_direction).mul(0.5).add(0.5);
                let value = mix(ground_color, sky_color, hemi_diffuse_weight);
                vec![irradiance().assign(irradiance().add(value))]
            }));
            return;
        }

        let (diffuse_name, specular_name) = match self.kind {
            LightKind::Directional => ("dynDirectionalDiffuse", "dynDirectionalSpecular"),
            LightKind::Point => ("dynPointDiffuse", "dynPointSpecular"),
            _ => ("dynSpotDiffuse", "dynSpotSpecular"),
        };
        let dynamic = DirectTarget {
            diffuse: vec3(0.0, 0.0, 0.0).to_var(diffuse_name),
            specular: vec3(0.0, 0.0, 0.0).to_var(specular_name),
        };
        out.push(dynamic.diffuse.clone());
        out.push(dynamic.specular.clone());

        out.push(loop_n("i", count, |i| {
            let mut body = Vec::new();
            let color = self.array(Colors).element_xyz(i.clone());
            let (light_direction, light_color) = if self.kind == LightKind::Directional {
                let light_color = to_var(None, color);
                let light_direction = to_var(
                    None,
                    self.array(Directions).element_xyz(i.clone()).normalize(),
                );
                body.extend([light_color.clone(), light_direction.clone()]);
                (light_direction, light_color)
            } else {
                let position_and_cutoff = self.array(PositionsAndCutoff);
                let light_view_position = position_and_cutoff.element_xyz(i.clone());
                let cutoff_distance = position_and_cutoff.element_w(i.clone());
                let surface_position = surface_position.cloned().unwrap_or_else(position_view);

                let light_vector = to_var(None, light_view_position.sub(surface_position));
                let light_direction = to_var(None, light_vector.normalize());
                body.extend([light_vector.clone(), light_direction.clone()]);
                let light_distance = length(light_vector);

                let light_color =
                    if self.kind == LightKind::Point {
                        let decay_exponent = self.array(Decays).element_x(i.clone());
                        color.mul(distance_attenuation(
                            light_distance,
                            cutoff_distance,
                            decay_exponent,
                        ))
                    } else {
                        let direction_and_decay = self.array(DirectionsAndDecay);
                        let spot_direction = direction_and_decay.element_xyz(i.clone());
                        let decay_exponent = direction_and_decay.element_w(i.clone());
                        let cone = self.array(Cones).element_xy(i.clone());
                        let angle_cos = light_direction.dot(spot_direction);
                        color.mul(smoothstep(cone.x(), cone.y(), angle_cos)).mul(
                            distance_attenuation(light_distance, cutoff_distance, decay_exponent),
                        )
                    };
                let light_color = to_var(None, light_color);
                body.push(light_color.clone());
                (light_direction, light_color)
            };

            direct(light_direction, light_color, &dynamic, &mut body);
            body
        }));

        let DirectTarget { diffuse, specular } = reflected_light;
        out.push(diffuse.assign(diffuse.add(dynamic.diffuse)));
        out.push(specular.assign(specular.add(dynamic.specular)));
    }
}
