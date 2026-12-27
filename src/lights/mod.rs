//! Ports of `three.js/src/lights`: `Light`, the light types this port
//! uses, `RectAreaLightNode`'s tables, the `LightShadow` family and `PointShadowNode`.

mod ies_spot_light;
mod light;
mod light_object;
mod light_shadow;
pub(crate) mod point_shadow;
mod rect_area_light_node;
mod shadow_filter;

pub use ies_spot_light::{IesMap, IesSpotLight};
pub use light::Light;
#[allow(deprecated)] // still exported, as three.js r188 still exports it
pub use light_object::LightProbe;
pub use light_object::{
    AmbientLight, DirectionalLight, HemisphereLight, LightKind, LightObject, PointLight,
    RectAreaLight, SpotLight,
};
pub use light_shadow::{LightShadow, ShadowCamera};
pub use point_shadow::{basic_point_shadow_filter, point_shadow_filter};
pub(crate) use point_shadow::{point_shadow, point_shadow_filtered, CUBE_DIRECTIONS, CUBE_UPS};
pub use rect_area_light_node::{LtcPair, LtcTextures, RectAreaLightNode};
pub use shadow_filter::{
    basic_shadow_filter, pcf_shadow_filter, vsm_pass_horizontal, vsm_pass_vertical,
    vsm_shadow_filter, ShadowFilter, ShadowFilterFn, ShadowFilterInputs, ShadowFilterMap,
    ShadowMapType,
};
