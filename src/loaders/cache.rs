//! Port of `three.js/src/loaders/Cache.js`: an opt-in store of loaded files,
//! as free functions over one store per thread (loaders are single-threaded).
//!
//! Loaders use three.js' keys. `file:<url>` holds a file's bytes as
//! `Vec<u8>` (a `String` added by the host is read too), and `image:<url>` a
//! decoded [`Image`](crate::textures::Image). A value of another type is
//! ignored, and the file is read.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use super::loader_utils::strip_prefix_ignore_case;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static FILES: RefCell<HashMap<String, Rc<dyn Any>>> = RefCell::new(HashMap::new());
}

/// `Cache.enabled`: `false` until [`set_enabled`].
pub fn enabled() -> bool {
    ENABLED.get()
}

/// `Cache.enabled = value`. Disabling keeps the entries; see [`clear`].
pub fn set_enabled(enabled: bool) {
    ENABLED.set(enabled);
}

/// `Cache.add( key, file )`. Does nothing while disabled, or for a blob URL.
pub fn add(key: &str, file: Rc<dyn Any>) {
    if enabled() && !is_blob_key(key) {
        let replaced = FILES.with_borrow_mut(|files| files.insert(key.to_string(), file));
        // Dropped outside the borrow: a host type's `Drop` may use the cache.
        drop(replaced);
    }
}

/// `Cache.get( key )`: `None` while disabled, for a blob URL, or when the
/// entry is not a `T`.
pub fn get<T: 'static>(key: &str) -> Option<Rc<T>> {
    if !enabled() || is_blob_key(key) {
        return None;
    }
    FILES
        .with_borrow(|files| files.get(key).cloned())?
        .downcast()
        .ok()
}

/// `Cache.remove( key )`, enabled or not.
pub fn remove(key: &str) {
    let removed = FILES.with_borrow_mut(|files| files.remove(key));
    drop(removed);
}

/// `Cache.clear()`, enabled or not.
pub fn clear() {
    let files = FILES.take();
    drop(files);
}

/// `isBlobURL( key )`: whether what follows the key's first `:` parses as a
/// `blob:` URL. The URL parser drops leading controls and spaces.
fn is_blob_key(key: &str) -> bool {
    let url = key.split_once(':').map_or(key, |(_, url)| url);
    strip_prefix_ignore_case(url.trim_start_matches(|c| c <= ' '), "blob:").is_some()
}
