use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::{Rc, Weak};

use super::{
    AmbientLight, DirectionalLight, HemisphereLight, IESSpotLight, LightKind, LightProbe,
    PointLight, ProjectorLight, RectAreaLight, SpotLight,
};
use crate::core::ObjectRef;
use crate::materials::lighting_model::{LightingBuilder, ReflectedLight};
use crate::materials::phong::LightDesc;
use crate::nodes::tsl::{irradiance, light_color_intensity, uniform};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};

/// Owns a light class's setup callback. Dropping the current handle restores
/// built-in setup. Dropping a superseded handle leaves its replacement intact.
/// Registration is shared by renderers on the current thread, like the
/// single-threaded scene graph. The last registration for the exact type wins.
/// Register between renders. Use uniforms for values that change between draws.
///
/// ```
/// use three_rs::PointLight;
/// use three_rs::lights::LightNodeRegistration;
/// use three_rs::nodes::tsl::if_then;
///
/// // Keep one handle in app state across renderer creation and teardown.
/// struct App { _point_lights: LightNodeRegistration }
/// let app = App { _point_lights: PointLight::register_node(|light| {
///     let lit = light.intensity().greater_than(0.0);
///     vec![if_then(lit, light.setup_builtin())]
/// }) };
/// ```
#[must_use = "keep this handle alive while the light override is needed"]
pub struct LightNodeRegistration(Rc<Registration>);

/// One light in the active lighting model. Use the accumulators directly
/// to replace setup, or wrap [`Self::setup_builtin`] to keep the model's BRDF.
pub struct LightNodeSetup<'a> {
    /// Index for TSL light accessors, including lights outside the scene.
    pub index: usize,
    /// The concrete light class.
    pub kind: LightKind,
    /// The lighting context's reflected light.
    pub reflected_light: ReflectedLight,
    /// The lighting context's diffuse irradiance.
    pub irradiance: NodeRef,
    light: ObjectRef,
    builtin: &'a mut dyn FnMut() -> Vec<NodeRef>,
}

impl LightNodeSetup<'_> {
    /// The source light. Use its object ID to select per-light uniforms.
    pub fn light(&self) -> &ObjectRef {
        &self.light
    }

    /// Raw `light.intensity`, updated with the render group's light uniforms.
    pub fn intensity(&self) -> NodeRef {
        uniform(
            UniformSource::LightIntensity(self.index),
            Type::F32,
            UniformGroup::Render,
            None,
        )
    }

    /// Linear `light.color * light.intensity`, before shadows and attenuation.
    pub fn color(&self) -> NodeRef {
        light_color_intensity(self.index)
    }

    /// Run the original setup once, including the receiver's shadow and
    /// the active model's direct or rectangular area light contribution.
    pub fn setup_builtin(self) -> Vec<NodeRef> {
        (self.builtin)()
    }
}

struct Registration {
    kind: LightKind,
    setup: Box<dyn Fn(LightNodeSetup<'_>) -> Vec<NodeRef>>,
    id: u64,
}

thread_local! {
    static NODES: RefCell<HashMap<LightKind, Weak<Registration>>> = RefCell::default();
}

impl Drop for LightNodeRegistration {
    fn drop(&mut self) {
        let _ = NODES.try_with(|nodes| {
            let mut nodes = nodes.borrow_mut();
            if nodes
                .get(&self.0.kind)
                .is_some_and(|node| node.as_ptr() == Rc::as_ptr(&self.0))
            {
                nodes.remove(&self.0.kind);
            }
        });
    }
}

macro_rules! light_nodes {
    ($($class:ident => $kind:ident),+ $(,)?) => {
        $(
            impl $class {
                /// Replace setup for this type. Keep the [`LightNodeRegistration`] in app state.
                pub fn register_node(
                    setup: impl Fn(LightNodeSetup<'_>) -> Vec<NodeRef> + 'static,
                ) -> LightNodeRegistration {
                    LightNodeRegistration::new(LightKind::$kind, setup)
                }
            }
        )+
    };
}

light_nodes! {
    AmbientLight => Ambient,
    PointLight => Point,
    SpotLight => Spot,
    IESSpotLight => IesSpot,
    ProjectorLight => Projector,
    DirectionalLight => Directional,
    HemisphereLight => Hemisphere,
    LightProbe => Probe,
    RectAreaLight => RectArea,
}

impl LightNodeRegistration {
    fn new(kind: LightKind, setup: impl Fn(LightNodeSetup<'_>) -> Vec<NodeRef> + 'static) -> Self {
        thread_local! { static NEXT: Cell<u64> = const { Cell::new(1) }; }
        let id = NEXT.with(|next| next.replace(next.get() + 1));
        let node = Rc::new(Registration {
            kind,
            setup: Box::new(setup),
            id,
        });
        NODES.with_borrow_mut(|nodes| nodes.insert(kind, Rc::downgrade(&node)));
        Self(node)
    }
}

impl LightKind {
    fn registration(self) -> Option<Rc<Registration>> {
        NODES.with_borrow(|nodes| nodes.get(&self).and_then(Weak::upgrade))
    }

    pub(crate) fn node_id(self) -> Option<u64> {
        self.registration().map(|node| node.id)
    }
}

pub(crate) trait LightStack {
    fn statements(&mut self) -> &mut Vec<NodeRef>;
    fn accumulators(&self) -> (ReflectedLight, NodeRef);
}

impl LightStack for Vec<NodeRef> {
    fn statements(&mut self) -> &mut Vec<NodeRef> {
        self
    }

    fn accumulators(&self) -> (ReflectedLight, NodeRef) {
        (ReflectedLight::properties(), irradiance())
    }
}

impl LightStack for LightingBuilder<'_> {
    fn statements(&mut self) -> &mut Vec<NodeRef> {
        &mut self.stack
    }

    fn accumulators(&self) -> (ReflectedLight, NodeRef) {
        (self.reflected_light.clone(), self.irradiance.clone())
    }
}

impl LightDesc {
    /// Resolve once per pass. With no overrides the draw key stays unchanged.
    pub(crate) fn node_key(lights: &[Self], ids: &[u32]) -> Option<u64> {
        NODES.with_borrow(|nodes| {
            if nodes.is_empty() {
                return None;
            }
            let mut state = None;
            for (light, id) in lights.iter().zip(ids) {
                if let Some(node) = nodes.get(&light.kind).and_then(Weak::upgrade) {
                    (node.id, id).hash(state.get_or_insert_with(DefaultHasher::new));
                }
            }
            state.map(|hash| hash.finish())
        })
    }

    pub(crate) fn setup<S: LightStack>(&self, stack: &mut S, mut builtin: impl FnMut(&mut S)) {
        let Some(node) = self.kind.registration() else {
            return builtin(stack);
        };
        // Standalone shader descriptions can lack a scene object.
        let Some(light) = self.spot.light.upgrade() else {
            return builtin(stack);
        };
        let (reflected_light, irradiance) = stack.accumulators();
        // A branch may be the first use. Initialise shared accumulators outside it.
        stack.statements().extend([
            reflected_light.direct_diffuse.clone(),
            reflected_light.direct_specular.clone(),
            reflected_light.indirect_diffuse.clone(),
            reflected_light.indirect_specular.clone(),
            irradiance.clone(),
        ]);
        let statements = (node.setup)(LightNodeSetup {
            light,
            index: self.index,
            kind: self.kind,
            reflected_light,
            irradiance,
            builtin: &mut || {
                let start = stack.statements().len();
                builtin(stack);
                stack.statements().split_off(start)
            },
        });
        stack.statements().extend(statements);
    }
}
