//! The focus animation and the rotation's inertia, which the JS runs in
//! `requestAnimationFrame` callbacks.

use super::transform::decompose_into;
use super::{ArcballControls, State};
use crate::addons::controls::orbit_controls::OrbitedMut;
use crate::addons::controls::{ControlsEvent, OrbitCamera};
use crate::math::{Matrix4, Vector3};

const MS_PER_SECOND: f64 = 1000.0;

/// One requested animation frame.
pub(super) struct Frame {
    id: u32,
    callback: Callback,
}

pub(super) enum Callback {
    /// The frame `onDoubleTap` requests.
    StartFocus { point: Vector3 },
    /// `onFocusAnim`'s own.
    Focus {
        point: Vector3,
        gizmo_matrix: Matrix4,
    },
    /// The frame `onSinglePanEnd` requests.
    StartRotation { speed: f64 },
    /// `onRotationAnim`'s own.
    Rotation { axis: Vector3, speed: f64 },
}

/// `easeOutCubic( t )`.
fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

impl ArcballControls {
    /// Runs the animation frames the controls have requested: the focus
    /// animation after a double click, and the rotation that goes on after a
    /// release. Call once per rendered frame with the same clock as the input
    /// handlers, in milliseconds.
    ///
    /// An event still queued from before the previous call is dropped.
    pub fn animate(&mut self, camera: &mut impl OrbitCamera, time: f64) {
        self.events.begin_update();
        let mut camera = camera.orbited_mut();
        for frame in std::mem::take(&mut self.frames) {
            match frame.callback {
                Callback::StartFocus { point } => {
                    self.enter(&mut camera, State::AnimationFocus);
                    let gizmo_matrix = self.gizmo_matrix_state;
                    self.focus_frame(&mut camera, time, point, gizmo_matrix);
                }
                Callback::Focus {
                    point,
                    gizmo_matrix,
                } => self.focus_frame(&mut camera, time, point, gizmo_matrix),
                Callback::StartRotation { speed } => {
                    self.enter(&mut camera, State::AnimationRotate);
                    let (from, to) = (self.cursor_prev, self.cursor_curr);
                    let axis = self.calculate_rotation_axis(&from, &to);
                    self.rotation_frame(&mut camera, time, axis, speed.min(self.w_max));
                }
                Callback::Rotation { axis, speed } => {
                    self.rotation_frame(&mut camera, time, axis, speed);
                }
            }
        }
        self.events.end_update();
    }

    /// Whether [`animate`](Self::animate) has something to do, for a host that
    /// only renders on demand: ask after each input as well as each frame.
    pub fn is_animating(&self) -> bool {
        !self.frames.is_empty()
    }

    /// `this._animationId = requestAnimationFrame( … )`.
    pub(super) fn request_frame(&mut self, callback: Callback) {
        let id = self.next_frame_id;
        self.next_frame_id = id.wrapping_add(1);
        self.frames.push(Frame { id, callback });
        self.animation_id = Some(id);
    }

    /// `cancelAnimationFrame( this._animationId )`, if there is one. Like the
    /// JS's, the id outlives a finished focus animation.
    pub(super) fn cancel_animation(&mut self) -> bool {
        let Some(id) = self.animation_id.take() else {
            return false;
        };
        self.frames.retain(|frame| frame.id != id);
        self.time_start = None;
        true
    }

    /// `onFocusAnim( time, point, cameraMatrix, gizmoMatrix )`.
    fn focus_frame(
        &mut self,
        camera: &mut OrbitedMut<'_>,
        time: f64,
        point: Vector3,
        gizmo_matrix: Matrix4,
    ) {
        let start = *self.time_start.get_or_insert(time);
        if self.state != State::AnimationFocus {
            self.animation_id = None;
            self.time_start = None;
            return;
        }

        let progress = (time - start) / self.focus_animation_time;
        self.gizmo_matrix_state = gizmo_matrix;
        decompose_into(&self.gizmo_matrix_state, &mut self.gizmos.borrow_mut());
        if progress >= 1.0 {
            self.focus(camera, &point, self.scale_factor, 1.0);
            self.time_start = None;
            self.state = State::Idle;
            self.activate_gizmos(false);
            self.events.push(ControlsEvent::Change);
        } else {
            let amount = ease_out_cubic(progress);
            let size = (1.0 - amount) + self.scale_factor * amount;
            self.focus(camera, &point, size, amount);
            self.events.push(ControlsEvent::Change);
            self.request_frame(Callback::Focus {
                point,
                gizmo_matrix,
            });
        }
    }

    /// `onRotationAnim( time, rotationAxis, w0 )`: `speed` radians per second,
    /// slowing down by `damping_factor` every second.
    fn rotation_frame(
        &mut self,
        camera: &mut OrbitedMut<'_>,
        time: f64,
        axis: Vector3,
        speed: f64,
    ) {
        if self.time_start.is_none() {
            self.angle_curr = 0.0;
        }
        let start = *self.time_start.get_or_insert(time);
        if self.state != State::AnimationRotate {
            self.animation_id = None;
            self.time_start = None;
            if self.state != State::Rotate {
                self.activate_gizmos(false);
                self.events.push(ControlsEvent::Change);
            }
            return;
        }

        let elapsed = (time - start) / MS_PER_SECOND;
        if speed - self.damping_factor * elapsed > 0.0 {
            self.angle_curr = 0.5 * -self.damping_factor * elapsed.powi(2) + speed * elapsed;
            let transform = self.rotate(&axis, self.angle_curr);
            self.apply(camera, &transform);
            self.events.push(ControlsEvent::Change);
            self.request_frame(Callback::Rotation { axis, speed });
        } else {
            self.animation_id = None;
            self.time_start = None;
            self.state = State::Idle;
            self.activate_gizmos(false);
            self.events.push(ControlsEvent::Change);
        }
    }
}
