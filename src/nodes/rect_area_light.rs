//! Port of `three.js/src/nodes/lighting/RectAreaLightNode.js`.

use std::cell::{Cell, RefCell};

use crate::addons::lights::RectAreaLightTexturesLib;
use crate::materials::lighting_model::{DirectRectAreaLightData, ReflectedLight};
use crate::nodes::tsl::{
    light_color_intensity, light_half_height, light_half_width, light_view_position,
};
use crate::textures::Texture;

thread_local! {
    /// Active LTC library for this thread (`_ltcLib` in three.js).
    static LTC_LIB: RefCell<Option<RectAreaLightTexturesLib>> = const { RefCell::new(None) };
    /// Bumped whenever [`RectAreaLightNode::set_ltc`] swaps in different
    /// texture handles so cached programs rebuild with the new bindings.
    static LTC_VERSION: Cell<u64> = const { Cell::new(0) };
}

/// `class RectAreaLightNode extends AnalyticLightNode`.
///
/// Manages the active Linearly Transformed Cosines (LTC) BRDF lookup textures
/// and builds the per-light uniforms (`lightColor`, `lightPosition`,
/// `halfWidth`, `halfHeight`) for each
/// [`RectAreaLight`](crate::lights::RectAreaLight).
///
/// Unlike three.js, calling [`set_ltc`](Self::set_ltc) is optional: if none
/// has been set on the current thread, the first `RectAreaLight` setup lazily
/// initialises [`RectAreaLightTexturesLib::init`]. Calling `set_ltc` works
/// line-for-line with three.js code and lets applications supply custom LTC
/// lookup textures.
pub struct RectAreaLightNode;

impl RectAreaLightNode {
    /// `RectAreaLightNode.setLTC( ltc )` — configures the LTC lookup textures
    /// used by `RectAreaLight` draws on this thread.
    pub fn set_ltc(ltc: RectAreaLightTexturesLib) {
        LTC_LIB.with(|cell| {
            let mut slot = cell.borrow_mut();
            let changed = match slot.as_ref() {
                Some(prev) => {
                    prev.ltc_float_1.id() != ltc.ltc_float_1.id()
                        || prev.ltc_float_2.id() != ltc.ltc_float_2.id()
                        || prev.ltc_half_1.id() != ltc.ltc_half_1.id()
                        || prev.ltc_half_2.id() != ltc.ltc_half_2.id()
                }
                None => true,
            };
            *slot = Some(ltc);
            if changed {
                LTC_VERSION.with(|v| v.set(v.get() + 1));
            }
        });
    }

    /// Cache-key generation counter for the installed LTC library.
    pub(crate) fn ltc_version() -> u64 {
        LTC_VERSION.with(Cell::get)
    }

    /// The `( ltc_1, ltc_2 )` pair for `float32_filterable`
    /// (`builder.isAvailable( 'float32Filterable' )`), lazily populating the
    /// default [`RectAreaLightTexturesLib::init`] if [`set_ltc`](Self::set_ltc)
    /// has not been called.
    pub(crate) fn ltc_textures(float32_filterable: bool) -> (Texture, Texture) {
        LTC_LIB.with(|cell| {
            let mut slot = cell.borrow_mut();
            let lib = slot.get_or_insert_with(RectAreaLightTexturesLib::init);
            if float32_filterable {
                (lib.ltc_float_1.clone(), lib.ltc_float_2.clone())
            } else {
                (lib.ltc_half_1.clone(), lib.ltc_half_2.clone())
            }
        })
    }

    /// `RectAreaLightNode.setupDirectRectArea( builder )`.
    pub(crate) fn setup_direct_rect_area(
        index: usize,
        float32_filterable: bool,
        reflected_light: ReflectedLight,
    ) -> DirectRectAreaLightData {
        let (ltc_1, ltc_2) = Self::ltc_textures(float32_filterable);
        DirectRectAreaLightData {
            light_color: light_color_intensity(index),
            light_position: light_view_position(index),
            half_width: light_half_width(index),
            half_height: light_half_height(index),
            ltc_1,
            ltc_2,
            reflected_light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_ltc_bumps_version_only_when_handles_change() {
        let default_lib = RectAreaLightTexturesLib::init();
        RectAreaLightNode::set_ltc(default_lib.clone());
        let v0 = RectAreaLightNode::ltc_version();
        // Re-setting the exact same library leaves the version unchanged.
        RectAreaLightNode::set_ltc(default_lib.clone());
        assert_eq!(RectAreaLightNode::ltc_version(), v0);

        let custom = Texture::data_rgba32float(1, 1, &[1.0, 0.0, 0.0, 1.0]);
        let custom_half = Texture::data_rgba16float(1, 1, &[0x3c00, 0, 0, 0x3c00]);
        RectAreaLightNode::set_ltc(RectAreaLightTexturesLib {
            ltc_float_1: custom.clone(),
            ltc_float_2: custom,
            ltc_half_1: custom_half.clone(),
            ltc_half_2: custom_half,
        });
        assert_eq!(RectAreaLightNode::ltc_version(), v0 + 1);

        // Restore built-in tables.
        RectAreaLightNode::set_ltc(default_lib);
        assert_eq!(RectAreaLightNode::ltc_version(), v0 + 2);
    }
}
