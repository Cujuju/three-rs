//! Port of `three.js/examples/jsm/controls/TrackballControls.js`.

use std::collections::HashMap;

use super::base::EventQueue;
use super::camera::sealed::ViewMut;
use super::{
    Controls, ControlsEvent, KeyCode, MouseAction, MouseButton, MouseButtons, OrbitCamera,
    PointerEvent, PointerType, WheelDelta, WheelEvent,
};
use crate::math::math_utils::clamp;
use crate::math::{Quaternion, Vector2, Vector3};

const EPS: f64 = 0.000001;

/// Zoom per unit of `deltaY`, by `deltaMode`.
const WHEEL_ZOOM_PER_PAGE: f64 = 0.025;
const WHEEL_ZOOM_PER_LINE: f64 = 0.01;
const WHEEL_ZOOM_PER_PIXEL: f64 = 0.00025;

/// `_STATE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    Rotate,
    Zoom,
    Pan,
    TouchRotate,
    TouchZoomPan,
}

/// Rotate a camera around a target with no fixed up: unlike
/// [`OrbitControls`](super::OrbitControls), it can go over the poles, and the
/// camera's `up` turns with it.
///
/// A port of `examples/jsm/controls/TrackballControls.js` as of the pinned
/// 5f610f5 (r187dev), for perspective and orthographic cameras. Left button
/// or one finger rotates, middle button, wheel or two fingers zoom, right
/// button or two fingers pan; holding A, S or D makes any button rotate, zoom
/// or pan.
///
/// As with [`OrbitControls`](super::OrbitControls), the host feeds input to
/// the handler methods with element-relative coordinates, the camera is an
/// argument, and dispatched events queue for
/// [`take_events`](Self::take_events). The handlers only record input:
/// [`update`](Self::update), once per frame, is what moves the camera.
///
/// # Differences from the JS
///
/// - `handleResize()` is [`set_element_size`](Self::set_element_size).
/// - [`Controls::disconnect`] forgets the pointers that are down. The JS keeps
///   them, and after a `connect` never listens for moves again.
/// - Two fingers at the same point divide by zero in the JS and leave the
///   camera at `NaN`; here that zoom step is skipped.
/// - A second pointer the JS has no position for (a mouse button pressed
///   during a touch) throws there; here the move or release is not tracked.
pub struct TrackballControls {
    /// `controls.enabled`. When `false`, input is ignored;
    /// [`update`](Self::update) still runs, so a throw keeps decaying.
    pub enabled: bool,

    /// The point the camera circles. Default the origin.
    pub target: Vector3,

    /// The rotation speed. Default 1.
    pub rotate_speed: f64,
    /// The zoom speed. Default 1.2.
    pub zoom_speed: f64,
    /// The pan speed. Default 0.3.
    pub pan_speed: f64,
    /// The speed of a two-finger roll. Default 1.
    pub roll_speed: f64,

    /// Whether rotation is off. Default `false`.
    pub no_rotate: bool,
    /// Whether zooming is off. Default `false`.
    pub no_zoom: bool,
    /// Whether panning is off. Default `false`.
    pub no_pan: bool,

    /// Whether twisting two fingers rolls the camera. Default `false`.
    pub multi_touch_roll: bool,

    /// Whether motion stops with the pointer instead of dying out. Default
    /// `false`.
    pub static_moving: bool,
    /// How fast motion dies out, in `[0, 1]`. Default 0.2.
    pub dynamic_damping_factor: f64,

    /// How close a perspective camera can come. Default 0.
    pub min_distance: f64,
    /// How far a perspective camera can go. Default infinity.
    pub max_distance: f64,
    /// The smallest zoom of an orthographic camera. Default 0.
    pub min_zoom: f64,
    /// The largest zoom of an orthographic camera. Default infinity.
    pub max_zoom: f64,

    /// The keys that make any button rotate, zoom and pan, in that order.
    /// Default A, S, D. [`KeyCode::Other`] matches no key.
    pub keys: [KeyCode; 3],
    /// What each button does. Default rotate, dolly (zoom), pan.
    pub mouse_buttons: MouseButtons,

    state: State,
    key_state: State,
    /// Whether `keydown` is listened for: a held key repeats, so the JS drops
    /// the listener until a key is released.
    key_listening: bool,
    /// Whether `pointermove` and `pointerup` are listened for.
    pointer_listening: bool,

    last_position: Vector3,
    last_up: Vector3,
    last_zoom: f64,
    touch_zoom_distance_start: f64,
    touch_zoom_distance_end: f64,
    touch_roll_angle: f64,
    /// `_touchRollPointerIds`.
    touch_roll_pointers: Option<(i32, i32)>,
    last_angle: f64,
    last_roll_angle: f64,

    eye: Vector3,

    move_prev: Vector2,
    move_curr: Vector2,
    last_axis: Vector3,

    zoom_start: Vector2,
    zoom_end: Vector2,

    pan_start: Vector2,
    pan_end: Vector2,

    /// The `pointerdown` event of each pointer that is down.
    pointers: Vec<PointerEvent>,
    pointer_positions: HashMap<i32, Vector2>,

    target0: Vector3,
    position0: Vector3,
    up0: Vector3,
    zoom0: f64,

    element_width: f64,
    element_height: f64,

    events: EventQueue,
    connected: bool,
}

impl TrackballControls {
    /// `new TrackballControls( camera, domElement )`. As in the JS, it runs
    /// one `update()`, which points the camera at the target.
    ///
    /// The element size starts at 800x500; call
    /// [`set_element_size`](Self::set_element_size) with the real one.
    pub fn new(camera: &mut (impl OrbitCamera + ?Sized)) -> Self {
        let view = camera.view();
        let mut controls = Self {
            enabled: true,

            target: Vector3::ZERO,

            rotate_speed: 1.0,
            zoom_speed: 1.2,
            pan_speed: 0.3,
            roll_speed: 1.0,

            no_rotate: false,
            no_zoom: false,
            no_pan: false,

            multi_touch_roll: false,

            static_moving: false,
            dynamic_damping_factor: 0.2,

            min_distance: 0.0,
            max_distance: f64::INFINITY,
            min_zoom: 0.0,
            max_zoom: f64::INFINITY,

            keys: [KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD],
            mouse_buttons: MouseButtons {
                left: MouseAction::Rotate,
                middle: MouseAction::Dolly,
                right: MouseAction::Pan,
            },

            state: State::None,
            key_state: State::None,
            key_listening: true,
            pointer_listening: false,

            last_position: Vector3::ZERO,
            last_up: Vector3::ZERO,
            last_zoom: 1.0,
            touch_zoom_distance_start: 0.0,
            touch_zoom_distance_end: 0.0,
            touch_roll_angle: 0.0,
            touch_roll_pointers: None,
            last_angle: 0.0,
            last_roll_angle: 0.0,

            eye: Vector3::ZERO,

            move_prev: Vector2::default(),
            move_curr: Vector2::default(),
            last_axis: Vector3::ZERO,

            zoom_start: Vector2::default(),
            zoom_end: Vector2::default(),

            pan_start: Vector2::default(),
            pan_end: Vector2::default(),

            pointers: Vec::new(),
            pointer_positions: HashMap::new(),

            target0: Vector3::ZERO,
            position0: view.position(),
            up0: view.up(),
            zoom0: view.zoom(),

            element_width: 800.0,
            element_height: 500.0,

            events: EventQueue::default(),
            connected: true,
        };

        // Force an update at start. No listener can hear its `change`.
        controls.update(camera);
        controls.events.take();
        controls
    }

    /// `handleResize()`, with the element's width and height, each clamped to
    /// at least 1 so that a collapsed element keeps the pointer finite.
    pub fn set_element_size(&mut self, width: f64, height: f64) {
        self.element_width = width.max(1.0);
        self.element_height = height.max(1.0);
    }

    /// Drains the dispatched events, oldest first. An event no one takes is
    /// dropped by the second [`update`](Self::update) after it.
    pub fn take_events(&mut self) -> Vec<ControlsEvent> {
        self.events.take()
    }

    /// `update()`: apply the input since the last call, and the motion still
    /// dying out. Call once per frame.
    pub fn update(&mut self, camera: &mut (impl OrbitCamera + ?Sized)) {
        self.events.begin_update();
        self.step(&mut camera.view_mut());
        self.events.end_update();
    }

    fn step(&mut self, camera: &mut ViewMut<'_>) {
        self.eye = camera.as_view().position();
        self.eye.sub(&self.target);

        if !self.no_rotate {
            self.rotate_camera(camera);

            if self.multi_touch_roll {
                self.roll_camera(camera);
            }
        }

        if !self.no_zoom {
            self.zoom_camera(camera);
        }

        if !self.no_pan {
            self.pan_camera(camera);
        }

        self.place_camera(camera);

        let orthographic = camera.as_view().is_orthographic();
        if !orthographic {
            self.check_distances(camera);
        }

        camera.look_at(&self.target);

        let view = camera.as_view();
        let (position, up, zoom) = (view.position(), view.up(), view.zoom());
        if self.last_position.distance_to_squared(&position) > EPS
            || self.last_up.distance_to_squared(&up) > EPS
            || (orthographic && self.last_zoom != zoom)
        {
            self.events.push(ControlsEvent::Change);

            self.last_position = position;
            self.last_up = up;
            if orthographic {
                self.last_zoom = zoom;
            }
        }
    }

    /// `reset()`: back to the position, up, zoom and target of construction.
    pub fn reset(&mut self, camera: &mut (impl OrbitCamera + ?Sized)) {
        self.state = State::None;
        self.key_state = State::None;

        let mut camera = camera.view_mut();
        self.target = self.target0;
        camera.set_position(self.position0);
        camera.set_up(self.up0);
        camera.set_zoom(self.zoom0);

        camera.update_projection_matrix();

        self.eye = self.position0;
        self.eye.sub(&self.target);

        camera.look_at(&self.target);

        self.events.push(ControlsEvent::Change);

        self.last_position = self.position0;
        self.last_up = self.up0;
        self.last_zoom = self.zoom0;
    }

    /// `object.position.addVectors( target, _eye )`.
    fn place_camera(&self, camera: &mut ViewMut<'_>) {
        let mut position = self.target;
        position.add(&self.eye);
        camera.set_position(position);
    }

    /// `_panCamera()`.
    fn pan_camera(&mut self, camera: &mut ViewMut<'_>) {
        let mut mouse_change = self.pan_end;
        mouse_change.sub(&self.pan_start);

        if mouse_change.length_sq() == 0.0 {
            return;
        }

        if let ViewMut::Orthographic(c) = camera {
            // Both by the width, as in the JS.
            mouse_change.x *= (c.right - c.left) / c.zoom / self.element_width;
            mouse_change.y *= (c.top - c.bottom) / c.zoom / self.element_width;
        }

        mouse_change.multiply_scalar(self.eye.length() * self.pan_speed);

        let up = camera.as_view().up();
        let mut pan = self.eye;
        pan.cross(&up).set_length(mouse_change.x);
        let mut vertical = up;
        vertical.set_length(mouse_change.y);
        pan.add(&vertical);

        // The JS moves the camera too, then overwrites it from the target.
        self.target.add(&pan);

        if self.static_moving {
            self.pan_start = self.pan_end;
        } else {
            let mut step = self.pan_end;
            step.sub(&self.pan_start)
                .multiply_scalar(self.dynamic_damping_factor);
            self.pan_start.add(&step);
        }
    }

    /// `_rotateCamera()`.
    fn rotate_camera(&mut self, camera: &mut ViewMut<'_>) {
        let dx = self.move_curr.x - self.move_prev.x;
        let dy = self.move_curr.y - self.move_prev.y;
        let angle = Vector3::new(dx, dy, 0.0).length();

        if angle != 0.0 {
            let mut eye_direction = self.eye;
            eye_direction.normalize();
            let mut up_direction = camera.as_view().up();
            up_direction.normalize();
            let mut sideways_direction = up_direction;
            sideways_direction.cross(&eye_direction).normalize();

            up_direction.set_length(dy);
            sideways_direction.set_length(dx);

            let mut axis = up_direction;
            axis.add(&sideways_direction).cross(&self.eye).normalize();

            self.last_axis = axis;
            self.last_angle = angle * self.rotate_speed;
            self.turn(camera);
        } else if !self.static_moving && self.last_angle != 0.0 {
            self.last_angle *= (1.0 - self.dynamic_damping_factor).sqrt();
            self.turn(camera);
        }

        self.move_prev = self.move_curr;
    }

    /// Turn the eye and the camera's up by `_lastAngle` about `_lastAxis`.
    fn turn(&mut self, camera: &mut ViewMut<'_>) {
        let mut quaternion = Quaternion::default();
        quaternion.set_from_axis_angle(&self.last_axis, self.last_angle);
        self.eye.apply_quaternion(&quaternion);
        turn_up(camera, &quaternion);
    }

    /// `_rollCamera()`.
    fn roll_camera(&mut self, camera: &mut ViewMut<'_>) {
        let angle = self.touch_roll_step();

        if angle != 0.0 {
            self.last_roll_angle = angle * self.roll_speed;
        } else if !self.static_moving && self.last_roll_angle != 0.0 {
            self.last_roll_angle *= (1.0 - self.dynamic_damping_factor).sqrt();
        } else {
            return;
        }

        let mut eye_direction = self.eye;
        eye_direction.normalize();
        let mut quaternion = Quaternion::default();
        quaternion.set_from_axis_angle(&eye_direction, self.last_roll_angle);
        turn_up(camera, &quaternion);
    }

    /// `_getTouchRollAngle()`: how far two fingers twisted since last asked.
    fn touch_roll_step(&mut self) -> f64 {
        use std::f64::consts::PI;

        let fingers = match self.pointers[..] {
            [first, second, ..]
                if first.pointer_type == PointerType::Touch
                    && second.pointer_type == PointerType::Touch =>
            {
                let ids = (first.pointer_id, second.pointer_id);
                self.pointer_positions
                    .get(&ids.0)
                    .zip(self.pointer_positions.get(&ids.1))
                    .map(|(a, b)| (ids, (b.y - a.y).atan2(b.x - a.x)))
            }
            _ => None,
        };
        let Some((ids, roll_angle)) = fingers else {
            self.touch_roll_pointers = None;
            return 0.0;
        };

        // fingers changed or new gesture started
        if self.touch_roll_pointers != Some(ids) {
            self.touch_roll_pointers = Some(ids);
            self.touch_roll_angle = roll_angle;
            return 0.0;
        }

        let mut angle = roll_angle - self.touch_roll_angle;
        self.touch_roll_angle = roll_angle;

        if angle > PI {
            angle -= 2.0 * PI;
        } else if angle < -PI {
            angle += 2.0 * PI;
        }

        angle
    }

    /// `_zoomCamera()`.
    fn zoom_camera(&mut self, camera: &mut ViewMut<'_>) {
        if self.state == State::TouchZoomPan {
            let factor = self.touch_zoom_distance_start / self.touch_zoom_distance_end;
            self.touch_zoom_distance_start = self.touch_zoom_distance_end;
            if factor.is_finite() && factor > 0.0 {
                self.zoom_by(camera, factor);
            }
        } else {
            let factor = 1.0 + (self.zoom_end.y - self.zoom_start.y) * self.zoom_speed;

            if factor != 1.0 && factor > 0.0 {
                self.zoom_by(camera, factor);
            }

            if self.static_moving {
                self.zoom_start = self.zoom_end;
            } else {
                self.zoom_start.y +=
                    (self.zoom_end.y - self.zoom_start.y) * self.dynamic_damping_factor;
            }
        }
    }

    fn zoom_by(&mut self, camera: &mut ViewMut<'_>, factor: f64) {
        if camera.as_view().is_orthographic() {
            let zoom = clamp(
                camera.as_view().zoom() / factor,
                self.min_zoom,
                self.max_zoom,
            );
            camera.set_zoom(zoom);

            if self.last_zoom != zoom {
                camera.update_projection_matrix();
            }
        } else {
            self.eye.multiply_scalar(factor);
        }
    }

    /// `_checkDistances()`.
    fn check_distances(&mut self, camera: &mut ViewMut<'_>) {
        if self.no_zoom && self.no_pan {
            return;
        }

        if self.eye.length_sq() > self.max_distance * self.max_distance {
            self.eye.set_length(self.max_distance);
            self.place_camera(camera);
            self.zoom_start = self.zoom_end;
        }

        if self.eye.length_sq() < self.min_distance * self.min_distance {
            self.eye.set_length(self.min_distance);
            self.place_camera(camera);
            self.zoom_start = self.zoom_end;
        }
    }

    /// `_getMouseOnScreen( pageX, pageY )`: `[0, 1]` across the element.
    fn on_screen(&self, x: f64, y: f64) -> Vector2 {
        Vector2::new(x / self.element_width, y / self.element_height)
    }

    /// `_getMouseOnCircle( pageX, pageY )`: `[-1, 1]` across the width, y up,
    /// in the same units.
    fn on_circle(&self, x: f64, y: f64) -> Vector2 {
        let half_width = self.element_width * 0.5;
        Vector2::new(
            (x - half_width) / half_width,
            (self.element_height + 2.0 * -y) / self.element_width,
        )
    }

    /// The held key's action, else the button's.
    fn active_state(&self) -> State {
        if self.key_state != State::None {
            self.key_state
        } else {
            self.state
        }
    }

    /// `onPointerDown`.
    pub fn pointer_down(&mut self, event: &PointerEvent) {
        if !self.connected || !self.enabled {
            return;
        }

        self.pointer_listening |= self.pointers.is_empty();
        self.pointers.push(*event);

        if event.pointer_type == PointerType::Touch {
            self.on_touch_start(event);
        } else {
            self.on_mouse_down(event);
        }
    }

    /// `onPointerMove`. The JS listens on the document, so a drag goes on
    /// outside the element.
    pub fn pointer_move(&mut self, event: &PointerEvent) {
        if !self.pointer_listening || !self.enabled {
            return;
        }

        if event.pointer_type == PointerType::Touch {
            self.on_touch_move(event);
        } else {
            self.on_mouse_move(event);
        }
    }

    /// `onPointerUp`.
    pub fn pointer_up(&mut self, event: &PointerEvent) {
        if !self.pointer_listening || !self.enabled {
            return;
        }

        if event.pointer_type == PointerType::Touch {
            self.on_touch_end(event);
        } else {
            self.state = State::None;
        }
        self.events.push(ControlsEvent::End);

        self.remove_pointer(event.pointer_id);
        self.pointer_listening = !self.pointers.is_empty();
    }

    /// `onPointerCancel`: forget the pointer. As in the JS, this neither ends
    /// the gesture nor dispatches `end`.
    pub fn pointer_cancel(&mut self, event: &PointerEvent) {
        if self.connected {
            self.remove_pointer(event.pointer_id);
        }
    }

    /// `onMouseWheel`. Returns whether the JS calls `preventDefault()`.
    pub fn wheel(&mut self, event: &WheelEvent) -> bool {
        if !self.connected || !self.enabled || self.no_zoom {
            return false;
        }

        self.zoom_start.y -= event.delta_y
            * match event.delta_mode {
                WheelDelta::Page => WHEEL_ZOOM_PER_PAGE,
                WheelDelta::Line => WHEEL_ZOOM_PER_LINE,
                WheelDelta::Pixel => WHEEL_ZOOM_PER_PIXEL,
            };

        self.events.push(ControlsEvent::Start);
        self.events.push(ControlsEvent::End);
        true
    }

    /// `onKeyDown`. Only the first key down since the last
    /// [`key_up`](Self::key_up) counts.
    pub fn key_down(&mut self, key: KeyCode) {
        if !self.connected || !self.key_listening || !self.enabled {
            return;
        }

        self.key_listening = false;

        if self.key_state != State::None || key == KeyCode::Other {
            return;
        }

        let [rotate, zoom, pan] = self.keys;
        if key == rotate && !self.no_rotate {
            self.key_state = State::Rotate;
        } else if key == zoom && !self.no_zoom {
            self.key_state = State::Zoom;
        } else if key == pan && !self.no_pan {
            self.key_state = State::Pan;
        }
    }

    /// `onKeyUp`, of whichever key.
    pub fn key_up(&mut self) {
        if !self.connected || !self.enabled {
            return;
        }

        self.key_state = State::None;
        self.key_listening = true;
    }

    fn on_mouse_down(&mut self, event: &PointerEvent) {
        let action = match event.button {
            MouseButton::Left => self.mouse_buttons.left,
            MouseButton::Middle => self.mouse_buttons.middle,
            MouseButton::Right => self.mouse_buttons.right,
            MouseButton::Other => MouseAction::None,
        };
        self.state = match action {
            MouseAction::Dolly => State::Zoom,
            MouseAction::Rotate => State::Rotate,
            MouseAction::Pan => State::Pan,
            MouseAction::None => State::None,
        };

        match self.active_state() {
            State::Rotate if !self.no_rotate => {
                self.move_curr = self.on_circle(event.client_x, event.client_y);
                self.move_prev = self.move_curr;
            }
            State::Zoom if !self.no_zoom => {
                self.zoom_start = self.on_screen(event.client_x, event.client_y);
                self.zoom_end = self.zoom_start;
            }
            State::Pan if !self.no_pan => {
                self.pan_start = self.on_screen(event.client_x, event.client_y);
                self.pan_end = self.pan_start;
            }
            _ => {}
        }

        self.events.push(ControlsEvent::Start);
    }

    fn on_mouse_move(&mut self, event: &PointerEvent) {
        match self.active_state() {
            State::Rotate if !self.no_rotate => {
                self.move_curr = self.on_circle(event.client_x, event.client_y);
            }
            State::Zoom if !self.no_zoom => {
                self.zoom_end = self.on_screen(event.client_x, event.client_y);
            }
            State::Pan if !self.no_pan => {
                self.pan_end = self.on_screen(event.client_x, event.client_y);
            }
            _ => {}
        }
    }

    fn on_touch_start(&mut self, event: &PointerEvent) {
        self.track_pointer(event);

        // Where the fingers went down, not where they are, as in the JS.
        if let [first, second, ..] = self.pointers[..] {
            self.state = State::TouchZoomPan;
            let dx = first.client_x - second.client_x;
            let dy = first.client_y - second.client_y;
            self.touch_zoom_distance_start = (dx * dx + dy * dy).sqrt();
            self.touch_zoom_distance_end = self.touch_zoom_distance_start;

            self.pan_start = self.on_screen(
                (first.client_x + second.client_x) / 2.0,
                (first.client_y + second.client_y) / 2.0,
            );
            self.pan_end = self.pan_start;
        } else {
            self.state = State::TouchRotate;
            self.move_curr = self.on_circle(event.client_x, event.client_y);
            self.move_prev = self.move_curr;
        }

        self.events.push(ControlsEvent::Start);
    }

    fn on_touch_move(&mut self, event: &PointerEvent) {
        self.track_pointer(event);

        if self.pointers.len() == 1 {
            self.move_curr = self.on_circle(event.client_x, event.client_y);
        } else if let Some(other) = self.second_pointer_position(event.pointer_id) {
            let dx = event.client_x - other.x;
            let dy = event.client_y - other.y;
            self.touch_zoom_distance_end = (dx * dx + dy * dy).sqrt();

            self.pan_end = self.on_screen(
                (event.client_x + other.x) / 2.0,
                (event.client_y + other.y) / 2.0,
            );
        }
    }

    fn on_touch_end(&mut self, event: &PointerEvent) {
        // The released finger is still counted.
        match self.pointers.len() {
            0 => self.state = State::None,
            1 => {
                self.state = State::TouchRotate;
                self.move_curr = self.on_circle(event.client_x, event.client_y);
                self.move_prev = self.move_curr;
            }
            2 => {
                self.state = State::TouchZoomPan;
                if let Some(position) = self.second_pointer_position(event.pointer_id) {
                    self.move_curr = self.on_circle(position.x, position.y);
                    self.move_prev = self.move_curr;
                }
            }
            _ => {}
        }
    }

    /// `_trackPointer( event )`.
    fn track_pointer(&mut self, event: &PointerEvent) {
        self.pointer_positions.insert(
            event.pointer_id,
            Vector2::new(event.client_x, event.client_y),
        );
    }

    /// `_removePointer( event )`.
    fn remove_pointer(&mut self, pointer_id: i32) {
        self.pointer_positions.remove(&pointer_id);
        if let Some(i) = self
            .pointers
            .iter()
            .position(|pointer| pointer.pointer_id == pointer_id)
        {
            self.pointers.remove(i);
        }
    }

    /// `_getSecondPointerPosition( event )`: where the first of the first two
    /// pointers that is not this one is.
    fn second_pointer_position(&self, pointer_id: i32) -> Option<Vector2> {
        self.pointers
            .iter()
            .take(2)
            .find(|pointer| pointer.pointer_id != pointer_id)
            .and_then(|pointer| self.pointer_positions.get(&pointer.pointer_id))
            .copied()
    }
}

fn turn_up(camera: &mut ViewMut<'_>, quaternion: &Quaternion) {
    let mut up = camera.as_view().up();
    up.apply_quaternion(quaternion);
    camera.set_up(up);
}

impl Controls for TrackballControls {
    fn enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn connect(&mut self, width: f64, height: f64) {
        self.disconnect();
        self.set_element_size(width, height);
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.pointer_listening = false;
        self.key_listening = true;
        self.pointers.clear();
        self.pointer_positions.clear();
    }

    fn dispose(&mut self) {
        self.disconnect();
    }

    /// `delta` is not read: damping is per call, as in the JS.
    fn update(&mut self, camera: &mut dyn OrbitCamera, _delta: f64) {
        TrackballControls::update(self, camera);
    }
}
