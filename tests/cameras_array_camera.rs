//! Port of `three.js/test/unit/src/cameras/ArrayCamera.tests.js`, plus the
//! `perCameraFrustumCulled` flag it has no case for.

use three_rs::cameras::{ArrayCamera, PerspectiveCamera, RenderCamera};

#[test]
fn extending() {
    let object = ArrayCamera::new(Vec::new());
    let base: &PerspectiveCamera = &object;
    assert_eq!(base.fov, 50.0, "ArrayCamera extends from PerspectiveCamera");
}

#[test]
fn per_camera_frustum_culled() {
    let mut object = ArrayCamera::new(vec![PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0)]);
    assert!(
        !RenderCamera::per_camera_frustum_culled(&object),
        "off by default"
    );

    object.per_camera_frustum_culled = true;
    assert!(
        RenderCamera::per_camera_frustum_culled(&object),
        "what the renderer reads follows the property"
    );
    assert!(
        !RenderCamera::per_camera_frustum_culled(&PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0)),
        "off for a camera without sub-cameras"
    );
}
