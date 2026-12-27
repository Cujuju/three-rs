//! `VXGIConeTracer.js`: the cone march through the voxel volume, and the
//! gather of a hemisphere of cones around a normal.
//!
//! Three's functions append to the `Fn()` being built. These return the
//! statements to list in the caller's block, in three's order, with the nodes
//! that hold the result.

use crate::nodes::tsl::{
    abs, break_loop, cross, dot, epsilon, exp2, float, fract, if_else, if_then, int, log2,
    loop_options, max, min_of, pi, r_sequence, sqrt, texture_3d_level, to_const, to_var, uint,
    vec3, vec3_join, vec4,
};
use crate::nodes::{NodeRef, Type};
use crate::textures::Data3DTexture;

/// The volume's uniforms a cone reads: `volume.boundsMinNode` and the rest.
/// They live as long as the volume, across a new grid.
#[derive(Clone)]
pub(super) struct VolumeNodes {
    /// `boundsMinNode`, the grid's minimum corner.
    pub bounds_min: NodeRef,
    /// `volumeSizeNode`, the grid's size in world units.
    pub volume_size: NodeRef,
    /// `voxelSizeNode`.
    pub voxel_size: NodeRef,
    /// `maxLevelNode`, the coarsest mip level.
    pub max_level: NodeRef,
    /// `stepScale`, a cone's step as a fraction of the texel it samples.
    pub step_scale: NodeRef,
    /// `directionalWidthNode`, the width of one direction's block.
    pub directional_width: NodeRef,
}

/// `intersectVolume( volume, origin, direction )`: the statements, `tEnter`
/// and `tExit` of a ray against the grid's box.
pub(super) fn intersect_volume(
    volume: &VolumeNodes,
    origin: &NodeRef,
    direction: &NodeRef,
) -> (Vec<NodeRef>, NodeRef, NodeRef) {
    let bounds_min = &volume.bounds_min;
    let bounds_max = to_const(None, bounds_min.add(volume.volume_size.clone()));
    let safe = |d: NodeRef| abs(d.clone()).less_than(epsilon()).select(epsilon(), d);
    let safe_direction = to_const(
        None,
        vec3_join(vec![
            safe(direction.x()),
            safe(direction.y()),
            safe(direction.z()),
        ]),
    );
    let inv_direction = to_const(None, float(1.0).div(safe_direction.clone()));
    let t0 = to_const(
        None,
        bounds_min.sub(origin.clone()).mul(inv_direction.clone()),
    );
    let t1 = to_const(
        None,
        bounds_max.sub(origin.clone()).mul(inv_direction.clone()),
    );
    let t_near = to_const(None, min_of(t0.clone(), t1.clone()));
    let t_far = to_const(None, max(t0.clone(), t1.clone()));
    let t_enter = to_const(
        None,
        max(max(t_near.x(), t_near.y()), max(t_near.z(), float(0.0))),
    );
    let t_exit = to_const(None, min_of(min_of(t_far.x(), t_far.y()), t_far.z()));
    (
        vec![
            bounds_max,
            safe_direction,
            inv_direction,
            t0,
            t1,
            t_near,
            t_far,
            t_enter.clone(),
            t_exit.clone(),
        ],
        t_enter,
        t_exit,
    )
}

/// `sampleDirectional( volume, directionalNode, uvw, level, direction )`: the
/// three direction blocks a ray faces, weighted by its squared components.
pub(super) fn sample_directional(
    volume: &VolumeNodes,
    directional: &Data3DTexture,
    uvw: &NodeRef,
    level: NodeRef,
    direction: &NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    let level = to_const(None, level);
    let weights = to_const(None, direction.mul(direction.clone()));
    // Keep the lookup inside its block: clamp x by half a texel of the coarser
    // blended level.
    let half_texel = to_const(
        None,
        exp2(crate::nodes::tsl::ceil(level.clone()))
            .mul(0.5)
            .div(volume.directional_width.clone()),
    );
    let u = to_const(
        None,
        uvw.x().clamp(half_texel.clone(), half_texel.one_minus()),
    );
    let result = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let mut statements = vec![
        level.clone(),
        weights.clone(),
        half_texel,
        u.clone(),
        result.clone(),
    ];
    for (axis, component) in ["x", "y", "z"].into_iter().enumerate() {
        let block = float(axis as f64 * 2.0).add(
            direction
                .swizzle(component)
                .less_than(0.0)
                .select(float(1.0), float(0.0)),
        );
        let block_uvw = vec3_join(vec![block.add(u.clone()).div(6.0), uvw.y(), uvw.z()]);
        statements.push(result.add_assign(
            texture_3d_level(directional, block_uvw, level.clone()).mul(weights.swizzle(component)),
        ));
    }
    (statements, result)
}

/// `radianceNode.sample( uvw ).level( level )`, or the directional levels
/// from level 1 on: what a cone and the debug march both read.
pub(super) fn sample_radiance(
    volume: &VolumeNodes,
    radiance: &Data3DTexture,
    directional: Option<&Data3DTexture>,
    uvw: &NodeRef,
    level: &NodeRef,
    direction: &NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    let Some(directional) = directional else {
        let value = to_const(None, texture_3d_level(radiance, uvw.clone(), level.clone()));
        return (vec![value.clone()], value);
    };
    // The finest level is isotropic, coarser levels are stored directionally
    // at half resolution; their weight only counts the surfaces facing the
    // ray.
    let value = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let (mut coarse, sampled) =
        sample_directional(volume, directional, uvw, level.sub(1.0), direction);
    coarse.push(value.assign(sampled));
    let pick = if_else(
        level.less_than(1.0),
        vec![value.assign(texture_3d_level(radiance, uvw.clone(), float(0.0)))],
        coarse,
    );
    (vec![value.clone(), pick], value)
}

/// `createConeTracer( volume, options )`.
pub(super) struct ConeTracer {
    pub volume: VolumeNodes,
    /// `volume.opacityNode`'s texture.
    pub opacity: Data3DTexture,
    /// `radianceNode`. A tracer without one only accumulates opacity.
    pub radiance: Option<Data3DTexture>,
    /// `directionalNode`.
    pub directional: Option<Data3DTexture>,
    /// `maxSteps`, 128 unless the caller says otherwise.
    pub max_steps: i64,
}

/// What a cone returns. A tracer with no radiance leaves `color` at zero, and
/// a trace with no AO distance `ao`; three's builder drops both, so they are
/// `None` here.
pub(super) struct Cone {
    pub statements: Vec<NodeRef>,
    pub color: Option<NodeRef>,
    pub alpha: NodeRef,
    pub ao: Option<NodeRef>,
}

impl ConeTracer {
    /// `trace( origin, direction, tanHalfAngle, maxDistance, aoDistance )`.
    /// `origin` and `direction` are read several times, so they are consts or
    /// vars.
    pub fn trace(
        &self,
        origin: &NodeRef,
        direction: &NodeRef,
        tan_half_angle: &NodeRef,
        max_distance: NodeRef,
        ao_distance: Option<&NodeRef>,
    ) -> Cone {
        let VolumeNodes {
            bounds_min,
            volume_size,
            voxel_size,
            max_level,
            step_scale,
            ..
        } = &self.volume;

        let mut statements = Vec::new();
        let color = self
            .radiance
            .as_ref()
            .map(|_| to_var(None, vec3(0.0, 0.0, 0.0)));
        statements.extend(color.clone());
        let alpha = to_var(None, float(0.0));
        statements.push(alpha.clone());
        let ao = ao_distance.map(|_| to_var(None, float(0.0)));
        statements.extend(ao.clone());

        let (intersection, t_enter, t_exit) = intersect_volume(&self.volume, origin, direction);
        statements.extend(intersection);

        // Cones start one voxel away from their origin so the voxels the
        // origin lies in are not sampled.
        let t = to_var(None, max(t_enter, voxel_size.clone()));
        let limit = to_const(None, min_of(t_exit.clone(), max_distance));
        // Interpolation weights of the three directional opacity values (sum
        // to one).
        let direction_weights = to_const(None, direction.mul(direction.clone()));
        statements.extend([t.clone(), limit.clone(), direction_weights.clone()]);
        // AO falloff 1 / ( 1 + r / aoDistance ).
        let ao_falloff = ao_distance.map(|distance| {
            to_const(
                None,
                distance
                    .greater_than(0.0)
                    .select(float(1.0).div(max(distance.clone(), epsilon())), float(0.0)),
            )
        });
        statements.extend(ao_falloff.clone());

        let march = loop_options("s", Type::I32, int(0), int(self.max_steps), "<", |_| {
            let mut body = vec![if_then(
                t.greater_than_equal(limit)
                    .or(alpha.greater_than_equal(0.98)),
                vec![break_loop()],
            )];
            let diameter = to_const(
                None,
                max(t.mul(2.0).mul(tan_half_angle.clone()), voxel_size.clone()),
            );
            let lod = to_const(
                None,
                log2(diameter.div(voxel_size.clone())).clamp(float(0.0), max_level.clone()),
            );
            let position = to_const(None, origin.add(direction.mul(t.clone())));
            let uvw = to_const(
                None,
                position.sub(bounds_min.clone()).div(volume_size.clone()),
            );
            let opacity = to_const(
                None,
                texture_3d_level(&self.opacity, uvw.clone(), lod.clone()),
            );
            // Directional opacity, corrected for a step that is a fraction
            // of the texel size.
            let a = to_const(
                None,
                dot(opacity.xyz(), direction_weights)
                    .clamp(float(0.0), float(1.0))
                    .one_minus()
                    .pow(step_scale.clone())
                    .one_minus(),
            );
            let weight = to_const(None, a.mul(alpha.one_minus()));
            body.extend([
                diameter,
                lod.clone(),
                position,
                uvw.clone(),
                opacity,
                a.clone(),
                weight.clone(),
            ]);
            if let (Some(texture), Some(color)) = (&self.radiance, &color) {
                let (sampling, radiance) = sample_radiance(
                    &self.volume,
                    texture,
                    self.directional.as_ref(),
                    &uvw,
                    &lod,
                    direction,
                );
                body.extend(sampling);
                body.push(
                    color.add_assign(
                        radiance
                            .xyz()
                            .div(max(radiance.w(), float(1e-4)))
                            .mul(weight.clone()),
                    ),
                );
            }
            body.push(alpha.add_assign(weight));
            if let (Some(ao), Some(falloff)) = (&ao, ao_falloff) {
                body.push(ao.add_assign(a.mul(ao.one_minus()).div(t.mul(falloff).add(1.0))));
            }
            body.push(t.add_assign(voxel_size.mul(exp2(lod)).mul(step_scale.clone())));
            body
        });
        statements.push(if_then(t_exit.greater_than(t.clone()), vec![march]));

        Cone {
            statements,
            color,
            alpha,
            ao,
        }
    }

    /// `gather( trace, origin, normal, … )`: stratified cosine-weighted cones
    /// over the hemisphere of `normal`, and the mean of their colour and AO.
    pub fn gather(&self, cones: &Gather<'_>) -> Gathered {
        let Gather {
            origin,
            normal,
            ref cone_count,
            tan_half_angle,
            max_distance,
            rotation,
            elevation,
            ao_distance,
        } = *cones;
        // The tangent frame.
        let up = abs(normal.y())
            .less_than(0.99)
            .select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0));
        let tangent = to_const(None, cross(normal.clone(), up).normalize());
        let bitangent = to_const(None, cross(normal.clone(), tangent.clone()));

        let color = to_var(None, vec3(0.0, 0.0, 0.0));
        let ao = ao_distance.map(|_| to_var(None, float(0.0)));
        let mut statements = vec![tangent.clone(), bitangent.clone(), color.clone()];
        statements.extend(ao.clone());

        // `float( coneCount )`: a JS number is a literal of either type.
        let (count, count_f32) = match cone_count {
            ConeCount::Fixed(count) => (uint(*count), float(f64::from(*count))),
            ConeCount::Node(count) => (count.clone(), count.to_float()),
        };
        statements.push(loop_options("c", Type::U32, uint(0), count, "<", |c| {
            let u1 = to_const(
                None,
                c.to_float().add(elevation.clone()).div(count_f32.clone()),
            );
            let u2 = to_const(None, fract(r_sequence(c.clone(), 1).add(rotation.clone())));
            let sin_theta = to_const(None, sqrt(u1.clone()));
            let cos_theta = to_const(None, sqrt(u1.one_minus()));
            let phi = to_const(None, u2.mul(pi().mul(2.0)));
            let direction = to_const(
                None,
                tangent
                    .mul(phi.cos().mul(sin_theta.clone()))
                    .add(bitangent.mul(phi.sin().mul(sin_theta.clone())))
                    .add(normal.mul(cos_theta.clone()))
                    .normalize(),
            );
            let cone = self.trace(
                origin,
                &direction,
                tan_half_angle,
                max_distance.clone(),
                ao_distance,
            );
            let mut body = vec![u1, u2, sin_theta, cos_theta, phi, direction];
            body.extend(cone.statements);
            if let Some(cone_color) = cone.color {
                body.push(color.add_assign(cone_color));
            }
            if let (Some(ao), Some(cone_ao)) = (&ao, cone.ao) {
                body.push(ao.add_assign(cone_ao));
            }
            body
        }));

        Gathered {
            statements,
            color: color.div(count_f32.clone()),
            ao: ao.map(|ao| ao.div(count_f32)),
        }
    }
}

/// `gather()`'s `coneCount`: a number, or the node's uniform.
pub(super) enum ConeCount {
    Fixed(u32),
    Node(NodeRef),
}

/// `gather()`'s arguments after the tracer.
pub(super) struct Gather<'a> {
    pub origin: &'a NodeRef,
    pub normal: &'a NodeRef,
    pub cone_count: ConeCount,
    pub tan_half_angle: &'a NodeRef,
    pub max_distance: &'a NodeRef,
    pub rotation: &'a NodeRef,
    pub elevation: &'a NodeRef,
    pub ao_distance: Option<&'a NodeRef>,
}

/// `gather()`'s result: the means, once `statements` have run.
pub(super) struct Gathered {
    pub statements: Vec<NodeRef>,
    pub color: NodeRef,
    pub ao: Option<NodeRef>,
}
