//! `three.js/examples/jsm/lights`: [`SunLight`], and `LightProbeGenerator.js`,
//! which r188 reduced to stubs when it removed `LightProbe` from the renderers.

use crate::core::ObjectRef;
use crate::error::Error;
#[allow(deprecated)] // the generator still returns one, as three.js' does
use crate::lights::LightProbe;
use crate::math::SphericalHarmonics3;
use crate::renderer::Renderer;
use crate::textures::CubeTexture;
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
