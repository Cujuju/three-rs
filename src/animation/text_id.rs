//! Strings as numbers. Three.js mixes a `StringKeyframeTrack` in an untyped
//! `Array`; the buffers here hold `f64`, so a string travels through them as an
//! id. The mixer only ever copies one (`_select`), so an id stays whole.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
struct Interner {
    ids: HashMap<Rc<str>, usize>,
    texts: Vec<Rc<str>>,
}

thread_local! {
    /// Grows by the distinct strings animated; scene trees stay on one thread.
    static INTERNER: RefCell<Interner> = RefCell::default();
}

/// The id of `text`, the same for equal strings.
pub(crate) fn text_id(text: &str) -> f64 {
    INTERNER.with_borrow_mut(|interner| {
        if let Some(&id) = interner.ids.get(text) {
            return id as f64;
        }
        let id = interner.texts.len();
        let text: Rc<str> = text.into();
        interner.texts.push(text.clone());
        interner.ids.insert(text, id);
        id as f64
    })
}

/// The string `id` was given for.
pub(crate) fn text_of(id: f64) -> Option<Rc<str>> {
    INTERNER.with_borrow(|interner| interner.texts.get(id as usize).cloned())
}
