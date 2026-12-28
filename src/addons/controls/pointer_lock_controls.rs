//! Port of `three.js/examples/jsm/controls/PointerLockControls.js`.

use std::f64::consts::{FRAC_PI_2, PI};

use super::Controls;
use crate::core::ObjectRef;
use crate::math::math_utils::{js_max, js_min};
use crate::math::{Euler, EulerOrder, Vector3};

/// `_MOUSE_SENSITIVITY`: radians per unit of mouse movement.
const MOUSE_SENSITIVITY: f64 = 0.002;

/// An event [`PointerLockControls`] dispatches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerLockControlsEvent {
    /// `'change'`: a mouse move turned the camera.
    Change,
    /// `'lock'`: the pointer was captured.
    Lock,
    /// `'unlock'`: the pointer was released.
    Unlock,
}

impl PointerLockControlsEvent {
    /// The JS event's `type` (`"change"`, `"lock"` or `"unlock"`).
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Change => "change",
            Self::Lock => "lock",
            Self::Unlock => "unlock",
        }
    }
}

/// What [`PointerLockControls::lock`] and
/// [`PointerLockControls::unlock`] ask of the browser in the JS, for the host
/// to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "the host captures or releases the pointer; the controls cannot"]
pub enum PointerLockRequest {
    /// `element.requestPointerLock( { unadjustedMovement } )`: hide the
    /// pointer and deliver its relative motion.
    Lock {
        /// `true` asks for motion without the system's mouse acceleration.
        unadjusted_movement: bool,
    },
    /// `document.exitPointerLock()`.
    Unlock,
}

/// Turn a camera with a captured mouse, as a first-person game does.
///
/// A port of `examples/jsm/controls/PointerLockControls.js` as of the pinned
/// 5f610f5 (r187dev).
///
/// # The host owns the pointer
///
/// 1. [`lock`](Self::lock) returns the request to capture the pointer, and
///    the host makes it (winit's `Window::set_cursor_grab` and
///    `set_cursor_visible`, or `requestPointerLock()` on the web).
/// 2. When the capture starts or ends, for whatever reason, the host calls
///    [`pointer_lock_change`](Self::pointer_lock_change); if it is refused,
///    [`pointer_lock_error`](Self::pointer_lock_error).
/// 3. Relative motion goes to [`mouse_move`](Self::mouse_move), which ignores
///    it unless locked.
///
/// The camera is an argument, as with the other ports: `&camera.node`.
pub struct PointerLockControls {
    /// `controls.enabled`. When `false`, mouse motion,
    /// [`move_forward`](Self::move_forward) and
    /// [`move_right`](Self::move_right) do nothing.
    pub enabled: bool,
    /// The highest the camera looks, as an angle from straight up. Default 0.
    pub min_polar_angle: f64,
    /// The lowest the camera looks, as an angle from straight up. Default π.
    pub max_polar_angle: f64,
    /// Multiplies the mouse's motion. Default 1.
    pub pointer_speed: f64,

    is_locked: bool,
    connected: bool,
}

impl Default for PointerLockControls {
    fn default() -> Self {
        Self::new()
    }
}

impl PointerLockControls {
    /// `new PointerLockControls( camera, domElement )`. The JS constructor
    /// does not read the camera, so this does not take it.
    pub fn new() -> Self {
        Self {
            enabled: true,
            min_polar_angle: 0.0,
            max_polar_angle: PI,
            pointer_speed: 1.0,
            is_locked: false,
            connected: true,
        }
    }

    /// `controls.isLocked`: whether the pointer is captured.
    ///
    /// It has the new value by the time the host sees
    /// [`Lock`](PointerLockControlsEvent::Lock) or
    /// [`Unlock`](PointerLockControlsEvent::Unlock). The JS dispatches those
    /// first and assigns after, so a listener there reads the old one.
    pub fn is_locked(&self) -> bool {
        self.is_locked
    }

    /// `lock( unadjustedMovement )`; three's default is `false`.
    pub fn lock(&self, unadjusted_movement: bool) -> PointerLockRequest {
        PointerLockRequest::Lock {
            unadjusted_movement,
        }
    }

    /// `unlock()`.
    pub fn unlock(&self) -> PointerLockRequest {
        PointerLockRequest::Unlock
    }

    /// `onPointerlockChange`: the pointer is (`true`) or is no longer
    /// (`false`) captured by the controls' element.
    pub fn pointer_lock_change(&mut self, locked: bool) -> Option<PointerLockControlsEvent> {
        if !self.connected {
            return None;
        }

        self.is_locked = locked;
        Some(if locked {
            PointerLockControlsEvent::Lock
        } else {
            PointerLockControlsEvent::Unlock
        })
    }

    /// `onPointerlockError`: report that the capture was refused.
    pub fn pointer_lock_error(&self) {
        if self.connected {
            eprintln!("THREE.PointerLockControls: Unable to use Pointer Lock API");
        }
    }

    /// `onMouseMove`, with the event's `movementX` and `movementY`: yaw and
    /// pitch the camera, the pitch kept between
    /// [`min_polar_angle`](Self::min_polar_angle) and
    /// [`max_polar_angle`](Self::max_polar_angle).
    pub fn mouse_move(
        &mut self,
        camera: &ObjectRef,
        movement_x: f64,
        movement_y: f64,
    ) -> Option<PointerLockControlsEvent> {
        if !self.connected || !self.enabled || !self.is_locked {
            return None;
        }

        let mut camera = camera.borrow_mut();

        let mut euler = Euler::default();
        euler.set_from_quaternion(&camera.quaternion, EulerOrder::YXZ);

        euler.y -= movement_x * MOUSE_SENSITIVITY * self.pointer_speed;
        euler.x -= movement_y * MOUSE_SENSITIVITY * self.pointer_speed;
        euler.x = js_max(
            FRAC_PI_2 - self.max_polar_angle,
            js_min(FRAC_PI_2 - self.min_polar_angle, euler.x),
        );

        camera.quaternion.set_from_euler(&euler);
        camera.sync_rotation_from_quaternion();

        Some(PointerLockControlsEvent::Change)
    }

    /// `getDirection( v )`: the way the camera looks, in its parent's frame.
    pub fn get_direction(&self, camera: &ObjectRef) -> Vector3 {
        let mut direction = Vector3::new(0.0, 0.0, -1.0);
        direction.apply_quaternion(&camera.borrow().quaternion);
        direction
    }

    /// `moveForward( distance )`: move parallel to the ground, whatever the
    /// pitch. Assumes the camera's up is +Y, and reads its `matrix` as last
    /// updated.
    pub fn move_forward(&self, camera: &ObjectRef, distance: f64) {
        if !self.enabled {
            return;
        }

        let mut camera = camera.borrow_mut();
        let mut right = Vector3::ZERO;
        right.set_from_matrix_column(&camera.matrix, 0);
        let mut forward = camera.up;
        forward.cross(&right);
        camera.position.add_scaled_vector(&forward, distance);
    }

    /// `moveRight( distance )`: sidestep parallel to the ground. Reads the
    /// camera's `matrix` as last updated.
    pub fn move_right(&self, camera: &ObjectRef, distance: f64) {
        if !self.enabled {
            return;
        }

        let mut camera = camera.borrow_mut();
        let mut right = Vector3::ZERO;
        right.set_from_matrix_column(&camera.matrix, 0);
        camera.position.add_scaled_vector(&right, distance);
    }
}

impl Controls for PointerLockControls {
    fn enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    /// The size is not read: the controls only see relative motion.
    fn connect(&mut self, _width: f64, _height: f64) {
        self.connected = true;
    }

    /// Leaves [`is_locked`](PointerLockControls::is_locked) as it is, and a
    /// captured pointer captured, as the JS does.
    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn dispose(&mut self) {
        self.disconnect();
    }
}
