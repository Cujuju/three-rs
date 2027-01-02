//! Numbers for things compared by identity, for the caches that outlive them.
//!
//! An address will not do as a cache key: once its owner is dropped, the next
//! allocation can have the same one, and would be served what was cached for
//! the first. JavaScript has no such trouble, as three's caches are keyed on
//! the objects.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// A number never handed out before.
pub(crate) fn next_identity() -> usize {
    thread_local! {
        static NEXT: Cell<usize> = const { Cell::new(0) };
    }
    NEXT.with(|next| next.replace(next.get() + 1))
}

/// Type-erased [`Weak`].
trait Pin {
    fn is_live(&self) -> bool;
}

impl<T: ?Sized> Pin for Weak<T> {
    fn is_live(&self) -> bool {
        self.strong_count() > 0
    }
}

#[derive(Default)]
struct Registry {
    /// By address. The `Weak` keeps the allocation reserved, though not its
    /// contents, so while an entry is here nothing else has its address.
    entries: HashMap<usize, (usize, Box<dyn Pin>)>,
    /// How many entries make the next sweep worth its walk.
    sweep_at: usize,
}

impl Registry {
    fn identity<T: ?Sized + 'static>(&mut self, rc: &Rc<T>) -> usize {
        let address = Rc::as_ptr(rc).cast::<()>() as usize;
        if let Some((id, _)) = self.entries.get(&address) {
            return *id;
        }
        if self.entries.len() >= self.sweep_at {
            self.entries.retain(|_, (_, pin)| pin.is_live());
            self.sweep_at = (self.entries.len() * 2).max(64);
        }
        let id = next_identity();
        self.entries
            .insert(address, (id, Box::new(Rc::downgrade(rc))));
        id
    }
}

/// The number that stands for what `rc` points to, the same for each of its
/// clones and never given to anything else.
pub(crate) fn identity<T: ?Sized + 'static>(rc: &Rc<T>) -> usize {
    thread_local! {
        static REGISTRY: RefCell<Registry> = RefCell::default();
    }
    REGISTRY.with(|registry| registry.borrow_mut().identity(rc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_reused_address_is_another_identity() {
        let mut registry = Registry::default();
        let kept = Rc::new(0u64);
        let kept_id = registry.identity(&kept);
        let ids: HashSet<usize> = (0..1000u64)
            .map(|i| registry.identity(&Rc::new(i)))
            .collect();
        assert_eq!(ids.len(), 1000);
        assert!(!ids.contains(&kept_id));
        assert_eq!(registry.identity(&kept.clone()), kept_id);
        assert!(registry.entries.len() < 200, "the dead ones are swept");
    }
}
