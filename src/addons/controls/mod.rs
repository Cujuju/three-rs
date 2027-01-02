//! Ports of `three.js/examples/jsm/controls/`.
//!
//! All of them: [`OrbitControls`], which 159 of Three's 230 WebGPU example
//! pages create and 25 of the 39 graded ones do, [`MapControls`],
//! [`TrackballControls`], [`ArcballControls`], [`FirstPersonControls`],
//! [`FlyControls`], [`PointerLockControls`], [`DragControls`] and
//! [`TransformControls`]. See `docs/controls.md`.

mod arcball_controls;
mod drag_controls;
mod events;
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
pub use drag_controls::{DragControls, DragControlsEvent};
pub use events::{ControlsEvent, CursorIcon};
pub use first_person_controls::FirstPersonControls;
pub use fly_controls::{FlyControls, MoveState};
pub use key_code::KeyCode;

pub use map_controls::MapControls;
pub use orbit_controls::{
    CursorStyle, Key, KeyEvent, MouseAction, MouseButton, MouseButtons, OrbitCamera, OrbitControls,
    PointerEvent, TouchAction, Touches, WheelDelta, WheelEvent,
};
pub use pointer_lock_controls::{
    PointerLockControls, PointerLockControlsEvent, PointerLockRequest,
};
pub use trackball_controls::TrackballControls;
pub use transform_controls::{
    Axis, Mode, Pointer, PointerType, Space, TransformCamera, TransformControls,
    TransformControlsEvent, TransformPointerEvent,
};
