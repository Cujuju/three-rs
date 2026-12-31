//! Ports of `three.js/src/nodes/lighting/LightsNode.js`,
//! `LightingContextNode.js`, `ShadowNode.js` and `PointShadowNode.js` as nodes
//! a graph can hold.
//!
//! A light a graph names itself is a `LightSlot`: an index no scene light
//! has, which its uniforms are read through, and shadow maps of its own in
//! each renderer that draws it. A light that is in the scene being drawn is read as that
//! scene's, map included. See `docs/nodes.md` §40.5.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::{Rc, Weak};

use super::builder::{current_context, push_context, ContextGuard};
use super::node::CustomNode;
use super::tsl::{block, outgoing_light, to_var, vec3};
use super::{NodeBuilder, NodeRef, NodeUpdate, NodeUpdateType, Type};
use crate::core::ObjectRef;
use crate::lights::{LightKind, LightShadow, ShadowMapType};
use crate::materials::lighting_model::{self, LightingModel, LightingNode};
use crate::materials::phong::{self, LightDesc, ShadowMap};
use crate::renderer::{Renderer, SlotTargets};

/// The first index a [`LightSlot`] takes. Scene lights are numbered from 0, so
/// the two ranges of `UniformSource::Light*( i )` never meet.
const FIRST_SLOT_INDEX: usize = 1 << 31;

/// What `builder.renderer`, `builder.object` and the scene's `lightsNode` tell
/// a lighting node. Scene overrides enter the draw key here. Graphs
/// naming their own lights also use [`LightingInputs::key`].
#[derive(Clone, Debug, Default)]
#[doc(hidden)]
pub struct LightingInputs {
    /// The registrations in effect for the scene's light types.
    pub scene_node_key: Option<u64>,
    /// `light.id` of every entry of `SetupContext::lights`, in its order.
    pub scene_lights: Rc<[u32]>,
    /// `builtinShadowContext( shadow, light )` of the pass, by `light.id`.
    pub context_shadow: Option<(u32, NodeRef)>,
    /// `builder.object.receiveShadow`.
    pub receive_shadow: bool,
    /// `renderer.shadowMap.enabled`.
    pub shadow_map_enabled: bool,
    /// `renderer.shadowMap.type`.
    pub shadow_map_type: ShadowMapType,
    /// `renderer.shadowMap.transmitted`.
    pub shadow_map_transmitted: bool,
    /// The renderer's shadow maps for the lights graphs name.
    pub slot_targets: SlotTargets,
}

impl Hash for LightingInputs {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if let Some(key) = self.scene_node_key {
            key.hash(state);
        }
    }
}

impl LightingInputs {
    /// `lightsNode.getCacheKey()` and the renderer's shadow state, for a
    /// program that reads `reads`. A replaced graph can refer to a light the
    /// caller is editing. Skip that candidate without borrowing it.
    pub(crate) fn key(&self, reads: &[LightRead]) -> Option<u64> {
        let state = &mut DefaultHasher::new();
        self.receive_shadow.hash(state);
        self.shadow_map_enabled.hash(state);
        self.shadow_map_type.hash(state);
        self.shadow_map_transmitted.hash(state);
        for LightRead { slot, .. } in reads {
            let object = slot.light.try_borrow().ok()?;
            slot.index.hash(state);
            self.scene_index(object.id).hash(state);
            object.cast_shadow.hash(state);
            self.shadow_context(object.id).map(NodeRef::key).hash(state);
            let light = object.light()?;
            light.kind.hash(state);
            if let Some(id) = light.kind.node_id() {
                (id, object.id).hash(state);
            }
            if light.kind.is_spot() {
                light.spot_maps(&slot.light).hash(state);
            }
            if light.kind == LightKind::RectArea {
                super::RectAreaLightNode::ltc_version().hash(state);
            }
            slot.with_shadow(light.shadow.as_deref(), |shadow| {
                shadow
                    .map(|shadow| {
                        let node = shadow.shadow_node.as_ref().map(NodeRef::key);
                        (
                            shadow.filter_node.clone(),
                            node,
                            shadow.camera.is_orthographic(),
                        )
                    })
                    .hash(state)
            });
        }
        Some(state.finish())
    }

    fn scene_index(&self, id: u32) -> Option<usize> {
        self.scene_lights.iter().position(|light| *light == id)
    }

    fn shadow_context(&self, id: u32) -> Option<&NodeRef> {
        self.context_shadow
            .as_ref()
            .filter(|(light, _)| *light == id)
            .map(|(_, shadow)| shadow)
    }
}

/// One light a program reads through its [`LightSlot`].
#[derive(Clone, Debug)]
pub(crate) struct LightRead {
    pub(crate) slot: Rc<LightSlot>,
    /// The program's uniforms name the slot, not the scene's light.
    pub(crate) own_index: bool,
    /// The program samples the slot's own shadow map.
    pub(crate) own_map: bool,
}

/// Adds `read` to `reads`, one entry per slot.
fn merge_read(reads: &mut Vec<LightRead>, read: &LightRead) {
    match reads.iter_mut().find(|r| Rc::ptr_eq(&r.slot, &read.slot)) {
        Some(known) => {
            known.own_index |= read.own_index;
            known.own_map |= read.own_map;
        }
        None => reads.push(read.clone()),
    }
}

/// `builder.lightsNode` and the renderer state a lighting node reads, for one
/// material's setup and build; what it read comes back in `reads`.
#[derive(Debug, Default)]
pub(crate) struct NodeLighting {
    inputs: LightingInputs,
    scene: Vec<LightDesc>,
    float32_filterable: bool,
    received_shadow_position: Option<NodeRef>,
    reads: RefCell<Vec<LightRead>>,
}

impl NodeLighting {
    pub(crate) fn new(
        inputs: LightingInputs,
        scene: Vec<LightDesc>,
        float32_filterable: bool,
        received_shadow_position: Option<NodeRef>,
    ) -> Self {
        Self {
            inputs,
            scene,
            float32_filterable,
            received_shadow_position,
            ..Self::default()
        }
    }

    /// The one in force, or an empty one outside a material's build.
    fn current() -> Rc<Self> {
        current_context(|cx| cx.lighting.clone()).unwrap_or_default()
    }

    pub(crate) fn reads(&self) -> Vec<LightRead> {
        self.reads.borrow().clone()
    }

    fn record(&self, slot: &Rc<LightSlot>, own_index: bool, own_map: bool) {
        let read = LightRead {
            slot: slot.clone(),
            own_index,
            own_map,
        };
        merge_read(&mut self.reads.borrow_mut(), &read);
    }

    /// `AnalyticLightNode.setup()`'s choice of shadow for a light the graph
    /// names itself.
    fn describe(&self, slot: &Rc<LightSlot>) -> LightDesc {
        let object = slot.light.borrow();
        let light = object.light().expect("three-rs: a slot holds a light");
        if let Some(index) = self.inputs.scene_index(object.id) {
            self.record(slot, false, false);
            return self.scene[index].clone();
        }

        let casts =
            object.cast_shadow && self.inputs.receive_shadow && self.inputs.shadow_map_enabled;
        let shadow = light.shadow.as_deref().filter(|_| casts);
        let shadow_map = shadow.map(|shadow| match &shadow.shadow_node {
            Some(node) => ShadowMap::Node(node.clone()),
            None => self.inputs.slot_targets.of(slot).shadow_map(
                slot.index,
                light.kind,
                shadow,
                &self.inputs,
            ),
        });
        let own_map = matches!(&shadow_map, Some(map) if !matches!(map, ShadowMap::Node(_)));
        self.record(slot, true, own_map);

        let shadow_map = shadow_map.map(|map| match self.inputs.shadow_context(object.id) {
            Some(shadow) => ShadowMap::Context {
                map: Box::new(map),
                shadow: shadow.clone(),
            },
            None => map,
        });
        LightDesc {
            index: slot.index,
            kind: light.kind,
            spot: light.spot_maps(&slot.light),
            shadow_map,
        }
    }
}

/// `material.receivedShadowPositionNode` and the lights, for the length of a
/// material's setup or build.
pub(crate) fn push_lighting(lighting: NodeLighting) -> ContextGuard {
    push_context(|cx| cx.lighting = Some(Rc::new(lighting)))
}

/// A light a node graph names itself: `AnalyticLightNode` and its `ShadowNode`.
pub(crate) struct LightSlot {
    /// What `UniformSource::Light*` and `Shadow*` name it by.
    pub(crate) index: usize,
    pub(crate) light: ObjectRef,
    /// `ShadowNode.shadow`, when it is not the light's.
    pub(crate) own_shadow: Option<RefCell<LightShadow>>,
    /// Dropped with the slot, which frees its maps in every renderer.
    pub(crate) alive: Rc<()>,
}

impl std::fmt::Debug for LightSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LightSlot")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl Drop for LightSlot {
    fn drop(&mut self) {
        super::tsl::forget_shadow_matrix(self.index);
    }
}

impl LightSlot {
    fn new(light: &ObjectRef, own_shadow: Option<LightShadow>) -> Rc<Self> {
        thread_local! { static NEXT: Cell<usize> = const { Cell::new(FIRST_SLOT_INDEX) }; }
        assert!(
            light.borrow().light().is_some(),
            "three-rs: a lighting node needs a light"
        );
        Rc::new(Self {
            index: NEXT.with(|next| next.replace(next.get() + 1)),
            light: light.clone(),
            own_shadow: own_shadow.map(RefCell::new),
            alive: Rc::default(),
        })
    }

    /// `_lightsNodeRef`: one light node per light, however many graphs name it.
    fn of(light: &ObjectRef) -> Rc<Self> {
        thread_local! {
            static SLOTS: RefCell<HashMap<u32, Weak<LightSlot>>> = RefCell::new(HashMap::new());
        }
        let id = light.borrow().id;
        SLOTS.with(|slots| {
            let mut slots = slots.borrow_mut();
            if let Some(slot) = slots.get(&id).and_then(Weak::upgrade) {
                return slot;
            }
            slots.retain(|_, slot| slot.strong_count() > 0);
            let slot = Self::new(light, None);
            slots.insert(id, Rc::downgrade(&slot));
            slot
        })
    }

    pub(crate) fn with_shadow<R>(
        &self,
        of_light: Option<&LightShadow>,
        f: impl FnOnce(Option<&LightShadow>) -> R,
    ) -> R {
        match &self.own_shadow {
            Some(shadow) => f(Some(&shadow.borrow())),
            None => f(of_light),
        }
    }
}

/// `ShadowNode.updateBefore()`: the map renders once per `render()`, before the
/// first draw that samples it.
impl NodeUpdate for LightSlot {
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Render
    }

    fn update_before(&self, renderer: &mut Renderer) -> bool {
        renderer.render_slot_shadow(self);
        true
    }
}

#[derive(Clone, Debug)]
enum LightSource {
    SceneIndex(usize),
    Slot(Rc<LightSlot>),
}

/// One entry of [`lights`](crate::nodes::tsl::lights)' list: a light, or the
/// index of one in the scene's list.
#[derive(Clone, Debug)]
pub struct LightRef(LightSource);

impl From<usize> for LightRef {
    fn from(index: usize) -> Self {
        Self(LightSource::SceneIndex(index))
    }
}

impl From<&ObjectRef> for LightRef {
    fn from(light: &ObjectRef) -> Self {
        Self(LightSource::Slot(LightSlot::of(light)))
    }
}

impl From<ObjectRef> for LightRef {
    fn from(light: ObjectRef) -> Self {
        Self::from(&light)
    }
}

/// `LightsNode`: a set of lights, from [`lights`](crate::nodes::tsl::lights).
///
/// It is what [`lights_node`](crate::materials::MeshBasicNodeMaterial::lights_node)
/// takes, and what [`lighting_context`](crate::nodes::tsl::lighting_context)
/// lights a graph with. As a node by itself it has no lighting model to run, so
/// it only reads the `outgoingLight` property, as three's does.
#[derive(Clone, Debug, Default)]
pub struct LightsNode {
    lights: Vec<LightRef>,
}

impl LightsNode {
    pub(crate) fn new(lights: Vec<LightRef>) -> Self {
        Self { lights }
    }

    /// `setupLightsNode()`: the set in `light.id` order, each light once.
    /// An index with no light in the scene names nothing.
    pub(crate) fn resolve(&self) -> Vec<LightDesc> {
        let lighting = NodeLighting::current();
        let mut found: Vec<(u32, LightDesc)> = Vec::new();
        for (position, desc) in lighting.scene.iter().enumerate() {
            let named = |light: &LightRef| match &light.0 {
                LightSource::SceneIndex(index) => *index == desc.index,
                LightSource::Slot(_) => false,
            };
            if self.lights.iter().any(named) {
                let id = lighting.inputs.scene_lights.get(position);
                found.push((id.copied().unwrap_or(0), desc.clone()));
            }
        }
        for light in &self.lights {
            if let LightSource::Slot(slot) = &light.0 {
                let id = slot.light.borrow().id;
                let desc = lighting.describe(slot);
                if !found.iter().any(|(_, known)| known.index == desc.index) {
                    found.push((id, desc));
                }
            }
        }
        found.sort_by_key(|(id, _)| *id);
        found.into_iter().map(|(_, desc)| desc).collect()
    }
}

impl From<LightsNode> for NodeRef {
    fn from(_: LightsNode) -> Self {
        outgoing_light()
    }
}

/// `LightingContextNode`.
pub(crate) struct LightingContextNode {
    pub(crate) lights: LightsNode,
    pub(crate) lighting_model: Rc<dyn LightingModel>,
    pub(crate) material_lightings: Vec<Rc<dyn LightingNode>>,
    pub(crate) backdrop: Option<NodeRef>,
    pub(crate) backdrop_alpha: Option<NodeRef>,
}

impl CustomNode for LightingContextNode {
    fn type_name(&self) -> &'static str {
        "LightingContextNode"
    }

    fn node_type(&self) -> Type {
        Type::Vec3
    }

    fn setup(&self, _: &NodeBuilder) -> NodeRef {
        let lighting = NodeLighting::current();
        let mut statements = Vec::new();
        let outgoing = lighting_model::lighting_context(
            self.lighting_model.as_ref(),
            &self.lights.resolve(),
            &self.material_lightings,
            lighting.received_shadow_position.as_ref(),
            lighting.float32_filterable,
            &|base| {
                lighting_model::backdrop_blend(
                    self.backdrop.as_ref(),
                    self.backdrop_alpha.as_ref(),
                    base,
                )
            },
            &mut statements,
        );
        block(statements, outgoing)
    }
}

/// `ShadowNode` and `PointShadowNode`: a light's shadow factor, 1 where it is
/// lit. It asks for no `castShadow` or `receiveShadow`, as three's does not.
pub(crate) struct ShadowNode {
    slot: Rc<LightSlot>,
}

impl ShadowNode {
    pub(crate) fn new(light: &ObjectRef, shadow: Option<LightShadow>) -> Self {
        assert!(
            shadow.is_some() || light.borrow().light().is_some_and(|l| l.shadow.is_some()),
            "three-rs: a shadow node needs a light that has a shadow"
        );
        Self {
            slot: match shadow {
                Some(shadow) => LightSlot::new(light, Some(shadow)),
                None => LightSlot::of(light),
            },
        }
    }
}

impl CustomNode for ShadowNode {
    fn type_name(&self) -> &'static str {
        "ShadowNode"
    }

    fn node_type(&self) -> Type {
        Type::Vec3
    }

    fn setup(&self, _: &NodeBuilder) -> NodeRef {
        let lighting = NodeLighting::current();
        // Three logs an error and builds nothing here; unshadowed is the value
        // every other shadow takes with `shadowMap.enabled` off.
        if !lighting.inputs.shadow_map_enabled {
            lighting.record(&self.slot, true, false);
            return vec3(1.0, 1.0, 1.0);
        }
        let map = {
            let object = self.slot.light.borrow();
            let light = object.light().expect("three-rs: a slot holds a light");
            self.slot.with_shadow(light.shadow.as_deref(), |shadow| {
                let shadow = shadow.expect("three-rs: a shadow node needs a light with a shadow");
                lighting.inputs.slot_targets.of(&self.slot).shadow_map(
                    self.slot.index,
                    light.kind,
                    shadow,
                    &lighting.inputs,
                )
            })
        };
        lighting.record(&self.slot, true, true);

        let mut statements = Vec::new();
        let factor = phong::shadow_node(
            self.slot.index,
            &map,
            lighting.received_shadow_position.as_ref(),
            &mut statements,
        );
        // `mix( 1, shadowNode, shadowIntensity ).toVar()`.
        let factor = to_var(None, factor);
        block(
            statements,
            match factor.ty() {
                Type::Vec3 => factor,
                _ => factor.to(Type::Vec3),
            },
        )
    }
}

#[test]
fn shadow_targets_follow_the_last_graph_without_another_lookup() {
    use crate::lights::DirectionalLight;
    use crate::math::Color;

    let light = DirectionalLight::new(Color::default(), 1.0);
    let targets = SlotTargets::default();
    let first = ShadowNode::new(&light, None);
    let second = ShadowNode::new(&light, None);
    let maps = Rc::downgrade(&targets.of(&first.slot));
    let matrix = Rc::downgrade(super::tsl::shadow_matrix(first.slot.index).as_rc());
    drop(first);
    targets.sweep();
    assert!(Rc::ptr_eq(
        &matrix.upgrade().unwrap(),
        super::tsl::shadow_matrix(second.slot.index).as_rc()
    ));
    assert!(Rc::ptr_eq(
        &maps.upgrade().unwrap(),
        &targets.of(&second.slot)
    ));
    drop(second);
    targets.sweep();
    assert!(maps.upgrade().is_none());
    assert!(matrix.upgrade().is_none());
}
