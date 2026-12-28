//! Ports of `three.js/src/lights`: `Light`, the light types this port
//! uses, `RectAreaLightNode`'s tables, the `LightShadow` family and `PointShadowNode`.

mod ies_spot_light;
mod light;
mod light_object;
mod light_probe_grid_node;
mod light_shadow;
pub(crate) mod point_shadow;
mod rect_area_light_node;
mod shadow_base_node;
mod shadow_filter;
mod sun_light_shadow;

pub use ies_spot_light::{IesMap, IesSpotLight};
pub use light::Light;
pub(crate) use light_object::light_probe_grid;
#[allow(deprecated)] // still exported, as three.js r188 still exports it
pub use light_object::LightProbe;
pub use light_object::{
    AmbientLight, DirectionalLight, HemisphereLight, LightColorContext, LightColorNode, LightKind,
    LightObject, PointLight, ProjectorLight, RectAreaLight, SpotLight, SunLight,
};
pub(crate) use light_probe_grid_node::LightProbeGridState;
pub use light_probe_grid_node::{evaluate_grid_irradiance, LightProbeGridNode, ATLAS_PADDING};
pub use light_shadow::{LightShadow, ShadowCamera};
pub use point_shadow::{basic_point_shadow_filter, point_shadow_filter};
pub(crate) use point_shadow::{point_shadow, point_shadow_filtered, CUBE_DIRECTIONS, CUBE_UPS};
pub use rect_area_light_node::{LtcPair, LtcTextures, RectAreaLightNode};
pub(crate) use shadow_base_node::PlanarShadow;
pub use shadow_base_node::{ShadowBaseNode, ShadowReferences, ShadowSetup};
pub use shadow_filter::{
    basic_shadow_filter, pcf_shadow_filter, vsm_pass_horizontal, vsm_pass_vertical,
    vsm_shadow_filter, ShadowFilter, ShadowFilterFn, ShadowFilterInputs, ShadowFilterMap,
    ShadowMapType,
};
pub use sun_light_shadow::SunCascades;
pub(crate) use sun_light_shadow::CASCADE_COUNT;
