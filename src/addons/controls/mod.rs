//! Ports of `three.js/examples/jsm/controls/`, and of the
//! `three.js/src/extras/Controls.js` they extend.
//!
//! - Orbit a target: [`OrbitControls`], [`MapControls`],
//!   [`TrackballControls`], [`ArcballControls`].
//! - Move through a scene: [`FirstPersonControls`], [`FlyControls`],
//!   [`PointerLockControls`].
//! - Move objects: [`DragControls`], [`TransformControls`].
//!
//! All implement [`Controls`]. See `docs/controls.md`.

mod arcball_controls;
mod base;
mod camera;
mod drag_controls;
mod first_person_controls;
mod fly_controls;
mod key_code;
mod map_controls;
mod orbit_controls;
mod pointer_lock_controls;
mod trackball_controls;
mod transform_controls;

pub use arcball_controls::{
    ArcballControls, ArcballInput, ArcballKey, ArcballMouseAction, ArcballOperation,
    ArcballStateError,
};
pub use base::{Controls, ControlsEvent, CursorIcon};
pub use camera::{OrbitCamera, OrbitCameraRef};
pub use drag_controls::{DragControls, DragControlsEvent};
pub use first_person_controls::FirstPersonControls;
pub use fly_controls::{FlyControls, MoveState};
pub use key_code::KeyCode;
pub use map_controls::MapControls;
pub use pointer_lock_controls::{
    PointerLockControls, PointerLockControlsEvent, PointerLockRequest,
};
pub use trackball_controls::TrackballControls;

pub use orbit_controls::{
    CursorStyle, Key, KeyEvent, MouseAction, MouseButton, MouseButtons, OrbitControls,
    OrbitControlsEvent, PointerEvent, TouchAction, Touches, WheelDelta, WheelEvent,
};
pub use transform_controls::{
    Axis, Mode, Pointer, PointerType, Space, TransformCamera, TransformControls,
    TransformControlsEvent, TransformPointerEvent,
};
