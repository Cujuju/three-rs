//! The camera argument the ported controls take: `this.object` in the JS.

use std::cell::{Ref, RefMut};

use crate::cameras::{ArrayCamera, CameraMut, OrthographicCamera, PerspectiveCamera};
use crate::core::ObjectRef;

pub(super) mod sealed {
    use crate::cameras::{OrthographicCamera, PerspectiveCamera};
    use crate::core::{ObjectRef, Raycaster};
    use crate::math::{Matrix4, Quaternion, Vector2, Vector3};

    #[derive(Clone, Copy)]
    pub enum View<'a> {
        Perspective(&'a PerspectiveCamera),
        Orthographic(&'a OrthographicCamera),
    }

    pub enum ViewMut<'a> {
        Perspective(&'a mut PerspectiveCamera),
        Orthographic(&'a mut OrthographicCamera),
    }

    impl View<'_> {
        /// The camera as an `Object3D`.
        pub fn node(self) -> ObjectRef {
            match self {
                Self::Perspective(c) => c.node.clone(),
                Self::Orthographic(c) => c.node.clone(),
            }
        }

        pub fn position(self) -> Vector3 {
            self.node().borrow().position
        }

        pub fn up(self) -> Vector3 {
            self.node().borrow().up
        }

        pub fn quaternion(self) -> Quaternion {
            self.node().borrow().quaternion
        }

        pub fn local_matrix(self) -> Matrix4 {
            self.node().borrow().matrix
        }

        pub fn zoom(self) -> f64 {
            match self {
                Self::Perspective(c) => c.zoom,
                Self::Orthographic(c) => c.zoom,
            }
        }

        /// `[ camera.near, camera.far ]`.
        pub fn near_far(self) -> (f64, f64) {
            match self {
                Self::Perspective(c) => (c.near, c.far),
                Self::Orthographic(c) => (c.near, c.far),
            }
        }

        pub fn projection_matrix_inverse(self) -> Matrix4 {
            match self {
                Self::Perspective(c) => c.projection_matrix_inverse,
                Self::Orthographic(c) => c.projection_matrix_inverse,
            }
        }

        pub fn unproject(self, v: &mut Vector3) {
            match self {
                Self::Perspective(c) => {
                    v.unproject(c);
                }
                Self::Orthographic(c) => {
                    v.unproject(c);
                }
            }
        }

        /// `raycaster.setFromCamera( coords, camera )`.
        pub fn set_ray(self, raycaster: &mut Raycaster, coords: &Vector2) {
            match self {
                Self::Perspective(c) => raycaster.set_from_camera(coords, c),
                Self::Orthographic(c) => raycaster.set_from_camera(coords, c),
            }
        }

        /// `camera.getWorldDirection()`: the way the camera looks.
        pub fn world_direction(self) -> Vector3 {
            let mut direction = self.node().get_world_direction();
            direction.negate();
            direction
        }

        pub fn is_orthographic(self) -> bool {
            matches!(self, Self::Orthographic(_))
        }
    }

    impl ViewMut<'_> {
        pub fn as_view(&self) -> View<'_> {
            match self {
                Self::Perspective(c) => View::Perspective(c),
                Self::Orthographic(c) => View::Orthographic(c),
            }
        }

        pub fn set_position(&mut self, position: Vector3) {
            self.as_view().node().borrow_mut().position = position;
        }

        pub fn set_up(&mut self, up: Vector3) {
            self.as_view().node().borrow_mut().up = up;
        }

        pub fn set_zoom(&mut self, zoom: f64) {
            match self {
                Self::Perspective(c) => c.zoom = zoom,
                Self::Orthographic(c) => c.zoom = zoom,
            }
        }

        /// `camera.near` and `camera.far`.
        pub fn set_near_far(&mut self, near: f64, far: f64) {
            match self {
                Self::Perspective(c) => (c.near, c.far) = (near, far),
                Self::Orthographic(c) => (c.near, c.far) = (near, far),
            }
        }

        /// `Object3D.lookAt()`, which refreshes `matrixWorld` (and, on a
        /// camera, `matrixWorldInverse`) from the position before it turns.
        pub fn look_at(&mut self, target: &Vector3) {
            let node = self.as_view().node();
            if let Some(parent) = node.parent() {
                parent.update_world_matrix(true, false);
            }
            self.update_matrix_world();
            node.look_at(target);
        }

        pub fn update_matrix_world(&mut self) {
            match self {
                Self::Perspective(c) => c.update_matrix_world(),
                Self::Orthographic(c) => c.update_matrix_world(),
            }
        }

        pub fn update_projection_matrix(&mut self) {
            match self {
                Self::Perspective(c) => c.update_projection_matrix(),
                Self::Orthographic(c) => c.update_projection_matrix(),
            }
        }
    }

    pub trait ReadSealed {
        fn view(&self) -> View<'_>;
    }

    pub trait WriteSealed: ReadSealed {
        fn view_mut(&mut self) -> ViewMut<'_>;
    }
}

use sealed::{View, ViewMut};

/// A camera the controls can read from
/// ([`OrbitControls::get_distance`](super::OrbitControls::get_distance),
/// [`DragControls::pointer_down`](super::DragControls::pointer_down)):
/// [`PerspectiveCamera`], [`OrthographicCamera`] or [`ArrayCamera`], plus `&`, `&mut`, `Ref`,
/// `RefMut`, `Box` and `CameraMut` wrappers.
///
/// Sealed so the camera hooks the controls call can evolve without a breaking
/// change (`docs/api.md` decision 11).
pub trait OrbitCameraRef: sealed::ReadSealed {
    /// The camera as an `Object3D`, for a [`Controls`](super::Controls)
    /// implementation outside this crate.
    fn object(&self) -> ObjectRef {
        self.view().node()
    }
}

/// A camera the controls can drive: [`PerspectiveCamera`],
/// [`OrthographicCamera`] or [`ArrayCamera`], plus `&mut`, `RefMut`, `Box` and
/// `CameraMut` wrappers. For any other smart pointer, reborrow: `&mut *guard`.
///
/// Sealed so the camera hooks the controls call can evolve without a breaking
/// change (`docs/api.md` decision 11).
pub trait OrbitCamera: OrbitCameraRef + sealed::WriteSealed {}

impl sealed::ReadSealed for PerspectiveCamera {
    fn view(&self) -> View<'_> {
        View::Perspective(self)
    }
}
impl sealed::WriteSealed for PerspectiveCamera {
    fn view_mut(&mut self) -> ViewMut<'_> {
        ViewMut::Perspective(self)
    }
}
impl OrbitCameraRef for PerspectiveCamera {}
impl OrbitCamera for PerspectiveCamera {}

impl sealed::ReadSealed for OrthographicCamera {
    fn view(&self) -> View<'_> {
        View::Orthographic(self)
    }
}
impl sealed::WriteSealed for OrthographicCamera {
    fn view_mut(&mut self) -> ViewMut<'_> {
        ViewMut::Orthographic(self)
    }
}
impl OrbitCameraRef for OrthographicCamera {}
impl OrbitCamera for OrthographicCamera {}

impl sealed::ReadSealed for ArrayCamera {
    fn view(&self) -> View<'_> {
        View::Perspective(&self.camera)
    }
}
impl sealed::WriteSealed for ArrayCamera {
    fn view_mut(&mut self) -> ViewMut<'_> {
        ViewMut::Perspective(&mut self.camera)
    }
}
impl OrbitCameraRef for ArrayCamera {}
impl OrbitCamera for ArrayCamera {}

impl sealed::ReadSealed for CameraMut<'_> {
    fn view(&self) -> View<'_> {
        (**self).view()
    }
}
impl sealed::WriteSealed for CameraMut<'_> {
    fn view_mut(&mut self) -> ViewMut<'_> {
        (**self).view_mut()
    }
}
impl OrbitCameraRef for CameraMut<'_> {}
impl OrbitCamera for CameraMut<'_> {}

impl<C: OrbitCameraRef + ?Sized> sealed::ReadSealed for &C {
    fn view(&self) -> View<'_> {
        (**self).view()
    }
}
impl<C: OrbitCameraRef + ?Sized> OrbitCameraRef for &C {}

impl<C: OrbitCameraRef + ?Sized> sealed::ReadSealed for &mut C {
    fn view(&self) -> View<'_> {
        (**self).view()
    }
}
impl<C: OrbitCamera + ?Sized> sealed::WriteSealed for &mut C {
    fn view_mut(&mut self) -> ViewMut<'_> {
        (**self).view_mut()
    }
}
impl<C: OrbitCameraRef + ?Sized> OrbitCameraRef for &mut C {}
impl<C: OrbitCamera + ?Sized> OrbitCamera for &mut C {}

impl<C: OrbitCameraRef + ?Sized> sealed::ReadSealed for Ref<'_, C> {
    fn view(&self) -> View<'_> {
        (**self).view()
    }
}
impl<C: OrbitCameraRef + ?Sized> OrbitCameraRef for Ref<'_, C> {}

impl<C: OrbitCameraRef + ?Sized> sealed::ReadSealed for RefMut<'_, C> {
    fn view(&self) -> View<'_> {
        (**self).view()
    }
}
impl<C: OrbitCamera + ?Sized> sealed::WriteSealed for RefMut<'_, C> {
    fn view_mut(&mut self) -> ViewMut<'_> {
        (**self).view_mut()
    }
}
impl<C: OrbitCameraRef + ?Sized> OrbitCameraRef for RefMut<'_, C> {}
impl<C: OrbitCamera + ?Sized> OrbitCamera for RefMut<'_, C> {}

impl<C: OrbitCameraRef + ?Sized> sealed::ReadSealed for Box<C> {
    fn view(&self) -> View<'_> {
        (**self).view()
    }
}
impl<C: OrbitCamera + ?Sized> sealed::WriteSealed for Box<C> {
    fn view_mut(&mut self) -> ViewMut<'_> {
        (**self).view_mut()
    }
}
impl<C: OrbitCameraRef + ?Sized> OrbitCameraRef for Box<C> {}
impl<C: OrbitCamera + ?Sized> OrbitCamera for Box<C> {}
