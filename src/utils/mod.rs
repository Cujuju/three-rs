//! Ports of `three.js/examples/jsm/utils`, plus the one seam that has no
//! three.js counterpart because in three.js it is the browser: `time`, which
//! is `performance.now()` and `Date.now()`.

use std::cell::RefCell;
use std::collections::HashSet;

pub mod sort_utils;
pub(crate) mod time;

pub use sort_utils::radix_sort;
pub use time::{date_now_ms, now_ms};

/// `warnOnce( message )` (`src/utils.js`): prints a warning the first time it
/// is given that message, on this thread.
pub(crate) fn warn_once(message: &'static str) {
    thread_local! {
        static CACHE: RefCell<HashSet<&'static str>> = RefCell::default();
    }
    if CACHE.with_borrow_mut(|cache| cache.insert(message)) {
        eprintln!("three-rs: {message}");
    }
}
