//! The module state of `three.js/src/nodes/lighting/RectAreaLightNode.js`:
//! the LTC lookup tables. The node's uniforms are
//! `LightObject::half_axes()`, and what it hands the lighting model is built
//! in `src/materials/phong.rs` with the other light nodes.

use std::cell::RefCell;

use crate::textures::Texture;

/// `RectAreaLightTexturesLib` as `RectAreaLightNode` reads it: the two 64×64
/// linearly-transformed-cosine tables, each as `FloatType` and as
/// `HalfFloatType`. [`crate::addons::lights::RectAreaLightTexturesLib`]
/// builds it.
#[derive(Clone, Debug)]
pub struct LtcTextures {
    /// `LTC_HALF_1`.
    pub half_1: Texture,
    /// `LTC_HALF_2`.
    pub half_2: Texture,
    /// `LTC_FLOAT_1`.
    pub float_1: Texture,
    /// `LTC_FLOAT_2`.
    pub float_2: Texture,
}

impl LtcTextures {
    /// `setupDirectRectArea()`'s pick: the float pair where
    /// `builder.isAvailable( 'float32Filterable' )`, else the half pair.
    pub(crate) fn pair(&self, float32_filterable: bool) -> LtcPair {
        let (ltc_1, ltc_2) = if float32_filterable {
            (&self.float_1, &self.float_2)
        } else {
            (&self.half_1, &self.half_2)
        };
        LtcPair {
            ltc_1: ltc_1.clone(),
            ltc_2: ltc_2.clone(),
        }
    }
}

/// `setupDirectRectArea()`'s `ltc_1` and `ltc_2`: the pair one device
/// samples. Hashed by texture identity, as a program's textures are.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct LtcPair {
    /// The inverse LTC matrix table.
    pub ltc_1: Texture,
    /// The LTC magnitude and Fresnel table.
    pub ltc_2: Texture,
}

impl std::hash::Hash for LtcPair {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.ltc_1.id().hash(state);
        self.ltc_2.id().hash(state);
    }
}

thread_local! {
    /// `let _ltcLib = null;`
    static LTC: RefCell<Option<LtcTextures>> = const { RefCell::new(None) };
}

/// `class RectAreaLightNode`, for its one static.
pub struct RectAreaLightNode;

impl RectAreaLightNode {
    /// `RectAreaLightNode.setLTC( ltc )` — the tables every
    /// [`RectAreaLight`](super::RectAreaLight) drawn by this thread is
    /// evaluated with. Call it before the first render that has one:
    ///
    /// ```
    /// use three_rs::addons::lights::RectAreaLightTexturesLib;
    /// use three_rs::lights::RectAreaLightNode;
    ///
    /// RectAreaLightNode::set_ltc(RectAreaLightTexturesLib::init());
    /// ```
    ///
    /// Without it three throws while building the material; here the light is
    /// skipped with a warning.
    pub fn set_ltc(ltc: LtcTextures) {
        LTC.with(|cell| *cell.borrow_mut() = Some(ltc));
    }

    /// The pair a renderer samples, or `None` before [`set_ltc`](Self::set_ltc).
    pub(crate) fn ltc(float32_filterable: bool) -> Option<LtcPair> {
        LTC.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|ltc| ltc.pair(float32_filterable))
        })
    }
}
