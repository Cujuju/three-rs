//! Ports of `three.js/src/cameras`.

mod array_camera;
mod cube_camera;
mod orthographic_camera;
mod perspective_camera;
mod stereo_camera;

pub use array_camera::ArrayCamera;
pub use cube_camera::CubeCamera;
pub use orthographic_camera::OrthographicCamera;
pub use perspective_camera::{CameraView, PerspectiveCamera};
pub use stereo_camera::StereoCamera;

use crate::core::Layers;
use crate::math::{Box3, CoordinateSystem, Matrix4, Quaternion, Vector3};

mod sealed {
    // Let generic renderers pass even a ?Sized camera to concrete hook signatures.
    pub trait AsCamera {
        fn as_camera(&self) -> &dyn super::RenderCamera;
    }

    impl<T: super::RenderCamera> AsCamera for T {
        fn as_camera(&self) -> &dyn super::RenderCamera {
            self
        }
    }

    pub trait Sealed: AsCamera {}
    impl Sealed for super::ArrayCamera {}
    impl Sealed for super::OrthographicCamera {}
    impl Sealed for super::PerspectiveCamera {}
    impl Sealed for crate::loaders::GltfCamera {}
}

/// An example's camera as the viewer and the browser shell hand it to
/// `OrbitControls`: a plain field of either kind, or a `PerspectiveCamera`
/// taken out of a `RefCell`.
///
/// An example whose `pass( scene, camera )` renders from `updateBefore()`
/// shares its camera with the pass (`docs/nodes.md` §57), so it holds an
/// `Rc<RefCell<PerspectiveCamera>>` and can only lend the camera as a
/// `RefMut`.
#[doc(hidden)]
pub enum CameraMut<'a> {
    /// A camera that is a plain field of the example.
    Borrowed(&'a mut PerspectiveCamera),
    /// An orthographic camera that is a plain field of the example.
    Orthographic(&'a mut OrthographicCamera),
    /// A camera the example shares with its passes.
    Shared(std::cell::RefMut<'a, PerspectiveCamera>),
}

impl<'a> From<&'a mut PerspectiveCamera> for CameraMut<'a> {
    fn from(camera: &'a mut PerspectiveCamera) -> Self {
        Self::Borrowed(camera)
    }
}

impl<'a> From<&'a mut OrthographicCamera> for CameraMut<'a> {
    fn from(camera: &'a mut OrthographicCamera) -> Self {
        Self::Orthographic(camera)
    }
}

impl<'a> From<std::cell::RefMut<'a, PerspectiveCamera>> for CameraMut<'a> {
    fn from(camera: std::cell::RefMut<'a, PerspectiveCamera>) -> Self {
        Self::Shared(camera)
    }
}

/// The slice of `Camera` that `Renderer.render()` and `_projectObject()`
/// actually read: `updateMatrixWorld()`, `projectionMatrix`,
/// `matrixWorldInverse`, `matrixWorld`, `layers` and `coordinateSystem`.
///
/// `Vector3::project()`/`unproject()` read the same four matrix accessors, and
/// `Raycaster.setFromCamera()` reads them and the type flags; nothing here is
/// renderer-only.
///
/// three.js has a real `Camera extends Object3D` base class that both cameras
/// extend; the port grew `PerspectiveCamera` first and kept them as separate
/// structs, so this trait is the base class's render-facing surface rather than
/// a new idea. It exists because lib3's SDF text page — and d3-three's, and three's
/// own `QuadMesh` path — use an `OrthographicCamera`, and `render()` took a
/// `&mut PerspectiveCamera` by name.
///
/// Sealed: it is implemented for `ArrayCamera`, `OrthographicCamera` and
/// `PerspectiveCamera` only, which is what three.js' render path takes, so a
/// method can be added to it without a break.
pub trait RenderCamera: sealed::Sealed {
    /// `camera.updateMatrixWorld()`, which also refreshes `matrixWorldInverse`.
    fn update_matrix_world(&mut self);
    /// `camera.projectionMatrix`.
    fn projection_matrix(&self) -> Matrix4;
    /// `camera.projectionMatrixInverse`, kept current by
    /// `update_projection_matrix()` on both cameras.
    fn projection_matrix_inverse(&self) -> Matrix4;
    /// `camera.matrixWorldInverse` — the view matrix.
    fn matrix_world_inverse(&self) -> Matrix4;
    /// `camera.coordinateSystem`.
    fn coordinate_system(&self) -> CoordinateSystem;
    /// `camera.reversedDepth` — whether the projection puts the near plane at
    /// depth 1 and the far plane at 0.
    fn reversed_depth(&self) -> bool;
    /// `Renderer._updateCamera()`'s reversed-depth half: set
    /// `camera._reversedDepth` and rebuild the projection, on an
    /// [`ArrayCamera`]'s sub-cameras too. A camera stays reversed once a
    /// renderer has reversed it, as three's does.
    #[doc(hidden)]
    fn use_reversed_depth(&mut self);
    /// `camera.matrixWorld`.
    fn matrix_world(&self) -> Matrix4;
    /// `camera.layers`.
    fn layers(&self) -> Layers;
    /// `camera.id` — the key `ReflectorBaseNode`'s `virtualCameras` map is
    /// held on.
    fn id(&self) -> u32;
    /// `camera.far` — the sort key scale `BatchedMesh`' custom sort uses.
    fn far(&self) -> f64;
    /// `camera.near` — `LineSegments2`' screen-space raycast clips to it.
    fn near(&self) -> f64;
    /// `camera.zoom`, which `LOD.update()` divides the distance by.
    fn zoom(&self) -> f64;
    /// `camera.setViewOffset( fullWidth, fullHeight, x, y, width, height )`,
    /// which both of three's cameras implement and `updateProjectionMatrix()`s
    /// through. On the trait so a render-pipeline hook or a pass node can
    /// jitter whichever camera it was handed (TRAA's
    /// `OnBeforeRenderPipeline`, issue #154 decision 3).
    fn set_view_offset(
        &mut self,
        full_width: f64,
        full_height: f64,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    );
    /// `camera.clearViewOffset()`.
    fn clear_view_offset(&mut self);
    /// `camera.isPerspectiveCamera`.
    fn is_perspective_camera(&self) -> bool {
        false
    }
    /// `camera.isOrthographicCamera`.
    fn is_orthographic_camera(&self) -> bool {
        false
    }
    /// `camera.isArrayCamera ? camera.cameras : []` — the sub-cameras one
    /// render draws through, each into its own viewport. Empty for every
    /// camera but an [`ArrayCamera`].
    fn sub_cameras(&self) -> &[PerspectiveCamera] {
        &[]
    }
    /// `camera.perCameraFrustumCulled` — whether objects are culled per
    /// sub-camera as well. `false` for every camera but an [`ArrayCamera`].
    fn per_camera_frustum_culled(&self) -> bool {
        false
    }
    /// The camera as a scene-graph object — `Camera extends Object3D` — for
    /// what needs the object itself rather than a copy of its matrices
    /// (`CameraHelper`'s `this.matrix = camera.matrixWorld`). `None` for a
    /// camera the port keeps outside the graph (`OrthographicCamera`).
    fn node(&self) -> Option<&crate::core::ObjectRef> {
        None
    }
    /// `camera.matrixWorldAutoUpdate`.
    fn matrix_world_auto_update(&self) -> bool;
}

impl RenderCamera for PerspectiveCamera {
    fn node(&self) -> Option<&crate::core::ObjectRef> {
        Some(&self.node)
    }
    fn set_view_offset(
        &mut self,
        full_width: f64,
        full_height: f64,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.set_view_offset(full_width, full_height, x, y, width, height);
    }
    fn clear_view_offset(&mut self) {
        self.clear_view_offset();
    }
    fn far(&self) -> f64 {
        self.far
    }
    fn zoom(&self) -> f64 {
        self.zoom
    }
    fn near(&self) -> f64 {
        self.near
    }
    fn is_perspective_camera(&self) -> bool {
        true
    }
    fn update_matrix_world(&mut self) {
        self.update_matrix_world();
    }
    fn projection_matrix(&self) -> Matrix4 {
        self.projection_matrix
    }
    fn projection_matrix_inverse(&self) -> Matrix4 {
        self.projection_matrix_inverse
    }
    fn matrix_world_inverse(&self) -> Matrix4 {
        self.matrix_world_inverse
    }
    fn coordinate_system(&self) -> CoordinateSystem {
        self.coordinate_system
    }
    fn reversed_depth(&self) -> bool {
        self.reversed_depth
    }
    fn use_reversed_depth(&mut self) {
        if !self.reversed_depth {
            self.reversed_depth = true;
            self.update_projection_matrix();
        }
    }
    fn matrix_world(&self) -> Matrix4 {
        self.node.borrow().matrix_world
    }
    fn layers(&self) -> Layers {
        self.node.borrow().layers
    }
    fn id(&self) -> u32 {
        self.node.borrow().id
    }
    fn matrix_world_auto_update(&self) -> bool {
        self.node.borrow().matrix_world_auto_update
    }
}

impl RenderCamera for OrthographicCamera {
    fn set_view_offset(
        &mut self,
        full_width: f64,
        full_height: f64,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.set_view_offset(full_width, full_height, x, y, width, height);
    }
    fn clear_view_offset(&mut self) {
        self.clear_view_offset();
    }
    fn far(&self) -> f64 {
        self.far
    }
    fn zoom(&self) -> f64 {
        self.zoom
    }
    fn near(&self) -> f64 {
        self.near
    }
    fn is_orthographic_camera(&self) -> bool {
        true
    }
    fn update_matrix_world(&mut self) {
        self.update_matrix_world();
    }
    fn projection_matrix(&self) -> Matrix4 {
        self.projection_matrix
    }
    fn projection_matrix_inverse(&self) -> Matrix4 {
        self.projection_matrix_inverse
    }
    fn matrix_world_inverse(&self) -> Matrix4 {
        self.matrix_world_inverse
    }
    fn coordinate_system(&self) -> CoordinateSystem {
        self.coordinate_system
    }
    fn reversed_depth(&self) -> bool {
        self.reversed_depth
    }
    fn use_reversed_depth(&mut self) {
        if !self.reversed_depth {
            self.reversed_depth = true;
            self.update_projection_matrix();
        }
    }
    fn matrix_world(&self) -> Matrix4 {
        self.object.matrix_world
    }
    fn layers(&self) -> Layers {
        self.object.layers
    }
    fn id(&self) -> u32 {
        self.object.id
    }
    fn matrix_world_auto_update(&self) -> bool {
        self.object.matrix_world_auto_update
    }
}

/// `Camera.updateMatrixWorld()`'s view-matrix step (`src/cameras/Camera.js`):
/// excludes scale from `matrixWorldInverse` so scaled camera nodes stay glTF
/// conformant.
pub(crate) fn camera_matrix_world_inverse(matrix_world: &Matrix4) -> Matrix4 {
    let mut position = Vector3::ZERO;
    let mut quaternion = Quaternion::default();
    let mut scale = Vector3::ZERO;
    matrix_world.decompose(&mut position, &mut quaternion, &mut scale);

    let mut inverse = if scale.x == 1.0 && scale.y == 1.0 && scale.z == 1.0 {
        *matrix_world
    } else {
        let mut unscaled = Matrix4::identity();
        unscaled.compose(&position, &quaternion, &Vector3::new(1.0, 1.0, 1.0));
        unscaled
    };
    inverse.invert();
    inverse
}

/// The `matrixWorldInverse` that `Camera.updateMatrixWorld()` and
/// `updateWorldMatrix()` derive from `matrixWorld`. As glTF asks, a camera's
/// scale is left out of its view matrix.
pub(crate) fn view_matrix(matrix_world: &Matrix4) -> Matrix4 {
    let one = Vector3::new(1.0, 1.0, 1.0);
    let (mut position, mut scale) = (Vector3::ZERO, Vector3::ZERO);
    let mut quaternion = Quaternion::default();
    matrix_world.decompose(&mut position, &mut quaternion, &mut scale);

    let mut view = *matrix_world;
    if scale != one {
        view.compose(&position, &quaternion, &one);
    }
    view.invert();
    view
}

impl RenderCamera for crate::loaders::GltfCamera {
    fn node(&self) -> Option<&crate::core::ObjectRef> {
        Some(self.node())
    }
    fn matrix_world_auto_update(&self) -> bool {
        self.node().borrow().matrix_world_auto_update
    }
    fn set_view_offset(
        &mut self,
        full_width: f64,
        full_height: f64,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        match self {
            Self::Perspective(camera) => {
                camera.set_view_offset(full_width, full_height, x, y, width, height)
            }
            Self::Orthographic { camera, .. } => {
                camera.set_view_offset(full_width, full_height, x, y, width, height)
            }
        }
    }
    fn clear_view_offset(&mut self) {
        match self {
            Self::Perspective(camera) => camera.clear_view_offset(),
            Self::Orthographic { camera, .. } => camera.clear_view_offset(),
        }
    }
    fn far(&self) -> f64 {
        match self {
            Self::Perspective(camera) => camera.far,
            Self::Orthographic { camera, .. } => camera.far,
        }
    }
    fn zoom(&self) -> f64 {
        match self {
            Self::Perspective(camera) => camera.zoom,
            Self::Orthographic { camera, .. } => camera.zoom,
        }
    }
    fn near(&self) -> f64 {
        match self {
            Self::Perspective(camera) => camera.near,
            Self::Orthographic { camera, .. } => camera.near,
        }
    }
    fn is_perspective_camera(&self) -> bool {
        matches!(self, Self::Perspective(_))
    }
    fn is_orthographic_camera(&self) -> bool {
        matches!(self, Self::Orthographic { .. })
    }
    fn update_matrix_world(&mut self) {
        self.update_matrix_world();
    }
    fn projection_matrix(&self) -> Matrix4 {
        match self {
            Self::Perspective(camera) => camera.projection_matrix,
            Self::Orthographic { camera, .. } => camera.projection_matrix,
        }
    }
    fn projection_matrix_inverse(&self) -> Matrix4 {
        match self {
            Self::Perspective(camera) => camera.projection_matrix_inverse,
            Self::Orthographic { camera, .. } => camera.projection_matrix_inverse,
        }
    }
    fn matrix_world_inverse(&self) -> Matrix4 {
        match self {
            Self::Perspective(camera) => camera.matrix_world_inverse,
            Self::Orthographic { camera, .. } => camera.matrix_world_inverse,
        }
    }
    fn coordinate_system(&self) -> CoordinateSystem {
        match self {
            Self::Perspective(camera) => camera.coordinate_system,
            Self::Orthographic { camera, .. } => camera.coordinate_system,
        }
    }
    fn reversed_depth(&self) -> bool {
        match self {
            Self::Perspective(camera) => camera.reversed_depth,
            Self::Orthographic { camera, .. } => camera.reversed_depth,
        }
    }
    fn use_reversed_depth(&mut self) {
        match self {
            Self::Perspective(camera) => RenderCamera::use_reversed_depth(camera.as_mut()),
            Self::Orthographic { camera, .. } => RenderCamera::use_reversed_depth(camera.as_mut()),
        }
    }
    fn matrix_world(&self) -> Matrix4 {
        self.node().borrow().matrix_world
    }
    fn layers(&self) -> Layers {
        self.node().borrow().layers
    }
    fn id(&self) -> u32 {
        self.node().borrow().id
    }
}

/// The camera's world basis, for [`PerspectiveCamera::fit`] and
/// [`OrthographicCamera::fit`]: the x and y columns of `matrix_world`, and
/// *minus* its z column, which is the direction a camera looks along. All three
/// are normalised, so a scaled camera node still gives a unit basis.
fn view_basis(matrix_world: &Matrix4) -> (Vector3, Vector3, Vector3) {
    let mut right = Vector3::ZERO;
    let mut up = Vector3::ZERO;
    let mut forward = Vector3::ZERO;
    matrix_world.extract_basis(&mut right, &mut up, &mut forward);

    right.normalize();
    up.normalize();
    forward.normalize().negate();

    (right, up, forward)
}

/// The box's eight corners as offsets from its centre, resolved in a camera
/// basis: `x` is the offset along `right`, `y` along `up`, `z` along `forward`
/// — that is, how much deeper than the centre the corner lies.
fn corner_offsets(box_: &Box3, right: &Vector3, up: &Vector3, forward: &Vector3) -> [Vector3; 8] {
    let center = box_.get_center();
    let mut offsets = [Vector3::ZERO; 8];

    for (i, offset) in offsets.iter_mut().enumerate() {
        // The same binary pattern `Box3::apply_matrix4()` uses.
        let corner = Vector3::new(
            if i & 4 == 0 { box_.min.x } else { box_.max.x },
            if i & 2 == 0 { box_.min.y } else { box_.max.y },
            if i & 1 == 0 { box_.min.z } else { box_.max.z },
        );

        let mut d = Vector3::ZERO;
        d.sub_vectors(&corner, &center);

        offset.set(d.dot(right), d.dot(up), d.dot(forward));
    }

    offsets
}
