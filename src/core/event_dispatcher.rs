//! String-keyed custom events, following three.js r187's EventDispatcher.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

type Callback<T> = dyn Fn(&str, &mut T, &EventDispatcher<T>);

/// A custom event callback. Clones identify the same listener, even across names.
pub struct EventListener<T = ()>(Rc<Callback<T>>);

impl<T> fmt::Debug for EventListener<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("EventListener")
            .field(&Rc::as_ptr(&self.0))
            .finish()
    }
}

impl<T> EventListener<T> {
    /// Receives the event name, shared mutable payload and dispatch target.
    pub fn new(callback: impl Fn(&str, &mut T, &EventDispatcher<T>) + 'static) -> Self {
        Self(Rc::new(callback))
    }
}

impl<T> PartialEq for EventListener<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Eq for EventListener<T> {}

impl<T> Clone for EventListener<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// Dispatches application-defined events synchronously in registration order.
/// Use an enum for different payloads or `()` for notifications without data.
///
/// ```
/// use three_rs::core::{EventDispatcher, EventListener};
///
/// let events = EventDispatcher::new();
/// let listener = EventListener::new(|_, message: &mut String, _| message.push('!'));
/// events.add_event_listener("start", &listener);
/// let mut message = String::from("vroom");
/// events.dispatch_event("start", &mut message);
/// assert_eq!(message, "vroom!");
/// events.remove_event_listener("start", &listener);
/// ```
pub struct EventDispatcher<T = ()> {
    listeners: RefCell<HashMap<String, Vec<EventListener<T>>>>,
}

impl<T> Default for EventDispatcher<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for EventDispatcher<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("EventDispatcher")
            .field(&self.listeners)
            .finish()
    }
}

impl<T> EventDispatcher<T> {
    /// Creates an empty dispatcher.
    pub fn new() -> Self {
        Self {
            listeners: RefCell::new(HashMap::new()),
        }
    }

    /// Registers a listener once per name.
    pub fn add_event_listener(&self, name: &str, listener: &EventListener<T>) {
        let mut listeners = self.listeners.borrow_mut();
        let list = listeners.entry(name.to_owned()).or_default();
        if !list.contains(listener) {
            list.push(listener.clone());
        }
    }

    /// Checks identity under this name only.
    pub fn has_event_listener(&self, name: &str, listener: &EventListener<T>) -> bool {
        self.listeners
            .borrow()
            .get(name)
            .is_some_and(|list| list.contains(listener))
    }

    /// Removes a registration if present.
    pub fn remove_event_listener(&self, name: &str, listener: &EventListener<T>) {
        let mut listeners = self.listeners.borrow_mut();
        if let Some(list) = listeners.get_mut(name) {
            list.retain(|item| item != listener);
            if list.is_empty() {
                listeners.remove(name);
            }
        }
    }

    /// Calls a snapshot. Changes affect subsequent dispatches, including nested ones.
    pub fn dispatch_event(&self, name: &str, payload: &mut T) {
        let snapshot = self.listeners.borrow().get(name).cloned();
        if let Some(list) = snapshot {
            for listener in list {
                (listener.0)(name, payload, self);
            }
        }
    }
}
