//! Ports of `three.js/examples/jsm/utils`, plus the one seam that has no
//! three.js counterpart because in three.js it is the browser: `time`, which
//! is `performance.now()` and `Date.now()`.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;

pub mod sort_utils;
pub(crate) mod time;

pub use sort_utils::radix_sort;
pub use time::{date_now_ms, now_ms};

/// `warnOnce( message )` (`src/utils.js`): prints a warning the first time it
/// is given that message, on this thread.
pub(crate) fn warn_once(message: impl Into<Cow<'static, str>>) {
    let message = message.into();
    thread_local! {
        static CACHE: RefCell<HashSet<Cow<'static, str>>> = RefCell::default();
    }
    CACHE.with_borrow_mut(|cache| {
        if !cache.contains(&message) {
            eprintln!("three-rs: {message}");
            cache.insert(message);
        }
    });
}
