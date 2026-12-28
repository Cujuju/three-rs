//! Port of `three.js/src/nodes/lighting/PointShadowNode.js` (the WebGPU branch)
//! plus the `PostProcessingUtils` filter it calls. `PointLightShadow`'s defaults
//! are `LightShadow::point()`.

use crate::math::Vector3;
use crate::nodes::builder::current_context;
use crate::nodes::node::NodeRef;
use crate::nodes::tsl::{
    abs, block, cross, cube_depth_texture_compare, float, frag_coord, if_node, int,
    interleaved_gradient_noise, length, loop_n, max, mix, normal_world, shadow_bias,
    shadow_camera_far, shadow_camera_near, shadow_intensity, shadow_map_size, shadow_matrix,
    shadow_normal_bias, shadow_position_world, shadow_radius, to_const, to_var, vec3, vec4_join,
    view_z_to_logarithmic_depth, vogel_disk_sample,
};
use crate::textures::CubeDepthTexture;

use super::shadow_filter::{ShadowFilter, ShadowFilterInputs, ShadowFilterMap};

/// The direction each cube face looks in as `renderShadow()` walks them, in
/// the WebGPU coordinate system. Cube textures are left-handed and sampled
/// with their X negated (`CubeTextureNode.setupUV()`), so the ±X pair is
/// swapped to match.
pub(crate) const CUBE_DIRECTIONS: [Vector3; 6] = [
    Vector3 {
        x: -1.0,
        y: 0.0,
        z: 0.0,
    },
    Vector3 {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    },
    Vector3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    },
    Vector3 {
        x: 0.0,
        y: -1.0,
        z: 0.0,
    },
    Vector3 {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    },
    Vector3 {
        x: 0.0,
        y: 0.0,
        z: -1.0,
    },
];

pub(crate) const CUBE_UPS: [Vector3; 6] = [
    Vector3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    },
    Vector3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    },
    Vector3 {
        x: 0.0,
        y: 0.0,
        z: -1.0,
    },
    Vector3 {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    },
    Vector3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    },
    Vector3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    },
];

/// `getPointShadowDepthFn( distance, near, far, bias )` — the depth the cube
/// shadow map stores for the point at `direction * distance`, as a function of
/// the largest absolute component of the direction. Each face stores the depth
/// along its own axis, and perspective depth is `depthA + depthB / max( |x|,
/// |y|, |z| )`, so everything but the division is computed once.
///
/// A logarithmic depth buffer has its own function of that component, worked
/// out in full at each tap.
enum PointShadowDepth {
    Projected {
        depth_a: NodeRef,
        depth_b: NodeRef,
    },
    Logarithmic {
        distance: NodeRef,
        near: NodeRef,
        far: NodeRef,
        bias: NodeRef,
    },
}

impl PointShadowDepth {
    fn new(distance: NodeRef, near: NodeRef, far: NodeRef, bias: NodeRef) -> Self {
        if current_context(|cx| cx.logarithmic_depth_buffer) {
            return Self::Logarithmic {
                distance,
                near,
                far,
                bias,
            };
        }
        let depth_range = far.sub(near.clone());
        let near_far = near
            .clone()
            .mul(far.clone())
            .div(depth_range.clone().mul(distance));
        if current_context(|cx| cx.reversed_depth_buffer) {
            return Self::Projected {
                depth_a: to_const(None, near.div(depth_range).add(bias).negate()),
                depth_b: to_const(None, near_far),
            };
        }
        Self::Projected {
            depth_a: to_const(None, far.div(depth_range).add(bias)),
            depth_b: to_const(None, near_far.negate()),
        }
    }

    fn at(&self, max_abs: NodeRef) -> NodeRef {
        match self {
            Self::Projected { depth_a, depth_b } => depth_a.add(depth_b.div(max_abs)),
            Self::Logarithmic {
                distance,
                near,
                far,
                bias,
            } => view_z_to_logarithmic_depth(
                max_abs.mul(distance.clone()).negate(),
                near.clone(),
                far.clone(),
            )
            .add(bias.clone()),
        }
    }

    /// The `toConst()`s made with the function, which are declared outside the
    /// taps' loop.
    fn constants(&self) -> Vec<NodeRef> {
        match self {
            Self::Projected { depth_a, depth_b } => vec![depth_a.clone(), depth_b.clone()],
            Self::Logarithmic { .. } => Vec::new(),
        }
    }
}

/// `BasicPointShadowFilter` — one hardware comparison along `bd3D`:
/// `cubeTexture( depthTexture, bd3D ).compare( dp )`.
pub fn basic_point_shadow_filter(inputs: &ShadowFilterInputs) -> NodeRef {
    match (&inputs.map, &inputs.dp) {
        (ShadowFilterMap::Cube(map), Some(dp)) => {
            cube_depth_texture_compare(map, inputs.shadow_coord.clone(), dp.clone())
        }
        (other, _) => panic!(
            "three-rs: BasicPointShadowFilter reads a cube depth texture and a dp, got {other:?}"
        ),
    }
}

/// `PointShadowFilter` — percentage-closer filtering with five Vogel-disk taps
/// in the tangent frame of `bd3D`, rotated per pixel by interleaved gradient
/// noise. Each tap is compared against the depth of the point next to the
/// fragment in its own direction, on whichever cube face it falls, so the
/// comparison is the same on every face.
pub fn point_shadow_filter(inputs: &ShadowFilterInputs) -> NodeRef {
    let index = inputs.index;
    let (depth_texture, distance) = match (&inputs.map, &inputs.distance) {
        (ShadowFilterMap::Cube(map), Some(distance)) => (map, distance.clone()),
        (other, _) => {
            panic!("three-rs: PointShadowFilter reads a cube depth texture and a distance, got {other:?}")
        }
    };
    let bd3d = inputs.shadow_coord.clone();

    let texel_size = to_const(None, shadow_radius(index).div(shadow_map_size(index).x()));

    let abs_dir = abs(bd3d.clone());
    let tangent = to_const(
        None,
        cross(
            bd3d.clone(),
            abs_dir
                .x()
                .greater_than(abs_dir.z())
                .select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0)),
        )
        .normalize(),
    );
    let bitangent = to_const(None, cross(bd3d.clone(), tangent.clone()));

    // `6.283_185_307_18` mirrors three.js's `PCFShadowFilter` literal (an approximation
    // of `TAU`, not the exact constant); keeping the same literal keeps this
    // pixel-identical to three.js's output.
    #[allow(clippy::approx_constant)]
    let phi = to_const(
        None,
        interleaved_gradient_noise(frag_coord().xy()).mul(6.283_185_307_18),
    );

    let depth = PointShadowDepth::new(
        distance,
        shadow_camera_near(index),
        shadow_camera_far(index),
        shadow_bias(index),
    );

    let result = to_var(None, float(0.0));
    let taps = loop_n("i", int(5), |i| {
        let sample = vogel_disk_sample(i.clone(), int(5), phi.clone());
        let direction = to_const(
            None,
            bd3d.add(
                tangent
                    .mul(sample.x())
                    .add(bitangent.mul(sample.y()))
                    .mul(texel_size.clone()),
            ),
        );
        let abs_direction = to_const(None, abs(direction.clone()));
        let max_abs = to_const(
            None,
            max(max(abs_direction.x(), abs_direction.y()), abs_direction.z()),
        );
        vec![result.add_assign(cube_depth_texture_compare(
            depth_texture,
            direction,
            depth.at(max_abs),
        ))]
    });

    let mut statements = vec![texel_size, tangent, bitangent, phi];
    statements.extend(depth.constants());
    statements.extend([result.clone(), taps]);
    block(statements, result.mul(1.0 / 5.0))
}

/// `pointShadowFilter` — the whole `PointShadowNode` shader side: the shadow
/// position is the vector from the light to the fragment, so the cube face is
/// picked by its largest component and the depth compared against the
/// perspective depth of that distance.
///
/// `shadowPositionWorld` must already have been assigned — that is
/// `ShadowBaseNode.setupShadowPosition()`, which the caller pushes because it
/// is a statement rather than an expression (same seam as `shadow_factor`).
pub(crate) fn point_shadow(index: usize, depth_texture: &CubeDepthTexture) -> NodeRef {
    point_shadow_filtered(index, depth_texture, &ShadowFilter::Pcf)
}

/// [`point_shadow`] through a given filter — `PointShadowNode.getShadowFilterFn(
/// type )` (`BasicPointShadowFilter` for `BasicShadowMap`, `PointShadowFilter`
/// otherwise, VSM included) or the light's own `shadow.filterNode`.
pub(crate) fn point_shadow_filtered(
    index: usize,
    depth_texture: &CubeDepthTexture,
    filter: &ShadowFilter,
) -> NodeRef {
    // `setupShadow()`: `shadowMatrix * ( shadowPositionWorld + normalWorld *
    // normalBias )`, and `PointShadowNode.setupShadowCoord()` leaves it
    // unprojected.
    let shadow_position = to_const(
        None,
        shadow_matrix(index)
            .mul(vec4_join(vec![
                shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
                float(1.0),
            ]))
            .xyz(),
    );
    let shadow_position_abs = to_const(None, abs(shadow_position.clone()));
    let view_z = max(
        max(shadow_position_abs.x(), shadow_position_abs.y()),
        shadow_position_abs.z(),
    );

    let near = shadow_camera_near(index);
    let far = shadow_camera_far(index);

    let result = to_var(None, float(1.0));

    let distance = length(shadow_position.clone());
    let depth = PointShadowDepth::new(
        distance.clone(),
        near.clone(),
        far.clone(),
        shadow_bias(index),
    );
    let filtered = filter.apply(&ShadowFilterInputs {
        index,
        map: ShadowFilterMap::Cube(depth_texture.clone()),
        shadow_coord: shadow_position.normalize(),
        dp: Some(depth.at(view_z.div(distance.clone()))),
        distance: Some(distance),
        depth_layer: None,
    });

    let node = if_node(
        vec![shadow_position, shadow_position_abs],
        result.clone(),
        view_z
            .sub(far)
            .less_than_equal(float(0.0))
            .and(view_z.sub(near).greater_than_equal(float(0.0))),
        vec![result.assign(filtered)],
    );

    mix(float(1.0), node, shadow_intensity(index))
}
