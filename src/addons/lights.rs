//! Ports of `three.js/examples/jsm/lights/`: [`SunLight`],
//! `RectAreaLightTexturesLib.js`, and `LightProbeGenerator.js`, which r188
//! reduced to stubs when it removed `LightProbe` from the renderers.

use crate::core::ObjectRef;
use crate::error::Error;
use crate::extras::to_half_float;
#[allow(deprecated)] // the generator still returns one, as three.js' does
use crate::lights::LightProbe;
use crate::lights::LtcTextures;
use crate::math::SphericalHarmonics3;
use crate::renderer::Renderer;
use crate::textures::{CubeTexture, MinFilter, Texture};
use crate::utils::warn_once;

pub use crate::lights::SunLight;

/// `class LightProbeGenerator`. It used to project an environment cube onto
/// spherical harmonics; since three.js r188 both methods warn and return an
/// empty [`LightProbe`].
#[deprecated(
    note = "three.js r188 removed `LightProbeGenerator`; use `Scene::environment` instead"
)]
pub struct LightProbeGenerator;

/// Both methods' body: `warnOnce( … ); return new LightProbe();`.
#[allow(deprecated)]
fn removed() -> ObjectRef {
    warn_once(
        "LightProbeGenerator: \"LightProbeGenerator\" has been removed. Use \"LightProbeGrid\" or \
         \"Scene.environment\" instead.",
    );
    LightProbe::new(SphericalHarmonics3::default(), 1.0)
}

#[allow(deprecated)] // the deprecated type's own methods
impl LightProbeGenerator {
    /// `LightProbeGenerator.fromCubeTexture()` — a new, empty [`LightProbe`].
    /// The cube is not read.
    ///
    /// # Errors
    ///
    /// Never; the signature is the one the working generator had.
    pub fn from_cube_texture(_cube_texture: &CubeTexture) -> Result<ObjectRef, Error> {
        Ok(removed())
    }

    /// `LightProbeGenerator.fromCubeRenderTarget()` — a new, empty
    /// [`LightProbe`]. Nothing is read back.
    ///
    /// # Errors
    ///
    /// Never; the signature is the one the working generator had.
    pub async fn from_cube_render_target_async(
        _renderer: &mut Renderer,
        _cube_render_target: &CubeTexture,
    ) -> Result<ObjectRef, Error> {
        Ok(removed())
    }

    /// [`from_cube_render_target_async`](Self::from_cube_render_target_async)
    /// without the `async`.
    ///
    /// # Errors
    ///
    /// Never; the signature is the one the working generator had.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_cube_render_target(
        _renderer: &mut Renderer,
        _cube_render_target: &CubeTexture,
    ) -> Result<ObjectRef, Error> {
        Ok(removed())
    }
}

/// `LTC_MAT_1` and `LTC_MAT_2` as `Float32Array`s, little endian: the output of
/// `tools/ltc_tables.mjs` over the pinned checkout.
const LTC_MAT_1: &[u8] = include_bytes!("rect_area_light_ltc_1.bin");
/// See [`LTC_MAT_1`].
const LTC_MAT_2: &[u8] = include_bytes!("rect_area_light_ltc_2.bin");

/// `class RectAreaLightTexturesLib` — the lookup tables a
/// [`RectAreaLight`](crate::lights::RectAreaLight) needs, from Heitz, Dupuy,
/// Hill and Neubelt's "Real-Time Polygonal-Light Shading with Linearly
/// Transformed Cosines".
pub struct RectAreaLightTexturesLib;

impl RectAreaLightTexturesLib {
    /// `RectAreaLightTexturesLib.init()`: the four `DataTexture`s, for
    /// [`RectAreaLightNode::set_ltc`](crate::lights::RectAreaLightNode::set_ltc).
    /// Three keeps them on the class; here the caller has them.
    pub fn init() -> LtcTextures {
        let tables = [LTC_MAT_1, LTC_MAT_2].map(|bytes| -> Vec<f32> {
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect()
        });
        // `LinearFilter, NearestFilter`: the mag filter is `DataTexture`'s
        // from these constructors, the min filter is not.
        let nearest = |texture: Texture| {
            texture.set_min_filter(MinFilter::Nearest);
            texture
        };
        let float = |table: &[f32]| nearest(Texture::data_rgba32float(64, 64, table));
        let half = |table: &[f32]| {
            let table: Vec<u16> = table.iter().map(|v| to_half_float(f64::from(*v))).collect();
            nearest(Texture::data_rgba16float(64, 64, &table))
        };
        LtcTextures {
            half_1: half(&tables[0]),
            half_2: half(&tables[1]),
            float_1: float(&tables[0]),
            float_2: float(&tables[1]),
        }
    }
}
