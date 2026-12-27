//! Port of `three.js/src/renderers/common/BundleGroup.js`.

use crate::core::object_ref::ObjectRef;
use crate::core::Object3D;
use crate::objects::Payload;

/// `BundleGroup` — a `Group` whose descendants the renderer records once into
/// a WebGPU render bundle and replays after the pass's other draws.
///
/// What is recorded is fixed until [`set_needs_update`](Self::set_needs_update):
/// an object added, removed or hidden below the group since is not looked at,
/// and nothing below it is frustum culled. The node is an `Object3D` with
/// `type = 'BundleGroup'`, `isGroup = true` and
/// [`is_static`](Object3D::is_static) on, which is `BundleGroup.static`: while
/// it is on, the transforms and material settings below the group are not
/// looked at either. Turn it off for a bundle with moving objects.
///
/// Only drawables belong in a bundle. As in three.js, a light below the group
/// does not light the scene, and a bundle group below another is not drawn.
#[derive(Clone, Debug, Default)]
pub struct BundleGroup {
    version: u32,
}

impl BundleGroup {
    /// `new BundleGroup()`, as a scene-graph [`ObjectRef`].
    #[allow(clippy::new_ret_no_self)] // Mirrors three.js's constructor, like every other object here.
    pub fn new() -> ObjectRef {
        let mut object = Object3D {
            object_type: "BundleGroup",
            is_group: true,
            is_static: true,
            ..Default::default()
        };
        object.payload = Payload::BundleGroup(Self::default());
        object.into_node()
    }

    /// `BundleGroup.version`.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// `bundleGroup.needsUpdate = true`: the group has changed and is walked
    /// and recorded again.
    pub fn set_needs_update(&mut self) {
        self.version = self.version.wrapping_add(1);
    }
}
