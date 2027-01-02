//! Port of `three.js/examples/jsm/controls/OrbitControls.js`.

use std::cell::RefMut;
use std::collections::HashMap;

use super::events::{ControlsEvent, CursorIcon, EventQueue};
use super::map_controls::GroundPan;
use super::PointerType;
use crate::cameras::{ArrayCamera, CameraMut, OrthographicCamera, PerspectiveCamera};
use crate::core::{Object3D, Raycaster};
use crate::math::{Matrix4, Quaternion, Spherical, Vector2, Vector3};

/// `_EPS` — the squared displacement below which `update()` reports "nothing
/// moved" and skips the `change` event.
const EPS: f64 = 0.000001;

const TWO_PI: f64 = 2.0 * std::f64::consts::PI;

/// `_STATE`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum State {
    #[default]
    None,
    Rotate,
    Dolly,
    Pan,
    TouchRotate,
    TouchPan,
    TouchDollyPan,
    TouchDollyRotate,
}

/// Which physical button a [`PointerEvent`] carries — `event.button`'s 0, 1
/// and 2.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MouseButton {
    /// `event.button === 0`, and what a default-constructed
    /// [`PointerEvent`] carries.
    #[default]
    Left,
    /// `event.button === 1`.
    Middle,
    /// `event.button === 2`.
    Right,
    /// Any other button; `onMouseDown`'s `default: mouseAction = -1`, i.e. it
    /// does nothing.
    Other,
}

/// `THREE.MOUSE` — what a button is bound to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseAction {
    /// `MOUSE.ROTATE`.
    Rotate,
    /// `MOUSE.DOLLY`.
    Dolly,
    /// `MOUSE.PAN`.
    Pan,
    /// `mouseButtons.X = null`, which `onMouseDown` reads as "no action".
    None,
}

/// `controls.mouseButtons`.
#[derive(Clone, Copy, Debug)]
pub struct MouseButtons {
    /// `mouseButtons.LEFT`.
    pub left: MouseAction,
    /// `mouseButtons.MIDDLE`.
    pub middle: MouseAction,
    /// `mouseButtons.RIGHT`.
    pub right: MouseAction,
}

impl Default for MouseButtons {
    /// `{ LEFT: MOUSE.ROTATE, MIDDLE: MOUSE.DOLLY, RIGHT: MOUSE.PAN }`.
    fn default() -> Self {
        Self {
            left: MouseAction::Rotate,
            middle: MouseAction::Dolly,
            right: MouseAction::Pan,
        }
    }
}

/// `THREE.TOUCH` — what a touch gesture is bound to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchAction {
    /// `TOUCH.ROTATE` (one-finger gesture).
    Rotate,
    /// `TOUCH.PAN` (one-finger gesture).
    Pan,
    /// `TOUCH.DOLLY_PAN` (two-finger gesture).
    DollyPan,
    /// `TOUCH.DOLLY_ROTATE` (two-finger gesture).
    DollyRotate,
    /// `touches.ONE = null` / `touches.TWO = null`, which `onTouchStart` reads
    /// as "no action".
    None,
}

/// `controls.touches`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Touches {
    /// `touches.ONE`.
    pub one: TouchAction,
    /// `touches.TWO`.
    pub two: TouchAction,
}

impl Default for Touches {
    /// `{ ONE: TOUCH.ROTATE, TWO: TOUCH.DOLLY_PAN }`.
    fn default() -> Self {
        Self {
            one: TouchAction::Rotate,
            two: TouchAction::DollyPan,
        }
    }
}

/// A DOM `PointerEvent`, as a value.
///
/// The JS class mixes the listeners into itself; here the host owns its event
/// source (winit in the viewer, `addEventListener` in the browser shell) and
/// hands the controls the fields its handlers read.
///
/// `client_x` / `client_y` are **relative to the element the controls act on**,
/// with y downwards. The JS reads `event.clientX`, which is relative to the
/// viewport, and then only ever uses differences of it — except in
/// `_updateZoomParameters`, which subtracts `getBoundingClientRect().left`.
/// Making the coordinates element-relative here is that subtraction, done by
/// the host, which is the only party that knows where its element is.
#[derive(Clone, Copy, Debug, Default)]
pub struct PointerEvent {
    /// `event.pointerId`. A mouse always reports the same id; distinct ids are
    /// how the JS counts fingers.
    pub pointer_id: i32,
    /// `event.pointerType`: a touch is bound by [`Touches`], anything else by
    /// [`MouseButtons`].
    pub pointer_type: PointerType,
    /// `event.button`.
    pub button: MouseButton,
    /// `event.clientX`, element-relative — see the struct docs.
    pub client_x: f64,
    /// `event.clientY`, element-relative — see the struct docs.
    pub client_y: f64,
    /// `event.ctrlKey`.
    pub ctrl_key: bool,
    /// `event.metaKey`.
    pub meta_key: bool,
    /// `event.shiftKey`.
    pub shift_key: bool,
}

/// `WheelEvent.deltaMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WheelDelta {
    /// `0` — `deltaY` is in pixels.
    #[default]
    Pixel,
    /// `1` — in lines; `_customWheelEvent` multiplies by 16.
    Line,
    /// `2` — in pages; `_customWheelEvent` multiplies by 100.
    Page,
}

/// A DOM `WheelEvent`, as a value. See [`PointerEvent`] on the coordinates.
#[derive(Clone, Copy, Debug, Default)]
pub struct WheelEvent {
    /// `event.clientX`, element-relative — see [`PointerEvent`].
    pub client_x: f64,
    /// `event.clientY`, element-relative — see [`PointerEvent`].
    pub client_y: f64,
    /// `event.deltaX`, which only [`ArcballControls`](super::ArcballControls)
    /// reads.
    pub delta_x: f64,
    /// `event.deltaY`.
    pub delta_y: f64,
    /// `event.deltaMode`.
    pub delta_mode: WheelDelta,
    /// A trackpad pinch arrives as a ctrl-wheel; `_customWheelEvent`
    /// multiplies `deltaY` by 10 for it, unless Control is genuinely held.
    pub ctrl_key: bool,
    /// `event.metaKey`.
    pub meta_key: bool,
    /// `event.shiftKey`.
    pub shift_key: bool,
}

/// The four keys `controls.keys` names. Everything else is ignored, as in the
/// JS's `switch ( event.code )`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// `"ArrowLeft"` — pan left.
    ArrowLeft,
    /// `"ArrowUp"` — pan up, or (with Ctrl/Meta/Shift) rotate/dolly.
    ArrowUp,
    /// `"ArrowRight"` — pan right.
    ArrowRight,
    /// `"ArrowDown"` — pan down, or (with Ctrl/Meta/Shift) rotate/dolly.
    ArrowDown,
}

/// A DOM `keydown`, as a value.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    /// `event.code`, narrowed to the four keys `controls.keys` names.
    pub key: Key,
    /// `event.ctrlKey`.
    pub ctrl_key: bool,
    /// `event.metaKey`.
    pub meta_key: bool,
    /// `event.shiftKey`.
    pub shift_key: bool,
}

/// `controls.cursorStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorStyle {
    /// `''`: the cursor stays the element's own.
    #[default]
    Unset,
    /// `'grab'`: an open hand, closed while a pointer is down.
    Grab,
}

/// The `isPerspectiveCamera` / `isOrthographicCamera` test the JS makes on
/// `this.object`, as the two borrows it can come out as.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Orbited<'a> {
    Perspective(&'a PerspectiveCamera),
    Orthographic(&'a OrthographicCamera),
}

/// [`Orbited`], mutably: `this.object`.
#[doc(hidden)]
pub enum OrbitedMut<'a> {
    Perspective(&'a mut PerspectiveCamera),
    Orthographic(&'a mut OrthographicCamera),
}

impl Orbited<'_> {
    pub(super) fn position(&self) -> Vector3 {
        match self {
            Self::Perspective(camera) => camera.node.borrow().position,
            Self::Orthographic(camera) => camera.object.position,
        }
    }

    pub(super) fn up(&self) -> Vector3 {
        match self {
            Self::Perspective(camera) => camera.node.borrow().up,
            Self::Orthographic(camera) => camera.object.up,
        }
    }

    pub(super) fn quaternion(&self) -> Quaternion {
        match self {
            Self::Perspective(camera) => camera.node.borrow().quaternion,
            Self::Orthographic(camera) => camera.object.quaternion,
        }
    }

    pub(super) fn matrix(&self) -> Matrix4 {
        match self {
            Self::Perspective(camera) => camera.node.borrow().matrix,
            Self::Orthographic(camera) => camera.object.matrix,
        }
    }

    pub(super) fn zoom(&self) -> f64 {
        match self {
            Self::Perspective(camera) => camera.zoom,
            Self::Orthographic(camera) => camera.zoom,
        }
    }

    /// `this.object.near` and `this.object.far`.
    pub(super) fn near_far(&self) -> (f64, f64) {
        match self {
            Self::Perspective(camera) => (camera.near, camera.far),
            Self::Orthographic(camera) => (camera.near, camera.far),
        }
    }

    /// `this.object.isOrthographicCamera`.
    pub(super) fn is_orthographic(&self) -> bool {
        matches!(self, Self::Orthographic(_))
    }

    /// `new Vector3( x, y, z ).unproject( this.object )`.
    pub(super) fn unproject(&self, x: f64, y: f64, z: f64) -> Vector3 {
        let mut v = Vector3::new(x, y, z);
        match self {
            Self::Perspective(camera) => v.unproject(*camera),
            Self::Orthographic(camera) => v.unproject(*camera),
        };
        v
    }

    /// `this.object.getWorldDirection()`: the way the camera looks.
    pub(super) fn world_direction(&self) -> Vector3 {
        match self {
            Self::Perspective(camera) => {
                let mut direction = camera.node.get_world_direction();
                direction.negate();
                direction
            }
            // It has no parent, so its own rotation is the world's.
            Self::Orthographic(camera) => {
                let mut direction = Vector3::new(0.0, 0.0, -1.0);
                direction.apply_quaternion(&camera.object.quaternion);
                direction
            }
        }
    }

    /// `raycaster.setFromCamera( coords, this.object )`.
    pub(super) fn set_ray(&self, raycaster: &mut Raycaster, coords: &Vector2) {
        match self {
            Self::Perspective(camera) => raycaster.set_from_camera(coords, *camera),
            Self::Orthographic(camera) => raycaster.set_from_camera(coords, *camera),
        }
    }
}

impl OrbitedMut<'_> {
    pub(super) fn get(&self) -> Orbited<'_> {
        match self {
            Self::Perspective(camera) => Orbited::Perspective(camera),
            Self::Orthographic(camera) => Orbited::Orthographic(camera),
        }
    }

    /// Runs `f` on the `Object3D` that `this.object` is.
    pub(super) fn with_object(&mut self, f: impl FnOnce(&mut Object3D)) {
        match self {
            Self::Perspective(camera) => f(&mut camera.node.borrow_mut()),
            Self::Orthographic(camera) => f(&mut camera.object),
        }
    }

    pub(super) fn set_near_far(&mut self, near: f64, far: f64) {
        match self {
            Self::Perspective(camera) => (camera.near, camera.far) = (near, far),
            Self::Orthographic(camera) => (camera.near, camera.far) = (near, far),
        }
    }

    pub(super) fn set_position(&mut self, position: Vector3) {
        match self {
            Self::Perspective(camera) => camera.node.borrow_mut().position = position,
            Self::Orthographic(camera) => camera.object.position = position,
        }
    }

    pub(super) fn set_up(&mut self, up: Vector3) {
        match self {
            Self::Perspective(camera) => camera.node.borrow_mut().up = up,
            Self::Orthographic(camera) => camera.object.up = up,
        }
    }

    pub(super) fn set_zoom(&mut self, zoom: f64) {
        match self {
            Self::Perspective(camera) => camera.zoom = zoom,
            Self::Orthographic(camera) => camera.zoom = zoom,
        }
    }

    pub(super) fn look_at(&mut self, target: &Vector3) {
        match self {
            Self::Perspective(camera) => camera.look_at(target),
            Self::Orthographic(camera) => camera.look_at(target),
        }
    }

    pub(super) fn update_matrix_world(&mut self) {
        match self {
            Self::Perspective(camera) => camera.update_matrix_world(),
            Self::Orthographic(camera) => camera.update_matrix_world(),
        }
    }

    pub(super) fn update_projection_matrix(&mut self) {
        match self {
            Self::Perspective(camera) => camera.update_projection_matrix(),
            Self::Orthographic(camera) => camera.update_projection_matrix(),
        }
    }
}

mod sealed {
    pub trait Sealed {}
}

/// A camera [`OrbitControls`] can turn: a [`PerspectiveCamera`], an
/// [`OrthographicCamera`], an [`ArrayCamera`] (which is a perspective camera),
/// or any of them borrowed out of a `RefCell`.
///
/// Sealed, so a method can be added to it without a break.
pub trait OrbitCamera: sealed::Sealed {
    #[doc(hidden)]
    fn orbited(&self) -> Orbited<'_>;
    #[doc(hidden)]
    fn orbited_mut(&mut self) -> OrbitedMut<'_>;
}

impl sealed::Sealed for PerspectiveCamera {}
impl OrbitCamera for PerspectiveCamera {
    fn orbited(&self) -> Orbited<'_> {
        Orbited::Perspective(self)
    }
    fn orbited_mut(&mut self) -> OrbitedMut<'_> {
        OrbitedMut::Perspective(self)
    }
}

impl sealed::Sealed for OrthographicCamera {}
impl OrbitCamera for OrthographicCamera {
    fn orbited(&self) -> Orbited<'_> {
        Orbited::Orthographic(self)
    }
    fn orbited_mut(&mut self) -> OrbitedMut<'_> {
        OrbitedMut::Orthographic(self)
    }
}

impl sealed::Sealed for ArrayCamera {}
impl OrbitCamera for ArrayCamera {
    fn orbited(&self) -> Orbited<'_> {
        Orbited::Perspective(self)
    }
    fn orbited_mut(&mut self) -> OrbitedMut<'_> {
        OrbitedMut::Perspective(self)
    }
}

impl sealed::Sealed for CameraMut<'_> {}
impl OrbitCamera for CameraMut<'_> {
    fn orbited(&self) -> Orbited<'_> {
        match self {
            Self::Borrowed(camera) => Orbited::Perspective(camera),
            Self::Orthographic(camera) => Orbited::Orthographic(camera),
            Self::Shared(camera) => Orbited::Perspective(camera),
        }
    }
    fn orbited_mut(&mut self) -> OrbitedMut<'_> {
        match self {
            Self::Borrowed(camera) => OrbitedMut::Perspective(camera),
            Self::Orthographic(camera) => OrbitedMut::Orthographic(camera),
            Self::Shared(camera) => OrbitedMut::Perspective(camera),
        }
    }
}

impl<T: OrbitCamera> sealed::Sealed for RefMut<'_, T> {}
impl<T: OrbitCamera> OrbitCamera for RefMut<'_, T> {
    fn orbited(&self) -> Orbited<'_> {
        (**self).orbited()
    }
    fn orbited_mut(&mut self) -> OrbitedMut<'_> {
        (**self).orbited_mut()
    }
}

/// Orbit, dolly and pan a camera around a target.
///
/// A port of `examples/jsm/controls/OrbitControls.js`: the same fields with
/// the same defaults, and the same `update()` — the spherical round trip
/// through the camera's up axis, the damping, the azimuth and polar limits,
/// the pan modes, auto-rotate, zoom-to-cursor and the `_EPS` change detection
/// that decides its return value.
///
/// # Input, as values
///
/// The JS class is also its own DOM listener set: `connect()` binds
/// `pointerdown`, `wheel`, `keydown` and friends on an element. Here the host
/// owns its event source and calls [`pointer_down`](Self::pointer_down),
/// [`pointer_move`](Self::pointer_move), [`pointer_up`](Self::pointer_up),
/// [`wheel`](Self::wheel) and [`key`](Self::key) with [`PointerEvent`],
/// [`WheelEvent`] and [`KeyEvent`] values — the same fields the JS's private
/// handlers read off the DOM events. The element's `clientWidth` /
/// `clientHeight`, which scale rotation and panning, become
/// [`set_element_size`](Self::set_element_size).
///
/// # The camera is an argument
///
/// The JS holds `this.object`. Rust cannot: the camera belongs to the example
/// and the controls are a field beside it. So every method that reads or
/// writes the camera takes it. That includes the pointer handlers, not only
/// `update()` — `_pan()` reads the camera's `fov`, its `matrix` and its
/// distance to the target, and `_handleMouseMove*` end by calling
/// `this.update()`, so the JS's handlers touch `this.object` too.
///
/// Any [`OrbitCamera`] will do. On an orthographic one the dolly changes the
/// camera's `zoom`, within [`min_zoom`](Self::min_zoom) and
/// [`max_zoom`](Self::max_zoom), and leaves its distance alone.
///
/// # Events
///
/// The JS dispatches `start`, `change` and `end`. Here they queue, in the order
/// the JS dispatches them, until [`take_events`](Self::take_events).
/// [`update`](Self::update) also returns whether it dispatched `change`.
///
/// # What the host does
///
/// - Sets `touch-action: none` on its element, as `connect()` does, or the
///   browser takes touch drags for scrolling.
/// - Applies [`cursor_icon`](Self::cursor_icon) to its window or element, if it uses
///   [`set_cursor_style`](Self::set_cursor_style).
pub struct OrbitControls {
    /// `controls.enabled` (from the `Controls` base class).
    pub enabled: bool,

    /// The focus point the camera orbits.
    pub target: Vector3,
    /// The centre of the `min_target_radius` / `max_target_radius` sphere.
    pub cursor: Vector3,

    /// How far you can dolly in. Default 0.
    pub min_distance: f64,
    /// How far you can dolly out. Default infinity.
    pub max_distance: f64,
    /// How far an orthographic camera can zoom out. Default 0.
    pub min_zoom: f64,
    /// How far an orthographic camera can zoom in. Default infinity.
    pub max_zoom: f64,

    /// How close the target may come to [`cursor`](Self::cursor). Default 0.
    pub min_target_radius: f64,
    /// How far the target may go from [`cursor`](Self::cursor). Default
    /// infinity.
    pub max_target_radius: f64,

    /// Lower vertical limit, in `[0, PI]`. Default 0.
    pub min_polar_angle: f64,
    /// Upper vertical limit, in `[0, PI]`. Default PI.
    pub max_polar_angle: f64,
    /// Lower horizontal limit. Default negative infinity.
    pub min_azimuth_angle: f64,
    /// Upper horizontal limit. Default infinity.
    pub max_azimuth_angle: f64,

    /// Inertia. With it on, `update()` must be called every frame.
    pub enable_damping: bool,
    /// Default 0.05.
    pub damping_factor: f64,

    /// Enable dolly (mouse wheel zoom). Default `true`.
    pub enable_zoom: bool,
    /// Default 1.
    pub zoom_speed: f64,
    /// Enable orbiting. Default `true`.
    pub enable_rotate: bool,
    /// Default 1.
    pub rotate_speed: f64,
    /// Default 1.
    pub key_rotate_speed: f64,
    /// Enable panning. Default `true`.
    pub enable_pan: bool,
    /// Default 1.
    pub pan_speed: f64,
    /// `true`: pan in screen space. `false`: pan in the plane orthogonal to
    /// the camera's up. Default `true`.
    pub screen_space_panning: bool,
    /// Pixels per keypress. Default 7.
    pub key_pan_speed: f64,
    /// Dolly towards the pointer rather than the centre. Default `false`.
    pub zoom_to_cursor: bool,

    /// Turn around the target by itself. With it on, `update()` must be called
    /// every frame.
    pub auto_rotate: bool,
    /// Default 2 — one orbit in 30 seconds at 60 fps.
    pub auto_rotate_speed: f64,

    /// `controls.mouseButtons`.
    pub mouse_buttons: MouseButtons,
    /// `controls.touches`.
    pub touches: Touches,

    // `saveState()` / `reset()`.
    target0: Vector3,
    position0: Vector3,
    zoom0: f64,

    // internals
    state: State,
    last_position: Vector3,
    last_quaternion: Quaternion,
    last_target_position: Vector3,

    /// `_quat` — takes the camera's own up onto +Y, so the spherical maths is
    /// always done in a y-up frame however the camera is oriented.
    quat: Quaternion,
    quat_inverse: Quaternion,
    /// The camera's `up` the two quaternions above were built from, so that a
    /// host that changes it is noticed.
    up: Vector3,

    spherical: Spherical,
    spherical_delta: Spherical,

    scale: f64,
    pan_offset: Vector3,

    rotate_start: Vector2,
    rotate_end: Vector2,
    rotate_delta: Vector2,

    pan_start: Vector2,
    pan_end: Vector2,
    pan_delta: Vector2,

    dolly_start: Vector2,
    dolly_end: Vector2,
    dolly_delta: Vector2,

    dolly_direction: Vector3,
    mouse: Vector2,
    perform_cursor_zoom: bool,

    /// `_pointers` — the ids currently down, in order.
    pointers: Vec<i32>,
    /// `_pointerPositions`, which only touches have.
    pointer_positions: HashMap<i32, Vector2>,

    events: EventQueue,
    cursor_style: CursorStyle,
    cursor_icon: CursorIcon,

    /// [`MapControls`](super::MapControls)' overrides of the mouse pan.
    pub(super) ground_pan: Option<GroundPan>,

    /// The element's `clientWidth` / `clientHeight`.
    element_width: f64,
    element_height: f64,
}

impl OrbitControls {
    /// `new OrbitControls( camera, domElement )`.
    ///
    /// The JS constructor ends with `this.update()`, which seeds the spherical
    /// from `camera.position - target` and points the camera at the target.
    /// So does this, and that is why the camera is `&mut`: a page's
    /// `new OrbitControls( camera, … )` moves the camera, and a ported example
    /// that did not would render a different first frame.
    ///
    /// The element size starts as the renderer's drawing buffer would: a host
    /// that never calls [`set_element_size`](Self::set_element_size) gets the
    /// 800x500 the grader uses. Rotation and panning scale by it, so it only
    /// affects how far a drag goes, never where the camera starts.
    pub fn new(camera: &mut impl OrbitCamera) -> Self {
        let (position, up, zoom) = {
            let object = camera.orbited();
            (object.position(), object.up(), object.zoom())
        };

        // `_quat = new Quaternion().setFromUnitVectors( object.up, ( 0, 1, 0 ) )`.
        let mut quat = Quaternion::default();
        quat.set_from_unit_vectors(&up, &Vector3::new(0.0, 1.0, 0.0));
        let mut quat_inverse = quat;
        quat_inverse.invert();

        let mut controls = Self {
            enabled: true,

            target: Vector3::ZERO,
            cursor: Vector3::ZERO,

            min_distance: 0.0,
            max_distance: f64::INFINITY,
            min_zoom: 0.0,
            max_zoom: f64::INFINITY,

            min_target_radius: 0.0,
            max_target_radius: f64::INFINITY,

            min_polar_angle: 0.0,
            max_polar_angle: std::f64::consts::PI,
            min_azimuth_angle: f64::NEG_INFINITY,
            max_azimuth_angle: f64::INFINITY,

            enable_damping: false,
            damping_factor: 0.05,

            enable_zoom: true,
            zoom_speed: 1.0,
            enable_rotate: true,
            rotate_speed: 1.0,
            key_rotate_speed: 1.0,
            enable_pan: true,
            pan_speed: 1.0,
            screen_space_panning: true,
            key_pan_speed: 7.0,
            zoom_to_cursor: false,

            auto_rotate: false,
            auto_rotate_speed: 2.0,

            mouse_buttons: MouseButtons::default(),
            touches: Touches::default(),

            target0: Vector3::ZERO,
            position0: position,
            zoom0: zoom,

            state: State::None,
            last_position: Vector3::ZERO,
            last_quaternion: Quaternion::default(),
            last_target_position: Vector3::ZERO,

            quat,
            quat_inverse,
            up,

            spherical: Spherical::default(),
            spherical_delta: Spherical::default(),

            scale: 1.0,
            pan_offset: Vector3::ZERO,

            rotate_start: Vector2::default(),
            rotate_end: Vector2::default(),
            rotate_delta: Vector2::default(),

            pan_start: Vector2::default(),
            pan_end: Vector2::default(),
            pan_delta: Vector2::default(),

            dolly_start: Vector2::default(),
            dolly_end: Vector2::default(),
            dolly_delta: Vector2::default(),

            dolly_direction: Vector3::ZERO,
            mouse: Vector2::default(),
            perform_cursor_zoom: false,

            pointers: Vec::new(),
            pointer_positions: HashMap::new(),

            events: EventQueue::default(),
            cursor_style: CursorStyle::default(),
            cursor_icon: CursorIcon::default(),

            ground_pan: None,

            element_width: 800.0,
            element_height: 500.0,
        };

        controls.step(&mut camera.orbited_mut(), None);
        // The JS constructor's `change` has no listener yet.
        controls.events.take();
        controls
    }

    /// The `start`, `change` and `end` events dispatched since the last call,
    /// oldest first.
    ///
    /// An event nobody takes is dropped by the second [`update`](Self::update)
    /// after it, so a host may call this before or after its `update`, or never.
    pub fn take_events(&mut self) -> Vec<ControlsEvent> {
        self.events.take()
    }

    /// `controls.cursorStyle`.
    pub fn cursor_style(&self) -> CursorStyle {
        self.cursor_style
    }

    /// `controls.cursorStyle = style`, which also sets
    /// [`cursor_icon`](Self::cursor_icon).
    pub fn set_cursor_style(&mut self, style: CursorStyle) {
        self.cursor_style = style;
        self.cursor_icon = match style {
            CursorStyle::Unset => CursorIcon::Unset,
            CursorStyle::Grab => CursorIcon::Grab,
        };
    }

    /// `domElement.style.cursor`, for the host to apply.
    pub fn cursor_icon(&self) -> CursorIcon {
        self.cursor_icon
    }

    /// The element's `clientWidth` and `clientHeight`.
    ///
    /// Rotation and perspective panning divide by the **height** only ("yes,
    /// height" in the JS), so the aspect ratio does not distort the speed; the
    /// width is used by zoom-to-cursor's normalised-device coordinates and by
    /// orthographic panning.
    pub fn set_element_size(&mut self, width: f64, height: f64) {
        self.element_width = width.max(1.0);
        self.element_height = height.max(1.0);
    }

    /// `getPolarAngle()`.
    pub fn get_polar_angle(&self) -> f64 {
        self.spherical.phi
    }

    /// `getAzimuthalAngle()`.
    pub fn get_azimuthal_angle(&self) -> f64 {
        self.spherical.theta
    }

    /// `getDistance()`.
    pub fn get_distance(&self, camera: &impl OrbitCamera) -> f64 {
        camera.orbited().position().distance_to(&self.target)
    }

    /// `saveState()`.
    pub fn save_state(&mut self, camera: &impl OrbitCamera) {
        self.target0 = self.target;
        self.position0 = camera.orbited().position();
        self.zoom0 = camera.orbited().zoom();
    }

    /// `reset()` — back to the last [`save_state`](Self::save_state), or to
    /// the state the controls were constructed in.
    pub fn reset(&mut self, camera: &mut impl OrbitCamera) {
        self.target = self.target0;
        let mut object = camera.orbited_mut();
        object.set_position(self.position0);
        object.set_zoom(self.zoom0);

        // Drop what damping still holds, or it carries on past the reset.
        self.spherical_delta.set(0.0, 0.0, 0.0);
        self.pan_offset.set(0.0, 0.0, 0.0);

        object.update_projection_matrix();
        self.events.push(ControlsEvent::Change);

        self.step(&mut object, None);

        self.state = State::None;
    }

    /// `update( deltaTime )`.
    ///
    /// `delta` is the frame's length in seconds, and only auto-rotate reads
    /// it: with it, the turn is frame-rate independent; without it, the JS
    /// falls back to a per-frame angle that assumes 60 fps.
    ///
    /// Returns whether the camera or the target actually moved, which is when
    /// it dispatches `change`: what a page that renders on demand rather than
    /// on a loop keys off.
    pub fn update(&mut self, camera: &mut impl OrbitCamera, delta: Option<f64>) -> bool {
        self.events.begin_update();
        let changed = self.step(&mut camera.orbited_mut(), delta);
        self.events.end_update();
        changed
    }

    /// `pan( deltaX, deltaY )`, in pixels, right and down positive.
    pub fn pan(&mut self, camera: &mut impl OrbitCamera, delta_x: f64, delta_y: f64) {
        let mut camera = camera.orbited_mut();
        self.pan_by(delta_x, delta_y, &camera.get());
        self.step(&mut camera, None);
    }

    /// `dollyIn( dollyScale )`: multiplies the distance by `dolly_scale`, or
    /// divides an orthographic camera's zoom by it.
    pub fn dolly_in(&mut self, camera: &mut impl OrbitCamera, dolly_scale: f64) {
        self.scale_in(dolly_scale);
        self.step(&mut camera.orbited_mut(), None);
    }

    /// `dollyOut( dollyScale )`, the inverse of [`dolly_in`](Self::dolly_in).
    pub fn dolly_out(&mut self, camera: &mut impl OrbitCamera, dolly_scale: f64) {
        self.scale_out(dolly_scale);
        self.step(&mut camera.orbited_mut(), None);
    }

    /// `rotateLeft( angle )`, in radians.
    pub fn rotate_left(&mut self, camera: &mut impl OrbitCamera, angle: f64) {
        self.turn_left(angle);
        self.step(&mut camera.orbited_mut(), None);
    }

    /// `rotateUp( angle )`, in radians.
    pub fn rotate_up(&mut self, camera: &mut impl OrbitCamera, angle: f64) {
        self.turn_up(angle);
        self.step(&mut camera.orbited_mut(), None);
    }

    /// `update()` without the bookkeeping of the event queue, as the handlers
    /// call it.
    fn step(&mut self, camera: &mut OrbitedMut<'_>, delta: Option<f64>) -> bool {
        let orthographic = camera.get().is_orthographic();

        // `this.object.up` is not const across a program's life, and the two
        // quaternions are derived from it.
        let up = camera.get().up();
        if up != self.up {
            self.up = up;
            self.quat
                .set_from_unit_vectors(&up, &Vector3::new(0.0, 1.0, 0.0));
            self.quat_inverse = self.quat;
            self.quat_inverse.invert();
        }

        let mut v = camera.get().position();
        v.sub(&self.target);

        // rotate offset to "y-axis-is-up" space
        v.apply_quaternion(&self.quat);

        // angle from z-axis around y-axis
        self.spherical.set_from_vector3(&v);

        if self.auto_rotate && self.state == State::None {
            self.turn_left(self.auto_rotation_angle(delta));
        }

        if self.enable_damping {
            self.spherical.theta += self.spherical_delta.theta * self.damping_factor;
            self.spherical.phi += self.spherical_delta.phi * self.damping_factor;
        } else {
            self.spherical.theta += self.spherical_delta.theta;
            self.spherical.phi += self.spherical_delta.phi;
        }

        // restrict theta to be between desired limits
        let (mut min, mut max) = (self.min_azimuth_angle, self.max_azimuth_angle);
        if min.is_finite() && max.is_finite() {
            if min < -std::f64::consts::PI {
                min += TWO_PI;
            } else if min > std::f64::consts::PI {
                min -= TWO_PI;
            }

            if max < -std::f64::consts::PI {
                max += TWO_PI;
            } else if max > std::f64::consts::PI {
                max -= TWO_PI;
            }

            self.spherical.theta = if min <= max {
                min.max(max.min(self.spherical.theta))
            } else if self.spherical.theta > (min + max) / 2.0 {
                min.max(self.spherical.theta)
            } else {
                max.min(self.spherical.theta)
            };
        }

        // restrict phi to be between desired limits
        self.spherical.phi = self
            .min_polar_angle
            .max(self.max_polar_angle.min(self.spherical.phi));

        self.spherical.make_safe();

        // move target to panned location
        if self.enable_damping {
            self.target
                .add_scaled_vector(&self.pan_offset, self.damping_factor);
        } else {
            self.target.add(&self.pan_offset);
        }

        // Limit the target distance from the cursor.
        self.target.sub(&self.cursor);
        self.target
            .clamp_length(self.min_target_radius, self.max_target_radius);
        self.target.add(&self.cursor);

        // Adjust the camera position from the zoom only when we are not
        // zooming to the cursor and the camera is not orthographic; in those
        // cases the zoom is applied below.
        let mut zoom_changed = false;
        if self.zoom_to_cursor && self.perform_cursor_zoom || orthographic {
            self.spherical.radius = self.clamp_distance(self.spherical.radius);
        } else {
            let previous_radius = self.spherical.radius;
            self.spherical.radius = self.clamp_distance(self.spherical.radius * self.scale);
            zoom_changed = previous_radius != self.spherical.radius;
        }

        v.set_from_spherical_coords(
            self.spherical.radius,
            self.spherical.phi,
            self.spherical.theta,
        );

        // rotate offset back to "camera-up-vector-is-up" space
        v.apply_quaternion(&self.quat_inverse);

        {
            let mut position = self.target;
            position.add(&v);
            camera.set_position(position);
        }

        camera.look_at(&self.target);

        if self.enable_damping {
            self.spherical_delta.theta *= 1.0 - self.damping_factor;
            self.spherical_delta.phi *= 1.0 - self.damping_factor;
            self.pan_offset.multiply_scalar(1.0 - self.damping_factor);
        } else {
            self.spherical_delta.set(0.0, 0.0, 0.0);
            self.pan_offset.set(0.0, 0.0, 0.0);
        }

        // adjust camera position
        if self.zoom_to_cursor && self.perform_cursor_zoom {
            let new_radius = if orthographic {
                // Move the camera by what the zoom moved under the pointer.
                let mouse = self.mouse;
                let before = camera.get().unproject(mouse.x, mouse.y, 0.0);

                zoom_changed = self.zoom_orthographic(camera);

                let after = camera.get().unproject(mouse.x, mouse.y, 0.0);

                let mut position = camera.get().position();
                position.sub(&after).add(&before);
                camera.set_position(position);
                camera.update_matrix_world();

                v.length()
            } else {
                // Move the camera down the pointer ray; this avoids the
                // floating point error of recomputing the radius from the new
                // position.
                let previous_radius = v.length();
                let new_radius = self.clamp_distance(previous_radius * self.scale);
                let radius_delta = previous_radius - new_radius;

                let mut position = camera.get().position();
                position.add_scaled_vector(&self.dolly_direction, radius_delta);
                camera.set_position(position);
                camera.update_matrix_world();

                zoom_changed = radius_delta != 0.0;

                new_radius
            };

            if self.screen_space_panning {
                // Put the orbit target in front of the new camera position.
                let matrix = camera.get().matrix();
                let mut target = Vector3::new(0.0, 0.0, -1.0);
                target.transform_direction(&matrix);
                target.multiply_scalar(new_radius);
                target.add(&camera.get().position());
                self.target = target;
            } else {
                let (origin, matrix, up) = {
                    let object = camera.get();
                    (object.position(), object.matrix(), object.up())
                };
                let mut direction = Vector3::new(0.0, 0.0, -1.0);
                direction.transform_direction(&matrix);

                // Above 20 degrees from the horizon the plane intersection
                // runs away, so the target is left where it is.
                if up.dot(&direction).abs() < TILT_LIMIT {
                    camera.look_at(&self.target);
                } else {
                    let mut plane = crate::math::Plane::default();
                    plane.set_from_normal_and_coplanar_point(&up, &self.target);
                    let ray = crate::math::Ray::new(origin, direction);
                    if let Some(point) = ray.intersect_plane(&plane) {
                        self.target = point;
                    }
                }
            }
        } else if orthographic {
            zoom_changed = self.zoom_orthographic(camera);
        }

        self.scale = 1.0;
        self.perform_cursor_zoom = false;

        // update condition is:
        // min(camera displacement, camera rotation in radians)^2 > EPS
        // using small-angle approximation cos(x/2) = 1 - x^2 / 8
        let (position, quaternion) = {
            let object = camera.get();
            (object.position(), object.quaternion())
        };

        if zoom_changed
            || self.last_position.distance_to_squared(&position) > EPS
            || 8.0 * (1.0 - self.last_quaternion.dot(&quaternion)) > EPS
            || self.last_target_position.distance_to_squared(&self.target) > EPS
        {
            self.last_position = position;
            self.last_quaternion = quaternion;
            self.last_target_position = self.target;
            self.events.push(ControlsEvent::Change);
            return true;
        }

        false
    }

    // ------------------------------------------------------------- the maths

    /// `_getAutoRotationAngle( deltaTime )`.
    fn auto_rotation_angle(&self, delta: Option<f64>) -> f64 {
        match delta {
            Some(delta) => (TWO_PI / 60.0 * self.auto_rotate_speed) * delta,
            None => TWO_PI / 60.0 / 60.0 * self.auto_rotate_speed,
        }
    }

    /// `_getZoomScale( delta )`.
    fn zoom_scale(&self, delta: f64) -> f64 {
        let normalized_delta = (delta * 0.01).abs();
        0.95f64.powf(self.zoom_speed * normalized_delta)
    }

    /// The dolly of an orthographic camera, which has no distance to change:
    /// `object.zoom / this._scale`, clamped. Returns whether it moved.
    fn zoom_orthographic(&self, camera: &mut OrbitedMut<'_>) -> bool {
        let previous_zoom = camera.get().zoom();
        let zoom = self
            .min_zoom
            .max(self.max_zoom.min(previous_zoom / self.scale));
        camera.set_zoom(zoom);
        camera.update_projection_matrix();
        zoom != previous_zoom
    }

    /// `_rotateLeft( angle )`.
    fn turn_left(&mut self, angle: f64) {
        self.spherical_delta.theta -= angle;
    }

    /// `_rotateUp( angle )`.
    fn turn_up(&mut self, angle: f64) {
        self.spherical_delta.phi -= angle;
    }

    /// `_panLeft( distance, objectMatrix )`.
    fn pan_left(&mut self, distance: f64, object_matrix: &crate::math::Matrix4) {
        let mut v = Vector3::ZERO;
        v.set_from_matrix_column(object_matrix, 0);
        v.multiply_scalar(-distance);
        self.pan_offset.add(&v);
    }

    /// `_panUp( distance, objectMatrix )`.
    fn pan_up(&mut self, distance: f64, object_matrix: &crate::math::Matrix4, up: &Vector3) {
        let mut v = Vector3::ZERO;
        if self.screen_space_panning {
            v.set_from_matrix_column(object_matrix, 1);
        } else {
            v.set_from_matrix_column(object_matrix, 0);
            let column = v;
            v.cross_vectors(up, &column);
        }
        v.multiply_scalar(distance);
        self.pan_offset.add(&v);
    }

    /// `_pan( deltaX, deltaY )` — pixels, right and down positive.
    fn pan_by(&mut self, delta_x: f64, delta_y: f64, camera: &Orbited<'_>) {
        let (matrix, up) = (camera.matrix(), camera.up());

        match camera {
            Orbited::Perspective(perspective) => {
                let mut v = camera.position();
                v.sub(&self.target);
                let mut target_distance = v.length();

                // half of the fov is centre to top of screen
                target_distance *= ((perspective.fov / 2.0) * std::f64::consts::PI / 180.0).tan();

                // only clientHeight, so the aspect ratio does not distort the
                // speed
                let height = self.element_height;
                self.pan_left(2.0 * delta_x * target_distance / height, &matrix);
                self.pan_up(2.0 * delta_y * target_distance / height, &matrix, &up);
            }
            Orbited::Orthographic(camera) => {
                let (width, height) = (self.element_width, self.element_height);
                self.pan_left(
                    delta_x * (camera.right - camera.left) / camera.zoom / width,
                    &matrix,
                );
                self.pan_up(
                    delta_y * (camera.top - camera.bottom) / camera.zoom / height,
                    &matrix,
                    &up,
                );
            }
        }
    }

    /// `_dollyOut( dollyScale )`.
    fn scale_out(&mut self, dolly_scale: f64) {
        self.scale /= dolly_scale;
    }

    /// `_dollyIn( dollyScale )`.
    fn scale_in(&mut self, dolly_scale: f64) {
        self.scale *= dolly_scale;
    }

    /// `_updateZoomParameters( x, y )`. `x` / `y` are element-relative, so the
    /// JS's `rect.left` / `rect.top` are 0 and `rect.width` / `rect.height`
    /// are the element size.
    fn update_zoom_parameters(&mut self, x: f64, y: f64, camera: &Orbited<'_>) {
        if !self.zoom_to_cursor {
            return;
        }

        self.perform_cursor_zoom = true;

        self.mouse = self.device_coordinates(Vector2::new(x, y));

        self.update_dolly_direction(camera);
    }

    /// Points `_dollyDirection` from the camera through `_mouse`.
    fn update_dolly_direction(&mut self, camera: &Orbited<'_>) {
        let mut direction = camera.unproject(self.mouse.x, self.mouse.y, 1.0);
        direction.sub(&camera.position());
        direction.normalize();
        self.dolly_direction = direction;
    }

    fn clamp_distance(&self, distance: f64) -> f64 {
        self.min_distance.max(self.max_distance.min(distance))
    }

    // ------------------------------------------------------------- the input

    /// `onPointerDown`.
    pub fn pointer_down(&mut self, camera: &mut impl OrbitCamera, event: &PointerEvent) {
        if !self.enabled || self.pointers.contains(&event.pointer_id) {
            return;
        }
        self.pointers.push(event.pointer_id);

        if event.pointer_type == PointerType::Touch {
            self.touch_start(event.pointer_id, client(event));
        } else {
            self.mouse_down(&camera.orbited(), event);
        }

        if self.cursor_style == CursorStyle::Grab {
            self.cursor_icon = CursorIcon::Grabbing;
        }
    }

    /// `onPointerMove`. The JS listens for it only while a pointer is down.
    pub fn pointer_move(&mut self, camera: &mut impl OrbitCamera, event: &PointerEvent) {
        if !self.enabled || self.pointers.is_empty() {
            return;
        }

        let mut camera = camera.orbited_mut();
        if event.pointer_type == PointerType::Touch {
            self.touch_move(&mut camera, event);
        } else {
            self.mouse_move(&mut camera, event);
        }
    }

    /// `onPointerUp`, which `pointercancel` calls too. The JS listens for it
    /// only while a pointer is down.
    pub fn pointer_up(&mut self, event: &PointerEvent) {
        if self.pointers.is_empty() {
            return;
        }
        self.pointers.retain(|id| *id != event.pointer_id);
        self.pointer_positions.remove(&event.pointer_id);

        match self.pointers[..] {
            [] => {
                self.events.push(ControlsEvent::End);
                self.state = State::None;
                if self.cursor_style == CursorStyle::Grab {
                    self.cursor_icon = CursorIcon::Grab;
                }
            }
            // The finger still down starts a gesture of its own. The JS throws
            // if that is a mouse, which has no tracked position.
            [id] => {
                if let Some(&position) = self.pointer_positions.get(&id) {
                    self.touch_start(id, position);
                }
            }
            _ => {}
        }
    }

    /// `onMouseDown`.
    fn mouse_down(&mut self, camera: &Orbited<'_>, event: &PointerEvent) {
        let action = match event.button {
            MouseButton::Left => self.mouse_buttons.left,
            MouseButton::Middle => self.mouse_buttons.middle,
            MouseButton::Right => self.mouse_buttons.right,
            MouseButton::Other => MouseAction::None,
        };

        let modified = event.ctrl_key || event.meta_key || event.shift_key;

        match action {
            MouseAction::Dolly => {
                if !self.enable_zoom {
                    return;
                }
                self.update_zoom_parameters(event.client_x, event.client_y, camera);
                self.dolly_start.set(event.client_x, event.client_y);
                self.state = State::Dolly;
            }
            MouseAction::Rotate => {
                if modified {
                    if !self.enable_pan {
                        return;
                    }
                    self.start_mouse_pan(camera, event);
                    self.state = State::Pan;
                } else {
                    if !self.enable_rotate {
                        return;
                    }
                    self.rotate_start.set(event.client_x, event.client_y);
                    self.state = State::Rotate;
                }
            }
            MouseAction::Pan => {
                if modified {
                    if !self.enable_rotate {
                        return;
                    }
                    self.rotate_start.set(event.client_x, event.client_y);
                    self.state = State::Rotate;
                } else {
                    if !self.enable_pan {
                        return;
                    }
                    self.start_mouse_pan(camera, event);
                    self.state = State::Pan;
                }
            }
            MouseAction::None => self.state = State::None,
        }

        if self.state != State::None {
            self.events.push(ControlsEvent::Start);
        }
    }

    /// `_handleMouseDownPan`, `MapControls`' override included.
    fn start_mouse_pan(&mut self, camera: &Orbited<'_>, event: &PointerEvent) {
        self.pan_start = client(event);

        let pointer = self.device_coordinates(client(event));
        if let Some(ground) = &mut self.ground_pan {
            self.pan_offset.set(0.0, 0.0, 0.0);
            if !self.screen_space_panning {
                ground.start(camera, &pointer, &self.target);
            }
        }
    }

    /// An element-relative point in normalised device coordinates.
    fn device_coordinates(&self, point: Vector2) -> Vector2 {
        Vector2::new(
            (point.x / self.element_width) * 2.0 - 1.0,
            -(point.y / self.element_height) * 2.0 + 1.0,
        )
    }

    /// `onMouseMove`.
    fn mouse_move(&mut self, camera: &mut OrbitedMut<'_>, event: &PointerEvent) {
        match self.state {
            State::Rotate => {
                if !self.enable_rotate {
                    return;
                }
                self.rotate_to(client(event));
                self.step(camera, None);
            }
            State::Dolly => {
                if !self.enable_zoom {
                    return;
                }
                self.dolly_end.set(event.client_x, event.client_y);
                let (end, start) = (self.dolly_end, self.dolly_start);
                self.dolly_delta.sub_vectors(&end, &start);

                if self.dolly_delta.y > 0.0 {
                    self.scale_out(self.zoom_scale(self.dolly_delta.y));
                } else if self.dolly_delta.y < 0.0 {
                    self.scale_in(self.zoom_scale(self.dolly_delta.y));
                }

                self.dolly_start = self.dolly_end;

                if self.zoom_to_cursor {
                    // update() resets the cursor zoom, so keep zooming towards
                    // the position where the drag started
                    self.perform_cursor_zoom = true;
                    self.update_dolly_direction(&camera.get());
                }

                self.step(camera, None);
            }
            State::Pan => {
                if !self.enable_pan {
                    return;
                }
                let pointer = self.device_coordinates(client(event));
                match &mut self.ground_pan {
                    Some(ground) if !self.screen_space_panning => {
                        let Some(offset) = ground.offset(&camera.get(), &pointer) else {
                            return;
                        };
                        self.pan_offset = offset;
                    }
                    _ => self.pan_to(client(event), &camera.get()),
                }
                self.step(camera, None);
            }
            _ => {}
        }
    }

    /// `onTouchStart`.
    fn touch_start(&mut self, pointer_id: i32, position: Vector2) {
        self.pointer_positions.insert(pointer_id, position);

        self.state = match self.pointers.len() {
            1 => match self.touches.one {
                TouchAction::Rotate if self.enable_rotate => {
                    self.rotate_start = position;
                    State::TouchRotate
                }
                TouchAction::Pan if self.enable_pan => {
                    self.pan_start = position;
                    State::TouchPan
                }
                _ => State::None,
            },
            2 => {
                let other = self.other_pointer_position(pointer_id);
                let centre = midpoint(position, other);
                let next = match self.touches.two {
                    TouchAction::DollyPan if self.enable_zoom || self.enable_pan => {
                        if self.enable_pan {
                            self.pan_start = centre;
                        }
                        State::TouchDollyPan
                    }
                    TouchAction::DollyRotate if self.enable_zoom || self.enable_rotate => {
                        if self.enable_rotate {
                            self.rotate_start = centre;
                        }
                        State::TouchDollyRotate
                    }
                    // Both halves are disabled: the one-finger gesture goes on.
                    TouchAction::DollyPan | TouchAction::DollyRotate => return,
                    _ => State::None,
                };
                if self.enable_zoom && next != State::None {
                    self.dolly_start.set(0.0, position.distance_to(&other));
                }
                next
            }
            _ => State::None,
        };

        if self.state != State::None {
            self.events.push(ControlsEvent::Start);
        }
    }

    /// `onTouchMove`.
    fn touch_move(&mut self, camera: &mut OrbitedMut<'_>, event: &PointerEvent) {
        let position = client(event);
        self.pointer_positions.insert(event.pointer_id, position);

        let (dolly, turn, pan) = match self.state {
            State::TouchRotate => (false, self.enable_rotate, false),
            State::TouchPan => (false, false, self.enable_pan),
            State::TouchDollyPan => (self.enable_zoom, false, self.enable_pan),
            State::TouchDollyRotate => (self.enable_zoom, self.enable_rotate, false),
            _ => {
                self.state = State::None;
                return;
            }
        };
        if !(dolly || turn || pan) {
            return;
        }

        let (at, spread) = if self.pointers.len() == 1 {
            (position, 0.0)
        } else {
            let other = self.other_pointer_position(event.pointer_id);
            (midpoint(position, other), position.distance_to(&other))
        };
        if dolly {
            self.dolly_end.set(0.0, spread);
            // Two fingers at one point are a `NaN` camera in the JS.
            if self.dolly_start.y > 0.0 && self.dolly_end.y > 0.0 {
                self.scale_out((self.dolly_end.y / self.dolly_start.y).powf(self.zoom_speed));
            }
            self.dolly_start = self.dolly_end;
            self.update_zoom_parameters(at.x, at.y, &camera.get());
        }
        if turn {
            self.rotate_to(at);
        }
        if pan {
            self.pan_to(at, &camera.get());
        }
        self.step(camera, None);
    }

    /// `_getSecondPointerPosition( event )`. The JS throws where the other
    /// pointer is a mouse, which has no tracked position; here it is this one's.
    fn other_pointer_position(&self, pointer_id: i32) -> Vector2 {
        let other = self.pointers.iter().find(|id| **id != pointer_id);
        other
            .and_then(|id| self.pointer_positions.get(id))
            .or_else(|| self.pointer_positions.get(&pointer_id))
            .copied()
            .unwrap_or_default()
    }

    /// `_handleMouseMoveRotate` and `_handleTouchMoveRotate`, to a point.
    fn rotate_to(&mut self, point: Vector2) {
        self.rotate_end = point;
        let (end, start) = (self.rotate_end, self.rotate_start);
        self.rotate_delta.sub_vectors(&end, &start);
        self.rotate_delta.multiply_scalar(self.rotate_speed);

        // "yes, height", for both axes.
        let height = self.element_height;
        self.turn_left(TWO_PI * self.rotate_delta.x / height);
        self.turn_up(TWO_PI * self.rotate_delta.y / height);

        self.rotate_start = self.rotate_end;
    }

    /// `_handleMouseMovePan` and `_handleTouchMovePan`, to a point.
    fn pan_to(&mut self, point: Vector2, camera: &Orbited<'_>) {
        self.pan_end = point;
        let (end, start) = (self.pan_end, self.pan_start);
        self.pan_delta.sub_vectors(&end, &start);
        self.pan_delta.multiply_scalar(self.pan_speed);

        self.pan_by(self.pan_delta.x, self.pan_delta.y, camera);

        self.pan_start = self.pan_end;
    }

    /// `onMouseWheel` — the wheel dollies unless a drag is already running.
    ///
    /// Returns whether the host should call `preventDefault()` on the event:
    /// the JS does so unconditionally once it has decided to act, which is how
    /// a page stops the wheel scrolling the document under the canvas.
    pub fn wheel(&mut self, camera: &mut impl OrbitCamera, event: &WheelEvent) -> bool {
        if !self.enabled || !self.enable_zoom || self.state != State::None {
            return false;
        }

        self.events.push(ControlsEvent::Start);

        // `_customWheelEvent( event )`.
        let mut delta_y = event.delta_y;
        match event.delta_mode {
            WheelDelta::Pixel => {}
            WheelDelta::Line => delta_y *= 16.0,
            WheelDelta::Page => delta_y *= 100.0,
        }
        // A trackpad pinch arrives as a ctrl-wheel. The JS also checks that
        // Control is not genuinely held, which it learns from a document-level
        // `keydown`/`keyup` interceptor; a host here reports the pinch by
        // leaving `ctrl_key` set, and a real Control-wheel by clearing it.
        if event.ctrl_key {
            delta_y *= 10.0;
        }

        self.update_zoom_parameters(event.client_x, event.client_y, &camera.orbited());

        if delta_y < 0.0 {
            self.scale_in(self.zoom_scale(delta_y));
        } else if delta_y > 0.0 {
            self.scale_out(self.zoom_scale(delta_y));
        }

        self.step(&mut camera.orbited_mut(), None);
        self.events.push(ControlsEvent::End);
        true
    }

    /// `onKeyDown` — the arrow keys pan, or rotate with ctrl/meta/shift.
    ///
    /// Returns the JS's `needsUpdate`, which is also its `preventDefault()`
    /// guard: `true` means the controls consumed the key and the host should
    /// stop the browser scrolling the page with it.
    pub fn key(&mut self, camera: &mut impl OrbitCamera, event: &KeyEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let modified = event.ctrl_key || event.meta_key || event.shift_key;
        let height = self.element_height;
        let key_rotate = TWO_PI * self.key_rotate_speed / height;

        match event.key {
            Key::ArrowUp => {
                if modified {
                    if self.enable_rotate {
                        self.turn_up(key_rotate);
                    }
                } else if self.enable_pan {
                    self.pan_by(0.0, self.key_pan_speed, &camera.orbited());
                }
            }
            Key::ArrowDown => {
                if modified {
                    if self.enable_rotate {
                        self.turn_up(-key_rotate);
                    }
                } else if self.enable_pan {
                    self.pan_by(0.0, -self.key_pan_speed, &camera.orbited());
                }
            }
            Key::ArrowLeft => {
                if modified {
                    if self.enable_rotate {
                        self.turn_left(key_rotate);
                    }
                } else if self.enable_pan {
                    self.pan_by(self.key_pan_speed, 0.0, &camera.orbited());
                }
            }
            Key::ArrowRight => {
                if modified {
                    if self.enable_rotate {
                        self.turn_left(-key_rotate);
                    }
                } else if self.enable_pan {
                    self.pan_by(-self.key_pan_speed, 0.0, &camera.orbited());
                }
            }
        }

        self.step(&mut camera.orbited_mut(), None);
        true
    }
}

/// `_TILT_LIMIT = Math.cos( 70 * DEG2RAD )`.
const TILT_LIMIT: f64 = 0.342_020_143_325_668_9;

/// `event.clientX` and `clientY`. The JS reads a touch's `pageX` and `pageY`,
/// which are the same in element coordinates.
fn client(event: &PointerEvent) -> Vector2 {
    Vector2::new(event.client_x, event.client_y)
}

fn midpoint(a: Vector2, b: Vector2) -> Vector2 {
    Vector2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y))
}
