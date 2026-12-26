//! Port of `examples/jsm/tsl/utils/RNoise.js`: texture-free analytic R² noise,
//! the per-pixel random numbers `SSRNode`'s stochastic mode and
//! `RecurrentDenoiseNode` draw, and the R1 to R4 sequences behind it. Gated
//! against three's dump of `tests/fixtures/tsl_batch/probe.html` in
//! `tests/nodes_tsl_batch.rs` (`docs/nodes.md` §85).

use super::{block, constant, float, floor, fract, int, mod_, to_var, vec2_join, vec4, vec4_join};
use crate::nodes::node::{NodeRef, Type};

/// The plastic number, `P³ = P + 1`, whose powers drive the R² sequence.
const P: f64 = 1.324_717_957_244_746;

/// `R1_STEPS` — the step of the R1 sequence in 0.32 fixed point, `round(
/// fract( 1 / φ_d^k ) · 2^32 )` with `φ_d` the real root of `x^( d + 1 ) = x +
/// 1`. Multiply by a sample index as a `u32` and scale by `2^-32` for the
/// sample in [0, 1).
pub const R1_STEPS: [u32; 1] = [2654435769];
/// `R2_STEPS` — the per-dimension steps of the R2 sequence; see [`R1_STEPS`].
pub const R2_STEPS: [u32; 2] = [3242174889, 2447445414];
/// `R3_STEPS` — the per-dimension steps of the R3 sequence; see [`R1_STEPS`].
pub const R3_STEPS: [u32; 3] = [3518319155, 2882110345, 2360945575];
/// `R4_STEPS` — the per-dimension steps of the R4 sequence; see [`R1_STEPS`].
pub const R4_STEPS: [u32; 4] = [3679390609, 3152041523, 2700274806, 2313257605];

/// `rSequence( index, dimensions )` — the sample of the R1, R2, R3 or R4
/// sequence at `index`, in [0, 1) per dimension. A `float` for one dimension
/// and a `vecN` for more.
///
/// The product wraps in `u32`, so the sample keeps its precision at any
/// index, where `fract( f32( index ) * step )` runs out of mantissa. The top
/// 24 bits are what an `f32` holds exactly.
///
/// # Panics
///
/// If `dimensions` is not 1 to 4.
pub fn r_sequence(index: NodeRef, dimensions: usize) -> NodeRef {
    let (steps, unsigned_type, float_type): (&[u32], _, _) = match dimensions {
        1 => (&R1_STEPS, Type::U32, Type::F32),
        2 => (&R2_STEPS, Type::UVec2, Type::Vec2),
        3 => (&R3_STEPS, Type::UVec3, Type::Vec3),
        4 => (&R4_STEPS, Type::UVec4, Type::Vec4),
        _ => panic!("three-rs: rSequence() has 1 to 4 dimensions, not {dimensions}"),
    };
    let shift = constant(unsigned_type, vec![8.0; dimensions]);
    let steps = constant(unsigned_type, steps.iter().map(|&s| f64::from(s)).collect());
    let values = steps.mul(index.to(Type::U32)).shift_right(shift);

    values.to(float_type).mul(1.0 / f64::from(1 << 24))
}

/// `bindAnalyticNoise( resolution, seed )` — returns the sampler `( uv,
/// sampleIndex ) => vec4`, three's `Fn( ( [ uvCoord, sampleIndex ] ) => … )`.
///
/// `resolution` is the `vec2` uniform holding the target size in pixels, and
/// `seed` is added to the index and to the coordinate hash so each pass gets
/// an independent R² phase (three's default is `0`). Index 0 samples
/// continuous screen pixels; other indices tile-shift by the R² sequence ([`r_sequence`]) into a
/// 32×32 period. The four components are independent R² dimensions.
///
/// The returned closure is a plain `Fn` (no layout), so each call inlines its
/// body where it is used, as three's does.
pub fn bind_analytic_noise(
    resolution: NodeRef,
    seed: i32,
) -> impl Fn(NodeRef, NodeRef) -> NodeRef + Clone + 'static {
    move |uv_coord: NodeRef, sample_index: NodeRef| {
        let index = sample_index.to(Type::I32).add(int(seed as i64));
        analytic_noise(&resolution, seed, uv_coord, r_sequence(index, 2))
    }
}

/// [`bind_analytic_noise`] as it was before three.js 0fc34db3b2, with the R²
/// sample as `fract( vec2( index · step ) )` in `f32`.
///
/// `SSRNode` and `RecurrentDenoiseNode` are still at that revision, as are the
/// dumps that gate them. Porting them to r188 moves them to
/// [`bind_analytic_noise`] and removes this.
pub(crate) fn bind_analytic_noise_r187(
    resolution: NodeRef,
    seed: i32,
) -> impl Fn(NodeRef, NodeRef) -> NodeRef + Clone + 'static {
    move |uv_coord: NodeRef, sample_index: NodeRef| {
        let index = sample_index.to(Type::I32).add(int(seed as i64));
        let sample = fract(vec2_join(vec![
            index.to(Type::F32).mul(0.7548776662),
            index.to(Type::F32).mul(0.5698402910),
        ]));
        analytic_noise(&resolution, seed, uv_coord, sample)
    }
}

/// The body of [`bind_analytic_noise`]'s returned `Fn`, with `sample` the R²
/// sample at `int( sampleIndex ) + seed`.
#[inline(never)]
fn analytic_noise(resolution: &NodeRef, seed: i32, uv_coord: NodeRef, sample: NodeRef) -> NodeRef {
    // `vec4()` with no arguments is `( 0, 0, 0, 1 )`.
    let noise = to_var(None, vec4(0.0, 0.0, 0.0, 1.0));
    let tile_size = float(32.0);

    let screen_pixel = floor(uv_coord.mul(resolution.clone()));
    let offset = floor(sample.mul(tile_size.clone()));
    let coords = mod_(screen_pixel.add(offset), tile_size);

    block(vec![noise.clone(), noise.assign(r4(coords, seed))], noise)
}

/// `r4( coords )` — four R² dimensions hashed from the sample coordinates.
fn r4(coords: NodeRef, seed: i32) -> NodeRef {
    let t = coords
        .x()
        .mul(1.0 / P)
        .add(coords.y().mul(1.0 / P.powi(2)))
        .add(float(seed));
    vec4_join(vec![
        fract(t.mul(P).mul(1.0 / P)),
        fract(t.mul(P * 2.0).mul(1.0 / P.powi(2))),
        // Not 1 / P³: three's magic constant, which it says gives better noise.
        fract(t.mul(P * 3.0).mul(0.4198754210)),
        fract(t.mul(P * 4.0).mul(1.0 / P.powi(3))),
    ])
}
