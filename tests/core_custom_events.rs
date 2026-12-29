//! Port of three.js r187 EventDispatcher.tests.js. Check private list state
//! through membership and call counts. An unregistered listener stands in for undefined.

use std::cell::Cell;
use std::rc::Rc;
use three_rs::core::{EventDispatcher, EventListener};

#[test]
fn instancing() {
    let dispatcher = EventDispatcher::new();
    let listener = EventListener::new(|_, _: &mut (), _| panic!("unexpected event"));
    assert!(!dispatcher.has_event_listener("anyType", &listener));
    dispatcher.dispatch_event("anyType", &mut ());
}

#[test]
fn add_event_listener() {
    let dispatcher = EventDispatcher::new();
    let listener = EventListener::new(|_, calls: &mut usize, _| *calls += 1);
    dispatcher.add_event_listener("anyType", &listener);
    let alias = listener.clone();
    assert_eq!(listener, alias);
    dispatcher.add_event_listener("anyType", &alias);
    assert!(dispatcher.has_event_listener("anyType", &listener));
    let mut calls = 0;
    dispatcher.dispatch_event("anyType", &mut calls);
    assert_eq!(calls, 1);
}

#[test]
fn has_event_listener() {
    let dispatcher = EventDispatcher::new();
    let listener = EventListener::new(|_, _: &mut (), _| {});
    dispatcher.add_event_listener("anyType", &listener);
    assert!(dispatcher.has_event_listener("anyType", &listener.clone()));
    assert!(!dispatcher.has_event_listener("anotherType", &listener));
}

#[test]
fn remove_event_listener() {
    let dispatcher = EventDispatcher::new();
    let listener = EventListener::new(|_, _: &mut (), _| panic!("removed listener"));
    let unknown = EventListener::new(|_, _, _| {});
    dispatcher.remove_event_listener("anyType", &listener);
    dispatcher.add_event_listener("anyType", &listener);
    dispatcher.add_event_listener("anotherType", &listener);
    dispatcher.remove_event_listener("unknownType", &listener);
    dispatcher.remove_event_listener("anyType", &unknown);
    assert!(dispatcher.has_event_listener("anyType", &listener));
    dispatcher.remove_event_listener("anyType", &listener.clone());
    dispatcher.remove_event_listener("anyType", &listener);
    assert!(!dispatcher.has_event_listener("anyType", &listener));
    assert!(dispatcher.has_event_listener("anotherType", &listener));
    dispatcher.dispatch_event("anyType", &mut ());
}

#[test]
fn dispatch_event() {
    let dispatcher = Rc::new(EventDispatcher::new());
    let target = Rc::downgrade(&dispatcher);
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    let listener = EventListener::new(move |name, _: &mut (), sender| {
        assert_eq!(name, "anyType");
        assert!(std::ptr::eq(sender, target.upgrade().unwrap().as_ref()));
        calls.set(calls.get() + 1);
    });
    dispatcher.add_event_listener("anyType", &listener);
    assert_eq!(count.get(), 0);
    dispatcher.dispatch_event("anyType", &mut ());
    assert_eq!(count.get(), 1);
    dispatcher.dispatch_event("anyType", &mut ());
    dispatcher.dispatch_event("anotherType", &mut ());
    assert_eq!(count.get(), 2);
}

#[test]
fn nested_dispatch_sees_changes_while_outer_dispatch_keeps_its_order() {
    let dispatcher = EventDispatcher::new();
    type Log = Vec<&'static str>;
    let old = EventListener::new(|_, log: &mut Log, _| log.push("old"));
    let new = EventListener::new(|_, log: &mut Log, _| log.push("new"));
    let removed = old.clone();
    let first = EventListener::new(move |name, log: &mut Log, target| {
        log.push("first");
        if target.has_event_listener(name, &removed) {
            target.remove_event_listener(name, &removed);
            target.add_event_listener(name, &new);
            target.dispatch_event(name, log);
        }
    });
    dispatcher.add_event_listener("change", &first);
    dispatcher.add_event_listener("change", &old);
    let mut log = Vec::new();
    dispatcher.dispatch_event("change", &mut log);
    assert_eq!(log, ["first", "first", "new", "old"]);
}
