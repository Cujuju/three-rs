//! Port of `three.js/examples/jsm/helpers/LightProbeHelperGPU.js`, which r188
//! reduced to a stub when it removed `LightProbe` from the renderers.

use std::rc::Rc;

use crate::core::{BufferGeometry, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::objects::Mesh;
use crate::utils::warn_once;

/// `class LightProbeHelper extends Mesh`. It used to draw a sphere shaded by
/// a probe's irradiance; since three.js r188 it is an empty, invisible mesh
/// that keeps the two fields.
#[deprecated(
    note = "three.js r188 removed `LightProbeHelper`; it draws nothing, as does the `LightProbe` \
            it stood for"
)]
pub struct LightProbeHelper {
    /// The `Mesh` itself, `visible = false`.
    pub node: ObjectRef,
    /// `this.lightProbe`.
    pub light_probe: ObjectRef,
    /// `this.size`.
    pub size: f64,
}

#[allow(deprecated)] // the deprecated type's own methods
impl LightProbeHelper {
    /// `new LightProbeHelper( lightProbe, size = 1 )`.
    pub fn new(light_probe: &ObjectRef, size: f64) -> Self {
        warn_once(
            "LightProbeHelper: \"LightProbeHelper\" has been removed. Use \
             \"LightProbeGridHelper\" instead.",
        );

        // `super()` — `Mesh`'s own default geometry and material.
        let node = Mesh::new(Rc::new(BufferGeometry::new()), MeshBasicNodeMaterial::new());
        {
            let mut object = node.borrow_mut();
            object.object_type = "LightProbeHelper";
            object.visible = false;
        }

        Self {
            node,
            light_probe: light_probe.clone(),
            size,
        }
    }
}
