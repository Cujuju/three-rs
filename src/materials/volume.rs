//! Port of `three.js/src/materials/nodes/VolumeNodeMaterial.js` and
//! `three.js/src/nodes/functions/VolumetricLightingModel.js` — a mesh whose
//! geometry bounds a participating medium, lit by marching a ray through it.
//!
//! three's `VolumeNodeMaterial` is a `NodeMaterial` with a lighting model of
//! its own. So is this one: [`VolumeNodeMaterial::build`] returns the crate's
//! material struct with the volume's defaults and a
//! [`LightingModel`] that holds the volume's nodes.
//!
//! # What is ported, and what is not
//!
//! * three takes a mesh's own `boundingBox` for skinned, batched and
//!   instanced meshes and computes it when it is `null`. Here a skinned or a
//!   batched mesh whose box has not been computed, and every instanced mesh,
//!   uses the box of its geometry.
//! * The WebGL branches (all steps on every ray, no `Break()`) are left out.

use std::rc::Rc;

use super::lighting_model::{DirectLightData, DirectRectAreaData, LightingBuilder, LightingModel};
use super::phong::{RayPosition, RectAreaLightData};
use super::{MeshBasicNodeMaterial, Side};
use crate::core::{BoundingBox, Object3D};
use crate::lights::LightKind;
use crate::math::Vector3;
use crate::nodes::builder::current_context;
use crate::nodes::node::{FnDef, Lazy, SettableValue, Type};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;

/// `Fn( ( { positionRay } ) => { … } )`: a property of the medium at a
/// world-space point on the ray.
pub type VolumeFn = Rc<dyn Fn(&NodeRef) -> NodeRef>;

/// `class VolumeNodeMaterial extends NodeMaterial`.
///
/// ```no_run
/// # use std::rc::Rc;
/// # use three_rs::materials::volume::VolumeNodeMaterial;
/// # use three_rs::nodes::tsl::*;
/// let mut volume = VolumeNodeMaterial::default();
/// volume.steps.set(vec![12.0]);
/// volume.scattering_node = Some(Rc::new(|position_ray| {
///     position_ray.y().negate().exp()
/// }));
/// let material = volume.build();
/// ```
#[derive(Clone)]
pub struct VolumeNodeMaterial {
    /// `steps` — how many steps a ray through the whole volume takes, 25 by
    /// default. A uniform: write it at any time.
    pub steps: SettableValue,
    /// `offsetNode` — how far to move the first step, as a fraction of a
    /// step, to turn banding into noise.
    pub offset_node: Option<NodeRef>,
    /// `scatteringNode` — the density at a point of the ray, `1` without it.
    pub scattering_node: Option<VolumeFn>,
    /// `scatteringEmissiveNode` — the light the medium itself gives off at a
    /// point of the ray.
    pub scattering_emissive_node: Option<VolumeFn>,
    /// `scatteringAnisotropyNode` — the Henyey-Greenstein `g`, from -1
    /// (backward) to 1 (forward).
    pub scattering_anisotropy_node: Option<NodeRef>,
    /// `depthNode` — the depth of the opaque scene in front of or inside the
    /// volume, where the ray ends.
    pub depth_node: Option<NodeRef>,
}

impl Default for VolumeNodeMaterial {
    fn default() -> Self {
        Self {
            steps: SettableValue::new(vec![25.0]),
            offset_node: None,
            scattering_node: None,
            scattering_emissive_node: None,
            scattering_anisotropy_node: None,
            depth_node: None,
        }
    }
}

impl std::fmt::Debug for VolumeNodeMaterial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VolumeNodeMaterial")
            .field("steps", &self.steps)
            .finish_non_exhaustive()
    }
}

impl VolumeNodeMaterial {
    /// The material to give a mesh: `lights`, `transparent`, `BackSide`,
    /// `premultipliedAlpha`, and neither depth test nor depth write.
    pub fn build(self) -> MeshBasicNodeMaterial {
        MeshBasicNodeMaterial {
            // three's class has no `color`, which reads as black.
            color_node: Some(vec3(0.0, 0.0, 0.0)),
            lights: true,
            transparent: true,
            side: Side::Back,
            premultiplied_alpha: true,
            depth_test: false,
            depth_write: false,
            lighting_model: Some(Rc::new(VolumetricLightingModel::new(self))),
            ..MeshBasicNodeMaterial::new()
        }
    }
}

/// `getBoundingBox( object )`.
fn bounding_box(object: &Object3D) -> BoundingBox {
    let own = object
        .skinned_mesh()
        .and_then(|mesh| mesh.bounding_box)
        .or_else(|| {
            object
                .payload
                .batched_mesh()
                .and_then(|mesh| mesh.bounding_box)
        });
    match own {
        Some(own) => BoundingBox {
            min: own.min,
            max: own.max,
        },
        None => object
            .geometry()
            .and_then(|geometry| geometry.compute_bounding_box())
            .unwrap_or(BoundingBox {
                min: Vector3::ZERO,
                max: Vector3::ZERO,
            }),
    }
}

/// `henyeyGreenstein( cosTheta, g )`: the phase function, normalized so that
/// isotropic scattering (`g = 0`) returns 1.
fn henyey_greenstein(cos_theta: NodeRef, g: NodeRef) -> NodeRef {
    thread_local! { static DEF: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = DEF.with(|def| {
        def.get(|| {
            shader_fn(
                None,
                vec![("cosTheta", Type::F32), ("g", Type::F32)],
                Type::F32,
                |args| {
                    let (cos_theta, g) = (args[0].clone(), args[1].clone());
                    let g2 = g.mul(g.clone());
                    g2.one_minus()
                        .div(g2.add(1.0).sub(g.mul(2.0).mul(cos_theta)).pow(1.5))
                },
            )
        })
    });
    call(&def, vec![cos_theta, g])
}

/// `max( v.x, v.y, v.z )`.
fn max_component(v: &NodeRef) -> NodeRef {
    v.x().max(v.y()).max(v.z())
}

/// `class VolumetricLightingModel extends LightingModel`.
#[derive(Debug)]
struct VolumetricLightingModel {
    material: VolumeNodeMaterial,
    bounding_box_min: NodeRef,
    bounding_box_max: NodeRef,
    material_steps: NodeRef,
    incoming_light: NodeRef,
    outgoing_ray_light: NodeRef,
    /// `_anisotropy`.
    anisotropy: Option<NodeRef>,
    /// `_viewDirection`.
    view_direction: NodeRef,
}

impl VolumetricLightingModel {
    fn new(material: VolumeNodeMaterial) -> Self {
        let corner = |pick: fn(BoundingBox) -> Vector3| {
            uniform_object(Type::Vec3, move |object| {
                let corner = pick(bounding_box(object));
                vec![corner.x, corner.y, corner.z]
            })
        };
        Self {
            bounding_box_min: corner(|bounds| bounds.min),
            bounding_box_max: corner(|bounds| bounds.max),
            material_steps: uniform(
                crate::nodes::node::UniformSource::Settable(material.steps.clone()),
                Type::I32,
                crate::nodes::node::UniformGroup::Object,
                None,
            ),
            incoming_light: property("incomingLight", Type::Vec3),
            outgoing_ray_light: property("outgoingRayLight", Type::Vec3),
            anisotropy: material
                .scattering_anisotropy_node
                .as_ref()
                .map(|g| g.to_float().clamp(-0.99, 0.99)),
            view_direction: position_view_direction().negate(),
            material,
        }
    }

    /// One turn of `Loop( steps, () => { … } )`.
    fn step(
        &self,
        builder: &mut LightingBuilder,
        position_ray: NodeRef,
        dist_travelled: &NodeRef,
        transmittance: &NodeRef,
        ray_length: &NodeRef,
        step_size: &NodeRef,
    ) {
        let incoming = &self.incoming_light;
        let outgoing = &self.outgoing_ray_light;

        builder.ray = Some(RayPosition {
            view: camera_view_matrix()
                .mul(vec4_join(vec![position_ray.clone(), float(1.0)]))
                .xyz(),
            world: position_ray.clone(),
        });
        builder.push(incoming.assign(float(0.0).to_vec3()));

        // `super.start( builder )`.
        builder.setup_lights(self);
        self.indirect(builder);
        builder.ray = None;

        // The density absorbs light whether the volume is lit or not.
        let density = match &self.material.scattering_node {
            Some(scattering) => scattering(&position_ray).to_vec3(),
            None => vec3(1.0, 1.0, 1.0),
        };
        let density = to_var(None, density.mul(0.01));
        builder.push(density.clone());

        let step_light = to_var(None, incoming.mul(density.clone()));
        builder.push(step_light.clone());
        if let Some(emissive) = &self.material.scattering_emissive_node {
            builder.push(
                step_light.assign(step_light.add(emissive(&position_ray).to_vec3().mul(0.01))),
            );
        }

        // The jittered last step can be past the end of the ray.
        let step_length = dist_travelled
            .less_than(ray_length.clone())
            .select(step_size.clone(), float(0.0));

        // Beer's law.
        let optical_depth = to_var(None, density.mul(step_length.clone()));
        builder.push(optical_depth.clone());
        let falloff = to_var(None, exp(optical_depth.negate()));
        builder.push(falloff.clone());

        // Integrate the light over the step: part of it is absorbed before it
        // leaves the step.
        let integral = optical_depth.greater_than(1e-3).select(
            falloff.one_minus().div(optical_depth.clone()),
            float(1.0).to_vec3(),
        );
        builder.push(step_light.assign(step_light.mul(integral.mul(step_length))));

        builder.push(outgoing.assign(outgoing.add(step_light.mul(transmittance.clone()))));
        builder.push(transmittance.assign(transmittance.mul(falloff)));

        // Stop when nothing behind is visible.
        builder.push(if_then(
            max_component(transmittance).less_than(1e-4),
            vec![break_loop()],
        ));

        // Move along the ray.
        builder.push(dist_travelled.assign(dist_travelled.add(step_size.clone())));
    }
}

impl LightingModel for VolumetricLightingModel {
    /// A volume absorbs and emits with no light in the scene at all.
    fn is_required(&self, _has_lights: bool) -> bool {
        true
    }

    fn start(&self, builder: &mut LightingBuilder) {
        // three's `lightingContext` declares the four accumulators before the
        // model starts; read in the loop first, they would be declared there.
        let reflected = builder.reflected_light.clone();
        builder.push(reflected.direct_diffuse);
        builder.push(reflected.direct_specular);
        builder.push(reflected.indirect_diffuse);
        builder.push(reflected.indirect_specular);

        // The ends of the ray are fractions of the way from the camera to the
        // back of the volume, chosen so that all steps are spent on the
        // visible part of the volume. The near end is where the ray enters
        // the bounding box, or the camera if it is inside.
        let mut declare = |node: NodeRef| {
            let var = to_var(None, node);
            builder.push(var.clone());
            var
        };
        let camera_position_local = declare(
            model_world_matrix_inverse()
                .mul(vec4_join(vec![camera_position(), float(1.0)]))
                .xyz(),
        );
        let ray_local = declare(position_local().sub(camera_position_local.clone()));
        let plane = |corner: &NodeRef| {
            corner
                .sub(camera_position_local.clone())
                .div(ray_local.clone())
        };
        let entry = declare(plane(&self.bounding_box_min).min(plane(&self.bounding_box_max)));
        let near = declare(max_component(&entry).clamp(0.0, 1.0));
        let start_pos = declare(mix(camera_position(), position_world(), near.clone()));

        // The far end is the back of the volume or the opaque scene,
        // whichever comes first.
        let end_pos = match &self.material.depth_node {
            Some(depth) => {
                let scene_view_z =
                    depth_to_view_z_deferred(depth.to_float(), camera_near(), camera_far(), || {
                        current_context(|context| context.orthographic_camera)
                    });
                let far = declare(scene_view_z.div(position_view().z()).min(1.0));
                // The opaque scene hides the volume.
                builder.push(if_then(far.less_than_equal(near), vec![discard()]));
                let end = to_var(None, mix(camera_position(), position_world(), far));
                builder.push(end.clone());
                end
            }
            None => position_world(),
        };

        let view_vector = end_pos.sub(start_pos.clone());
        let ray_length = view_vector.length();
        let steps = self.material_steps.to_float();
        let mut declare = |node: NodeRef| {
            let var = to_var(None, node);
            builder.push(var.clone());
            var
        };

        let diagonal = model_world_matrix()
            .mul(vec4_join(vec![
                self.bounding_box_max.sub(self.bounding_box_min.clone()),
                float(0.0),
            ]))
            .xyz()
            .length();
        let step_size = declare(diagonal.div(steps.clone()));
        let ray_dir = declare(view_vector.normalize());
        let dist_travelled = declare(float(0.0));
        let transmittance = declare(vec3(1.0, 1.0, 1.0));

        if let Some(offset) = &self.material.offset_node {
            // Reduce banding.
            builder.push(
                dist_travelled.assign(dist_travelled.add(offset.to_float().mul(step_size.clone()))),
            );
        }

        let count = ceil(ray_length.div(step_size.clone())).min(steps).to_int();
        let outer = std::mem::take(&mut builder.stack);
        let march = loop_n("i", count, |_| {
            let position_ray = start_pos.add(ray_dir.mul(dist_travelled.clone()));
            self.step(
                builder,
                position_ray,
                &dist_travelled,
                &transmittance,
                &ray_length,
                &step_size,
            );
            std::mem::take(&mut builder.stack)
        });
        builder.stack = outer;
        builder.push(march);

        // The light is already premultiplied by the coverage of the volume.
        let outgoing = &self.outgoing_ray_light;
        let alpha = diffuse_color().w();
        builder.push(outgoing.assign(outgoing.mul(alpha.clone())));
        let third = 1.0 / 3.0;
        builder.push(
            alpha.assign(alpha.mul(transmittance.dot(vec3(third, third, third)).one_minus())),
        );
    }

    /// Only lights with a `distance` take part: a point, a spot or a projector light.
    /// three skips a directional light because its `distance` is `undefined`.
    fn direct(&self, data: &DirectLightData, builder: &mut LightingBuilder) {
        if !matches!(
            data.light_kind,
            LightKind::Point | LightKind::Spot | LightKind::Projector
        ) {
            return;
        }
        let direct_light = to_var(None, data.light_color.xyz());
        builder.push(direct_light.clone());
        if let Some(shadow) = &data.shadow_node {
            builder.push(direct_light.assign(direct_light.mul(shadow.clone())));
        }
        if let Some(anisotropy) = &self.anisotropy {
            let cos_theta = data.light_direction.dot(self.view_direction.clone());
            let phase = henyey_greenstein(cos_theta, anisotropy.clone());
            builder.push(direct_light.assign(direct_light.mul(phase)));
        }
        let incoming = &self.incoming_light;
        builder.push(incoming.assign(incoming.add(direct_light)));
    }

    /// The form factor of the rectangle seen from the point on the ray. three
    /// raises the light's colour with it to 1.5.
    fn direct_rect_area(&self, data: &DirectRectAreaData, builder: &mut LightingBuilder) {
        let RectAreaLightData {
            light_color,
            light_position,
            half_width,
            half_height,
            ..
        } = &data.light;

        // counterclockwise; light shines in local neg z direction
        let p0 = light_position.add(half_width).sub(half_height);
        let p1 = light_position.sub(half_width).sub(half_height);
        let p2 = light_position.sub(half_width).add(half_height);
        let p3 = light_position.add(half_width).add(half_height);

        // `builder.context.positionView`
        let p = match &builder.ray {
            Some(ray) => ray.view.clone(),
            None => position_view(),
        };

        let direct_light = light_color
            .xyz()
            .mul(ltc_evaluate_volume(p, p0, p1, p2, p3))
            .pow(1.5);

        let incoming = &self.incoming_light;
        builder.push(incoming.assign(incoming.add(direct_light)));
    }

    fn finish(&self, builder: &mut LightingBuilder) {
        builder.push(outgoing_light().assign(self.outgoing_ray_light.clone()));
    }

    fn returns_premultiplied_light(&self) -> bool {
        true
    }
}
