//! The three circles that show the trackball, and the grid that shows a pan.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use super::transform::decompose_into;
use super::ArcballControls;
use crate::addons::controls::orbit_controls::Orbited;
use crate::addons::controls::ControlsEvent;
use crate::core::BufferGeometry;
use crate::extras::{Curve, EllipseCurve};
use crate::helpers::GridHelper;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::math_utils::DEG2RAD;
use crate::math::{Color, Matrix4, Vector3};
use crate::objects::Line;

/// `_curvePts`.
const CURVE_POINTS: usize = 128;

const X_COLOR: u32 = 0xff8080;
const Y_COLOR: u32 = 0x80ff80;
const Z_COLOR: u32 = 0x8080ff;
const IDLE_OPACITY: f64 = 0.6;
const ACTIVE_OPACITY: f64 = 1.0;

const GRID_COLOR: u32 = 0x888888;
/// The grid's side, in lengths of the view's longer side.
const GRID_VIEWS: f64 = 3.0;
/// Twenty squares along the view's longer side. The JS divides two rounded
/// lengths to get this number, and loses the last line when that comes out
/// just below it.
const GRID_DIVISIONS: usize = 60;

fn circle(radius: f64) -> Rc<BufferGeometry> {
    let curve = EllipseCurve {
        x_radius: radius,
        y_radius: radius,
        ..EllipseCurve::default()
    };
    let points: Vec<Vector3> = curve
        .get_points(CURVE_POINTS)
        .iter()
        .map(|p| Vector3::new(p.x, p.y, 0.0))
        .collect();
    let mut geometry = BufferGeometry::default();
    geometry.set_from_points(&points);
    Rc::new(geometry)
}

impl ArcballControls {
    /// `makeGizmos( tbCenter, tbRadius )`.
    pub(super) fn make_gizmos(&mut self, camera: Orbited<'_>, center: Vector3, radius: f64) {
        let geometry = circle(radius);
        let line = |color: u32| {
            let mut material = MeshBasicNodeMaterial::line(Color::from_hex(color));
            material.fog = false;
            material.transparent = true;
            material.opacity = IDLE_OPACITY;
            Line::new(geometry.clone(), material)
        };
        let (x, y, z) = (line(X_COLOR), line(Y_COLOR), line(Z_COLOR));
        x.borrow_mut().set_rotation(0.0, FRAC_PI_2, 0.0);
        y.borrow_mut().set_rotation(FRAC_PI_2, 0.0, 0.0);

        self.gizmo_matrix_state0 = Matrix4::default();
        self.gizmo_matrix_state0
            .set_position(center.x, center.y, center.z);
        self.gizmo_matrix_state = self.gizmo_matrix_state0;
        if camera.zoom() != 1.0 {
            // As big on screen as at zoom 1.
            let size = 1.0 / camera.zoom();
            let mut scale = Matrix4::default();
            scale.make_scale(size, size, size);
            self.gizmo_matrix_state = scale;
            self.gizmo_matrix_state
                .set_position(center.x, center.y, center.z);
        }
        decompose_into(&self.gizmo_matrix_state, &mut self.gizmos.borrow_mut());

        self.gizmos.clear();
        for line in [x, y, z] {
            self.gizmos.add(&line);
        }
    }

    /// Gives the circles a radius of `radius` before the gizmos' own scale.
    pub(super) fn resize_gizmos(&mut self, radius: f64) {
        let geometry = circle(radius);
        for gizmo in self.gizmos.children() {
            if let Some(line) = gizmo.borrow_mut().line_mut() {
                line.geometry = geometry.clone();
            }
        }
    }

    /// The radius that is `tb_radius` once the gizmos' scale is applied.
    pub(super) fn unscaled_radius(&self) -> f64 {
        let scale = self.gizmos.borrow().scale;
        self.tb_radius / ((scale.x + scale.y + scale.z) / 3.0)
    }

    /// `activateGizmos( isActive )`: draws the circles opaque, as during a
    /// rotation, or faint.
    pub fn activate_gizmos(&mut self, is_active: bool) {
        let opacity = if is_active {
            ACTIVE_OPACITY
        } else {
            IDLE_OPACITY
        };
        for gizmo in self.gizmos.children() {
            let mut gizmo = gizmo.borrow_mut();
            if let Some(material) = gizmo.line_mut().and_then(|line| line.material.as_mut()) {
                material.opacity = opacity;
            }
        }
    }

    /// `setGizmosVisible( value )`.
    pub fn set_gizmos_visible(&mut self, visible: bool) {
        self.gizmos.borrow_mut().visible = visible;
        self.events.push(ControlsEvent::Change);
    }

    /// `drawGrid()`.
    pub(super) fn draw_grid(&mut self, camera: Orbited<'_>) {
        let (Some(scene), None) = (&self.scene, &self.grid) else {
            return;
        };
        let size = match camera {
            Orbited::Orthographic(c) => (c.right - c.left).max(c.bottom - c.top) / c.zoom,
            Orbited::Perspective(c) => {
                let distance = camera.position().distance_to(&self.gizmos_position());
                let half_fov_v = DEG2RAD * c.fov * 0.5;
                let half_fov_h = (c.aspect * half_fov_v.tan()).atan();
                half_fov_v.max(half_fov_h).tan() * distance * 2.0
            }
        } * GRID_VIEWS;

        let color = Color::from_hex(GRID_COLOR);
        let grid = GridHelper::new(size, GRID_DIVISIONS, color, color);
        {
            let mut grid = grid.borrow_mut();
            grid.position = self.gizmos_position();
            grid.quaternion = camera.quaternion();
            grid.rotate_x(FRAC_PI_2);
        }
        scene.add(&grid);
        self.grid = Some(grid);
    }

    /// `disposeGrid()`: takes the grid a pan drew out of the scene.
    pub fn dispose_grid(&mut self) {
        if let Some(scene) = &self.scene {
            if let Some(grid) = self.grid.take() {
                scene.remove(&grid);
            }
        }
    }
}
