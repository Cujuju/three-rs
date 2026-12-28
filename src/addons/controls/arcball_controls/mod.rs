//! Port of `three.js/examples/jsm/controls/ArcballControls.js`.

mod actions;
mod animation;
mod gestures;
mod gizmos;
mod input;
mod state;
mod transform;

pub use actions::{ArcballInput, ArcballKey, ArcballMouseAction, ArcballOperation};
pub use state::ArcballStateError;

use super::base::EventQueue;
use super::camera::sealed::ViewMut;
use super::{Controls, ControlsEvent, MouseButton, OrbitCamera, PointerEvent};
use crate::core::{ObjectRef, Raycaster};
use crate::math::math_utils::clamp;
use crate::math::{Matrix4, Vector3};
use crate::objects::Group;

const EPS: f64 = 0.000001;

/// `STATE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    Rotate,
    Pan,
    Scale,
    Fov,
    Focus,
    ZRotate,
    AnimationFocus,
    AnimationRotate,
}

/// `INPUT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    None,
    OneFinger,
    OneFingerSwitched,
    TwoFinger,
    MultFinger,
    Cursor,
}

/// What the JS reads from the pointer events it keeps.
#[derive(Clone, Copy, Debug)]
struct Press {
    pointer_id: i32,
    x: f64,
    y: f64,
    time: f64,
}

impl Press {
    fn new(event: &PointerEvent, time: f64) -> Self {
        Self {
            pointer_id: event.pointer_id,
            x: event.client_x,
            y: event.client_y,
            time,
        }
    }

    /// `calculatePointersDistance( p0, p1 )`.
    fn distance_to(&self, x: f64, y: f64) -> f64 {
        ((x - self.x).powi(2) + (y - self.y).powi(2)).sqrt()
    }

    fn middle(&self, other: &Self) -> (f64, f64) {
        ((self.x + other.x) / 2.0, (self.y + other.y) / 2.0)
    }
}

/// Turn a camera around a target as if rolling a ball, with full touch
/// support, inertia, and circles that show the ball.
///
/// A port of `examples/jsm/controls/ArcballControls.js` as of the pinned
/// 5f610f5 (r187dev), for perspective and orthographic cameras. Left button
/// or one finger rotates; right button, Ctrl-left or two fingers pan; wheel,
/// middle button or a pinch zooms; Shift with the wheel or the middle button,
/// or three fingers, change the field of view; twisting two fingers rolls;
/// a double click focuses the surface under the cursor.
/// [`set_mouse_action`](Self::set_mouse_action) rebinds the mouse.
///
/// As with [`OrbitControls`](super::OrbitControls), the host feeds input to
/// the handler methods with element-relative coordinates, the camera is an
/// argument, and dispatched events queue for
/// [`take_events`](Self::take_events). The handlers move the camera at once.
///
/// # Time
///
/// The JS reads the clock and requests animation frames. Here the pointer
/// handlers take the time, in milliseconds on any clock, and the host calls
/// [`animate`](Self::animate) with the same clock every frame.
///
/// # The scene
///
/// With a scene, the controls add their [`gizmos`](Self::gizmos) to it, draw
/// a grid in it while panning ([`enable_grid`](Self::enable_grid)), and can
/// focus what is in it. [`Controls::dispose`] takes both out again.
///
/// # Differences from the JS
///
/// - [`Controls::disconnect`] forgets the pointers that are down. The JS keeps
///   them, and after a `connect` ignores the mouse.
/// - The clipboard is the host's: [`copy_state`](Self::copy_state) returns the
///   JSON and [`set_state_from_json`](Self::set_state_from_json) reads it.
/// - `enableGizmos`, which nothing in the JS reads, is left out; see
///   [`set_gizmos_visible`](Self::set_gizmos_visible).
pub struct ArcballControls {
    /// `controls.enabled`. When `false`, input is ignored; an animation that
    /// is running still finishes.
    pub enabled: bool,

    /// The point the camera turns around. Call [`update`](Self::update) after
    /// changing it. Default the origin. Panning and focusing move the gizmos
    /// and not this, as in the JS.
    pub target: Vector3,

    /// The scene, if the controls were given one.
    pub scene: Option<ObjectRef>,

    /// The size of the trackball, relative to the view. Default 0.67. Set it
    /// with [`set_tb_radius`](Self::set_tb_radius).
    pub radius_factor: f64,
    /// How long focusing takes, in milliseconds. Default 500.
    pub focus_animation_time: f64,

    /// Whether zooming moves the camera's near and far planes along. Default
    /// `false`.
    pub adjust_near_far: bool,
    /// The zoom of one wheel notch. Default 1.1.
    pub scale_factor: f64,
    /// How fast the rotation slows after a release, in radians per second
    /// squared. Default 25.
    pub damping_factor: f64,
    /// The fastest the rotation goes on after a release, in radians per
    /// second. Default 20.
    pub w_max: f64,
    /// Whether focusing and releasing a rotation animate. Default `true`.
    pub enable_animations: bool,
    /// Whether a pan draws a grid in the scene. Default `false`.
    pub enable_grid: bool,
    /// Whether the wheel zooms at the cursor and not at the center. Default
    /// `false`.
    pub cursor_zoom: bool,
    /// The smallest field of view, in degrees. Default 5.
    pub min_fov: f64,
    /// The largest field of view, in degrees. Default 90.
    pub max_fov: f64,
    /// The rotation speed. Default 1.
    pub rotate_speed: f64,
    /// Whether panning is on. Default `true`.
    pub enable_pan: bool,
    /// Whether rotation is on. Default `true`.
    pub enable_rotate: bool,
    /// Whether zooming, and changing the field of view, is on. Default `true`.
    pub enable_zoom: bool,
    /// Whether a double click focuses. Default `true`.
    pub enable_focus: bool,
    /// How close a perspective camera can come. Default 0.
    pub min_distance: f64,
    /// How far a perspective camera can go. Default infinity.
    pub max_distance: f64,
    /// The smallest zoom of an orthographic camera. Default 0.
    pub min_zoom: f64,
    /// The largest zoom of an orthographic camera. Default infinity.
    pub max_zoom: f64,

    /// `getRaycaster()`: what a double click finds the surface with. Its
    /// `near` and `far` are the camera's.
    pub raycaster: Raycaster,
    /// `window.devicePixelRatio`, which the click and pinch distances scale
    /// with. Default 1.
    pub device_pixel_ratio: f64,

    connected: bool,
    element_width: f64,
    element_height: f64,
    events: EventQueue,

    mouse_actions: Vec<ArcballMouseAction>,
    state: State,
    input: Input,
    button: MouseButton,
    /// Whether `pointermove` and `pointerup` are listened for.
    listening: bool,

    current_target: Vector3,
    tb_radius: f64,
    gizmos: ObjectRef,
    grid: Option<ObjectRef>,

    /// The camera's and the gizmos' matrices when the operation began, which
    /// its transform multiplies.
    camera_matrix_state: Matrix4,
    gizmo_matrix_state: Matrix4,
    fov_state: f64,
    zoom_state: f64,
    up_state: Vector3,

    /// What `reset()` goes back to.
    target0: Vector3,
    camera_matrix_state0: Matrix4,
    gizmo_matrix_state0: Matrix4,
    up0: Vector3,
    zoom0: f64,
    fov0: f64,
    near_pos: f64,
    far_pos: f64,

    initial_near: f64,
    initial_far: f64,
    /// The planes' distances from the target, towards the camera.
    near_pos0: f64,
    far_pos0: f64,

    /// Where the operation began and where it is, on the trackball or on the
    /// plane through its center.
    start_cursor: Vector3,
    current_cursor: Vector3,
    rotation_axis: Vector3,

    /// The fingers that are down, for `event.isPrimary`.
    touches_down: Vec<i32>,
    primary_touch: Option<i32>,
    touch_start: Vec<Press>,
    touch_current: Vec<Press>,
    start_finger_distance: f64,
    current_finger_distance: f64,
    start_finger_rotation: f64,
    current_finger_rotation: f64,

    /// Whether the press can still be a click.
    down_valid: bool,
    down_events: Vec<Press>,
    /// When the first click of a double click ended.
    clicked_at: Option<f64>,

    frames: Vec<animation::Frame>,
    next_frame_id: u32,
    animation_id: Option<u32>,
    time_start: Option<f64>,

    /// The last two moves of a rotation, for its inertia.
    time_prev: f64,
    time_curr: f64,
    angle_prev: f64,
    angle_curr: f64,
    cursor_prev: Vector3,
    cursor_curr: Vector3,
    w_prev: f64,
    w_curr: f64,
}

impl ArcballControls {
    /// `new ArcballControls( camera, domElement, scene )`. Turns `camera` to
    /// the origin. The element's size is [`set_element_size`](Self::set_element_size).
    pub fn new(camera: &mut (impl OrbitCamera + ?Sized), scene: Option<&ObjectRef>) -> Self {
        let mut controls = Self {
            enabled: true,
            target: Vector3::ZERO,
            scene: scene.cloned(),
            radius_factor: 0.67,
            focus_animation_time: 500.0,
            adjust_near_far: false,
            scale_factor: 1.1,
            damping_factor: 25.0,
            w_max: 20.0,
            enable_animations: true,
            enable_grid: false,
            cursor_zoom: false,
            min_fov: 5.0,
            max_fov: 90.0,
            rotate_speed: 1.0,
            enable_pan: true,
            enable_rotate: true,
            enable_zoom: true,
            enable_focus: true,
            min_distance: 0.0,
            max_distance: f64::INFINITY,
            min_zoom: 0.0,
            max_zoom: f64::INFINITY,
            raycaster: Raycaster::default(),
            device_pixel_ratio: 1.0,
            connected: true,
            element_width: 1.0,
            element_height: 1.0,
            events: EventQueue::default(),
            mouse_actions: actions::default_mouse_actions(),
            state: State::Idle,
            input: Input::None,
            button: MouseButton::Other,
            listening: false,
            current_target: Vector3::ZERO,
            tb_radius: 1.0,
            gizmos: Group::new(),
            grid: None,
            camera_matrix_state: Matrix4::default(),
            gizmo_matrix_state: Matrix4::default(),
            fov_state: 1.0,
            zoom_state: 1.0,
            up_state: Vector3::ZERO,
            target0: Vector3::ZERO,
            camera_matrix_state0: Matrix4::default(),
            gizmo_matrix_state0: Matrix4::default(),
            up0: Vector3::ZERO,
            zoom0: 1.0,
            fov0: 0.0,
            near_pos: 0.0,
            far_pos: 0.0,
            initial_near: 0.0,
            initial_far: 0.0,
            near_pos0: 0.0,
            far_pos0: 0.0,
            start_cursor: Vector3::ZERO,
            current_cursor: Vector3::ZERO,
            rotation_axis: Vector3::ZERO,
            touches_down: Vec::new(),
            primary_touch: None,
            touch_start: Vec::new(),
            touch_current: Vec::new(),
            start_finger_distance: 0.0,
            current_finger_distance: 0.0,
            start_finger_rotation: 0.0,
            current_finger_rotation: 0.0,
            down_valid: true,
            down_events: Vec::new(),
            clicked_at: None,
            frames: Vec::new(),
            next_frame_id: 0,
            animation_id: None,
            time_start: None,
            time_prev: 0.0,
            time_curr: 0.0,
            angle_prev: 0.0,
            angle_curr: 0.0,
            cursor_prev: Vector3::ZERO,
            cursor_curr: Vector3::ZERO,
            w_prev: 0.0,
            w_curr: 0.0,
        };
        controls.set_camera(camera);
        if let Some(scene) = &controls.scene {
            scene.add(&controls.gizmos);
        }
        controls
    }

    /// `setCamera( camera )`: takes over `camera`, turns it to
    /// [`target`](Self::target), and makes its state the one
    /// [`reset`](Self::reset) goes back to.
    pub fn set_camera(&mut self, camera: &mut (impl OrbitCamera + ?Sized)) {
        let mut camera = camera.view_mut();
        let node = camera.as_view().node();
        camera.look_at(&self.target);
        node.borrow_mut().update_matrix();

        if let ViewMut::Perspective(c) = &camera {
            (self.fov0, self.fov_state) = (c.fov, c.fov);
        }
        let view = camera.as_view();
        self.camera_matrix_state0 = view.local_matrix();
        self.camera_matrix_state = self.camera_matrix_state0;
        (self.zoom0, self.zoom_state) = (view.zoom(), view.zoom());
        (self.initial_near, self.initial_far) = view.near_far();
        (self.near_pos, self.far_pos) = view.near_far();
        let distance = view.position().distance_to(&self.target);
        self.near_pos0 = distance - self.initial_near;
        self.far_pos0 = distance - self.initial_far;
        (self.up0, self.up_state) = (view.up(), view.up());
        camera.update_projection_matrix();

        self.tb_radius = self.calculate_tb_radius(camera.as_view());
        self.make_gizmos(camera.as_view(), self.target, self.tb_radius);
    }

    /// The size of the element the pointer coordinates are relative to, each
    /// side clamped to at least 1 so that a collapsed element keeps the
    /// camera finite.
    pub fn set_element_size(&mut self, width: f64, height: f64) {
        self.element_width = width.max(1.0);
        self.element_height = height.max(1.0);
    }

    /// The window's `resize`: fits the trackball to the camera's new aspect
    /// ratio or planes. Update those, and the
    /// [element's size](Self::set_element_size), first.
    pub fn handle_resize(&mut self, camera: &(impl super::OrbitCameraRef + ?Sized)) {
        if !self.connected {
            return;
        }
        self.tb_radius = self.calculate_tb_radius(camera.view());
        self.resize_gizmos(self.unscaled_radius());
        self.events.push(ControlsEvent::Change);
    }

    /// `setTbRadius( value )`: sets [`radius_factor`](Self::radius_factor).
    pub fn set_tb_radius(&mut self, camera: &(impl super::OrbitCameraRef + ?Sized), value: f64) {
        self.radius_factor = value;
        self.tb_radius = self.calculate_tb_radius(camera.view());
        self.resize_gizmos(self.tb_radius);
        self.events.push(ControlsEvent::Change);
    }

    /// The group of three circles, which is in the scene if there is one.
    pub fn gizmos(&self) -> &ObjectRef {
        &self.gizmos
    }

    /// Drains the dispatched events, oldest first. An event no one takes is
    /// dropped by the second [`animate`](Self::animate) after it.
    pub fn take_events(&mut self) -> Vec<ControlsEvent> {
        self.events.take()
    }

    /// `update()`: applies a changed [`target`](Self::target) and the
    /// distance, zoom and field-of-view limits. Only needed after changing
    /// the camera or these fields.
    pub fn update(&mut self, camera: &mut (impl OrbitCamera + ?Sized)) {
        let mut camera = camera.view_mut();
        if self.target != self.current_target {
            self.gizmos.borrow_mut().position = self.target;
            self.tb_radius = self.calculate_tb_radius(camera.as_view());
            self.make_gizmos(camera.as_view(), self.target, self.tb_radius);
            self.current_target = self.target;
        }

        if camera.as_view().is_orthographic() {
            let zoom = camera.as_view().zoom();
            if zoom > self.max_zoom || zoom < self.min_zoom {
                let size = clamp(zoom, self.min_zoom, self.max_zoom) / zoom;
                let transform = self.scale(&mut camera, size, &self.gizmos_position(), true);
                self.apply(&mut camera, &transform);
            }
        } else {
            let distance = camera
                .as_view()
                .position()
                .distance_to(&self.gizmos_position());
            if distance > self.max_distance + EPS || distance < self.min_distance - EPS {
                let size = clamp(distance, self.min_distance, self.max_distance) / distance;
                let transform = self.scale(&mut camera, size, &self.gizmos_position(), true);
                self.apply(&mut camera, &transform);
                self.update_matrix_state(&mut camera);
            }
            if let ViewMut::Perspective(c) = &mut camera {
                if c.fov < self.min_fov || c.fov > self.max_fov {
                    c.fov = clamp(c.fov, self.min_fov, self.max_fov);
                    c.update_projection_matrix();
                }
            }
            let old_radius = self.tb_radius;
            self.tb_radius = self.calculate_tb_radius(camera.as_view());
            if (old_radius - self.tb_radius).abs() > EPS {
                self.resize_gizmos(self.unscaled_radius());
            }
        }
        camera.look_at(&self.gizmos_position());
    }

    /// `updateTbState( newState, true )`.
    fn enter(&mut self, camera: &mut ViewMut<'_>, state: State) {
        self.state = state;
        self.update_matrix_state(camera);
    }

    /// `updateMatrixState()`.
    fn update_matrix_state(&mut self, camera: &mut ViewMut<'_>) {
        self.camera_matrix_state = camera.as_view().local_matrix();
        self.gizmo_matrix_state = self.gizmos.borrow().matrix;
        match camera {
            ViewMut::Orthographic(c) => {
                c.update_projection_matrix();
                self.zoom_state = c.zoom;
            }
            ViewMut::Perspective(c) => self.fov_state = c.fov,
        }
    }
}

impl Controls for ArcballControls {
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
        self.connected = true;
        self.set_element_size(width, height);
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.listening = false;
        self.input = Input::None;
        self.touches_down.clear();
        self.touch_start.clear();
        self.touch_current.clear();
        self.down_events.clear();
        self.clicked_at = None;
    }

    /// Also stops the animation and takes the gizmos and the grid out of the
    /// scene.
    fn dispose(&mut self) {
        self.cancel_animation();
        self.disconnect();
        if let Some(scene) = &self.scene {
            scene.remove(&self.gizmos);
        }
        self.dispose_grid();
    }

    /// [`ArcballControls::update`]. It does not run the animations, which
    /// need a clock: see [`ArcballControls::animate`].
    fn update(&mut self, camera: &mut dyn OrbitCamera, _delta: f64) {
        self.update(camera);
    }
}
