//! Port of `three.js/examples/jsm/controls/MapControls.js`.

use std::ops::{Deref, DerefMut};

use super::camera::sealed::View;
use super::{
    Controls, MouseAction, MouseButtons, OrbitCamera, OrbitControls, TouchAction, Touches,
};
use crate::core::Raycaster;
use crate::math::{Plane, Vector2, Vector3};

/// `MapControls`' own pan state: the ground plane through the target and the
/// point on it under the pointer when the drag began.
#[derive(Clone, Debug, Default)]
pub(super) struct GroundPan {
    /// The module-level `_plane`, which the JS shares between instances.
    plane: Plane,
    raycaster: Raycaster,
    /// `_panWorldStart`.
    world_start: Vector3,
}

impl GroundPan {
    /// `_handleMouseDownPan`: remember the ground point under the pointer.
    pub fn start(&mut self, camera: View<'_>, pointer: &Vector2, target: &Vector3) {
        self.plane
            .set_from_normal_and_coplanar_point(&camera.up(), target);
        camera.set_ray(&mut self.raycaster, pointer);
        if let Some(point) = self.raycaster.ray.intersect_plane(&self.plane) {
            self.world_start = point;
        }
    }

    /// `_handleMouseMovePan`: the pan that puts the remembered point back
    /// under the pointer, or `None` when the pointer is off the ground.
    pub fn offset(&mut self, camera: View<'_>, pointer: &Vector2) -> Option<Vector3> {
        camera.set_ray(&mut self.raycaster, pointer);
        let mut point = self.raycaster.ray.intersect_plane(&self.plane)?;
        point.sub(&self.world_start).negate();
        Some(point)
    }
}

/// Move a camera over a map: the left button drags the ground, the right one
/// orbits, the middle one and the wheel dolly.
///
/// A port of `examples/jsm/controls/MapControls.js`: an [`OrbitControls`]
/// with other defaults (`screen_space_panning` off, `mouse_buttons` pan,
/// dolly, rotate, `touches` pan and dolly-rotate) and a mouse pan that keeps
/// the ground point under the pointer where it is, on the plane through the
/// target with the camera's up as its normal. Everything else is
/// [`OrbitControls`]', reached through `Deref`.
///
/// Not to be confused with the `three-rs-controls` crate's `MapControls`,
/// which is a design of its own.
pub struct MapControls {
    orbit: OrbitControls,
}

impl MapControls {
    /// `new MapControls( camera, domElement )`. Like
    /// [`OrbitControls::new`], it points the camera at the target.
    pub fn new(camera: &mut (impl OrbitCamera + ?Sized)) -> Self {
        let mut orbit = OrbitControls::new(camera);
        orbit.screen_space_panning = false;
        orbit.mouse_buttons = MouseButtons {
            left: MouseAction::Pan,
            middle: MouseAction::Dolly,
            right: MouseAction::Rotate,
        };
        orbit.touches = Touches {
            one: TouchAction::Pan,
            two: TouchAction::DollyRotate,
        };
        orbit.ground_pan = Some(GroundPan::default());
        Self { orbit }
    }

    /// [`OrbitControls::update`], which [`Controls::update`] would otherwise
    /// hide where the trait is in scope.
    pub fn update(&mut self, camera: &mut (impl OrbitCamera + ?Sized), delta: Option<f64>) -> bool {
        self.orbit.update(camera, delta)
    }
}

impl Deref for MapControls {
    type Target = OrbitControls;

    fn deref(&self) -> &OrbitControls {
        &self.orbit
    }
}

impl DerefMut for MapControls {
    fn deref_mut(&mut self) -> &mut OrbitControls {
        &mut self.orbit
    }
}

impl Controls for MapControls {
    fn enabled(&self) -> bool {
        self.orbit.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.orbit.enabled = enabled;
    }

    fn is_connected(&self) -> bool {
        self.orbit.is_connected()
    }

    fn connect(&mut self, width: f64, height: f64) {
        self.orbit.connect(width, height);
    }

    fn disconnect(&mut self) {
        self.orbit.disconnect();
    }

    fn dispose(&mut self) {
        self.orbit.dispose();
    }

    fn update(&mut self, camera: &mut dyn OrbitCamera, delta: f64) {
        self.orbit.update(camera, Some(delta));
    }
}
