//! What a drag, a double click and the finger gestures do: the JS's
//! `onSinglePan*`, `onDoubleTap`, `onRotate*`, `onPinch*`, `onDoublePan*` and
//! `onTriplePan*`.

use super::animation::Callback;
use super::transform::position_of;
use super::{ArcballControls, ArcballOperation, Press, State};
use crate::addons::controls::camera::sealed::ViewMut;
use crate::addons::controls::ControlsEvent;
use crate::math::math_utils::{js_max, DEG2RAD};

/// How many wheel notches a drag over the element's whole height is worth.
const SCREEN_NOTCHES: f64 = 8.0;
/// A release this long after the last move, in milliseconds, has no inertia.
const MAX_INERTIA_DELAY: f64 = 120.0;
/// The closest two fingers count as, in CSS pixels.
const MIN_PINCH_DISTANCE: f64 = 12.0;

const MS_PER_SECOND: f64 = 1000.0;

/// `calculateAngularSpeed( p0, p1, t0, t1 )`, in radians per second.
fn angular_speed(p0: f64, p1: f64, t0: f64, t1: f64) -> f64 {
    let t = (t1 - t0) / MS_PER_SECOND;
    if t == 0.0 {
        return 0.0;
    }
    (p1 - p0) / t
}

/// `getAngle( p1, p2 )`, in degrees.
fn angle(p1: &Press, p2: &Press) -> f64 {
    (p2.y - p1.y).atan2(p2.x - p1.x) * 180.0 / std::f64::consts::PI
}

impl ArcballControls {
    /// The zoom factor of `notches` wheel notches: `scale_factor` for one.
    pub(super) fn zoom_factor(&self, notches: f64) -> f64 {
        if notches < 0.0 {
            1.0 / self.scale_factor.powf(-notches)
        } else if notches > 0.0 {
            self.scale_factor.powf(notches)
        } else {
            1.0
        }
    }

    /// The zoom factor of the drag from the start cursor to here.
    fn drag_zoom_factor(&mut self, y: f64) -> f64 {
        self.current_cursor.y = self.cursor_ndc(0.0, y).y * 0.5;
        self.zoom_factor((self.current_cursor.y - self.start_cursor.y) * SCREEN_NOTCHES)
    }

    fn start_drag_zoom(&mut self, y: f64) {
        self.start_cursor.y = self.cursor_ndc(0.0, y).y * 0.5;
        self.current_cursor = self.start_cursor;
    }

    /// `onSinglePanStart( event, operation )`.
    pub(super) fn single_pan_start(
        &mut self,
        camera: &mut ViewMut<'_>,
        (x, y): (f64, f64),
        time: f64,
        operation: ArcballOperation,
    ) {
        if !self.enabled {
            return;
        }
        self.events.push(ControlsEvent::Start);

        let allowed = match operation {
            ArcballOperation::Pan => self.enable_pan,
            ArcballOperation::Rotate => self.enable_rotate,
            ArcballOperation::Zoom => self.enable_zoom,
            ArcballOperation::Fov => self.enable_zoom && !camera.as_view().is_orthographic(),
        };
        if !allowed {
            return;
        }
        if self.cancel_animation() && operation != ArcballOperation::Rotate {
            self.activate_gizmos(false);
            self.events.push(ControlsEvent::Change);
        }
        self.enter(camera, operation.state());

        match operation {
            ArcballOperation::Pan => {
                self.start_cursor = self.unproject_on_plane(camera.as_view(), x, y, false);
                if self.enable_grid {
                    self.draw_grid(camera.as_view());
                    self.events.push(ControlsEvent::Change);
                }
            }
            ArcballOperation::Rotate => {
                self.start_cursor = self.unproject_on_surface(camera.as_view(), x, y);
                self.activate_gizmos(true);
                if self.enable_animations {
                    (self.time_prev, self.time_curr) = (time, time);
                    (self.angle_prev, self.angle_curr) = (0.0, 0.0);
                    (self.cursor_prev, self.cursor_curr) = (self.start_cursor, self.start_cursor);
                    (self.w_prev, self.w_curr) = (0.0, 0.0);
                }
                self.events.push(ControlsEvent::Change);
            }
            ArcballOperation::Zoom | ArcballOperation::Fov => self.start_drag_zoom(y),
        }
    }

    /// `onSinglePanMove( event, opState )`. The operation changes mid-drag
    /// with the modifier key, which starts it over from here.
    pub(super) fn single_pan_move(
        &mut self,
        camera: &mut ViewMut<'_>,
        (x, y): (f64, f64),
        time: f64,
        operation: ArcballOperation,
    ) {
        if !self.enabled {
            return;
        }
        let allowed = match operation {
            ArcballOperation::Pan => self.enable_pan,
            ArcballOperation::Rotate => self.enable_rotate,
            ArcballOperation::Zoom => self.enable_zoom,
            ArcballOperation::Fov => self.enable_zoom && !camera.as_view().is_orthographic(),
        };
        if allowed && self.state != operation.state() {
            self.events.push(ControlsEvent::End);
            self.events.push(ControlsEvent::Start);
            self.enter(camera, operation.state());
            match operation {
                ArcballOperation::Pan => {
                    self.start_cursor = self.unproject_on_plane(camera.as_view(), x, y, false);
                    if self.enable_grid {
                        self.draw_grid(camera.as_view());
                    }
                }
                ArcballOperation::Rotate => {
                    self.start_cursor = self.unproject_on_surface(camera.as_view(), x, y);
                }
                ArcballOperation::Zoom | ArcballOperation::Fov => self.start_drag_zoom(y),
            }
            if operation != ArcballOperation::Pan && self.enable_grid {
                self.dispose_grid();
            }
            self.activate_gizmos(operation == ArcballOperation::Rotate);
        } else if allowed {
            match operation {
                ArcballOperation::Pan => {
                    self.current_cursor = self.unproject_on_plane(camera.as_view(), x, y, false);
                    let transform = self.pan(camera.as_view(), false);
                    self.apply(camera, &transform);
                }
                ArcballOperation::Rotate => self.rotate_to(camera, (x, y), time),
                ArcballOperation::Zoom => {
                    let size = self.drag_zoom_factor(y);
                    let point = position_of(&self.gizmo_matrix_state);
                    let transform = self.scale(camera, size, &point, true);
                    self.apply(camera, &transform);
                }
                ArcballOperation::Fov => self.drag_fov(camera, y),
            }
        }
        self.events.push(ControlsEvent::Change);
    }

    fn rotate_to(&mut self, camera: &mut ViewMut<'_>, (x, y): (f64, f64), time: f64) {
        let (from, to) = (
            self.start_cursor,
            self.unproject_on_surface(camera.as_view(), x, y),
        );
        self.current_cursor = to;
        let amount =
            js_max(from.distance_to(&to) / self.tb_radius, from.angle_to(&to)) * self.rotate_speed;
        let axis = self.calculate_rotation_axis(&from, &to);
        let transform = self.rotate(&axis, amount);
        self.apply(camera, &transform);

        if self.enable_animations {
            self.time_prev = self.time_curr;
            self.time_curr = time;
            self.angle_prev = self.angle_curr;
            self.angle_curr = amount;
            self.cursor_prev = self.cursor_curr;
            self.cursor_curr = to;
            self.w_prev = self.w_curr;
            self.w_curr = angular_speed(
                self.angle_prev,
                self.angle_curr,
                self.time_prev,
                self.time_curr,
            );
        }
    }

    fn drag_fov(&mut self, camera: &mut ViewMut<'_>, y: f64) {
        let size = self.drag_zoom_factor(y);
        let point = position_of(&self.gizmo_matrix_state);
        self.change_fov(camera, size, self.fov_state, &point);
    }

    /// `onSinglePanEnd()`.
    pub(super) fn single_pan_end(&mut self, time: f64) {
        match self.state {
            State::Rotate => {
                if !self.enable_rotate {
                    return;
                }
                if self.enable_animations && time - self.time_curr < MAX_INERTIA_DELAY {
                    let speed = ((self.w_prev + self.w_curr) / 2.0).abs();
                    self.request_frame(Callback::StartRotation { speed });
                } else {
                    self.state = State::Idle;
                    self.activate_gizmos(false);
                    self.events.push(ControlsEvent::Change);
                }
            }
            State::Pan | State::Idle => {
                self.state = State::Idle;
                if self.enable_grid {
                    self.dispose_grid();
                }
                self.activate_gizmos(false);
                self.events.push(ControlsEvent::Change);
            }
            _ => {}
        }
        self.events.push(ControlsEvent::End);
    }

    /// `onDoubleTap( event )`.
    pub(super) fn double_tap(&mut self, camera: &mut ViewMut<'_>, (x, y): (f64, f64)) {
        if self.enabled && self.enable_pan && self.enable_focus && self.scene.is_some() {
            self.events.push(ControlsEvent::Start);
            if let Some(point) = self.unproject_on_scene(camera.as_view(), x, y) {
                if self.enable_animations {
                    self.cancel_animation();
                    self.time_start = None;
                    self.request_frame(Callback::StartFocus { point });
                } else {
                    self.enter(camera, State::Focus);
                    self.focus(camera, &point, self.scale_factor, 1.0);
                    self.state = State::Idle;
                    self.events.push(ControlsEvent::Change);
                }
            }
        }
        self.events.push(ControlsEvent::End);
    }

    /// The first two fingers, where they went down and where they are.
    fn two_fingers(&self) -> Option<([Press; 2], [Press; 2])> {
        let first_two = |list: &[Press]| Some([*list.first()?, *list.get(1)?]);
        Some((
            first_two(&self.touch_start)?,
            first_two(&self.touch_current)?,
        ))
    }

    /// The sum of the angles the two fingers' line had at first and has now.
    fn finger_rotation(start: &[Press; 2], current: &[Press; 2]) -> f64 {
        angle(&current[1], &current[0]) + angle(&start[1], &start[0])
    }

    /// `onRotateStart()`, `onPinchStart()` and `onDoublePanStart()`: all three
    /// run at once, each on its own share of the fingers' motion.
    pub(super) fn two_finger_start(&mut self, camera: &mut ViewMut<'_>) {
        let Some((start, current)) = self.two_fingers() else {
            return;
        };
        if !self.enabled {
            return;
        }

        if self.enable_rotate {
            self.events.push(ControlsEvent::Start);
            self.enter(camera, State::ZRotate);
            self.start_finger_rotation = Self::finger_rotation(&start, &current);
            self.current_finger_rotation = self.start_finger_rotation;
            self.rotation_axis = camera.as_view().world_direction();
            if !self.enable_pan && !self.enable_zoom {
                self.activate_gizmos(true);
            }
        }
        if self.enable_zoom {
            self.events.push(ControlsEvent::Start);
            self.enter(camera, State::Scale);
            self.start_finger_distance = current[0].distance_to(current[1].x, current[1].y);
            self.current_finger_distance = self.start_finger_distance;
            self.activate_gizmos(false);
        }
        if self.enable_pan {
            self.events.push(ControlsEvent::Start);
            self.enter(camera, State::Pan);
            let (x, y) = current[0].middle(&current[1]);
            self.start_cursor = self.unproject_on_plane(camera.as_view(), x, y, true);
            self.current_cursor = self.start_cursor;
            self.activate_gizmos(false);
        }
    }

    /// `onRotateMove()`, `onPinchMove()` and `onDoublePanMove()`. Each enters
    /// its own state first, so it starts from where the one before left the
    /// camera.
    pub(super) fn two_finger_move(&mut self, camera: &mut ViewMut<'_>) {
        let Some((start, current)) = self.two_fingers() else {
            return;
        };
        if !self.enabled {
            return;
        }
        let (x, y) = current[0].middle(&current[1]);

        if self.enable_rotate {
            if self.state != State::ZRotate {
                self.enter(camera, State::ZRotate);
                self.start_finger_rotation = self.current_finger_rotation;
            }
            self.current_finger_rotation = Self::finger_rotation(&start, &current);
            let mut point = position_of(&self.gizmo_matrix_state);
            if self.enable_pan {
                let view = camera.as_view();
                let mut offset = self.unproject_on_plane(view, x, y, false);
                offset
                    .apply_quaternion(&view.quaternion())
                    .multiply_scalar(1.0 / view.zoom());
                point.add(&offset);
            }
            let amount = DEG2RAD * (self.start_finger_rotation - self.current_finger_rotation);
            let transform = self.z_rotate(&point, amount);
            self.apply(camera, &transform);
            self.events.push(ControlsEvent::Change);
        }

        if self.enable_zoom {
            if self.state != State::Scale {
                self.start_finger_distance = self.current_finger_distance;
                self.enter(camera, State::Scale);
            }
            self.current_finger_distance = js_max(
                current[0].distance_to(current[1].x, current[1].y),
                MIN_PINCH_DISTANCE * self.device_pixel_ratio,
            );
            let amount = self.current_finger_distance / self.start_finger_distance;
            let point = if self.enable_pan {
                self.scale_point(camera.as_view(), x, y)
            } else {
                self.gizmos_position()
            };
            let transform = self.scale(camera, amount, &point, true);
            self.apply(camera, &transform);
            self.events.push(ControlsEvent::Change);
        }

        if self.enable_pan {
            if self.state != State::Pan {
                self.enter(camera, State::Pan);
                self.start_cursor = self.current_cursor;
            }
            self.current_cursor = self.unproject_on_plane(camera.as_view(), x, y, true);
            let transform = self.pan(camera.as_view(), true);
            self.apply(camera, &transform);
            self.events.push(ControlsEvent::Change);
        }
    }

    /// `onDoublePanEnd()`, `onPinchEnd()` and `onRotateEnd()`.
    pub(super) fn two_finger_end(&mut self) {
        self.state = State::Idle;
        self.activate_gizmos(false);
        for _ in 0..3 {
            self.events.push(ControlsEvent::End);
        }
    }

    /// The height of the middle of all the fingers.
    fn fingers_y(&self) -> f64 {
        let sum: f64 = self.touch_current.iter().map(|touch| touch.y).sum();
        sum / self.touch_current.len() as f64
    }

    /// `onTriplePanStart()`.
    pub(super) fn triple_pan_start(&mut self, camera: &mut ViewMut<'_>) {
        if self.enabled && self.enable_zoom {
            self.events.push(ControlsEvent::Start);
            self.enter(camera, State::Scale);
            self.start_drag_zoom(self.fingers_y());
        }
    }

    /// `onTriplePanMove()`.
    pub(super) fn triple_pan_move(&mut self, camera: &mut ViewMut<'_>) {
        if self.enabled && self.enable_zoom {
            self.drag_fov(camera, self.fingers_y());
            self.events.push(ControlsEvent::Change);
        }
    }

    /// `onTriplePanEnd()`.
    pub(super) fn triple_pan_end(&mut self) {
        self.state = State::Idle;
        self.events.push(ControlsEvent::End);
    }
}
