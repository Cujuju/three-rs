//! The `Payload::Light` half of every light: what `AmbientLight`,
//! `PointLight`, `SpotLight`, `DirectionalLight`, `HemisphereLight`,
//! `LightProbe` and `RectAreaLight` add to `Object3D`.
//!
//! One struct covers all seven because the renderer's light list is uniform —
//! `LightsNode.setupLights()` switches on the light's type, which `kind`
//! records.

use std::cell::Cell;
use std::rc::Rc;

use super::{Light, LightShadow};
use crate::core::{Object3D, ObjectRef};
use crate::materials::spot_light::SpotLightMaps;
use crate::math::{Color, Matrix4, SphericalHarmonics3, Vector3};
use crate::nodes::NodeRef;
use crate::objects::Payload;
use crate::textures::Texture;

/// Which `Light` subclass this is. `LightsNode` sorts and sets up lights by
/// type, and the node graph differs per type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum LightKind {
    /// `AmbientLight`.
    Ambient,
    /// `PointLight`.
    Point,
    /// `SpotLight`.
    Spot,
    /// `IESSpotLight` — a `SpotLight` whose cone falloff is an IES profile.
    IesSpot,
    /// `ProjectorLight` — a `SpotLight` that lights a rectangular frame.
    Projector,
    /// `DirectionalLight`.
    Directional,
    /// `HemisphereLight`.
    Hemisphere,
    /// `LightProbe` — irradiance from nine spherical-harmonic coefficients,
    /// added to `irradiance` like an ambient light and never a direct term.
    Probe,
    /// `RectAreaLight` — uniform rectangular area light evaluated with
    /// Linearly Transformed Cosines (LTC) on PBR materials.
    RectArea,
}

impl LightKind {
    /// `light.isSpotLight` — `SpotLight` and its two subclasses.
    pub fn is_spot(self) -> bool {
        matches!(
            self,
            LightKind::Spot | LightKind::IesSpot | LightKind::Projector
        )
    }
}

/// `spotLight.colorNode` — a TSL function from the light's projection
/// coordinate (a `vec3`: uv, then depth) to the colour projected there.
#[derive(Clone)]
pub struct SpotLightColorNode {
    id: u64,
    function: Rc<dyn Fn(NodeRef) -> NodeRef>,
}

impl SpotLightColorNode {
    /// `spotLight.colorNode = Fn( ( [ coord ] ) => … )`. Each call makes a
    /// distinct node, so build it once and clone it to share programs.
    pub fn new(function: impl Fn(NodeRef) -> NodeRef + 'static) -> Self {
        thread_local! {
            static NEXT_ID: Cell<u64> = const { Cell::new(0) };
        }
        Self {
            id: NEXT_ID.replace(NEXT_ID.get() + 1),
            function: Rc::new(function),
        }
    }

    /// What the program cache keys on: never reused, unlike an address.
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn call(&self, coord: NodeRef) -> NodeRef {
        (self.function)(coord)
    }
}

impl std::fmt::Debug for SpotLightColorNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SpotLightColorNode").field(&self.id).finish()
    }
}

/// `class <X>Light extends Light extends Object3D`, minus the `Object3D` half
/// (which is the scene-graph [`ObjectRef`] carrying this as a [`Payload`]).
pub struct LightObject {
    /// The `color`/`intensity` state common to every light kind.
    pub light: Light,
    /// Which `Light` subclass this is.
    pub kind: LightKind,
    /// `PointLight.distance` / `SpotLight.distance` — the cutoff distance, `0`
    /// meaning no cutoff. The shader calls it `cutoffDistance`.
    pub distance: f64,
    /// `PointLight.decay` / `SpotLight.decay`, default 2.
    pub decay: f64,
    /// `SpotLight.angle`, in radians.
    pub angle: f64,
    /// `SpotLight.penumbra`.
    pub penumbra: f64,
    /// `SpotLight.map` — a texture the light projects, tinting its colour.
    pub map: Option<Texture>,
    /// `spotLight.colorNode` — projected instead of [`map`](Self::map) when
    /// set. Ad hoc in three, so `copy()` and [`Clone`] do not carry it.
    pub color_node: Option<SpotLightColorNode>,
    /// `IESSpotLight.iesMap` — the normalised intensity profile: x is the
    /// tilt from 0 to 180 degrees, y the twist around the light's axis.
    pub ies_map: Option<Texture>,
    /// `ProjectorLight.aspect` — the frame's aspect ratio; `None` takes the
    /// map's, or 1 with no map.
    pub aspect: Option<f64>,
    /// `HemisphereLight.groundColor`.
    pub ground_color: Color,
    /// `LightProbe.sh` — the probe's irradiance as order-2 spherical
    /// harmonics. All zero, and unread, on every other kind.
    pub sh: SphericalHarmonics3,
    /// `RectAreaLight.width`, default 10.
    pub width: f64,
    /// `RectAreaLight.height`, default 10.
    pub height: f64,
    /// `SpotLight.target` / `DirectionalLight.target` — an `Object3D` at the
    /// origin by default, never added to the scene, so its `matrixWorld` is
    /// just its local matrix.
    pub target: Option<ObjectRef>,
    /// `Object3D.castShadow`.
    pub cast_shadow: bool,
    /// `light.shadow` — present for the shadow-casting light types. Boxed
    /// because the shadow owns a camera, which owns an `Object3D`, which can
    /// own a light.
    pub shadow: Option<Box<LightShadow>>,
}

/// `SpotLight.copy()` / `DirectionalLight.copy()` clone the target rather
/// than sharing it, because the target is a real `Object3D` with its own
/// transform.
impl Clone for LightObject {
    fn clone(&self) -> Self {
        Self {
            light: self.light.clone(),
            kind: self.kind,
            distance: self.distance,
            decay: self.decay,
            angle: self.angle,
            penumbra: self.penumbra,
            map: self.map.clone(),
            color_node: None,
            ies_map: self.ies_map.clone(),
            aspect: self.aspect,
            ground_color: self.ground_color,
            sh: self.sh,
            width: self.width,
            height: self.height,
            target: self.target.as_ref().map(|t| t.borrow().clone().into_node()),
            cast_shadow: self.cast_shadow,
            shadow: self.shadow.clone(),
        }
    }
}

impl LightObject {
    fn base(kind: LightKind, color: Color, intensity: f64) -> Self {
        Self {
            light: Light::new(color, intensity),
            kind,
            distance: 0.0,
            decay: 2.0,
            angle: std::f64::consts::FRAC_PI_3,
            penumbra: 0.0,
            map: None,
            color_node: None,
            ies_map: None,
            aspect: None,
            ground_color: Color::new(0.0, 0.0, 0.0),
            sh: SphericalHarmonics3::default(),
            width: 10.0,
            height: 10.0,
            target: None,
            cast_shadow: false,
            shadow: None,
        }
    }

    /// `light.color.clone().multiplyScalar( light.intensity )` —
    /// `AnalyticLightNode.update()`'s single `vec3` colour uniform.
    pub(crate) fn color_intensity(&self) -> Color {
        let c = self.light.color;
        let i = self.light.intensity;
        Color::new(c.r * i, c.g * i, c.b * i)
    }

    /// `LightProbeNode.update()`: each coefficient times the intensity,
    /// padded to the `vec4` a `uniformArray()` element occupies.
    pub(crate) fn sh_intensity(&self) -> [[f32; 4]; 9] {
        let i = self.light.intensity;
        self.sh
            .coefficients
            .map(|c| [(c.x * i) as f32, (c.y * i) as f32, (c.z * i) as f32, 0.0])
    }

    /// `cos( light.angle )` — `SpotLightNode.update()`.
    pub(crate) fn cone_cos(&self) -> f64 {
        self.angle.cos()
    }

    /// `cos( light.angle * ( 1 - light.penumbra ) )`, which
    /// `ProjectorLightNode.update()` caps below 1: its shader divides by the
    /// angle, which a full penumbra makes 0.
    pub(crate) fn penumbra_cos(&self) -> f64 {
        const PROJECTOR_MAX_PENUMBRA_COS: f64 = 0.99999;
        let cos = (self.angle * (1.0 - self.penumbra)).cos();
        if self.kind == LightKind::Projector {
            cos.min(PROJECTOR_MAX_PENUMBRA_COS)
        } else {
            cos
        }
    }

    /// `SpotLightShadow.updateMatrices()`'s projection half, after
    /// `ProjectorLightNode.update()` has set `shadow.aspect`. Does nothing for
    /// a light that is not a spot light.
    ///
    /// **Divergence**: three sets the aspect after the frame's shadow maps are
    /// drawn, so a change reaches a cast shadow one frame late there.
    pub(crate) fn update_spot_projection(&mut self, custom: Option<&mut LightShadow>) {
        if !self.kind.is_spot() {
            return;
        }
        let projector_aspect = (self.kind == LightKind::Projector).then(|| {
            self.aspect.unwrap_or_else(|| {
                self.map.as_ref().map_or(1.0, |map| {
                    let (width, height) = map.size();
                    f64::from(width) / f64::from(height)
                })
            })
        });
        let (angle, distance) = (self.angle, self.distance);
        if let Some(shadow) = custom.or(self.shadow.as_deref_mut()) {
            if let Some(aspect) = projector_aspect {
                shadow.aspect = aspect;
            }
            shadow.update_spot_projection(angle, distance);
        }
    }

    /// What of this light, the payload of `node`, changes the code a spot light
    /// generates.
    pub(crate) fn spot_maps(&self, node: &ObjectRef) -> SpotLightMaps {
        SpotLightMaps {
            map: self.map.clone(),
            color_node: self.color_node.clone(),
            ies_map: self.ies_map.clone(),
            light: node.downgrade(),
        }
    }

    /// The world-space position the lighting uniforms are built from
    /// (`Object3D.matrixWorld`'s translation). The matrix lives on the node, so
    /// the caller passes it in.
    pub(crate) fn world_position(matrix_world: &Matrix4) -> Vector3 {
        let mut v = Vector3::default();
        v.set_from_matrix_position(matrix_world);
        v
    }

    /// `HemisphereLightNode.update()`: the ground colour carries the intensity
    /// just as the sky colour does.
    pub(crate) fn ground_color_intensity(&self) -> Color {
        let c = self.ground_color;
        let i = self.light.intensity;
        Color::new(c.r * i, c.g * i, c.b * i)
    }

    /// `set power( power )` — luminous power in lumens. `RectAreaLight` uses
    /// `intensity * width * height * π`, `SpotLight` `intensity * π` and
    /// `PointLight` `intensity * 4π`.
    pub fn set_power(&mut self, power: f64) {
        match self.kind {
            LightKind::RectArea => {
                self.light.intensity = power / (self.width * self.height * std::f64::consts::PI);
            }
            kind if kind.is_spot() => {
                self.light.intensity = power / std::f64::consts::PI;
            }
            _ => {
                self.light.intensity = power / (4.0 * std::f64::consts::PI);
            }
        }
    }

    /// `get power()` — luminous power in lumens: the inverse of
    /// [`set_power`](Self::set_power).
    pub fn power(&self) -> f64 {
        match self.kind {
            LightKind::RectArea => {
                self.light.intensity * self.width * self.height * std::f64::consts::PI
            }
            kind if kind.is_spot() => self.light.intensity * std::f64::consts::PI,
            _ => self.light.intensity * 4.0 * std::f64::consts::PI,
        }
    }

    /// `RectAreaLightNode.update()`: the half-width and half-height axes of
    /// the rectangle in view space (`extractRotation( viewMatrix *
    /// light.matrixWorld )` applied to `( width / 2, 0, 0 )` and
    /// `( 0, height / 2, 0 )`).
    pub(crate) fn rect_area_half_extents(
        &self,
        matrix_world: &Matrix4,
        camera_view: &Matrix4,
    ) -> (Vector3, Vector3) {
        let mut m1 = *matrix_world;
        m1.premultiply(camera_view);
        let mut m2 = Matrix4::identity();
        m2.extract_rotation(&m1);

        let mut half_width = Vector3::new(self.width * 0.5, 0.0, 0.0);
        let mut half_height = Vector3::new(0.0, self.height * 0.5, 0.0);
        half_width.apply_matrix4(&m2);
        half_height.apply_matrix4(&m2);
        (half_width, half_height)
    }

    /// `light.target.matrixWorld`'s translation, or the origin when the light
    /// has no target.
    pub(crate) fn target_world_position(&self) -> Vector3 {
        match &self.target {
            Some(target) => {
                let m = target.borrow().matrix_world;
                Self::world_position(&m)
            }
            None => Vector3::new(0.0, 0.0, 0.0),
        }
    }
}

fn into_node(object_type: &'static str, light: LightObject) -> ObjectRef {
    let object = Object3D {
        object_type,
        is_light: true,
        payload: Payload::Light(light),
        ..Default::default()
    };
    object.into_node()
}

/// `class AmbientLight extends Light` — `new AmbientLight( color, intensity )`.
pub struct AmbientLight;

impl AmbientLight {
    /// `new AmbientLight( color, intensity )`, as a scene-graph [`ObjectRef`]. An
    /// ambient light adds no shadow and no direction: `LightsNode` reads only
    /// its colour and intensity.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        into_node(
            "AmbientLight",
            LightObject::base(LightKind::Ambient, color, intensity),
        )
    }
}

/// `class PointLight extends Light`.
pub struct PointLight;

impl PointLight {
    /// `new PointLight( color, intensity, distance = 0, decay = 2 )`, as a
    /// scene-graph [`ObjectRef`]. `object.is_light` is what
    /// `Renderer._projectObject()` branches on, so the node is collected into
    /// `RenderList.lights` and never drawn — while anything added under it (the
    /// bulb sphere of `webgpu_lights_phong`) is an ordinary child and draws
    /// through the walk.
    ///
    /// `this.shadow = new PointLightShadow()` — present whether or not the
    /// light casts; `Object3D.castShadow` is the switch.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64, distance: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::Point, color, intensity);
        light.distance = distance;
        light.shadow = Some(Box::new(LightShadow::point()));
        into_node("PointLight", light)
    }
}

/// `class HemisphereLight extends Light`.
pub struct HemisphereLight;

impl HemisphereLight {
    /// `new HemisphereLight( skyColor, groundColor, intensity = 1 )`.
    ///
    /// The constructor does one thing beyond `Light`'s: `this.position.copy(
    /// Object3D.DEFAULT_UP )`. That matters, because `HemisphereLightNode` takes
    /// its direction from `lightPosition( light ).normalize()` — at the origin
    /// the normalize would be undefined.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(sky_color: Color, ground_color: Color, intensity: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::Hemisphere, sky_color, intensity);
        light.ground_color = ground_color;
        let node = into_node("HemisphereLight", light);
        node.borrow_mut().position.set(0.0, 1.0, 0.0);
        node
    }
}

/// `class SpotLight extends Light`.
pub struct SpotLight;

impl SpotLight {
    /// `new SpotLight( color, intensity )` — `distance 0`, `angle π/3`,
    /// `penumbra 0`, `decay 2`, a target at the origin and a
    /// `SpotLightShadow`.
    ///
    /// Like `HemisphereLight`, the constructor sets `this.position.copy(
    /// Object3D.DEFAULT_UP )`. A page that never moves the light sees it:
    /// `webgpu_backdrop` hangs its spot light on the camera, so the light
    /// sits one unit above the eye and the highlights sit high on the spheres.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        spot_node(LightKind::Spot, color, intensity)
    }
}

/// `SpotLight`'s constructor, which its subclasses run unchanged: neither
/// sets a `type` of its own.
fn spot_node(kind: LightKind, color: Color, intensity: f64) -> ObjectRef {
    let mut light = LightObject::base(kind, color, intensity);
    light.target = Some(Object3D::new_node());
    light.shadow = Some(Box::new(LightShadow::spot()));
    let node = into_node("SpotLight", light);
    node.borrow_mut().position.set(0.0, 1.0, 0.0);
    node
}

/// `class IESSpotLight extends SpotLight` — a spot light whose falloff off its
/// axis is [`LightObject::ies_map`] instead of the smoothed cone.
pub struct IESSpotLight;

impl IESSpotLight {
    /// `new IESSpotLight( color, intensity )`. With no `ies_map` it lights as a
    /// [`SpotLight`] does.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        spot_node(LightKind::IesSpot, color, intensity)
    }
}

/// `class ProjectorLight extends SpotLight` — a spot light that fills a
/// rectangular frame of [`LightObject::aspect`], soft at its edges by
/// `penumbra`, like a slide projector.
pub struct ProjectorLight;

impl ProjectorLight {
    /// `new ProjectorLight( color, intensity )`.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        spot_node(LightKind::Projector, color, intensity)
    }
}

/// `class DirectionalLight extends Light`.
pub struct DirectionalLight;

impl DirectionalLight {
    /// `new DirectionalLight( color, intensity )` — a target at the origin,
    /// a `DirectionalLightShadow`, and `this.position.copy(
    /// Object3D.DEFAULT_UP )`, so an unmoved light shines straight down.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::Directional, color, intensity);
        light.target = Some(Object3D::new_node());
        light.shadow = Some(Box::new(LightShadow::directional()));
        let node = into_node("DirectionalLight", light);
        node.borrow_mut().position.set(0.0, 1.0, 0.0);
        node
    }
}

/// `class LightProbe extends Light`.
///
/// A probe holds the irradiance of an environment as nine spherical-harmonic
/// coefficients (see [`SphericalHarmonics3`]) and lights a material by
/// `LightProbeNode`: `irradiance += getShIrradianceAt( normalWorld, sh *
/// intensity )`. It has no direction, no shadow, and its position is not
/// read by the lighting — only `LightProbeHelper` honours it.
pub struct LightProbe;

impl LightProbe {
    /// `new LightProbe( sh = new SphericalHarmonics3(), intensity = 1 )`. The
    /// colour is `Light`'s default, white; `LightProbeNode` never reads it.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(sh: SphericalHarmonics3, intensity: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::Probe, Color::default(), intensity);
        light.sh = sh;
        into_node("LightProbe", light)
    }

    /// `lightProbe.copy( source )`'s `Light` half: the colour, the intensity
    /// and `sh.copy( source.sh )`.
    ///
    /// Three's `copy()` also runs `Object3D.copy()`, which the port has no
    /// general form of; `webgpu_lightprobe` copies a probe straight from
    /// `LightProbeGenerator`, which sits at the origin untransformed, and then
    /// sets the position itself, so the transform is left as it is here.
    ///
    /// # Panics
    ///
    /// If either node is not a light.
    pub fn copy(target: &ObjectRef, source: &ObjectRef) {
        let (light, sh) = {
            let source = source.borrow();
            let source = source
                .light()
                .expect("three-rs: LightProbe::copy reads a light");
            (source.light.clone(), source.sh)
        };
        let mut target = target.borrow_mut();
        let target = target
            .light_mut()
            .expect("three-rs: LightProbe::copy writes a light");
        target.light = light;
        target.sh = sh;
    }
}

/// `class RectAreaLight extends Light`.
///
/// Emits light uniformly across a rectangular plane of size `width × height`,
/// shining along local `-Z`. Supported on PBR materials (`Standard`,
/// `Physical`) with no shadow support.
pub struct RectAreaLight;

impl RectAreaLight {
    /// `new RectAreaLight( color, intensity, width = 10, height = 10 )`, as a
    /// scene-graph [`ObjectRef`].
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`.
    pub fn new(color: Color, intensity: f64, width: f64, height: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::RectArea, color, intensity);
        light.width = width;
        light.height = height;
        into_node("RectAreaLight", light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn rect_area_light_properties_and_power() {
        let node = RectAreaLight::new(Color::from_hex(0xaaaaaa), 1.0, 10.0, 10.0);
        {
            let obj = node.borrow();
            assert!(obj.is_light);
            assert_eq!(obj.object_type, "RectAreaLight");
            assert_eq!(obj.position, Vector3::new(0.0, 0.0, 0.0));
            let light = obj.light().expect("RectAreaLight payload");
            assert_eq!(light.kind, LightKind::RectArea);
            assert_eq!(light.width, 10.0);
            assert_eq!(light.height, 10.0);
            assert!(light.shadow.is_none());
            assert!(light.target.is_none());
        }

        // Mirrors three.js `test/unit/src/lights/RectAreaLight.tests.js` ("power").
        let mut obj = node.borrow_mut();
        let light = obj.light_mut().unwrap();
        light.light.intensity = 100.0;
        assert!((light.power() - 100.0 * 10.0 * 10.0 * PI).abs() < 1e-9);

        light.light.intensity = 40.0;
        assert!((light.power() - 40.0 * 10.0 * 10.0 * PI).abs() < 1e-9);

        light.set_power(100.0);
        assert!((light.light.intensity - 100.0 / (10.0 * 10.0 * PI)).abs() < 1e-12);
    }

    /// `test/unit/src/lights/SpotLight.tests.js` ("power"), for the subclasses
    /// too: they inherit the accessors.
    #[test]
    fn spot_light_power() {
        for node in [
            SpotLight::new(Color::from_hex(0xaaaaaa), 1.0),
            IESSpotLight::new(Color::from_hex(0xaaaaaa), 1.0),
            ProjectorLight::new(Color::from_hex(0xaaaaaa), 1.0),
        ] {
            let mut obj = node.borrow_mut();
            let light = obj.light_mut().unwrap();
            light.light.intensity = 100.0;
            assert!((light.power() - 100.0 * PI).abs() < 1e-9);
            light.set_power(40.0);
            assert!((light.light.intensity - 40.0 / PI).abs() < 1e-12);
        }
    }

    #[test]
    fn spot_light_clone_shares_maps_but_not_the_ad_hoc_color_node() {
        let map = Texture::data_rgba8(4, 2, vec![255; 32]);
        let ies_map = Texture::data_r8(2, 1, &[255, 0]);
        let node = ProjectorLight::new(Color::from_hex(0xffffff), 1.0);
        {
            let mut obj = node.borrow_mut();
            let light = obj.light_mut().unwrap();
            light.map = Some(map.clone());
            light.ies_map = Some(ies_map.clone());
            light.aspect = Some(1.5);
            light.color_node = Some(SpotLightColorNode::new(|coord| coord));
        }
        let copy = node.borrow().clone();
        let light = copy.light().unwrap();
        assert_eq!(light.kind, LightKind::Projector);
        assert_eq!(light.map.as_ref().map(Texture::id), Some(map.id()));
        assert_eq!(light.ies_map.as_ref().map(Texture::id), Some(ies_map.id()));
        assert_eq!(light.aspect, Some(1.5));
        assert!(light.color_node.is_none());
    }

    /// `ProjectorLightNode.update()`: `aspect`, else the map's, else 1.
    #[test]
    fn projector_aspect_drives_the_shadow_camera() {
        let node = ProjectorLight::new(Color::from_hex(0xffffff), 1.0);
        let mut obj = node.borrow_mut();
        let light = obj.light_mut().unwrap();
        let aspect = |light: &mut LightObject| {
            light.update_spot_projection(None);
            light.shadow.as_ref().unwrap().aspect
        };
        assert_eq!(aspect(light), 1.0);
        light.map = Some(Texture::data_rgba8(4, 2, vec![255; 32]));
        assert_eq!(aspect(light), 2.0);
        light.aspect = Some(0.5);
        assert_eq!(aspect(light), 0.5);

        light.penumbra = 1.0;
        assert_eq!(light.penumbra_cos(), 0.99999);
    }

    #[test]
    fn rect_area_light_clone_preserves_dimensions() {
        let node = RectAreaLight::new(Color::from_hex(0xff0088), 3.5, 4.0, 8.0);
        let cloned = node.borrow().clone().into_node();
        let obj = cloned.borrow();
        let light = obj.light().unwrap();
        assert_eq!(light.kind, LightKind::RectArea);
        assert_eq!(light.width, 4.0);
        assert_eq!(light.height, 8.0);
        assert_eq!(light.light.intensity, 3.5);
    }

    #[test]
    fn rect_area_half_extents_extracts_rotation_and_ignores_scale() {
        let node = RectAreaLight::new(Color::from_hex(0xffffff), 1.0, 4.0, 10.0);
        {
            let mut obj = node.borrow_mut();
            obj.set_rotation(0.0, std::f64::consts::FRAC_PI_2, 0.0);
            obj.scale.set(3.0, 5.0, 2.0);
            obj.update_matrix_world(None);
        }
        let obj = node.borrow();
        let light = obj.light().unwrap();
        let (hw, hh) = light.rect_area_half_extents(&obj.matrix_world, &Matrix4::identity());
        // +X rotated +90 deg about Y is -Z, scaled by width/2 = 2 (object scale ignored).
        assert!((hw.x).abs() < 1e-12);
        assert!((hw.y).abs() < 1e-12);
        assert!((hw.z - (-2.0)).abs() < 1e-12);
        // +Y unchanged, scaled by height/2 = 5.
        assert!((hh.x).abs() < 1e-12);
        assert!((hh.y - 5.0).abs() < 1e-12);
        assert!((hh.z).abs() < 1e-12);
    }
}
