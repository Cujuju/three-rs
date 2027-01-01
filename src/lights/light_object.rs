//! The `Payload::Light` half of every light: what `AmbientLight`,
//! `PointLight`, `SpotLight`, `ProjectorLight`, `DirectionalLight`,
//! `HemisphereLight`, `RectAreaLight`, `LightProbe` and `SunLight` add to
//! `Object3D`.
//!
//! One struct covers them all because the renderer's light list is uniform —
//! `LightsNode.setupLights()` switches on the light's type, which `kind`
//! records.

use std::rc::Rc;

use super::{Light, LightProbeGridNode, LightShadow};
use crate::core::{Object3D, ObjectRef};
use crate::math::{Color, Matrix4, SphericalHarmonics3, Vector3};
use crate::nodes::NodeRef;
use crate::objects::Payload;
use crate::textures::Texture;
use crate::utils::warn_once;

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
    /// `ProjectorLight` — a `SpotLight` lighting its shadow camera's
    /// rectangle rather than a cone.
    Projector,
    /// `DirectionalLight`.
    Directional,
    /// `HemisphereLight`.
    Hemisphere,
    /// `RectAreaLight`.
    RectArea,
    /// `LightProbe` — irradiance from nine spherical-harmonic coefficients,
    /// added to `irradiance` like an ambient light and never a direct term.
    Probe,
    /// `LightProbeGrid` — a grid of L2 irradiance probes in a 3-D atlas, a
    /// light like any other as far as `LightsNode` is concerned.
    ProbeGrid,
    /// `SunLight` — a directional light with no target, whose shadow is
    /// cascaded over the view frustum.
    Sun,
}

/// `builder` as a [`LightColorNode::Build`] function sees it.
#[derive(Clone, Copy, Debug, Default)]
pub struct LightColorContext {
    /// `builder.material.isVolumeNodeMaterial`: the light is being set up for
    /// a step of a volume's ray and not for a surface.
    pub is_volume_node_material: bool,
}

/// `light.colorNode`, in the forms three.js gives it.
///
/// A program is keyed on the node's or the function's identity, so keep one
/// and clone it.
#[derive(Clone)]
pub enum LightColorNode {
    /// A node that stands in for the light's `color * intensity` uniform. A
    /// spot or projector light, whose `colorNode` three.js calls, multiplies
    /// its colour by the node inside its frustum instead.
    Node(NodeRef),
    /// `SpotLight.colorNode`: a function from the light's projected coordinate
    /// (a `vec3`, its `xy` in `[0, 1]` across the light's frustum) to the node
    /// its colour is multiplied by. Only spot and projector lights read it.
    Function(Rc<dyn Fn(NodeRef) -> NodeRef>),
    /// `Fn( ( builder ) => { … } )()`: a [`Node`](Self::Node) that reads the
    /// material being built. The function runs once for each material.
    Build(Rc<dyn Fn(&LightColorContext) -> NodeRef>),
}

impl LightColorNode {
    /// Wraps the function form, [`LightColorNode::Function`].
    pub fn new(color_node: impl Fn(NodeRef) -> NodeRef + 'static) -> Self {
        Self::Function(Rc::new(color_node))
    }

    /// Wraps a `Fn` of the builder, [`LightColorNode::Build`].
    pub fn from_builder(color_node: impl Fn(&LightColorContext) -> NodeRef + 'static) -> Self {
        Self::Build(Rc::new(color_node))
    }

    /// `colorNode( lightCoord )`.
    pub fn call(&self, light_coord: NodeRef, context: &LightColorContext) -> NodeRef {
        match self {
            Self::Node(node) => node.clone(),
            Self::Function(function) => function(light_coord),
            Self::Build(build) => build(context),
        }
    }
}

impl From<NodeRef> for LightColorNode {
    fn from(node: NodeRef) -> Self {
        Self::Node(node)
    }
}

impl std::fmt::Debug for LightColorNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LightColorNode")
    }
}

impl std::hash::Hash for LightColorNode {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Node(node) => node.key().hash(state),
            Self::Function(function) => (Rc::as_ptr(function) as *const () as usize).hash(state),
            Self::Build(build) => (Rc::as_ptr(build) as *const () as usize).hash(state),
        }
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
    /// `SpotLight.map` — a texture the light projects through its shadow
    /// camera, modulating its colour. The light needs no `cast_shadow`.
    pub map: Option<Texture>,
    /// `light.colorNode`. On a `SpotLight` or `ProjectorLight`, a function of
    /// the light's projected coordinate that modulates its colour, in place of
    /// `map`. On any other light, a node that replaces the `color * intensity`
    /// uniform, before the shadow and the distance attenuation multiply it
    /// (`AnalyticLightNode`'s constructor). `None` keeps the uniform. See
    /// [`LightColorNode`].
    pub color_node: Option<LightColorNode>,
    /// `ProjectorLight.aspect` — the aspect ratio of the lit rectangle, or
    /// `None` for that of `map` (1 with no map). It overwrites
    /// `shadow.aspect`, so set it here.
    pub aspect: Option<f64>,
    /// `IESSpotLight.iesMap` — the photometric profile that replaces a spot
    /// light's cone. See [`IesSpotLight`](super::IesSpotLight).
    pub ies_map: Option<Texture>,
    /// `HemisphereLight.groundColor`.
    pub ground_color: Color,
    /// `RectAreaLight.width`, default 10.
    pub width: f64,
    /// `RectAreaLight.height`, default 10.
    pub height: f64,
    /// `LightProbe.sh` — the probe's irradiance as order-2 spherical
    /// harmonics. Data only: no shader reads it since three.js r188.
    pub sh: SphericalHarmonics3,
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
    /// The `LightProbeGridNode` of a [`LightKind::ProbeGrid`].
    pub(crate) probe_grid: Option<LightProbeGridNode>,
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
            color_node: self.color_node.clone(),
            aspect: self.aspect,
            ies_map: self.ies_map.clone(),
            ground_color: self.ground_color,
            width: self.width,
            height: self.height,
            sh: self.sh,
            target: self.target.as_ref().map(|t| t.borrow().clone().into_node()),
            cast_shadow: self.cast_shadow,
            shadow: self.shadow.clone(),
            probe_grid: self.probe_grid.clone(),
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
            aspect: None,
            ies_map: None,
            ground_color: Color::new(0.0, 0.0, 0.0),
            width: 10.0,
            height: 10.0,
            sh: SphericalHarmonics3::default(),
            target: None,
            cast_shadow: false,
            shadow: None,
            probe_grid: None,
        }
    }

    /// `light.color.clone().multiplyScalar( light.intensity )` —
    /// `AnalyticLightNode.update()`'s single `vec3` colour uniform.
    pub(crate) fn color_intensity(&self) -> Color {
        let c = self.light.color;
        let i = self.light.intensity;
        Color::new(c.r * i, c.g * i, c.b * i)
    }

    /// `cos( light.angle )` — `SpotLightNode.update()`.
    pub(crate) fn cone_cos(&self) -> f64 {
        self.angle.cos()
    }

    /// `cos( light.angle * ( 1 - light.penumbra ) )`, which
    /// `ProjectorLightNode.update()` keeps under 1: its attenuation divides by
    /// the angle.
    pub(crate) fn penumbra_cos(&self) -> f64 {
        let penumbra_cos = (self.angle * (1.0 - self.penumbra)).cos();
        if self.kind == LightKind::Projector {
            penumbra_cos.min(0.99999)
        } else {
            penumbra_cos
        }
    }

    /// `SpotLightShadow.updateMatrices()`'s projection half, for the lights
    /// whose shadow is one, after `ProjectorLightNode.update()`'s
    /// `shadow.aspect`.
    ///
    /// Three sets a projector's aspect after its shadow map is drawn, so a
    /// changed aspect reaches a cast shadow a frame late there and at once
    /// here.
    pub(crate) fn update_spot_shadow_projection(&mut self) {
        let aspect = match self.kind {
            LightKind::Spot => None,
            LightKind::Projector => Some(self.aspect.unwrap_or_else(|| {
                self.map.as_ref().map_or(1.0, |map| {
                    let (width, height) = map.size();
                    f64::from(width) / f64::from(height)
                })
            })),
            _ => return,
        };
        if let Some(shadow) = &mut self.shadow {
            if let Some(aspect) = aspect {
                shadow.aspect = aspect;
            }
            shadow.update_spot_projection(self.angle, self.distance);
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

    /// `RectAreaLightNode.update()`'s `halfWidth` and `halfHeight`: half the
    /// light's width along its local x and half its height along its local y,
    /// turned by the rotation of `matrix_world` into world space. The light's
    /// scale does not reach them.
    pub(crate) fn half_axes(&self, matrix_world: &Matrix4) -> [Vector3; 2] {
        let mut rotation = Matrix4::identity();
        rotation.extract_rotation(matrix_world);
        [
            Vector3::new(self.width * 0.5, 0.0, 0.0),
            Vector3::new(0.0, self.height * 0.5, 0.0),
        ]
        .map(|mut axis| {
            axis.apply_matrix4(&rotation);
            axis
        })
    }

    /// `power / intensity`: `4π` for a `PointLight`, `π` for a `SpotLight`
    /// whatever its angle, and for a `RectAreaLight`, whose intensity is a
    /// luminance in nits, its area times π.
    fn lumens_per_intensity(&self) -> f64 {
        use std::f64::consts::PI;
        match self.kind {
            LightKind::RectArea => self.width * self.height * PI,
            LightKind::Spot | LightKind::Projector => PI,
            _ => 4.0 * PI,
        }
    }

    /// `set power( power )` — `PointLight`, `SpotLight` and `RectAreaLight`.
    pub fn set_power(&mut self, power: f64) {
        self.light.intensity = power / self.lumens_per_intensity();
    }

    /// `get power()` — luminous power in lumens: `intensity * 4π` for a
    /// `PointLight`, `intensity * π` for a `SpotLight` and `intensity * width *
    /// height * π` for a `RectAreaLight`.
    pub fn power(&self) -> f64 {
        self.light.intensity * self.lumens_per_intensity()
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

/// `new LightProbeGrid( … )`'s `Light( 0xffffff, 1 )` half, with the node the
/// grid is lit through.
pub(crate) fn light_probe_grid(node: LightProbeGridNode) -> ObjectRef {
    let mut light = LightObject::base(LightKind::ProbeGrid, Color::new(1.0, 1.0, 1.0), 1.0);
    light.probe_grid = Some(node);
    into_node("LightProbeGrid", light)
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
        let mut light = LightObject::base(LightKind::Spot, color, intensity);
        light.target = Some(Object3D::new_node());
        light.shadow = Some(Box::new(LightShadow::spot()));
        let node = into_node("SpotLight", light);
        node.borrow_mut().position.set(0.0, 1.0, 0.0);
        node
    }
}

/// `class ProjectorLight extends SpotLight`.
pub struct ProjectorLight;

impl ProjectorLight {
    /// `new ProjectorLight( color, intensity )` — a [`SpotLight`] that lights
    /// its shadow camera's rectangle, faded towards the edges by `penumbra`,
    /// and `aspect = null`.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        let node = SpotLight::new(color, intensity);
        {
            let mut object = node.borrow_mut();
            object.object_type = "ProjectorLight";
            let light = object
                .light_mut()
                .expect("three-rs: SpotLight::new makes a light");
            light.kind = LightKind::Projector;
        }
        node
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

/// `class RectAreaLight extends Light` — a rectangle that emits evenly from
/// its face towards local −z.
///
/// Only `MeshStandardNodeMaterial`, `MeshPhysicalNodeMaterial` and
/// [`VolumeNodeMaterial`](crate::materials::volume::VolumeNodeMaterial) are lit by
/// one (and a custom [`LightingModel`](crate::materials::lighting_model::LightingModel) that
/// implements `direct_rect_area`), it casts no shadow, and the lookup tables
/// have to be handed over first with
/// [`RectAreaLightNode::set_ltc`](super::RectAreaLightNode::set_ltc).
pub struct RectAreaLight;

impl RectAreaLight {
    /// `new RectAreaLight( color, intensity = 1, width = 10, height = 10 )`.
    /// Point it with [`ObjectRef::look_at`].
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64, width: f64, height: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::RectArea, color, intensity);
        light.width = width;
        light.height = height;
        into_node("RectAreaLight", light)
    }
}

/// Port of `three.js/examples/jsm/lights/SunLight.js` — `class SunLight
/// extends Light`: a light at infinity, like a [`DirectionalLight`] that has
/// no target and always shines from its position towards the origin. Its shadow
/// needs no fitting: two cascades follow the view camera.
///
/// `shadow.camera`'s `near` and `far` are the only planes of it the cascades
/// read; `far` is how far from the camera shadows are drawn.
pub struct SunLight;

impl SunLight {
    /// `new SunLight( color, intensity )` — a `SunLightShadow`, and
    /// `this.position.copy( Object3D.DEFAULT_UP )`.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(color: Color, intensity: f64) -> ObjectRef {
        let mut light = LightObject::base(LightKind::Sun, color, intensity);
        light.shadow = Some(Box::new(LightShadow::sun()));
        let node = into_node("SunLight", light);
        node.borrow_mut().position.set(0.0, 1.0, 0.0);
        node
    }
}

/// `class LightProbe extends Light`, which three.js r188 deprecated.
///
/// It still holds an environment's irradiance as nine spherical-harmonic
/// coefficients (see [`SphericalHarmonics3`]), but the renderer no longer
/// evaluates it: r188's node libraries register no node for `LightProbe`, so
/// `LightsNode.setupLightsNode()` warns that the light has none and skips it.
/// Adding one to a scene changes nothing.
#[deprecated(
    note = "three.js r188 removed `LightProbe` support from the renderer, so a probe has no \
            effect; use `Scene::environment` instead"
)]
pub struct LightProbe;

#[allow(deprecated)] // the deprecated type's own methods
impl LightProbe {
    /// `new LightProbe( sh = new SphericalHarmonics3(), intensity = 1 )`,
    /// which warns once that the class has no effect.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(sh: SphericalHarmonics3, intensity: f64) -> ObjectRef {
        warn_once(
            "LightProbe: \"LightProbe\" has been removed. Use \"LightProbeGrid\" or \
             \"Scene.environment\" instead.",
        );
        let mut light = LightObject::base(LightKind::Probe, Color::default(), intensity);
        light.sh = sh;
        into_node("LightProbe", light)
    }

    /// `lightProbe.copy( source )`'s `Light` half: the colour, the intensity
    /// and `sh.copy( source.sh )`.
    ///
    /// Three's `copy()` also runs `Object3D.copy()`, which the port has no
    /// general form of, so the transform is left as it is here.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The shadow camera's aspect after `ProjectorLightNode.update()`.
    fn aspect(light: &mut LightObject) -> f64 {
        light.update_spot_shadow_projection();
        match &light.shadow.as_ref().unwrap().camera {
            crate::lights::ShadowCamera::Perspective(camera) => camera.aspect,
            _ => panic!("a projector's shadow camera is a PerspectiveCamera"),
        }
    }

    /// `SpotLight`'s `power` is `intensity * π` whatever the cone, and its
    /// subclasses inherit it; `PointLight`'s is `intensity * 4π`.
    #[test]
    fn power_is_pi_per_candela_for_a_spot_light() {
        use std::f64::consts::PI;
        let color = Color::default();
        for (node, lumens_per_candela) in [
            (SpotLight::new(color, 2.0), PI),
            (super::super::IesSpotLight::new(color, 2.0), PI),
            (ProjectorLight::new(color, 2.0), PI),
            (PointLight::new(color, 2.0, 0.0), 4.0 * PI),
        ] {
            let mut node = node.borrow_mut();
            let light = node.light_mut().unwrap();
            light.angle = 0.3;
            assert_eq!(light.power(), 2.0 * lumens_per_candela);
            light.set_power(100.0);
            assert_eq!(light.light.intensity, 100.0 / lumens_per_candela);
        }
    }

    #[test]
    fn a_projector_takes_its_aspect_from_itself_then_its_map() {
        let node = ProjectorLight::new(Color::default(), 1.0);
        let mut node = node.borrow_mut();
        assert_eq!(node.object_type, "ProjectorLight");
        let light = node.light_mut().unwrap();

        assert_eq!(aspect(light), 1.0);
        light.map = Some(Texture::new(4, 2, None));
        assert_eq!(aspect(light), 2.0);
        light.aspect = Some(0.5);
        assert_eq!(aspect(light), 0.5);
    }

    #[test]
    fn only_a_projector_keeps_its_penumbra_cosine_under_one() {
        for (node, expected) in [
            (SpotLight::new(Color::default(), 1.0), 1.0),
            (ProjectorLight::new(Color::default(), 1.0), 0.99999),
        ] {
            let mut node = node.borrow_mut();
            let light = node.light_mut().unwrap();
            light.penumbra = 1.0;
            assert_eq!(light.penumbra_cos(), expected);
            light.penumbra = 0.0;
            assert_eq!(light.penumbra_cos(), std::f64::consts::FRAC_PI_3.cos());
        }
    }

    /// `RectAreaLightNode.update()` for a light turned a quarter about z under
    /// a scale: the axes turn, their lengths stay the light's.
    #[test]
    fn half_axes_turn_with_the_light_and_ignore_its_scale() {
        let mut light = LightObject::base(LightKind::RectArea, Color::new(1.0, 1.0, 1.0), 1.0);
        light.width = 4.0;
        light.height = 10.0;
        let mut matrix_world = Matrix4::identity();
        matrix_world
            .make_rotation_z(std::f64::consts::FRAC_PI_2)
            .scale(&Vector3::new(3.0, 3.0, 3.0));
        let [w, h] = light.half_axes(&matrix_world);
        for (axis, expected) in [(w, [0.0, 2.0, 0.0]), (h, [-5.0, 0.0, 0.0])] {
            for (a, b) in [axis.x, axis.y, axis.z].into_iter().zip(expected) {
                assert!((a - b).abs() < 1e-12, "{axis:?} is not {expected:?}");
            }
        }
    }
}
