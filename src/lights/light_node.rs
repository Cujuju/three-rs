use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{
    AmbientLight, DirectionalLight, HemisphereLight, IESSpotLight, LightKind, LightProbe,
    PointLight, ProjectorLight, RectAreaLight, SpotLight,
};
use crate::materials::lighting_model::{LightingBuilder, ReflectedLight};
use crate::materials::phong::LightDesc;
use crate::nodes::tsl::{irradiance, light_color_intensity, uniform};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};

/// A light class's `setup()`. Return the statements to emit for this light.
/// Registration is shared by renderers on the current thread, like the
/// single-threaded scene graph. The last registration for the exact type wins.
/// Register between renders. Use uniforms for values that change between draws.
///
/// ```
/// use three_rs::PointLight;
/// use three_rs::nodes::tsl::if_then;
///
/// PointLight::register_node(|light| {
///     let lit = light.intensity().greater_than(0.0);
///     vec![if_then(lit, light.setup_builtin())]
/// });
/// ```
pub type LightNode = fn(LightNodeSetup<'_>) -> Vec<NodeRef>;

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
    builtin: &'a mut dyn FnMut() -> Vec<NodeRef>,
}

impl LightNodeSetup<'_> {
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

#[derive(Clone, Copy)]
struct Registration {
    setup: LightNode,
    id: u64,
}

// Skip the scene scan when no class has an override.
thread_local! { static ACTIVE: Cell<usize> = const { Cell::new(0) }; }

// A function pointer cannot retain a scene, graph or GPU resource.
macro_rules! light_nodes {
    ($($class:ident => $kind:ident),+ $(,)?) => {
        $(
            impl $class {
                fn registration() -> &'static std::thread::LocalKey<Cell<Option<Registration>>> {
                    thread_local! {
                        static NODE: Cell<Option<Registration>> = const { Cell::new(None) };
                    }
                    &NODE
                }

                /// Replace this light type's [`LightNode`] on the current thread.
                pub fn register_node(setup: LightNode) {
                    if Self::registration().replace(Some(Registration::new(setup))).is_none() {
                        ACTIVE.set(ACTIVE.get() + 1);
                    }
                }

                /// Restore this light type's built-in setup on the current thread.
                pub fn unregister_node() {
                    if Self::registration().take().is_some() {
                        ACTIVE.set(ACTIVE.get() - 1);
                    }
                }
            }
        )+

        impl LightKind {
            fn registration(self) -> Option<Registration> {
                match self {
                    $(Self::$kind => $class::registration().get(),)+
                }
            }
        }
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

impl Registration {
    fn new(setup: LightNode) -> Self {
        thread_local! { static NEXT: Cell<u64> = const { Cell::new(1) }; }
        let id = NEXT.with(|next| next.replace(next.get() + 1));
        Self { setup, id }
    }
}

impl LightKind {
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
    pub(crate) fn node_key(lights: &[Self]) -> Option<u64> {
        if ACTIVE.get() == 0 {
            return None;
        }
        let mut ids = lights
            .iter()
            .filter_map(|light| light.kind.node_id())
            .peekable();
        ids.peek()?;
        let mut state = DefaultHasher::new();
        for id in ids {
            id.hash(&mut state);
        }
        Some(state.finish())
    }

    pub(crate) fn setup<S: LightStack>(&self, stack: &mut S, mut builtin: impl FnMut(&mut S)) {
        let Some(node) = self.kind.registration() else {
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
