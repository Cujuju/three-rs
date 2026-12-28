//! Port of `three.js/examples/jsm/lighting/DynamicLighting.js` and
//! `three.js/examples/jsm/tsl/lighting/DynamicLightsNode.js`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::core::{ObjectRef, WeakObjectRef};
use crate::lights::{LightKind, LightObject};
use crate::objects::Scene;
use crate::utils::warn_once;

use super::LightDataNode;

/// [`DynamicLighting`]'s options: how many lights of each kind its uniform
/// arrays hold. Ambient lights have no maximum, as they are summed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicLightingOptions {
    /// `options.maxDirectionalLights`.
    pub max_directional_lights: usize,
    /// `options.maxPointLights`.
    pub max_point_lights: usize,
    /// `options.maxSpotLights`.
    pub max_spot_lights: usize,
    /// `options.maxHemisphereLights`.
    pub max_hemisphere_lights: usize,
}

impl Default for DynamicLightingOptions {
    fn default() -> Self {
        Self {
            max_directional_lights: 8,
            max_point_lights: 16,
            max_spot_lights: 16,
            max_hemisphere_lights: 4,
        }
    }
}

impl DynamicLightingOptions {
    /// `_lightTypeToMaxProp`: 0 for the ambient lights, which have none.
    fn max_count(&self, kind: LightKind) -> usize {
        match kind {
            LightKind::Directional => self.max_directional_lights,
            LightKind::Point => self.max_point_lights,
            LightKind::Spot => self.max_spot_lights,
            LightKind::Hemisphere => self.max_hemisphere_lights,
            _ => 0,
        }
    }
}

/// A lighting implementation that batches the supported analytic lights into
/// uniform arrays, so that a change in the number of lights does not recompile
/// materials.
///
/// ```no_run
/// use three_rs::addons::lighting::{DynamicLighting, DynamicLightingOptions};
/// # let mut renderer = three_rs::Renderer::new(Default::default()).unwrap();
/// renderer.lighting = Some(DynamicLighting::new(DynamicLightingOptions {
///     max_point_lights: 64,
///     ..Default::default()
/// }));
/// ```
///
/// Ambient, directional, point, spot and hemisphere lights are batched. A
/// light that casts a shadow, a spot light with a `map` or a `color_node`, and
/// every other kind of light keeps a node of its own, and still costs a
/// program when it is added. So does the first light of a kind in a scene.
///
/// A material with a light list of its own (`lights_node`) is not affected.
#[derive(Default)]
pub struct DynamicLighting {
    options: DynamicLightingOptions,
    /// `this._nodes`: each scene's `DynamicLightsNode._dataNodes`, keyed on
    /// the scene's id. The reference drops the entry with the scene.
    nodes: RefCell<HashMap<u32, (WeakObjectRef, DataNodes)>>,
}

/// In the order their first light was seen.
type DataNodes = Vec<Rc<LightDataNode>>;

impl fmt::Debug for DynamicLighting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynamicLighting")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// `canBatchLight( light )`.
fn can_batch_light(casts_shadow: bool, light: &LightObject) -> bool {
    // `_lightClassToType.has( light.constructor )`: an `IESSpotLight` is a
    // class of its own.
    let batched_class = match light.kind {
        LightKind::Ambient | LightKind::Directional | LightKind::Point | LightKind::Hemisphere => {
            true
        }
        // `isSpecialSpotLight( light )`.
        LightKind::Spot => {
            light.ies_map.is_none() && light.map.is_none() && light.color_node.is_none()
        }
        _ => false,
    };
    batched_class && !casts_shadow
}

/// The class name that starts the data node's warning.
fn data_node_name(kind: LightKind) -> &'static str {
    match kind {
        LightKind::Directional => "DirectionalLightDataNode",
        LightKind::Point => "PointLightDataNode",
        LightKind::Spot => "SpotLightDataNode",
        LightKind::Hemisphere => "HemisphereLightDataNode",
        _ => "AmbientLightDataNode",
    }
}

impl DynamicLighting {
    /// `new DynamicLighting( options )`.
    pub fn new(options: DynamicLightingOptions) -> Self {
        Self {
            options,
            nodes: RefCell::default(),
        }
    }

    /// `this.options`.
    pub fn options(&self) -> DynamicLightingOptions {
        self.options
    }

    /// `getNode( scene ).setLights( lights )`: takes the lights to batch out of
    /// `lights` and returns them, in the order they were in, with the scene's
    /// data nodes. A data node stays when its last light has gone, so that the
    /// next one costs nothing either.
    pub(crate) fn set_lights(
        &self,
        scene: &Scene,
        lights: &mut Vec<ObjectRef>,
    ) -> (Vec<ObjectRef>, DataNodes) {
        let (batched, builtin): (Vec<_>, Vec<_>) = lights.drain(..).partition(|light| {
            let object = light.borrow();
            object
                .light()
                .is_some_and(|light| can_batch_light(object.cast_shadow, light))
        });

        let mut nodes = self.nodes.borrow_mut();
        nodes.retain(|_, (scene, _)| scene.upgrade().is_some());
        let id = scene.node.borrow().id;
        let (_, data_nodes) = nodes
            .entry(id)
            .or_insert_with(|| (scene.node.downgrade(), Vec::new()));

        let mut counts: Vec<(LightKind, usize)> = Vec::new();
        for light in &batched {
            let Some(kind) = light.borrow().light().map(|light| light.kind) else {
                continue;
            };
            match counts.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, count)) => *count += 1,
                None => counts.push((kind, 1)),
            }
        }
        for (kind, count) in counts {
            let max_count = self.options.max_count(kind);
            if !data_nodes.iter().any(|node| node.kind() == kind) {
                data_nodes.push(Rc::new(LightDataNode::new(kind, max_count)));
            }
            if kind != LightKind::Ambient && count > max_count {
                warn_once(format!(
                    "{}: {count} lights exceed the configured max of {max_count}. \
                     Excess lights are ignored.",
                    data_node_name(kind)
                ));
            }
        }

        lights.extend(builtin);
        (batched, data_nodes.clone())
    }
}
