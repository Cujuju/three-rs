//! Port of `three.js/src/lights/webgpu/IESSpotLight.js`.

use super::SpotLight;
use crate::core::ObjectRef;
use crate::math::Color;
use crate::textures::Texture;

/// `class IESSpotLight extends SpotLight` — a spot light whose attenuation
/// off its axis is a measured photometric profile.
///
/// Give it the profile [`IesLoader`](crate::loaders::IesLoader) reads:
///
/// ```no_run
/// use three_rs::lights::IesSpotLight;
/// use three_rs::loaders::IesLoader;
/// use three_rs::Color;
///
/// let light = IesSpotLight::new(Color::from_hex(0xff0000), 500.0);
/// let profile = IesLoader::new().load("ies/007cfb11e343e2f42e3b476be4ab684e.ies").unwrap();
/// light.borrow_mut().light_mut().unwrap().ies_map = Some(profile);
/// ```
///
/// The profile replaces the cone: [`angle`](super::LightObject::angle) no
/// longer cuts the light off, but still sets the field of view of its shadow.
/// Without a profile it is a plain [`SpotLight`].
pub struct IesSpotLight;

impl IesSpotLight {
    /// `new IESSpotLight( color, intensity )`, with [`SpotLight::new`]'s
    /// defaults and `iesMap = null`.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        SpotLight::new(color, intensity)
    }
}

/// `IESSpotLight.iesMap` as a program sees it: hashed by texture identity, as
/// a program's textures are.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct IesMap(pub Texture);

impl std::hash::Hash for IesMap {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.id().hash(state);
    }
}
