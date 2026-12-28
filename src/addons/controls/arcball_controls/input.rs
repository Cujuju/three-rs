//! The event listeners.

use super::{ArcballControls, ArcballInput, ArcballKey, ArcballOperation, Input, Press, State};
use crate::addons::controls::{
    ControlsEvent, MouseButton, OrbitCamera, PointerEvent, PointerType, WheelEvent,
};

/// `_switchSensibility`: how far the finger left from a two-finger gesture
/// moves before it rotates, in device pixels.
const SWITCH_THRESHOLD: f64 = 32.0;
/// `_movementThreshold`: a press that moves further, in device pixels, is not
/// a click.
const CLICK_MOVEMENT: f64 = 24.0;
/// `_posThreshold`: how far apart, in device pixels, the clicks of a double
/// click can be.
const DOUBLE_CLICK_MOVEMENT: f64 = 24.0;
/// `_maxDownTime`: how long a click can take, in milliseconds.
const CLICK_TIME: f64 = 250.0;
/// `_maxInterval`: how long after the first click the second can end, in
/// milliseconds.
const DOUBLE_CLICK_TIME: f64 = 300.0;
/// One notch of a mouse wheel, in pixels.
const NOTCH_DELTA: f64 = 125.0;

impl ArcballControls {
    /// `pointerdown`. `time` is `performance.now()`: any clock in
    /// milliseconds that all the calls share.
    pub fn pointer_down(
        &mut self,
        camera: &mut (impl OrbitCamera + ?Sized),
        event: &PointerEvent,
        time: f64,
    ) {
        if !self.connected {
            return;
        }
        let mut camera = camera.view_mut();
        let touch = event.pointer_type == PointerType::Touch;
        if touch {
            if self.touches_down.is_empty() {
                self.primary_touch = Some(event.pointer_id);
            }
            self.touches_down.retain(|id| *id != event.pointer_id);
            self.touches_down.push(event.pointer_id);
        }

        let press = Press::new(event, time);
        self.down_valid = event.button == MouseButton::Left && self.is_primary(event);
        if self.down_valid {
            self.down_events.push(press);
        }

        let at = (event.client_x, event.client_y);
        if touch && self.input != Input::Cursor {
            self.touch_start.push(press);
            self.touch_current.push(press);
            match self.input {
                Input::None => {
                    self.input = Input::OneFinger;
                    self.single_pan_start(&mut camera, at, time, ArcballOperation::Rotate);
                    self.listening = true;
                }
                Input::OneFinger | Input::OneFingerSwitched => {
                    self.input = Input::TwoFinger;
                    self.two_finger_start(&mut camera);
                }
                Input::TwoFinger => {
                    self.input = Input::MultFinger;
                    self.triple_pan_start(&mut camera);
                }
                Input::MultFinger | Input::Cursor => {}
            }
        } else if !touch && self.input == Input::None {
            let input = ArcballInput::Button(event.button);
            if let Some(operation) = self.operation_for(input, held_key(event)) {
                self.listening = true;
                self.input = Input::Cursor;
                self.button = event.button;
                self.single_pan_start(&mut camera, at, time, operation);
            }
        }
    }

    /// `pointermove`. Listen for it on the window: a drag may leave the
    /// element.
    pub fn pointer_move(
        &mut self,
        camera: &mut (impl OrbitCamera + ?Sized),
        event: &PointerEvent,
        time: f64,
    ) {
        if !self.connected || !self.listening {
            return;
        }
        let mut camera = camera.view_mut();
        let touch = event.pointer_type == PointerType::Touch;
        let at = (event.client_x, event.client_y);
        if touch && self.input != Input::Cursor {
            if self.input == Input::OneFingerSwitched {
                let moved = self
                    .touch_current
                    .first()
                    .map_or(0.0, |finger| finger.distance_to(at.0, at.1));
                if moved * self.device_pixel_ratio >= SWITCH_THRESHOLD {
                    self.input = Input::OneFinger;
                    self.update_touch(event, time);
                    self.single_pan_start(&mut camera, at, time, ArcballOperation::Rotate);
                }
            } else if self.input != Input::None {
                self.update_touch(event, time);
                match self.input {
                    Input::OneFinger => {
                        self.single_pan_move(&mut camera, at, time, ArcballOperation::Rotate);
                    }
                    Input::TwoFinger => self.two_finger_move(&mut camera),
                    _ => self.triple_pan_move(&mut camera),
                }
            }
        } else if !touch && self.input == Input::Cursor {
            let input = ArcballInput::Button(self.button);
            if let Some(operation) = self.operation_for(input, held_key(event)) {
                self.single_pan_move(&mut camera, at, time, operation);
            }
        }

        if self.down_valid {
            let moved = self
                .down_events
                .last()
                .map_or(0.0, |down| down.distance_to(at.0, at.1));
            if moved * self.device_pixel_ratio > CLICK_MOVEMENT {
                self.down_valid = false;
            }
        }
    }

    /// `pointerup`. Listen for it on the window.
    pub fn pointer_up(
        &mut self,
        camera: &mut (impl OrbitCamera + ?Sized),
        event: &PointerEvent,
        time: f64,
    ) {
        let primary = self.is_primary(event);
        self.touches_down.retain(|id| *id != event.pointer_id);
        if !self.connected || !self.listening {
            return;
        }
        let touch = event.pointer_type == PointerType::Touch;
        if touch && self.input != Input::Cursor {
            let mut touches = self.touch_current.iter();
            if let Some(index) = touches.position(|t| t.pointer_id == event.pointer_id) {
                self.touch_current.remove(index);
                self.touch_start.remove(index);
            }
            match self.input {
                Input::OneFinger | Input::OneFingerSwitched => {
                    self.listening = false;
                    self.input = Input::None;
                    self.single_pan_end(time);
                }
                Input::TwoFinger => {
                    self.two_finger_end();
                    self.input = Input::OneFingerSwitched;
                }
                Input::MultFinger if self.touch_current.is_empty() => {
                    self.listening = false;
                    self.input = Input::None;
                    self.triple_pan_end();
                }
                _ => {}
            }
        } else if !touch && self.input == Input::Cursor {
            self.listening = false;
            self.input = Input::None;
            self.single_pan_end(time);
        }

        if primary && self.is_double_click(time) {
            let at = (event.client_x, event.client_y);
            self.double_tap(&mut camera.view_mut(), at);
        }
    }

    /// `pointercancel`: forgets every finger.
    pub fn pointer_cancel(&mut self, event: &PointerEvent) {
        self.touches_down.retain(|id| *id != event.pointer_id);
        if self.connected {
            self.touch_start.clear();
            self.touch_current.clear();
            self.input = Input::None;
        }
    }

    /// `wheel`. Returns whether the JS would call `event.preventDefault()`.
    pub fn wheel(&mut self, camera: &mut (impl OrbitCamera + ?Sized), event: &WheelEvent) -> bool {
        if !self.connected || !self.enabled || !self.enable_zoom {
            return false;
        }
        let key = ArcballKey::held(event.ctrl_key, event.meta_key, event.shift_key);
        let Some(operation) = self.operation_for(ArcballInput::Wheel, key) else {
            return false;
        };
        let mut camera = camera.view_mut();
        self.events.push(ControlsEvent::Start);

        if operation == ArcballOperation::Fov {
            if !camera.as_view().is_orthographic() {
                self.enter(&mut camera, State::Fov);
                let size = if event.delta_x != 0.0 {
                    self.zoom_factor(-event.delta_x / NOTCH_DELTA)
                } else if event.delta_y != 0.0 {
                    // One whole notch, however little the wheel turned.
                    self.zoom_factor(-event.delta_y.signum())
                } else {
                    1.0
                };
                // `enter` has just read the camera's own field of view.
                self.change_fov(&mut camera, size, self.fov_state, &self.gizmos_position());
            }
        } else {
            self.enter(&mut camera, State::Scale);
            let size = self.zoom_factor(-event.delta_y / NOTCH_DELTA);
            let point = if self.cursor_zoom && self.enable_pan {
                self.scale_point(camera.as_view(), event.client_x, event.client_y)
            } else {
                self.gizmos_position()
            };
            let transform = self.scale(&mut camera, size, &point, true);
            self.apply(&mut camera, &transform);
        }

        if self.grid.is_some() {
            self.dispose_grid();
            self.draw_grid(camera.as_view());
        }
        self.state = State::Idle;
        self.events.push(ControlsEvent::Change);
        self.events.push(ControlsEvent::End);
        true
    }

    /// `event.isPrimary`: the mouse, a pen, and the first finger of a touch.
    fn is_primary(&self, event: &PointerEvent) -> bool {
        event.pointer_type != PointerType::Touch || self.primary_touch == Some(event.pointer_id)
    }

    /// `updateTouchEvent( event )`.
    fn update_touch(&mut self, event: &PointerEvent, time: f64) {
        let mut touches = self.touch_current.iter_mut();
        if let Some(touch) = touches.find(|t| t.pointer_id == event.pointer_id) {
            *touch = Press::new(event, time);
        }
    }

    /// The end of `onPointerUp`: whether this release of the primary pointer
    /// is the second click of a double click.
    fn is_double_click(&mut self, time: f64) -> bool {
        let last = self.down_events.last().filter(|_| self.down_valid);
        if !last.is_some_and(|down| time - down.time <= CLICK_TIME) {
            self.down_valid = false;
            self.clicked_at = None;
            self.down_events.clear();
            return false;
        }

        let Some(clicked_at) = self.clicked_at else {
            self.clicked_at = Some(time);
            return false;
        };
        let apart = match self.down_events[..] {
            [first, second, ..] => first.distance_to(second.x, second.y),
            _ => 0.0,
        };
        if time - clicked_at <= DOUBLE_CLICK_TIME
            && apart * self.device_pixel_ratio <= DOUBLE_CLICK_MOVEMENT
        {
            self.clicked_at = None;
            self.down_events.clear();
            return true;
        }
        // The first click of the next double click.
        self.down_events.remove(0);
        self.clicked_at = Some(time);
        false
    }
}

fn held_key(event: &PointerEvent) -> Option<ArcballKey> {
    ArcballKey::held(event.ctrl_key, event.meta_key, event.shift_key)
}
