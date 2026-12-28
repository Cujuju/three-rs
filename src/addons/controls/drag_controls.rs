//! Port of `three.js/examples/jsm/controls/DragControls.js`.

use super::camera::sealed::View;
use super::{
    Controls, CursorIcon, MouseAction, MouseButton, MouseButtons, OrbitCameraRef, PointerEvent,
    PointerType, TouchAction,
};
use crate::core::{ObjectRef, Raycaster};
use crate::math::{Matrix4, Plane, Vector2, Vector3};

/// An event [`DragControls`] dispatches, with the object it is about.
#[derive(Clone, Debug)]
pub enum DragControlsEvent {
    /// `'dragstart'`: the pointer went down on an object.
    DragStart(ObjectRef),
    /// `'drag'`: the object was moved or turned.
    Drag(ObjectRef),
    /// `'dragend'`: the pointer was released, or left the element.
    DragEnd(ObjectRef),
    /// `'hoveron'`: a mouse or pen moved onto an object.
    HoverOn(ObjectRef),
    /// `'hoveroff'`: it moved off again.
    HoverOff(ObjectRef),
}

impl DragControlsEvent {
    /// The JS event's `type` (`"dragstart"`, `"hoveron"`, …).
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::DragStart(_) => "dragstart",
            Self::Drag(_) => "drag",
            Self::DragEnd(_) => "dragend",
            Self::HoverOn(_) => "hoveron",
            Self::HoverOff(_) => "hoveroff",
        }
    }

    /// The JS event's `object`.
    pub fn object(&self) -> &ObjectRef {
        match self {
            Self::DragStart(object)
            | Self::Drag(object)
            | Self::DragEnd(object)
            | Self::HoverOn(object)
            | Self::HoverOff(object) => object,
        }
    }
}

/// `STATE`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    None,
    Pan,
    Rotate,
}

/// Move and turn objects by dragging them.
///
/// A port of `examples/jsm/controls/DragControls.js` as of the pinned 5f610f5
/// (r187dev). A pan drag keeps the grabbed point under the pointer, on the
/// plane through the object that faces the camera; a rotate drag turns the
/// object about the camera's up and right.
///
/// The camera is an argument of the two handlers that raycast through it.
/// Every handler returns the events it dispatched, in order. The host applies
/// [`cursor_icon`](Self::cursor_icon) after each call if it wants three's
/// cursors.
///
/// # Differences from the JS
///
/// - The JS keeps the dragged and hovered object, and the drag's vectors, in
///   module variables that every `DragControls` on the page shares. Here each
///   value has its own.
/// - With [`transform_group`](Self::transform_group), pressing an object that
///   is in no `Group` throws in the JS; here it selects nothing.
/// - Panning an object that has no parent throws in the JS; here its position
///   is taken to be in world space.
pub struct DragControls {
    /// `controls.enabled`.
    pub enabled: bool,
    /// The objects that can be dragged.
    pub objects: Vec<ObjectRef>,
    /// Whether children of [`objects`](Self::objects) can be dragged on their
    /// own. Default `true`.
    pub recursive: bool,
    /// Whether to drag the outermost `Group` above the object that was hit.
    /// Default `false`.
    pub transform_group: bool,
    /// How fast a rotate drag turns the object, in radians per half element
    /// size. Default 1.
    pub rotate_speed: f64,
    /// `controls.raycaster`, for its `layers` and `params`.
    pub raycaster: Raycaster,
    /// Which button pans and which rotates. Default pan, pan, rotate.
    ///
    /// `MOUSE.DOLLY` and `TOUCH.PAN` are the same number in three, so
    /// [`MouseAction::Dolly`] pans.
    pub mouse_buttons: MouseButtons,
    /// `touches.ONE`: what a finger does. Default [`TouchAction::Pan`].
    ///
    /// `TOUCH.DOLLY_PAN` and `MOUSE.PAN` are the same number in three, so
    /// [`TouchAction::DollyPan`] pans.
    pub touch: TouchAction,

    state: State,
    selected: Option<ObjectRef>,
    hovered: Option<ObjectRef>,
    cursor_icon: CursorIcon,
    connected: bool,

    plane: Plane,
    offset: Vector3,
    previous_pointer: Vector2,
    inverse_matrix: Matrix4,
    up: Vector3,
    right: Vector3,

    element_width: f64,
    element_height: f64,
}

impl DragControls {
    /// `new DragControls( objects, camera, domElement )`. The JS constructor
    /// does not read the camera, so this does not take it.
    ///
    /// The element size starts at 800x500; call
    /// [`set_element_size`](Self::set_element_size) with the real one.
    pub fn new(objects: Vec<ObjectRef>) -> Self {
        Self {
            enabled: true,
            objects,
            recursive: true,
            transform_group: false,
            rotate_speed: 1.0,
            raycaster: Raycaster::default(),
            mouse_buttons: MouseButtons {
                left: MouseAction::Pan,
                middle: MouseAction::Pan,
                right: MouseAction::Rotate,
            },
            touch: TouchAction::Pan,

            state: State::None,
            selected: None,
            hovered: None,
            cursor_icon: CursorIcon::Unset,
            connected: true,

            plane: Plane::default(),
            offset: Vector3::ZERO,
            previous_pointer: Vector2::default(),
            inverse_matrix: Matrix4::identity(),
            up: Vector3::ZERO,
            right: Vector3::ZERO,

            element_width: 800.0,
            element_height: 500.0,
        }
    }

    /// The element's `getBoundingClientRect()` width and height, each clamped
    /// to at least 1 so that a collapsed element keeps the pointer finite.
    pub fn set_element_size(&mut self, width: f64, height: f64) {
        self.element_width = width.max(1.0);
        self.element_height = height.max(1.0);
    }

    /// `domElement.style.cursor`: [`Pointer`](CursorIcon::Pointer) over an
    /// object, [`Move`](CursorIcon::Move) while dragging one.
    pub fn cursor_icon(&self) -> CursorIcon {
        self.cursor_icon
    }

    /// `_updatePointer( event )`.
    fn pointer(&self, event: &PointerEvent) -> Vector2 {
        Vector2::new(
            event.client_x / self.element_width * 2.0 - 1.0,
            -event.client_y / self.element_height * 2.0 + 1.0,
        )
    }

    /// `_updateState( event )`.
    fn update_state(&mut self, event: &PointerEvent) {
        self.state = if event.pointer_type == PointerType::Touch {
            match self.touch {
                TouchAction::Pan | TouchAction::DollyPan => State::Pan,
                TouchAction::Rotate => State::Rotate,
                TouchAction::DollyRotate | TouchAction::None => State::None,
            }
        } else {
            let action = match event.button {
                MouseButton::Left => self.mouse_buttons.left,
                MouseButton::Middle => self.mouse_buttons.middle,
                MouseButton::Right => self.mouse_buttons.right,
                MouseButton::Other => MouseAction::None,
            };
            match action {
                MouseAction::Pan | MouseAction::Dolly => State::Pan,
                MouseAction::Rotate => State::Rotate,
                MouseAction::None => State::None,
            }
        };
    }

    /// The nearest object under the pointer.
    fn pick(&mut self, camera: View<'_>, pointer: &Vector2) -> Option<ObjectRef> {
        camera.set_ray(&mut self.raycaster, pointer);
        self.raycaster
            .intersect_objects(&self.objects, self.recursive)
            .into_iter()
            .next()
            .map(|hit| hit.object)
    }

    /// Put the drag plane through `object`, facing the camera, and return the
    /// object's world position.
    fn face_plane(&mut self, camera: View<'_>, object: &ObjectRef) -> Vector3 {
        let normal = camera.world_direction();
        let world_position = world_position(object);
        self.plane
            .set_from_normal_and_coplanar_point(&normal, &world_position);
        world_position
    }

    /// `onPointerDown`: grab the object under the pointer.
    pub fn pointer_down(
        &mut self,
        camera: &(impl OrbitCameraRef + ?Sized),
        event: &PointerEvent,
    ) -> Vec<DragControlsEvent> {
        let mut events = Vec::new();
        if !self.connected || !self.enabled {
            return events;
        }

        let camera = camera.view();
        let pointer = self.pointer(event);
        self.update_state(event);

        if let Some(hit) = self.pick(camera, &pointer) {
            self.selected = if self.transform_group {
                outermost_group(&hit)
            } else {
                Some(hit)
            };
            if let Some(selected) = self.selected.clone() {
                events.extend(self.start_drag(camera, selected));
            }
        }

        self.previous_pointer = pointer;
        events
    }

    /// The part of `onPointerDown` after `_selected` is found.
    fn start_drag(&mut self, camera: View<'_>, selected: ObjectRef) -> Option<DragControlsEvent> {
        let world_position = self.face_plane(camera, &selected);
        let intersection = self.raycaster.ray.intersect_plane(&self.plane)?;

        match self.state {
            State::Pan => {
                self.inverse_matrix = selected
                    .parent()
                    .map_or_else(Matrix4::identity, |parent| parent.borrow().matrix_world);
                self.inverse_matrix.invert();
                self.offset = intersection;
                self.offset.sub(&world_position);
            }
            State::Rotate => {
                // the controls only support Y+ up
                let quaternion = camera.quaternion();
                self.up.set(0.0, 1.0, 0.0);
                self.up.apply_quaternion(&quaternion).normalize();
                self.right.set(1.0, 0.0, 0.0);
                self.right.apply_quaternion(&quaternion).normalize();
            }
            State::None => return None,
        }

        self.cursor_icon = CursorIcon::Move;
        Some(DragControlsEvent::DragStart(selected))
    }

    /// `onPointerMove`: drag the grabbed object, or, for a mouse or pen, find
    /// the object it hovers over.
    pub fn pointer_move(
        &mut self,
        camera: &(impl OrbitCameraRef + ?Sized),
        event: &PointerEvent,
    ) -> Vec<DragControlsEvent> {
        let mut events = Vec::new();
        if !self.connected || !self.enabled {
            return events;
        }

        let camera = camera.view();
        let pointer = self.pointer(event);
        camera.set_ray(&mut self.raycaster, &pointer);

        if let Some(selected) = self.selected.clone() {
            events.extend(self.drag(selected, &pointer));
        } else if event.pointer_type != PointerType::Touch {
            self.hover(camera, &pointer, &mut events);
        }

        self.previous_pointer = pointer;
        events
    }

    fn drag(&mut self, selected: ObjectRef, pointer: &Vector2) -> Option<DragControlsEvent> {
        match self.state {
            State::Pan => {
                let mut position = self.raycaster.ray.intersect_plane(&self.plane)?;
                position
                    .sub(&self.offset)
                    .apply_matrix4(&self.inverse_matrix);
                selected.borrow_mut().position = position;
            }
            State::Rotate => {
                let mut diff = Vector2::default();
                diff.sub_vectors(pointer, &self.previous_pointer)
                    .multiply_scalar(self.rotate_speed);
                self.right.normalize();
                let mut object = selected.borrow_mut();
                object.rotate_on_world_axis(&self.up, diff.x);
                object.rotate_on_world_axis(&self.right, -diff.y);
            }
            State::None => return None,
        }
        Some(DragControlsEvent::Drag(selected))
    }

    fn hover(&mut self, camera: View<'_>, pointer: &Vector2, events: &mut Vec<DragControlsEvent>) {
        let hit = self.pick(camera, pointer);
        if let Some(object) = &hit {
            self.face_plane(camera, object);
        }

        let unchanged = match (&self.hovered, &hit) {
            (Some(old), Some(new)) => ObjectRef::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            return;
        }

        if let Some(old) = self.hovered.take() {
            events.push(DragControlsEvent::HoverOff(old));
            self.cursor_icon = CursorIcon::Auto;
        }
        if let Some(object) = hit {
            events.push(DragControlsEvent::HoverOn(object.clone()));
            self.cursor_icon = CursorIcon::Pointer;
            self.hovered = Some(object);
        }
    }

    /// `onPointerCancel`, which the JS runs on `pointerup` and
    /// `pointerleave`: let go of the grabbed object.
    pub fn pointer_up(&mut self) -> Vec<DragControlsEvent> {
        let mut events = Vec::new();
        if !self.connected || !self.enabled {
            return events;
        }

        if let Some(selected) = self.selected.take() {
            events.push(DragControlsEvent::DragEnd(selected));
        }

        self.cursor_icon = if self.hovered.is_some() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Auto
        };
        self.state = State::None;
        events
    }
}

/// `setFromMatrixPosition( object.matrixWorld )`.
fn world_position(object: &ObjectRef) -> Vector3 {
    let mut position = Vector3::ZERO;
    position.set_from_matrix_position(&object.borrow().matrix_world);
    position
}

/// `findGroup( obj )`: the outermost `Group` among `object` and its ancestors.
fn outermost_group(object: &ObjectRef) -> Option<ObjectRef> {
    let mut group = None;
    let mut next = Some(object.clone());
    while let Some(node) = next {
        if node.borrow().is_group {
            group = Some(node.clone());
        }
        next = node.parent();
    }
    group
}

impl Controls for DragControls {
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

    /// As in the JS, an object being dragged stays grabbed, and resumes on
    /// the first move after a `connect`.
    fn disconnect(&mut self) {
        self.connected = false;
        self.cursor_icon = CursorIcon::Unset;
    }

    fn dispose(&mut self) {
        self.disconnect();
    }
}
