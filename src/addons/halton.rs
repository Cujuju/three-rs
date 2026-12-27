//! Port of `three.js/examples/jsm/math/Halton.js` — the Halton low-discrepancy
//! sequence, which the temporal anti-aliasing nodes jitter the camera with.

/// `halton( index, base )` — the radical inverse of `index`, counted from 1,
/// in `base`, a prime. In `[0, 1)`. The operations are in three's order, so
/// the doubles are the same bits.
///
/// Panics when `base` is 0, and never returns when it is 1.
pub fn halton(mut index: u32, base: u32) -> f64 {
    let mut fraction = 1.0;
    let mut result = 0.0;
    while index > 0 {
        fraction /= f64::from(base);
        result += fraction * f64::from(index % base);
        index /= base;
    }
    result
}

/// `haltonSequence( baseX, baseY, length )` — the first `length` elements of
/// the two-dimensional sequence, `Halton( 2, 3 )` for sub-pixel jitter.
pub fn halton_sequence(base_x: u32, base_y: u32, length: usize) -> Vec<[f64; 2]> {
    (1..)
        .take(length)
        .map(|index| [halton(index, base_x), halton(index, base_y)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `haltonSequence( 2, 3, 32 )`'s entries, as JS computes them.
    #[test]
    fn halton_sequence_matches_three() {
        let offsets = halton_sequence(2, 3, 32);
        assert_eq!(offsets.len(), 32);
        assert_eq!(offsets[0], [0.5, 1.0 / 3.0]);
        assert_eq!(offsets[1], [0.25, 2.0 / 3.0]);
        assert_eq!(offsets[2], [0.75, 1.0 / 9.0]);
        assert_eq!(offsets[31][0], 1.0 / 64.0);
    }
}
