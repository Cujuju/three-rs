//! The one `Math.random()` everything outside the renderer reads.
//!
//! The browser's generator has no Rust counterpart in `std`, so this is
//! xorshift128+ (V8's `Math.random()` algorithm) seeded from `std`'s per-process
//! hash keys, or the browser's own `Math.random()` on wasm32. As with the clock
//! in [`super::time`], [`crate::testing::pin_random`] replaces it per thread.

use std::cell::RefCell;

use crate::testing::DeterministicRandom;

enum Pinned {
    Generator(DeterministicRandom),
    Replay(std::vec::IntoIter<f64>),
}

thread_local! {
    static PINNED: RefCell<Option<Pinned>> = const { RefCell::new(None) };
}

/// Pins [`random`] on this thread, or restores the real generator with `None`.
pub(crate) fn pin(random: Option<DeterministicRandom>) {
    PINNED.set(random.map(Pinned::Generator));
}

pub(crate) fn replay(draws: Vec<f64>) {
    PINNED.set(Some(Pinned::Replay(draws.into_iter())));
}

/// `Math.random()`: uniform in `[ 0, 1 )`. Not for cryptography.
pub(crate) fn random() -> f64 {
    PINNED
        .with_borrow_mut(|pinned| match pinned.as_mut()? {
            Pinned::Generator(generator) => Some(generator.next()),
            Pinned::Replay(draws) => Some(draws.next().expect("pinned random draws exhausted")),
        })
        .unwrap_or_else(real_random)
}

#[cfg(target_arch = "wasm32")]
fn real_random() -> f64 {
    js_sys::Math::random()
}

#[cfg(not(target_arch = "wasm32"))]
fn real_random() -> f64 {
    use std::cell::Cell;
    use std::hash::{BuildHasher, RandomState};

    /// Bits of a `u64` beyond an `f64`'s 53-bit significand.
    const EXCESS_BITS: u32 = u64::BITS - f64::MANTISSA_DIGITS;
    /// `2^53`: the number of evenly spaced values in `[ 0, 1 )`.
    const STEPS: f64 = (1u64 << f64::MANTISSA_DIGITS) as f64;

    thread_local! {
        static STATE: Cell<[u64; 2]> = Cell::new({
            let keys = RandomState::new();
            // Xorshift must not start from the all-zero state.
            [keys.hash_one(0u8) | 1, keys.hash_one(1u8)]
        });
    }

    STATE.with(|state| {
        let [mut s1, s0] = state.get();
        s1 ^= s1 << 23;
        s1 ^= s1 >> 17;
        s1 ^= s0;
        s1 ^= s0 >> 26;
        state.set([s0, s1]);
        (s0.wrapping_add(s1) >> EXCESS_BITS) as f64 / STEPS
    })
}
