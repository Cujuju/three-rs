//! Port of `three.js/src/math/FrustumArray.js`.

use super::{Box3, CoordinateSystem, Frustum, Matrix4, Sphere, Vector3};
use crate::cameras::{ArrayCamera, PerspectiveCamera};
use crate::core::ObjectRef;

/// Port of three.js' `FrustumArray`: one [`Frustum`] per sub-camera of an
/// [`ArrayCamera`]. Every test passes when *any* of the frustums passes it, so
/// an empty array contains nothing.
#[derive(Clone, Debug)]
pub struct FrustumArray {
    /// `frustumArray.coordinateSystem`. As in three.js, no test reads it:
    /// [`set_from_array_camera`](Self::set_from_array_camera) takes each
    /// sub-camera's own.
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
        self.frustums.clear();
        self.frustums
            .extend(camera_array.cameras.iter().map(camera_frustum));
        self
    }

    /// `FrustumArray.getFrustum()`. `None` past the last sub-camera, where
    /// three.js can return one left over from a longer array.
    pub fn get_frustum(&self, index: usize) -> Option<&Frustum> {
        self.frustums.get(index)
    }

    /// `FrustumArray.intersectsObject()`.
    pub fn intersects_object(&self, object: &ObjectRef) -> bool {
        self.frustums.iter().any(|f| f.intersects_object(object))
    }

    /// `FrustumArray.intersectsSprite()`.
    pub fn intersects_sprite(&self, sprite: &ObjectRef) -> bool {
        self.frustums.iter().any(|f| f.intersects_sprite(sprite))
    }

    /// `FrustumArray.intersectsSphere()`.
    pub fn intersects_sphere(&self, sphere: &Sphere) -> bool {
        self.frustums.iter().any(|f| f.intersects_sphere(sphere))
    }

    /// `FrustumArray.intersectsBox()`.
    pub fn intersects_box(&self, box3: &Box3) -> bool {
        self.frustums.iter().any(|f| f.intersects_box(box3))
    }

    /// `FrustumArray.containsPoint()`.
    pub fn contains_point(&self, point: &Vector3) -> bool {
        self.frustums.iter().any(|f| f.contains_point(point))
    }

    /// `FrustumArray.copy()`.
    pub fn copy(&mut self, source: &Self) -> &mut Self {
        self.clone_from(source);
        self
    }
}

/// `FrustumArray.setFromArrayCamera()` for one sub-camera.
pub(crate) fn camera_frustum(camera: &PerspectiveCamera) -> Frustum {
    let mut matrix = Matrix4::identity();
    matrix.multiply_matrices(&camera.projection_matrix, &camera.matrix_world_inverse);
    let mut frustum = Frustum::default();
    frustum.set_from_projection_matrix(&matrix, camera.coordinate_system, camera.reversed_depth);
    frustum
}
