//! `quantizeAndInverse()`: the inverse cosine transform of "Practical Fast 1-D
//! DCT Algorithms with 11 Multiplications", in 12-bit fixed point.

use super::{BLOCK_SIDE, BLOCK_TEXELS};

// Cosines and sines of sixteenths of pi, and square roots, times 4096.
const COS_1: i64 = 4017;
const SIN_1: i64 = 799;
const COS_3: i64 = 3406;
const SIN_3: i64 = 2276;
const COS_6: i64 = 1567;
const SIN_6: i64 = 3784;
const SQRT_2: i64 = 5793;
const SQRT_1_2: i64 = 2896;

/// `( x + half ) >> bits` on 32 bits, as JavaScript's.
fn round(x: i64, bits: u32) -> i64 {
    i64::from((x + (1 << (bits - 1))) as i32 >> bits)
}

fn half(x: i64) -> i64 {
    round(x, 1)
}

/// The eight outputs. `bits` is the precision the products lose, and `scale`
/// what the odd inputs that are not multiplied lack; `bias` joins the result.
fn butterfly(input: [i64; BLOCK_SIDE], bits: u32, scale: u32, bias: i64) -> [i64; BLOCK_SIDE] {
    let [p0, p1, p2, p3, p4, p5, p6, p7] = input;
    let v0 = round(SQRT_2 * p0, bits);
    let v1 = round(SQRT_2 * p4, bits);
    let v4 = round(SQRT_1_2 * (p1 - p7), bits);
    let v7 = round(SQRT_1_2 * (p1 + p7), bits);
    let (v5, v6) = (p3 << scale, p5 << scale);

    let v0 = half(v0 + v1) + bias;
    let v1 = v0 - v1;
    let v3 = round(p2 * SIN_6 + p6 * COS_6, bits);
    let v2 = round(p2 * COS_6 - p6 * SIN_6, bits);
    let v4 = half(v4 + v6);
    let v6 = v4 - v6;
    let v7 = half(v7 + v5);
    let v5 = v7 - v5;

    let v0 = half(v0 + v3);
    let v3 = v0 - v3;
    let v1 = half(v1 + v2);
    let v2 = v1 - v2;
    let (v4, v7) = (
        round(v4 * COS_3 - v7 * SIN_3, 12),
        round(v4 * SIN_3 + v7 * COS_3, 12),
    );
    let (v5, v6) = (
        round(v5 * COS_1 - v6 * SIN_1, 12),
        round(v5 * SIN_1 + v6 * COS_1, 12),
    );
    [
        v0 + v7,
        v1 + v6,
        v2 + v5,
        v3 + v4,
        v3 - v4,
        v2 - v5,
        v1 - v6,
        v0 - v7,
    ]
}

/// Turns a block's coefficients into texels of 0 to 255.
pub(super) fn transform(block: &mut [i16; BLOCK_TEXELS], quantization: &[u16; BLOCK_TEXELS]) {
    let mut rows = [0i16; BLOCK_TEXELS];
    for (y, out) in rows.as_chunks_mut::<BLOCK_SIDE>().0.iter_mut().enumerate() {
        let at = y * BLOCK_SIDE;
        let input: [i64; BLOCK_SIDE] =
            std::array::from_fn(|x| i64::from(block[at + x]) * i64::from(quantization[at + x]));
        *out = if block[at + 1..at + BLOCK_SIDE].iter().all(|c| *c == 0) {
            [round(SQRT_2 * input[0], 10) as i16; BLOCK_SIDE]
        } else {
            butterfly(input, 8, 4, 0).map(|value| value as i16)
        };
    }
    for x in 0..BLOCK_SIDE {
        /// 128, and a half to round with, in the result's four extra bits.
        const LEVEL: i64 = 2056;
        let input: [i64; BLOCK_SIDE] = std::array::from_fn(|y| i64::from(rows[y * BLOCK_SIDE + x]));
        let texels = if input[1..].iter().all(|c| *c == 0) {
            [round(SQRT_2 * input[0], 14) + LEVEL; BLOCK_SIDE]
        } else {
            // Halved once more on the way.
            butterfly(input, 12, 0, 2 * LEVEL)
        };
        for (y, texel) in texels.into_iter().enumerate() {
            block[y * BLOCK_SIDE + x] = (texel >> 4).clamp(0, 255) as i16;
        }
    }
}
