//! Port of `three.js/src/loaders/LoadingManager.js`.
//!
//! Loads are synchronous here, so every event of a load fires before its
//! `load()` returns. A loader that reads several files starts all of them
//! before it finishes one, as three.js does, so `on_load` fires once for it.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use super::loader::Loader;
use super::nfc::to_nfc;

/// `onStart` and `onProgress`: `( url, itemsLoaded, itemsTotal )`.
type ProgressCallback = Rc<dyn Fn(&str, usize, usize)>;

/// `onError`: `( url )`.
type ErrorCallback = Rc<dyn Fn(&str)>;

/// `setURLModifier()`'s callback.
type UrlModifier = Rc<dyn Fn(&str) -> String>;

/// What stands in for `addHandler( regex, … )`'s regular expression.
type HandlerTest = Rc<dyn Fn(&str) -> bool>;

struct Handler {
    id: HandlerId,
    test: HandlerTest,
    loader: Rc<dyn Loader>,
}

/// Names one [`LoadingManager::add_handler`] call, to remove it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandlerId(usize);

/// The DOM's `AbortSignal`, as far as the loaders use it.
#[derive(Debug, Clone, Default)]
pub struct AbortSignal(Rc<Cell<bool>>);

impl AbortSignal {
    /// `signal.aborted`.
    pub fn aborted(&self) -> bool {
        self.0.get()
    }
}

/// The DOM's `AbortController`. Clones share one signal.
#[derive(Debug, Clone, Default)]
pub struct AbortController {
    signal: AbortSignal,
}

impl AbortController {
    /// `new AbortController()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `controller.signal`.
    pub fn signal(&self) -> AbortSignal {
        self.signal.clone()
    }

    /// `controller.abort()`.
    pub fn abort(&self) {
        self.signal.0.set(true);
    }

    /// Whether two handles are the same controller.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.signal.0, &other.signal.0)
    }
}

#[derive(Default)]
struct Inner {
    is_loading: Cell<bool>,
    items_loaded: Cell<usize>,
    items_total: Cell<usize>,
    on_start: RefCell<Option<ProgressCallback>>,
    on_load: RefCell<Option<Rc<dyn Fn()>>>,
    on_progress: RefCell<Option<ProgressCallback>>,
    on_error: RefCell<Option<ErrorCallback>>,
    url_modifier: RefCell<Option<UrlModifier>>,
    handlers: RefCell<Vec<Handler>>,
    next_handler: Cell<usize>,
    abort_controller: RefCell<Option<AbortController>>,
}

/// three.js' `LoadingManager`: counts items in flight and reports them.
///
/// A handle: clones share one manager. Callbacks may call back into it.
#[derive(Clone, Default)]
pub struct LoadingManager(Rc<Inner>);

impl std::fmt::Debug for LoadingManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadingManager")
            .field("items_loaded", &self.0.items_loaded.get())
            .field("items_total", &self.0.items_total.get())
            .finish_non_exhaustive()
    }
}

thread_local! {
    static DEFAULT: OnceCell<LoadingManager> = const { OnceCell::new() };
}

/// `DefaultLoadingManager`: the one a loader uses unless given another. One
/// per thread, since the scene and its loaders are single-threaded.
pub fn default_loading_manager() -> LoadingManager {
    DEFAULT.with(|manager| manager.get_or_init(LoadingManager::new).clone())
}

/// Copies a callback out of its cell, so that running it holds no borrow.
fn callback<T: ?Sized>(slot: &RefCell<Option<Rc<T>>>) -> Option<Rc<T>> {
    slot.borrow().clone()
}

impl LoadingManager {
    /// `new LoadingManager()`, with no callbacks.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether two handles are the same manager.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// `manager.onStart = ( url, itemsLoaded, itemsTotal ) => …`: an item
    /// started while none was in flight.
    pub fn set_on_start(&self, on_start: impl Fn(&str, usize, usize) + 'static) -> &Self {
        self.0.on_start.replace(Some(Rc::new(on_start)));
        self
    }

    /// `manager.onLoad = () => …`: every started item has ended.
    pub fn set_on_load(&self, on_load: impl Fn() + 'static) -> &Self {
        self.0.on_load.replace(Some(Rc::new(on_load)));
        self
    }

    /// `manager.onProgress = ( url, itemsLoaded, itemsTotal ) => …`: an item
    /// ended.
    pub fn set_on_progress(&self, on_progress: impl Fn(&str, usize, usize) + 'static) -> &Self {
        self.0.on_progress.replace(Some(Rc::new(on_progress)));
        self
    }

    /// `manager.onError = ( url ) => …`: an item failed. It still ends.
    pub fn set_on_error(&self, on_error: impl Fn(&str) + 'static) -> &Self {
        self.0.on_error.replace(Some(Rc::new(on_error)));
        self
    }

    /// `manager.onStart = manager.onLoad = … = undefined`.
    pub fn clear_callbacks(&self) -> &Self {
        self.0.on_start.take();
        self.0.on_load.take();
        self.0.on_progress.take();
        self.0.on_error.take();
        self
    }

    /// `manager.itemStart( url )`. Every call needs one
    /// [`item_end`](Self::item_end).
    pub fn item_start(&self, url: &str) {
        let inner = &self.0;
        inner.items_total.set(inner.items_total.get() + 1);
        if !inner.is_loading.get() {
            if let Some(on_start) = callback(&inner.on_start) {
                on_start(url, inner.items_loaded.get(), inner.items_total.get());
            }
        }
        inner.is_loading.set(true);
    }

    /// `manager.itemEnd( url )`.
    pub fn item_end(&self, url: &str) {
        let inner = &self.0;
        inner.items_loaded.set(inner.items_loaded.get() + 1);
        if let Some(on_progress) = callback(&inner.on_progress) {
            on_progress(url, inner.items_loaded.get(), inner.items_total.get());
        }
        // A synchronous load inside `on_progress` may have finished the batch.
        let finished = inner.items_loaded.get() == inner.items_total.get();
        if finished && inner.is_loading.replace(false) {
            if let Some(on_load) = callback(&inner.on_load) {
                on_load();
            }
        }
    }

    /// `manager.itemError( url )`.
    pub fn item_error(&self, url: &str) {
        if let Some(on_error) = callback(&self.0.on_error) {
            on_error(url);
        }
    }

    /// `manager.resolveURL( url )`: `url` in Unicode NFC, then through the
    /// modifier when there is one.
    pub fn resolve_url(&self, url: &str) -> String {
        let url = to_nfc(url);
        match callback(&self.0.url_modifier) {
            Some(modifier) => modifier(&url),
            None => url.into_owned(),
        }
    }

    /// `manager.setURLModifier( transform )`. Loaders pass every path they
    /// read through it.
    pub fn set_url_modifier(&self, transform: impl Fn(&str) -> String + 'static) -> &Self {
        self.0.url_modifier.replace(Some(Rc::new(transform)));
        self
    }

    /// `manager.setURLModifier( undefined )`.
    pub fn clear_url_modifier(&self) -> &Self {
        self.0.url_modifier.take();
        self
    }

    pub(super) fn has_url_modifier(&self) -> bool {
        self.0.url_modifier.borrow().is_some()
    }

    /// `manager.addHandler( regex, loader )`, with a predicate for the regex.
    pub fn add_handler(
        &self,
        test: impl Fn(&str) -> bool + 'static,
        loader: Rc<dyn Loader>,
    ) -> HandlerId {
        let id = HandlerId(self.0.next_handler.get());
        self.0.next_handler.set(id.0 + 1);
        self.0.handlers.borrow_mut().push(Handler {
            id,
            test: Rc::new(test),
            loader,
        });
        id
    }

    /// `manager.removeHandler( regex )`. An id already removed is ignored.
    pub fn remove_handler(&self, id: HandlerId) -> &Self {
        let removed = {
            let mut handlers = self.0.handlers.borrow_mut();
            let index = handlers.iter().position(|handler| handler.id == id);
            index.map(|index| handlers.remove(index))
        };
        drop(removed);
        self
    }

    /// `manager.getHandler( file )`: the loader of the first handler added
    /// whose test accepts `file`.
    pub fn get_handler(&self, file: &str) -> Option<Rc<dyn Loader>> {
        let handlers: Vec<_> = self
            .0
            .handlers
            .borrow()
            .iter()
            .map(|handler| (handler.test.clone(), handler.loader.clone()))
            .collect();
        handlers
            .into_iter()
            .find_map(|(test, loader)| test(file).then_some(loader))
    }

    /// `manager.abortController`, made on first use.
    pub fn abort_controller(&self) -> AbortController {
        self.0
            .abort_controller
            .borrow_mut()
            .get_or_insert_with(AbortController::new)
            .clone()
    }

    /// `manager.abort()`: fails the files started and not yet finished with
    /// [`Error::Aborted`](crate::Error::Aborted). Loads are synchronous, so
    /// only a callback can call it in time. Later loads are unaffected.
    pub fn abort(&self) -> &Self {
        self.abort_controller().abort();
        self.0.abort_controller.take();
        self
    }
}
