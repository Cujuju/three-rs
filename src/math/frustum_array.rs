//! Port of `three.js/src/math/FrustumArray.js`.

use super::{Box3, CoordinateSystem, Frustum, Matrix4, Sphere, Vector3};
use crate::cameras::{ArrayCamera, PerspectiveCamera};
use crate::core::{Object3D, ObjectRef};

/// Port of three.js' `FrustumArray`: one [`Frustum`] per sub-camera of an
/// [`ArrayCamera`]. Every test passes when *any* of the frustums passes it, so
/// an empty array contains nothing.
#[derive(Clone, Debug)]
pub struct FrustumArray {
    /// `frustumArray.coordinateSystem`. As in three.js,
    /// [`set_from_array_camera`](Self::set_from_array_camera) reads each
    /// sub-camera's own instead.
    pub coordinate_system: CoordinateSystem,
    frustums: Vec<Frustum>,
}

impl Default for FrustumArray {
    fn default() -> Self {
        Self::new()
    }
}

impl FrustumArray {
    /// `new FrustumArray()`.
    pub const fn new() -> Self {
        Self {
            coordinate_system: CoordinateSystem::WebGl,
            frustums: Vec::new(),
        }
    }

    /// `FrustumArray.setFromArrayCamera()`. Each sub-camera's
    /// `matrix_world_inverse` must be up to date.
    pub fn set_from_array_camera(&mut self, camera_array: &ArrayCamera) -> &mut Self {
        self.set_from_cameras(&camera_array.cameras)
    }

    /// [`set_from_array_camera`](Self::set_from_array_camera) on the
    /// `cameras` alone, which is what the renderer's camera trait exposes.
    pub(crate) fn set_from_cameras(&mut self, cameras: &[PerspectiveCamera]) -> &mut Self {
        self.frustums.clear();
        self.frustums.extend(cameras.iter().map(|camera| {
            let mut proj_screen_matrix = Matrix4::identity();
            proj_screen_matrix
                .multiply_matrices(&camera.projection_matrix, &camera.matrix_world_inverse);
            let mut frustum = Frustum::default();
            // The port's cameras have no `reversedDepth`.
            frustum.set_from_projection_matrix(
                &proj_screen_matrix,
                camera.coordinate_system,
                false,
            );
            frustum
        }));
        self
    }

    /// `FrustumArray.intersectsObject()`.
    pub fn intersects_object(&self, object: &ObjectRef) -> bool {
        self.frustums
            .iter()
            .any(|frustum| frustum.intersects_object(object))
    }

    /// [`intersects_object`](Self::intersects_object) for an object the
    /// render list has already borrowed.
    pub(crate) fn intersects_object_node(&self, object: &Object3D) -> bool {
        self.frustums
            .iter()
            .any(|frustum| frustum.intersects_object_node(object))
    }

    /// `FrustumArray.intersectsSprite()`.
    pub fn intersects_sprite(&self, sprite: &ObjectRef) -> bool {
        self.frustums
            .iter()
            .any(|frustum| frustum.intersects_sprite(sprite))
    }

    /// `FrustumArray.intersectsSphere()`.
    pub fn intersects_sphere(&self, sphere: &Sphere) -> bool {
        self.frustums
            .iter()
            .any(|frustum| frustum.intersects_sphere(sphere))
    }

    /// `FrustumArray.intersectsBox()`.
    pub fn intersects_box(&self, box3: &Box3) -> bool {
        self.frustums
            .iter()
            .any(|frustum| frustum.intersects_box(box3))
    }

    /// `FrustumArray.containsPoint()`.
    pub fn contains_point(&self, point: &Vector3) -> bool {
        self.frustums
            .iter()
            .any(|frustum| frustum.contains_point(point))
    }

    /// `FrustumArray.copy()`.
    pub fn copy(&mut self, source: &Self) -> &mut Self {
        self.clone_from(source);
        self
    }
}
