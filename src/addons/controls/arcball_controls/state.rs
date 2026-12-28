//! Saving and restoring: `saveState()`, `reset()` and the clipboard's JSON.

use serde_json::{json, Value};

use super::transform::decompose_into;
use super::{ArcballControls, State};
use crate::addons::controls::camera::sealed::{View, ViewMut};
use crate::addons::controls::{ControlsEvent, OrbitCamera, OrbitCameraRef};
use crate::math::{Matrix4, Vector3};

/// Why [`ArcballControls::set_state_from_json`] could not read a state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArcballStateError {
    /// The text is not JSON, with the parser's message.
    Json(String),
    /// This field of `arcballState` is missing or not of its type.
    Field(&'static str),
}

impl std::fmt::Display for ArcballStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(message) => write!(f, "the arcball state is not JSON: {message}"),
            Self::Field(name) => write!(f, "the arcball state has no valid `{name}`"),
        }
    }
}

impl std::error::Error for ArcballStateError {}

fn number(state: &Value, name: &'static str) -> Result<f64, ArcballStateError> {
    state[name].as_f64().ok_or(ArcballStateError::Field(name))
}

/// A vector as `copyState()` writes it, or as the array the JS reads `target`
/// from.
fn vector(state: &Value, name: &'static str) -> Result<Vector3, ArcballStateError> {
    let value = &state[name];
    let component = |key, index: usize| value[key].as_f64().or(value[index].as_f64());
    match (component("x", 0), component("y", 1), component("z", 2)) {
        (Some(x), Some(y), Some(z)) => Ok(Vector3::new(x, y, z)),
        _ => Err(ArcballStateError::Field(name)),
    }
}

fn matrix(state: &Value, name: &'static str) -> Result<Matrix4, ArcballStateError> {
    let elements: Option<Vec<f64>> = state[name]["elements"]
        .as_array()
        .and_then(|elements| elements.iter().map(Value::as_f64).collect());
    let elements = elements.and_then(|e| <[f64; 16]>::try_from(e).ok());
    let elements = elements.ok_or(ArcballStateError::Field(name))?;
    Ok(Matrix4 { elements })
}

impl ArcballControls {
    /// `saveState()`: what [`reset`](Self::reset) goes back to.
    pub fn save_state(&mut self, camera: &mut (impl OrbitCamera + ?Sized)) {
        let camera = camera.view();
        camera.node().borrow_mut().update_matrix();
        self.gizmos.borrow_mut().update_matrix();
        self.target0 = self.target;
        self.camera_matrix_state0 = camera.local_matrix();
        self.gizmo_matrix_state0 = self.gizmos.borrow().matrix;
        (self.near_pos, self.far_pos) = camera.near_far();
        self.zoom0 = camera.zoom();
        self.up0 = camera.up();
        if let View::Perspective(c) = camera {
            self.fov0 = c.fov;
        }
    }

    /// `reset()`: back to the state at the last
    /// [`save_state`](Self::save_state), or else at
    /// [`set_camera`](Self::set_camera).
    pub fn reset(&mut self, camera: &mut (impl OrbitCamera + ?Sized)) {
        let mut camera = camera.view_mut();
        self.target = self.target0;
        if let ViewMut::Perspective(c) = &mut camera {
            c.fov = self.fov0;
        }
        camera.set_near_far(self.near_pos, self.far_pos);
        self.camera_matrix_state = self.camera_matrix_state0;
        self.gizmo_matrix_state = self.gizmo_matrix_state0;
        self.restore(&mut camera, self.zoom0, self.up0);
    }

    /// What `reset()` and `setStateFromJSON()` do once the matrix states are
    /// set.
    fn restore(&mut self, camera: &mut ViewMut<'_>, zoom: f64, up: Vector3) {
        let node = camera.as_view().node();
        camera.set_zoom(zoom);
        camera.set_up(up);
        decompose_into(&self.camera_matrix_state, &node);
        node.borrow_mut().update_matrix();
        camera.update_projection_matrix();
        decompose_into(&self.gizmo_matrix_state, &self.gizmos);
        self.gizmos.borrow_mut().update_matrix();

        self.tb_radius = self.calculate_tb_radius(camera.as_view());
        self.make_gizmos(camera.as_view(), self.gizmos_position(), self.tb_radius);
        camera.look_at(&self.gizmos_position());
        self.state = State::Idle;
        self.events.push(ControlsEvent::Change);
    }

    /// The JSON `copyState()` puts on the clipboard; that is left to the host.
    pub fn copy_state(&self, camera: &(impl OrbitCameraRef + ?Sized)) -> String {
        let camera = camera.view();
        let vector = |v: Vector3| json!({ "x": v.x, "y": v.y, "z": v.z });
        let matrix = |m: Matrix4| json!({ "elements": m.elements });
        let (near, far) = camera.near_far();
        let mut state = json!({
            "cameraFar": far,
            "cameraMatrix": matrix(camera.local_matrix()),
            "cameraNear": near,
            "cameraUp": vector(camera.up()),
            "cameraZoom": camera.zoom(),
            "gizmoMatrix": matrix(self.gizmos.borrow().matrix),
            "target": vector(self.target),
        });
        if let View::Perspective(c) = camera {
            state["cameraFov"] = json!(c.fov);
        }
        json!({ "arcballState": state }).to_string()
    }

    /// `setStateFromJSON( json )`, which `pasteState()` calls with the
    /// clipboard's text: restores a [`copy_state`](Self::copy_state). JSON
    /// without an `arcballState` changes nothing, and neither does an error.
    ///
    /// The JS reads `target` as an array, though it wrote an object, and so
    /// leaves the target's coordinates `undefined`; here both are read.
    pub fn set_state_from_json(
        &mut self,
        camera: &mut (impl OrbitCamera + ?Sized),
        json: &str,
    ) -> Result<(), ArcballStateError> {
        let json: Value =
            serde_json::from_str(json).map_err(|e| ArcballStateError::Json(e.to_string()))?;
        let state = &json["arcballState"];
        if state.is_null() {
            return Ok(());
        }

        let mut camera = camera.view_mut();
        let target = vector(state, "target")?;
        let camera_matrix = matrix(state, "cameraMatrix")?;
        let gizmo_matrix = matrix(state, "gizmoMatrix")?;
        let up = vector(state, "cameraUp")?;
        let zoom = number(state, "cameraZoom")?;
        let (near, far) = (number(state, "cameraNear")?, number(state, "cameraFar")?);
        if let ViewMut::Perspective(c) = &mut camera {
            c.fov = number(state, "cameraFov")?;
        }

        camera.set_near_far(near, far);
        self.target = target;
        self.camera_matrix_state = camera_matrix;
        self.gizmo_matrix_state = gizmo_matrix;
        // What `reset()` goes back to stays what it was.
        let saved = self.gizmo_matrix_state0;
        self.restore(&mut camera, zoom, up);
        self.gizmo_matrix_state0 = saved;
        Ok(())
    }
}
