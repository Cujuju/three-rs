//! Port of `three.js/examples/jsm/loaders/materialx/MaterialXHextile.js`: the
//! hex tiling behind MaterialX's `hextiledimage` and `hextilednormalmap`.
//!
//! A texture repeated over a grid of hexagons, each turned, scaled and shifted
//! at random, does not show its period. Every point is covered by three
//! hexagons: [`mx_hextile_coord`] gives the coordinates to sample for each and
//! their weights, and [`mx_hextile_compute_blend_weights`] sharpens the
//! weights by the luminance of what was sampled.
//!
//! They are plain functions in three, not `Fn`s, and here too.

use crate::nodes::tsl::{
    abs, dot, dpdx, dpdy, float, floor, fract, max, mix, step, vec2, vec2_join, vec3, vec3_join,
};
use crate::nodes::NodeRef;

/// `Math.sqrt( 3 ) * 2`.
fn hextile_sqrt3_2() -> f64 {
    3.0_f64.sqrt() * 2.0
}

const HEXTILE_EPSILON: f64 = 1e-6;
const HEXTILE_PI_OVER_180: f64 = std::f64::consts::PI / 180.0;

fn to_radians(degrees: NodeRef) -> NodeRef {
    degrees.mul(HEXTILE_PI_OVER_180)
}

/// `vec2( x, x )`.
fn splat2(x: &NodeRef) -> NodeRef {
    vec2_join(vec![x.clone(), x.clone()])
}

/// `vec3( x, x, x )`.
fn splat3(x: &NodeRef) -> NodeRef {
    vec3_join(vec![x.clone(), x.clone(), x.clone()])
}

/// `vec3( element( a, i ), element( b, i ), element( c, i ) )`.
fn gather([a, b, c]: &[NodeRef; 3], i: usize) -> NodeRef {
    vec3_join(vec![a.element(i), b.element(i), c.element(i)])
}

fn mx_hextile_hash(point: NodeRef) -> NodeRef {
    let x = point.element(0);
    let y = point.element(1);
    let p3_base = vec3_join(vec![x.clone(), y, x]);
    let p3_scaled = p3_base.mul(vec3(0.1031, 0.103, 0.0973));
    let p3_fract = fract(p3_scaled);
    let p3_yzx = vec3_join(vec![
        p3_fract.element(1),
        p3_fract.element(2),
        p3_fract.element(0),
    ]);
    let p3_offset = p3_yzx.add(33.33);
    let p3 = p3_fract.add(dot(&p3_fract, p3_offset));
    let lhs = splat2(&p3.element(0)).add(vec2_join(vec![p3.element(1), p3.element(2)]));
    let rhs = vec2_join(vec![p3.element(2), p3.element(1)]);
    fract(lhs.mul(rhs))
}

fn mx_schlick_gain(x: NodeRef, r: &NodeRef) -> NodeRef {
    let rr = r.clamp(0.001, 0.999);
    let a = float(1.0)
        .div(rr)
        .sub(2.0)
        .mul(float(1.0).sub(float(2.0).mul(&x)));
    let low = x.div(a.add(1.0));
    let high = a.sub(&x).div(a.sub(1.0));
    mix(low, high, step(0.5, x))
}

fn normalize_blend_weights(weights: &NodeRef) -> NodeRef {
    let sum = weights
        .element(0)
        .add(weights.element(1))
        .add(weights.element(2));
    weights.div(sum)
}

fn mx_rotate2d(point: &NodeRef, sine: NodeRef, cosine: NodeRef) -> NodeRef {
    vec2_join(vec![
        cosine.mul(point.element(0)).sub(sine.mul(point.element(1))),
        sine.mul(point.element(0)).add(cosine.mul(point.element(1))),
    ])
}

fn to_tile_center(tile_id: &NodeRef) -> NodeRef {
    let scaled = tile_id.div(hextile_sqrt3_2());
    let sy = scaled.element(1);
    vec2_join(vec![
        scaled.element(0).add(float(0.5).mul(&sy)),
        float(0.8660254).mul(sy),
    ])
}

/// `mxHextileComputeBlendWeights( luminanceWeights, tileWeights, falloff )` —
/// the `vec3` of weights, summing to one, of the three samples.
///
/// `luminance_weights` is a `vec3` of what each sample's brightness adds to
/// its weight, `tile_weights` is [`HextileCoord::weights`], and `falloff` is
/// the contrast of the seams: `0.5` leaves them as they are.
pub fn mx_hextile_compute_blend_weights(
    luminance_weights: impl Into<NodeRef>,
    tile_weights: impl Into<NodeRef>,
    falloff: impl Into<NodeRef>,
) -> NodeRef {
    let falloff = falloff.into();
    let weighted = luminance_weights
        .into()
        .mul(tile_weights.into().pow(vec3(7.0, 7.0, 7.0)));
    let normalized = normalize_blend_weights(&weighted);
    let gained = vec3_join(
        (0..3)
            .map(|i| mx_schlick_gain(normalized.element(i), &falloff))
            .collect(),
    );
    let gained_normalized = normalize_blend_weights(&gained);
    let apply_falloff = step(HEXTILE_EPSILON, abs(falloff.sub(0.5)));
    mix(normalized, gained_normalized, apply_falloff)
}

/// What [`mx_hextile_coord`] returns: one entry per hexagon over the point.
#[derive(Clone)]
pub struct HextileCoord {
    /// The coordinate to sample.
    pub coords: [NodeRef; 3],
    /// Its derivative along x, for `texture_grad`: the coordinate jumps from
    /// one hexagon to the next, and the automatic derivative with it.
    pub ddx: [NodeRef; 3],
    /// Its derivative along y.
    pub ddy: [NodeRef; 3],
    /// The three weights, a `vec3`.
    pub weights: NodeRef,
}

/// `mxHextileCoord( coord, rotation, rotationRange, scale, scaleRange,
/// offset, offsetRange )`.
///
/// Each `_range` is a `vec2` of the least and the most of a random value per
/// hexagon, `rotation_range` in degrees. `rotation`, `scale` and `offset` are
/// how much of it to apply, `0` to `1`.
pub fn mx_hextile_coord(
    coord: impl Into<NodeRef>,
    rotation: impl Into<NodeRef>,
    rotation_range: impl Into<NodeRef>,
    scale: impl Into<NodeRef>,
    scale_range: impl Into<NodeRef>,
    offset: impl Into<NodeRef>,
    offset_range: impl Into<NodeRef>,
) -> HextileCoord {
    let (coord, rotation, rotation_range) = (coord.into(), rotation.into(), rotation_range.into());
    let (scale, scale_range) = (scale.into(), scale_range.into());
    let (offset, offset_range) = (offset.into(), offset_range.into());

    let st = coord.mul(hextile_sqrt3_2());
    let st_skewed = vec2_join(vec![
        st.element(0).add(float(-0.57735027).mul(st.element(1))),
        float(1.15470054).mul(st.element(1)),
    ]);
    let st_frac = fract(&st_skewed);
    let tx = st_frac.element(0);
    let ty = st_frac.element(1);
    let tz = float(1.0).sub(&tx).sub(&ty);
    let s = step(0.0, float(0.0).sub(&tz));
    let s2 = float(2.0).mul(&s).sub(1.0);
    let w1 = float(0.0).sub(tz).mul(&s2);
    let w2 = s.sub(ty.mul(&s2));
    let w3 = s.sub(tx.mul(s2));
    let base_id = floor(st_skewed);
    let one_minus_s = float(1.0).sub(&s);
    let ids = [
        base_id.add(splat2(&s)),
        base_id.add(vec2_join(vec![s.clone(), one_minus_s.clone()])),
        base_id.add(vec2_join(vec![one_minus_s, s])),
    ];

    let centers = ids.each_ref().map(to_tile_center);

    let seed_offset = vec2(0.12345, 0.12345);
    let rands = ids.map(|id| mx_hextile_hash(id.add(&seed_offset)));

    let rr = vec2_join(vec![
        to_radians(rotation_range.element(0)),
        to_radians(rotation_range.element(1)),
    ]);
    let rotations = mix(
        splat3(&rr.element(0)),
        splat3(&rr.element(1)),
        gather(&rands, 0).mul(rotation),
    );
    let random_scale = mix(
        splat3(&scale_range.element(0)),
        splat3(&scale_range.element(1)),
        gather(&rands, 1),
    );
    let scales = mix(vec3(1.0, 1.0, 1.0), random_scale, scale);
    let offsets = rands.map(|rand| {
        mix(
            splat2(&offset_range.element(0)),
            splat2(&offset_range.element(1)),
            rand.mul(&offset),
        )
    });

    // `rotated / safeScale`, which `sampleCoord` and `sampleDerivative` share.
    let turn = |vector: &NodeRef, i: usize| {
        let rotation = rotations.element(i);
        let rotated = mx_rotate2d(vector, rotation.sin(), rotation.cos());
        let safe_scale = max(scales.element(i), HEXTILE_EPSILON);
        rotated.div(splat2(&safe_scale))
    };

    let ddx = dpdx(&coord);
    let ddy = dpdy(&coord);

    HextileCoord {
        coords: std::array::from_fn(|i| {
            turn(&coord.sub(&centers[i]), i)
                .add(&centers[i])
                .add(&offsets[i])
        }),
        ddx: std::array::from_fn(|i| turn(&ddx, i)),
        ddy: std::array::from_fn(|i| turn(&ddy, i)),
        weights: vec3_join(vec![w1, w2, w3]),
    }
}
