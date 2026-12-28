//! The matrices each operation multiplies the camera and the gizmos by, and
//! the cursor positions they start from.

use super::{ArcballControls, State};
use crate::addons::controls::camera::sealed::{View, ViewMut};
use crate::core::ObjectRef;
use crate::math::math_utils::{clamp, js_max, js_min, DEG2RAD, RAD2DEG};
use crate::math::{Box3, Matrix4, Quaternion, Vector2, Vector3};

/// The angle, in degrees above the trackball's equator, from which the cursor
/// is on the sphere and not on the hyperboloid around it.
const SPHERE_MIN_ANGLE: f64 = 45.0;

/// `_transformation`.
pub(super) struct Transform {
    camera: Matrix4,
    gizmos: Option<Matrix4>,
}

fn translation(v: &Vector3) -> Matrix4 {
    let mut m = Matrix4::default();
    m.make_translation(v.x, v.y, v.z);
    m
}

fn scaling(s: f64) -> Matrix4 {
    let mut m = Matrix4::default();
    m.make_scale(s, s, s);
    m
}

fn negated(v: &Vector3) -> Vector3 {
    Vector3::new(-v.x, -v.y, -v.z)
}

/// `T( point ) · m · T( -point )`.
fn about(point: &Vector3, m: &Matrix4) -> Matrix4 {
    let mut out = translation(point);
    out.multiply(m).multiply(&translation(&negated(point)));
    out
}

pub(super) fn position_of(m: &Matrix4) -> Vector3 {
    let mut v = Vector3::ZERO;
    v.set_from_matrix_position(m);
    v
}

/// `matrix.decompose( object.position, object.quaternion, object.scale )`.
pub(super) fn decompose_into(matrix: &Matrix4, object: &ObjectRef) {
    let (mut position, mut scale) = (Vector3::ZERO, Vector3::ZERO);
    let mut quaternion = Quaternion::default();
    matrix.decompose(&mut position, &mut quaternion, &mut scale);

    let mut object = object.borrow_mut();
    object.position = position;
    object.quaternion = quaternion;
    object.scale = scale;
    object.sync_rotation_from_quaternion();
}

impl ArcballControls {
    pub(super) fn gizmos_position(&self) -> Vector3 {
        self.gizmos.borrow().position
    }

    /// `applyTransformMatrix( transformation )`.
    pub(super) fn apply(&mut self, camera: &mut ViewMut<'_>, transform: &Transform) {
        let node = camera.as_view().node();
        let mut matrix = self.camera_matrix_state;
        matrix.premultiply(&transform.camera);
        decompose_into(&matrix, &node);
        node.borrow_mut().update_matrix();
        if matches!(
            self.state,
            State::Rotate | State::ZRotate | State::AnimationRotate
        ) {
            let mut up = self.up_state;
            up.apply_quaternion(&camera.as_view().quaternion());
            camera.set_up(up);
        }

        if let Some(gizmos) = &transform.gizmos {
            let mut matrix = self.gizmo_matrix_state;
            matrix.premultiply(gizmos);
            decompose_into(&matrix, &self.gizmos);
            self.gizmos.borrow_mut().update_matrix();
        }

        if matches!(
            self.state,
            State::Scale | State::Focus | State::AnimationFocus
        ) {
            self.tb_radius = self.calculate_tb_radius(camera.as_view());
            self.update_near_far(camera);
        }
    }

    /// The `adjustNearFar` half of `applyTransformMatrix`.
    fn update_near_far(&mut self, camera: &mut ViewMut<'_>) {
        let planes = if self.adjust_near_far {
            let distance = camera
                .as_view()
                .position()
                .distance_to(&self.gizmos_position());
            let mut bounds = Box3::default();
            bounds.set_from_object(&self.gizmos, false);
            let sphere = bounds.get_bounding_sphere();
            let center = sphere.center.length();

            let near = js_min(
                js_max(self.near_pos0, sphere.radius + center),
                distance - self.initial_near,
            );
            let far = js_min(
                js_min(self.far_pos0, -sphere.radius + center),
                distance - self.initial_far,
            );
            (distance - near, distance - far)
        } else {
            (self.initial_near, self.initial_far)
        };
        if self.adjust_near_far || camera.as_view().near_far() != planes {
            camera.set_near_far(planes.0, planes.1);
            camera.update_projection_matrix();
        }
    }

    /// `calculateTbRadius( camera )`.
    pub(super) fn calculate_tb_radius(&self, camera: View<'_>) -> f64 {
        match camera {
            View::Perspective(c) => {
                let distance = camera.position().distance_to(&self.gizmos_position());
                let half_fov_v = DEG2RAD * c.fov * 0.5;
                let half_fov_h = (c.aspect * half_fov_v.tan()).atan();
                js_min(half_fov_v, half_fov_h).tan() * distance * self.radius_factor
            }
            View::Orthographic(c) => js_min(c.top, c.right) * self.radius_factor,
        }
    }

    /// `pan( p0, p1, adjust )`.
    pub(super) fn pan(&self, camera: View<'_>, adjust: bool) -> Transform {
        let mut movement = self.start_cursor;
        movement.sub(&self.current_cursor);
        if camera.is_orthographic() {
            movement.multiply_scalar(1.0 / camera.zoom());
        } else if adjust {
            let distance = camera.position().distance_to(&self.gizmos_position());
            let factor = self.initial_distance() / distance;
            movement.multiply_scalar(1.0 / factor);
        }

        let mut offset = Vector3::new(movement.x, movement.y, 0.0);
        offset.apply_quaternion(&camera.quaternion());
        let matrix = translation(&offset);
        Transform {
            camera: matrix,
            gizmos: Some(matrix),
        }
    }

    /// The camera's distance from the gizmos when the state was last saved.
    fn initial_distance(&self) -> f64 {
        position_of(&self.camera_matrix_state0).distance_to(&position_of(&self.gizmo_matrix_state0))
    }

    /// `calculateRotationAxis( vec1, vec2 )`.
    pub(super) fn calculate_rotation_axis(&mut self, from: &Vector3, to: &Vector3) -> Vector3 {
        let mut rotation = Matrix4::default();
        rotation.extract_rotation(&self.camera_matrix_state);
        let mut quaternion = Quaternion::default();
        quaternion.set_from_rotation_matrix(&rotation);
        self.rotation_axis
            .cross_vectors(from, to)
            .apply_quaternion(&quaternion)
            .normalize();
        self.rotation_axis
    }

    /// `rotate( axis, angle )`: around the gizmos.
    pub(super) fn rotate(&self, axis: &Vector3, angle: f64) -> Transform {
        let mut rotation = Matrix4::default();
        rotation.make_rotation_axis(axis, -angle);
        Transform {
            camera: about(&self.gizmos_position(), &rotation),
            gizmos: None,
        }
    }

    /// `zRotate( point, angle )`: around the view direction through `point`.
    pub(super) fn z_rotate(&self, point: &Vector3, angle: f64) -> Transform {
        let mut rotation = Matrix4::default();
        rotation.make_rotation_axis(&self.rotation_axis, angle);

        let mut from_point = position_of(&self.gizmo_matrix_state);
        from_point.sub(point);
        let mut moved = from_point;
        moved.apply_axis_angle(&self.rotation_axis, angle);
        moved.sub(&from_point);
        Transform {
            camera: about(point, &rotation),
            gizmos: Some(translation(&moved)),
        }
    }

    /// `scale( size, point, scaleGizmos )`, which on an orthographic camera
    /// also sets the zoom.
    pub(super) fn scale(
        &self,
        camera: &mut ViewMut<'_>,
        size: f64,
        point: &Vector3,
        scale_gizmos: bool,
    ) -> Transform {
        let mut inverse = 1.0 / size;
        let gizmos = position_of(&self.gizmo_matrix_state);

        if camera.as_view().is_orthographic() {
            let mut zoom = self.zoom_state * size;
            if zoom > self.max_zoom {
                zoom = self.max_zoom;
                inverse = self.zoom_state / self.max_zoom;
            } else if zoom < self.min_zoom {
                zoom = self.min_zoom;
                inverse = self.zoom_state / self.min_zoom;
            }
            camera.set_zoom(zoom);
            camera.update_projection_matrix();

            // Scaled about themselves, and moved with the camera to keep
            // `point` where it is on screen.
            let mut offset = *point;
            offset.sub(&gizmos);
            let mut scaled = offset;
            scaled.multiply_scalar(inverse);
            offset.sub(&scaled);
            let moved = translation(&offset);
            let mut gizmos = about(&gizmos, &scaling(inverse));
            gizmos.premultiply(&moved);
            return Transform {
                camera: moved,
                gizmos: Some(gizmos),
            };
        }

        let towards = |from: &Vector3, inverse: f64| {
            let distance = from.distance_to(point);
            let mut offset = *point;
            offset
                .sub(from)
                .normalize()
                .multiply_scalar(distance - distance * inverse);
            translation(&offset)
        };

        let eye = position_of(&self.camera_matrix_state);
        let distance = eye.distance_to(point);
        let new_distance = distance - (distance - distance * inverse);
        if new_distance < self.min_distance {
            inverse = self.min_distance / distance;
        } else if new_distance > self.max_distance {
            inverse = self.max_distance / distance;
        }
        Transform {
            camera: towards(&eye, inverse),
            gizmos: scale_gizmos.then(|| {
                let mut m = towards(&gizmos, inverse);
                m.multiply(&about(&gizmos, &scaling(inverse)));
                m
            }),
        }
    }

    /// `focus( point, size, amount )`: moves the camera and the gizmos
    /// `amount` of the way to `point`, and zooms by `size`.
    pub(super) fn focus(
        &mut self,
        camera: &mut ViewMut<'_>,
        point: &Vector3,
        size: f64,
        amount: f64,
    ) {
        let mut offset = *point;
        offset.sub(&self.gizmos_position()).multiply_scalar(amount);
        let moved = translation(&offset);

        let saved = (self.gizmo_matrix_state, self.camera_matrix_state);
        self.gizmo_matrix_state.premultiply(&moved);
        decompose_into(&self.gizmo_matrix_state, &self.gizmos);
        self.camera_matrix_state.premultiply(&moved);
        decompose_into(&self.camera_matrix_state, &camera.as_view().node());

        if self.enable_zoom {
            let transform = self.scale(camera, size, &self.gizmos_position(), true);
            self.apply(camera, &transform);
        }
        (self.gizmo_matrix_state, self.camera_matrix_state) = saved;
    }

    /// The field-of-view operation: zoom by `size` as far as the distance
    /// limits allow, but by changing the field of view (from `fov`), and move
    /// the camera so that `point` keeps its size.
    pub(super) fn change_fov(
        &mut self,
        camera: &mut ViewMut<'_>,
        size: f64,
        fov: f64,
        point: &Vector3,
    ) {
        let x = position_of(&self.camera_matrix_state).distance_to(&self.gizmos_position());
        let x_new = clamp(x / size, self.min_distance, self.max_distance);
        let y = x * (DEG2RAD * fov * 0.5).tan();
        let new_fov = clamp(
            RAD2DEG * ((y / x_new).atan() * 2.0),
            self.min_fov,
            self.max_fov,
        );
        let new_distance = y / (DEG2RAD * (new_fov / 2.0)).tan();

        if let ViewMut::Perspective(c) = camera {
            c.fov = new_fov;
            c.update_projection_matrix();
        }
        let transform = self.scale(camera, x / new_distance, point, false);
        self.apply(camera, &transform);
    }

    /// `getCursorNDC( cursorX, cursorY, canvas )`.
    pub(super) fn cursor_ndc(&self, x: f64, y: f64) -> Vector2 {
        Vector2::new(
            x / self.element_width * 2.0 - 1.0,
            (self.element_height - y) / self.element_height * 2.0 - 1.0,
        )
    }

    /// The cursor on the near plane of a perspective camera, or in the units
    /// of an orthographic one (`getCursorPosition`), in camera space.
    fn cursor_in_camera(&self, camera: View<'_>, x: f64, y: f64) -> Vector3 {
        let ndc = self.cursor_ndc(x, y);
        match camera {
            View::Perspective(_) => {
                let mut v = Vector3::new(ndc.x, ndc.y, -1.0);
                v.apply_matrix4(&camera.projection_matrix_inverse());
                v
            }
            View::Orthographic(c) => Vector3::new(
                ndc.x * (c.right - c.left) * 0.5,
                ndc.y * (c.top - c.bottom) * 0.5,
                0.0,
            ),
        }
    }

    /// `unprojectOnTbSurface( … )`: the cursor on the trackball, a sphere that
    /// turns into a hyperboloid towards its silhouette.
    pub(super) fn unproject_on_surface(&self, camera: View<'_>, x: f64, y: f64) -> Vector3 {
        let mut cursor = self.cursor_in_camera(camera, x, y);
        let radius2 = self.tb_radius.powi(2);

        if camera.is_orthographic() {
            let from_center2 = cursor.x.powi(2) + cursor.y.powi(2);
            cursor.z = if from_center2 <= radius2 * 0.5 {
                (radius2 - from_center2).sqrt()
            } else {
                radius2 * 0.5 / from_center2.sqrt()
            };
            return cursor;
        }

        let l = (cursor.x.powi(2) + cursor.y.powi(2)).sqrt();
        if l == 0.0 {
            return Vector3::new(cursor.x, cursor.y, self.tb_radius);
        }

        // In the plane of the ray and the view axis, the ray is
        // `y = m * x + q`, and the trackball is at the origin.
        let m = cursor.z / l;
        let q = camera.position().distance_to(&self.gizmos_position());
        let at_ray_length = |x: f64, y: f64| {
            let mut ray = cursor;
            ray.normalize()
                .multiply_scalar((x.powi(2) + (q - y).powi(2)).sqrt());
            ray.z += q;
            ray
        };

        // `x^2 + y^2 = r^2`
        let (a, b, c) = (m.powi(2) + 1.0, 2.0 * m * q, q.powi(2) - radius2);
        let delta = b.powi(2) - 4.0 * a * c;
        if delta >= 0.0 {
            let x = (-b - delta.sqrt()) / (2.0 * a);
            let y = m * x + q;
            if RAD2DEG * Vector2::new(x, y).angle() >= SPHERE_MIN_ANGLE {
                return at_ray_length(x, y);
            }
        }

        // `y = ( 1 / x ) * ( r^2 / 2 )`
        let (a, b, c) = (m, q, -radius2 * 0.5);
        let delta = b.powi(2) - 4.0 * a * c;
        let x = (-b - delta.sqrt()) / (2.0 * a);
        at_ray_length(x, m * x + q)
    }

    /// `unprojectOnTbPlane( … )`: the cursor on the plane through the
    /// trackball's center that faces the camera; with `initial_distance`, at
    /// the distance the saved state has.
    pub(super) fn unproject_on_plane(
        &self,
        camera: View<'_>,
        x: f64,
        y: f64,
        initial_distance: bool,
    ) -> Vector3 {
        let mut cursor = self.cursor_in_camera(camera, x, y);
        if camera.is_orthographic() {
            return cursor;
        }

        let l = (cursor.x.powi(2) + cursor.y.powi(2)).sqrt();
        if l == 0.0 {
            return Vector3::ZERO;
        }
        let m = cursor.z / l;
        let q = if initial_distance {
            self.initial_distance()
        } else {
            camera.position().distance_to(&self.gizmos_position())
        };
        let x = -q / m;
        cursor
            .normalize()
            .multiply_scalar((q.powi(2) + x.powi(2)).sqrt());
        cursor.z = 0.0;
        cursor
    }

    /// The world position under the cursor on the plane of
    /// [`unproject_on_plane`](Self::unproject_on_plane), where a pinch and a
    /// `cursor_zoom` wheel scale from.
    pub(super) fn scale_point(&self, camera: View<'_>, x: f64, y: f64) -> Vector3 {
        let mut point = self.unproject_on_plane(camera, x, y, false);
        point.apply_quaternion(&camera.quaternion());
        if camera.is_orthographic() {
            point.multiply_scalar(1.0 / camera.zoom());
        }
        point.add(&self.gizmos_position());
        point
    }

    /// `unprojectOnObj( cursor, camera )`: the surface under the cursor.
    pub(super) fn unproject_on_scene(
        &mut self,
        camera: View<'_>,
        x: f64,
        y: f64,
    ) -> Option<Vector3> {
        let scene = self.scene.as_ref()?;
        let cursor = self.cursor_ndc(x, y);
        (self.raycaster.near, self.raycaster.far) = camera.near_far();
        camera.set_ray(&mut self.raycaster, &cursor);
        let children = scene.children();
        let hits = self.raycaster.intersect_objects(&children, true);
        hits.iter()
            .find(|hit| hit.face.is_some())
            .map(|hit| hit.point)
    }
}
