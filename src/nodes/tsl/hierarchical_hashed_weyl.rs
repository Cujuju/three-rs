//! Port of `examples/jsm/tsl/utils/HierarchicalHashedWeyl.js`: texture-free
//! noise that is stratified over the pixels of a tile and over time. Gated
//! against three's dump of `webgpu_tsl_noise_smoothing` in
//! `tests/nodes_tsl_noise_wgsl.rs`.

use super::{block, floor, to_var, uint, vec4_join, R1_STEPS, R4_STEPS};
use crate::nodes::node::{NodeRef, Type};

/// `hashUint( input )`: a `u32` to `u32` integer hash.
fn hash_uint(input: NodeRef) -> NodeRef {
    let value = to_var(None, input.to(Type::U32));
    let round = |shift: u32, multiplier: u32| {
        value.assign(
            value
                .bit_xor(value.shift_right(uint(shift)))
                .mul(uint(multiplier)),
        )
    };
    let statements = vec![
        value.clone(),
        round(16, 0x21f0_aaad),
        round(15, 0x735a_2d97),
    ];
    block(statements, value.bit_xor(value.shift_right(uint(15))))
}

/// `pixelHash( x, y, seed )`.
fn pixel_hash(x: NodeRef, y: NodeRef, seed: NodeRef) -> NodeRef {
    hash_uint(
        x.mul(uint(0x9e37_79b1))
            .bit_xor(y.mul(uint(0x85eb_ca77)))
            .bit_xor(seed),
    )
}

/// `hierarchicalHashedWeyl( coordinate, index, seed )` — Hierarchical Hashed
/// Weyl noise, a `float` in [0, 1): each aligned 8×8 tile gets a scrambled
/// three-level hierarchical rank pattern and a hashed phase, shifted by a Weyl
/// sequence over time. The algorithm is Houston Stratified Noise, described at
/// <https://ben3d.ca/blog/houston-stratified-noise>.
///
/// `coordinate` is a `vec2` of pixels and `index` the frame or sample. Use a
/// different `seed` for each dimension, or [`hierarchical_hashed_weyl_step`]
/// for a different temporal step as well.
pub fn hierarchical_hashed_weyl(
    coordinate: impl Into<NodeRef>,
    index: impl Into<NodeRef>,
    seed: u32,
) -> NodeRef {
    hierarchical_hashed_weyl_step(coordinate, index, seed, R1_STEPS[0])
}

/// [`hierarchical_hashed_weyl`] with its fourth argument, the temporal `step`:
/// one of [`R2_STEPS`](super::R2_STEPS), [`R3_STEPS`](super::R3_STEPS) or
/// [`R4_STEPS`] per dimension. The default is [`R1_STEPS`]' only one.
pub fn hierarchical_hashed_weyl_step(
    coordinate: impl Into<NodeRef>,
    index: impl Into<NodeRef>,
    seed: u32,
    step: u32,
) -> NodeRef {
    let coordinate = coordinate.into();
    let x = coordinate.x().to(Type::U32);
    let y = coordinate.y().to(Type::U32);
    let s = uint(seed);
    let rank = to_var(None, uint(0));
    let mut statements = vec![rank.clone()];

    for level in 0..3u32 {
        let scramble = pixel_hash(
            x.shift_right(uint(level + 1)),
            y.shift_right(uint(level + 1)),
            // `Math.imul( level + 1, 0x632be5ab ) >>> 0`.
            s.bit_xor(uint((level + 1).wrapping_mul(0x632b_e5ab))),
        );
        let a = x.shift_right(uint(level)).bit_and(uint(1));
        let b = y.shift_right(uint(level)).bit_and(uint(1));
        let low = scramble
            .bit_and(uint(4))
            .not_equal(uint(0))
            .select(a.clone(), b.clone());
        let child = a.bit_xor(b).shift_left(uint(1)).bit_or(low);
        statements.push(
            rank.assign(
                rank.bit_or(
                    child
                        .bit_xor(scramble.bit_and(uint(3)))
                        .shift_left(uint(30 - 2 * level)),
                ),
            ),
        );
    }

    let phase = pixel_hash(
        x.shift_right(uint(3)),
        y.shift_right(uint(3)),
        s.bit_xor(uint(0x02e5_be93)),
    );
    let sample = rank
        .add(phase)
        .add(index.into().to(Type::U32).mul(uint(step)))
        .shift_right(uint(8))
        .to(Type::F32)
        .div(16_777_216.0);
    block(statements, sample)
}

/// `bindHierarchicalHashedWeyl( resolution, seed )` — returns the sampler
/// `( uv, sampleIndex ) => vec4`: four independently seeded dimensions of
/// [`hierarchical_hashed_weyl`], each with its own step of [`R4_STEPS`].
///
/// `resolution` is the `vec2` uniform holding the target size in pixels, and
/// `seed` seeds the dimensions so that each pass gets independent noise.
/// Three's default is `0`.
pub fn bind_hierarchical_hashed_weyl(
    resolution: NodeRef,
    seed: u32,
) -> impl Fn(NodeRef, NodeRef) -> NodeRef + Clone + 'static {
    move |uv_coord: NodeRef, sample_index: NodeRef| {
        let pixel = floor(uv_coord.mul(resolution.clone()));
        let dimension = |k: u32| {
            hierarchical_hashed_weyl_step(
                pixel.clone(),
                sample_index.clone(),
                seed.wrapping_mul(4).wrapping_add(k + 1),
                R4_STEPS[k as usize],
            )
        };
        vec4_join((0..4).map(dimension).collect())
    }
}
