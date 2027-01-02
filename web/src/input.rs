//! The canvas' DOM events, as the values `OrbitControls` takes.

use super::{running::State, Error};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use three_rs::addons::controls::{Key, KeyEvent, MouseButton, PointerType, WheelDelta};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlCanvasElement};

const EVENTS: &[&str] = &[
    "pointerdown",
    "pointermove",
    "pointerup",
    "pointercancel",
    "lostpointercapture",
    "wheel",
    "contextmenu",
];
/// On the window: they say whether Control is held, which tells a Control-wheel
/// from a trackpad pinch.
const MODIFIERS: &[&str] = &["keydown", "keyup", "blur"];

pub(crate) struct Input {
    canvas: HtmlCanvasElement,
    callback: Closure<dyn FnMut(Event)>,
    captured: Rc<RefCell<Vec<i32>>>,
    touch_action: String,
    added_tab_index: bool,
    keys: bool,
    window: web_sys::Window,
    modifier: Closure<dyn FnMut(Event)>,
}

impl Input {
    pub fn new(canvas: HtmlCanvasElement, state: Weak<State>, keys: bool) -> Result<Self, Error> {
        let window = super::window()?;
        let control = Rc::new(Cell::new(false));
        let held = control.clone();
        let modifier = Closure::new(move |event: Event| {
            if let Some(key) = event.dyn_ref::<web_sys::KeyboardEvent>() {
                if key.key() == "Control" {
                    held.set(event.type_() == "keydown");
                }
            } else {
                held.set(false);
            }
        });
        let captured = Rc::new(RefCell::new(Vec::new()));
        let ids = captured.clone();
        let element = canvas.clone();
        let callback = Closure::new(move |event: Event| {
            let Some(state) = state.upgrade() else { return };
            let kind = event.type_();
            let pointer = event.dyn_ref::<web_sys::PointerEvent>();
            if let Some(p) = pointer {
                let id = p.pointer_id();
                match kind.as_str() {
                    "pointerdown" => {
                        let _ = element.set_pointer_capture(id);
                        ids.borrow_mut().push(id);
                    }
                    "pointermove" if !ids.borrow().contains(&id) => return,
                    "pointerup" | "pointercancel" | "lostpointercapture" => {
                        if !ids.borrow().contains(&id) {
                            return;
                        }
                        ids.borrow_mut().retain(|i| *i != id);
                        let _ = element.release_pointer_capture(id);
                    }
                    _ => {}
                }
            }
            let Ok(mut canvas) = state.canvas.try_borrow_mut() else {
                return;
            };
            let mut prevent = false;
            canvas.app.with_controls(&mut |controls, mut camera| {
                prevent = match kind.as_str() {
                    "wheel" => controls.wheel(
                        &mut camera,
                        &wheel_event(&element, event.unchecked_ref(), control.get()),
                    ),
                    "keydown" => key_event(event.unchecked_ref())
                        .is_some_and(|key| controls.key(&mut camera, &key)),
                    "contextmenu" => controls.enabled,
                    _ => {
                        let Some(pointer) = pointer else { return };
                        let p = pointer_event(&element, pointer);
                        match kind.as_str() {
                            "pointerdown" => controls.pointer_down(&mut camera, &p),
                            "pointermove" => controls.pointer_move(&mut camera, &p),
                            _ => controls.pointer_up(&p),
                        }
                        false
                    }
                };
            });
            if prevent {
                event.prevent_default();
            }
            state.invalidate();
        });
        let input = Self {
            touch_action: canvas.style().get_property_value("touch-action")?,
            added_tab_index: keys && !canvas.has_attribute("tabindex"),
            keys,
            window,
            modifier,
            canvas,
            callback,
            captured,
        };
        if input.added_tab_index {
            input.canvas.set_attribute("tabindex", "0")?;
        }
        input.canvas.style().set_property("touch-action", "none")?;
        let options = web_sys::AddEventListenerOptions::new();
        options.set_passive(false);
        for name in MODIFIERS {
            input.window.add_event_listener_with_callback_and_bool(
                name,
                input.modifier.as_ref().unchecked_ref(),
                *name != "blur",
            )?;
        }
        for name in input.events() {
            input
                .canvas
                .add_event_listener_with_callback_and_add_event_listener_options(
                    name,
                    input.callback.as_ref().unchecked_ref(),
                    &options,
                )?;
        }
        Ok(input)
    }

    fn events(&self) -> impl Iterator<Item = &'static str> {
        EVENTS.iter().copied().chain(self.keys.then_some("keydown"))
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        for name in MODIFIERS {
            let _ = self.window.remove_event_listener_with_callback_and_bool(
                name,
                self.modifier.as_ref().unchecked_ref(),
                *name != "blur",
            );
        }
        for name in self.events() {
            let _ = self
                .canvas
                .remove_event_listener_with_callback(name, self.callback.as_ref().unchecked_ref());
        }
        for id in self.captured.borrow_mut().drain(..) {
            let _ = self.canvas.release_pointer_capture(id);
        }
        if self.added_tab_index {
            let _ = self.canvas.remove_attribute("tabindex");
        }
        let _ = self
            .canvas
            .style()
            .set_property("touch-action", &self.touch_action);
    }
}

/// The event's place in the canvas, in CSS pixels before any CSS transform.
fn local(canvas: &HtmlCanvasElement, event: &web_sys::MouseEvent) -> (f64, f64) {
    let rect = canvas.get_bounding_client_rect();
    (
        (f64::from(event.client_x()) - rect.left()) * f64::from(canvas.client_width())
            / rect.width().max(1.0),
        (f64::from(event.client_y()) - rect.top()) * f64::from(canvas.client_height())
            / rect.height().max(1.0),
    )
}

fn pointer_event(
    canvas: &HtmlCanvasElement,
    event: &web_sys::PointerEvent,
) -> three_rs::addons::controls::PointerEvent {
    let (client_x, client_y) = local(canvas, event);
    three_rs::addons::controls::PointerEvent {
        pointer_id: event.pointer_id(),
        pointer_type: match event.pointer_type().as_str() {
            "touch" => PointerType::Touch,
            "pen" => PointerType::Pen,
            _ => PointerType::Mouse,
        },
        button: match event.button() {
            0 => MouseButton::Left,
            1 => MouseButton::Middle,
            2 => MouseButton::Right,
            _ => MouseButton::Other,
        },
        client_x,
        client_y,
        ctrl_key: event.ctrl_key(),
        meta_key: event.meta_key(),
        shift_key: event.shift_key(),
    }
}

fn wheel_event(
    canvas: &HtmlCanvasElement,
    event: &web_sys::WheelEvent,
    control_held: bool,
) -> three_rs::addons::controls::WheelEvent {
    let (client_x, client_y) = local(canvas, event);
    three_rs::addons::controls::WheelEvent {
        client_x,
        client_y,
        delta_x: event.delta_x(),
        delta_y: event.delta_y(),
        // `WheelEvent.DOM_DELTA_PIXEL` / `_LINE` / `_PAGE`, which the port
        // scales exactly as `OrbitControls._customWheelEvent` does.
        delta_mode: match event.delta_mode() {
            1 => WheelDelta::Line,
            2 => WheelDelta::Page,
            _ => WheelDelta::Pixel,
        },
        ctrl_key: event.ctrl_key() && !control_held,
        meta_key: event.meta_key(),
        shift_key: event.shift_key(),
    }
}

/// The four keys `OrbitControls` reacts to. Anything else is left to the page,
/// unprevented.
fn key_event(event: &web_sys::KeyboardEvent) -> Option<KeyEvent> {
    let key = match event.key().as_str() {
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowUp" => Key::ArrowUp,
        "ArrowRight" => Key::ArrowRight,
        "ArrowDown" => Key::ArrowDown,
        _ => return None,
    };
    Some(KeyEvent {
        key,
        ctrl_key: event.ctrl_key(),
        meta_key: event.meta_key(),
        shift_key: event.shift_key(),
    })
}
