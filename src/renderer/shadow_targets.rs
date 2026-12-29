//! The textures one light's shadow renders into, and `ShadowNode.updateBefore()`
//! for a light a node graph names itself. The passes are `render_light_shadow`
//! in `mod.rs`, shared with the scene's own lights.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

use super::{light_state, LightState, PassMode, RenderTarget, RenderTargetOptions, Renderer};
use crate::cameras::RenderCamera;
use crate::core::{Layers, ObjectRef};
use crate::lights::{
    vsm_pass_horizontal, vsm_pass_vertical, LightKind, LightShadow, ShadowFilter, ShadowFilterFn,
    ShadowFilterMap, ShadowMapType,
};
use crate::materials::phong::ShadowMap;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{CoordinateSystem, Matrix4, Vector2};
use crate::nodes::lighting::{LightRead, LightSlot, LightingInputs};
use crate::objects::Scene;
use crate::textures::{CubeDepthTexture, DepthTexture, TextureFilter, TextureType};

/// Only PCF uses bilinear hardware comparisons.
pub(super) fn depth_filter(shadow_type: ShadowMapType) -> TextureFilter {
    if shadow_type == ShadowMapType::Pcf {
        TextureFilter::Linear
    } else {
        TextureFilter::Nearest
    }
}

/// `ShadowNode`'s VSM state for one light: the two `RGFormat` /
/// `HalfFloatType` blur targets and the quad materials that fill them. Built
/// once, like three's, so the materials keep their ids and the programs stay
/// cached.
pub(super) struct VsmPasses {
    pub(super) vertical: RenderTarget,
    pub(super) horizontal: RenderTarget,
    pub(super) vertical_material: MeshBasicNodeMaterial,
    pub(super) horizontal_material: MeshBasicNodeMaterial,
}

impl VsmPasses {
    fn new(index: usize, depth: &DepthTexture, width: u32, height: u32) -> Self {
        // `builder.createRenderTarget( w, h, { format: RGFormat, type:
        // HalfFloatType, depthBuffer: false } )`.
        let target = || {
            let target = RenderTarget::new_with_options(
                width,
                height,
                RenderTargetOptions {
                    texture_type: TextureType::HalfFloat,
                    samples: 0,
                    depth_buffer: false,
                    min_filter: TextureFilter::Linear,
                    mag_filter: TextureFilter::Linear,
                },
            )
            .expect("three-rs: HalfFloat is a colour type");
            target.set_rg_format();
            target
        };
        let vertical = target();
        let horizontal = target();
        let mut vertical_material = MeshBasicNodeMaterial::new();
        vertical_material.name = "VSMVertical".into();
        vertical_material.fragment_node = Some(vsm_pass_vertical(index, depth));
        let mut horizontal_material = MeshBasicNodeMaterial::new();
        horizontal_material.name = "VSMHorizontal".into();
        horizontal_material.fragment_node = Some(vsm_pass_horizontal(index, &vertical.texture()));
        Self {
            vertical,
            horizontal,
            vertical_material,
            horizontal_material,
        }
    }
}

/// One light's shadow render targets, each made on first use. No borrow is held
/// across a render, so a nested render can reach the same light.
#[derive(Default)]
pub(crate) struct ShadowTargets {
    /// The scene light's requested planar texture. Graph slots own their maps.
    light_depth: Option<DepthTexture>,
    planar: RefCell<Option<RenderTarget>>,
    vsm: RefCell<Option<VsmPasses>>,
    /// The cube a [`LightSlot`] renders into; a scene light's is on its
    /// [`LightShadow`].
    cube_depth: RefCell<Option<CubeDepthTexture>>,
    /// The cube last given GPU textures, with its colour attachment.
    pub(super) cube: RefCell<Option<(CubeDepthTexture, wgpu::Texture)>>,
    /// The last planar draw, including a quad's deferred VSM blur.
    /// Compiling a program can allocate targets without drawing them.
    pub(super) planar_draw: Cell<Option<ShadowMapType>>,
}

impl ShadowTargets {
    /// `ShadowNode.setupRenderTarget()`: an `rgba8unorm` colour target —
    /// sampled only with `shadowMap.transmitted`, where it holds each caster's
    /// `castShadowNode` — plus the `depth24plus` `ShadowDepthTexture` every
    /// `textureSampleCompare` reads.
    pub(super) fn planar(&self, map_size: Vector2) -> RenderTarget {
        self.planar
            .borrow_mut()
            .get_or_insert_with(|| {
                let target = RenderTarget::new_with_options(
                    map_size.x as u32,
                    map_size.y as u32,
                    RenderTargetOptions {
                        texture_type: TextureType::UnsignedByte,
                        samples: 0,
                        depth_buffer: true,
                        min_filter: TextureFilter::Linear,
                        mag_filter: TextureFilter::Linear,
                    },
                )
                .expect("three-rs: the shadow target is an UnsignedByte colour type");
                let depth = self.light_depth.clone().unwrap_or_default();
                // A light can move to a new target with a different size.
                depth.inner().borrow_mut().gpu = Default::default();
                depth.set_filters(TextureFilter::Linear, TextureFilter::Linear);
                target.set_depth_texture(depth);
                target
            })
            .clone()
    }

    /// Reads the light's VSM passes, making them on first use.
    pub(super) fn with_vsm<R>(
        &self,
        index: usize,
        depth: &DepthTexture,
        map_size: Vector2,
        read: impl FnOnce(&VsmPasses) -> R,
    ) -> R {
        let mut vsm = self.vsm.borrow_mut();
        let (width, height) = (map_size.x as u32, map_size.y as u32);
        read(vsm.get_or_insert_with(|| VsmPasses::new(index, depth, width, height)))
    }

    fn cube_depth(&self, map_size: Vector2) -> CubeDepthTexture {
        self.cube_depth
            .borrow_mut()
            .get_or_insert_with(|| CubeDepthTexture::new(map_size.x as u32))
            .clone()
    }

    /// `ShadowNode.setupShadow()`'s choice of texture and filter for a spot or
    /// directional light: the VSM moments, or the depth map, with the colour
    /// target beside it under `shadowMap.transmitted`.
    pub(super) fn planar_map(
        &self,
        index: usize,
        shadow: &LightShadow,
        shadow_type: ShadowMapType,
        transmitted: bool,
        logarithmic_depth_buffer: bool,
    ) -> ShadowMap {
        let map_size = shadow.map_size;
        let filter_node = shadow.filter_node.as_ref();
        let target = self.planar(map_size);
        let depth = target
            .depth_texture()
            .expect("three-rs: the shadow target has a depth texture");
        let filter = ShadowFilter::of(shadow_type, filter_node);
        let map = if shadow_type == ShadowMapType::Vsm {
            let moments = self.with_vsm(index, &depth, map_size, |vsm| vsm.horizontal.texture());
            ShadowMap::Filtered {
                map: ShadowFilterMap::Moments(moments),
                filter,
            }
        } else if matches!(filter, ShadowFilter::Pcf) {
            ShadowMap::Planar(depth)
        } else {
            ShadowMap::Filtered {
                map: ShadowFilterMap::Depth(depth),
                filter,
            }
        };
        let map = if transmitted {
            ShadowMap::Transmitted {
                map: Box::new(map),
                color: target.texture(),
            }
        } else {
            map
        };
        if logarithmic_depth_buffer && !shadow.camera.is_orthographic() {
            ShadowMap::Logarithmic(Box::new(map))
        } else {
            map
        }
    }

    /// `PointShadowNode.getShadowFilterFn( type )`: `BasicPointShadowFilter`
    /// for `BasicShadowMap`, `PointShadowFilter` for everything else — VSM
    /// included — unless the light brings its own `filterNode`.
    pub(super) fn cube_map(
        depth: CubeDepthTexture,
        shadow_type: ShadowMapType,
        filter_node: Option<&ShadowFilterFn>,
    ) -> ShadowMap {
        let filter = match (filter_node, shadow_type) {
            (Some(filter), _) => ShadowFilter::Custom(filter.clone()),
            (None, ShadowMapType::Basic) => ShadowFilter::Basic,
            (None, _) => ShadowFilter::Pcf,
        };
        match filter {
            ShadowFilter::Pcf => ShadowMap::Cube(depth),
            filter => ShadowMap::Filtered {
                map: ShadowFilterMap::Cube(depth),
                filter,
            },
        }
    }

    /// The map a [`LightSlot`]'s shadow is read from. It holds handles only;
    /// [`Renderer::render_slot_shadow`] draws into them.
    pub(crate) fn shadow_map(
        &self,
        index: usize,
        kind: LightKind,
        shadow: &LightShadow,
        inputs: &LightingInputs,
    ) -> ShadowMap {
        let filter_node = shadow.filter_node.as_ref();
        if kind == LightKind::Point {
            let depth = self.cube_depth(shadow.map_size);
            return Self::cube_map(depth, inputs.shadow_map_type, filter_node);
        }
        self.planar_map(
            index,
            shadow,
            inputs.shadow_map_type,
            inputs.shadow_map_transmitted,
            crate::nodes::builder::current_context(|cx| cx.logarithmic_depth_buffer),
        )
    }
}

/// A renderer's [`ShadowTargets`] for each [`LightSlot`] it draws. They hold
/// GPU textures of its device, so two renderers sharing a light share none.
#[derive(Clone, Default)]
#[doc(hidden)]
pub struct SlotTargets(Rc<RefCell<HashMap<usize, SlotEntry>>>);

struct SlotEntry {
    slot: Weak<()>,
    targets: Rc<ShadowTargets>,
}

impl std::fmt::Debug for SlotTargets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SlotTargets")
    }
}

impl SlotTargets {
    /// A renderer keeps one set of targets per live slot.
    pub(crate) fn of(&self, slot: &LightSlot) -> Rc<ShadowTargets> {
        self.0
            .borrow_mut()
            .entry(slot.index)
            .or_insert_with(|| SlotEntry {
                slot: Rc::downgrade(&slot.alive),
                targets: Rc::default(),
            })
            .targets
            .clone()
    }

    pub(crate) fn sweep(&self) {
        self.0
            .borrow_mut()
            .retain(|_, entry| entry.slot.strong_count() > 0);
    }
}

/// `frame.scene` and what of `frame.camera` a shadow render reads.
pub(super) struct ShadowScene {
    /// `None` draws an empty map.
    pub(super) root: Option<ObjectRef>,
    /// A detached caster root still belongs to the destination scene's pass.
    pub(super) scene_id: Option<u32>,
    pub(super) layers: Layers,
    pub(super) coordinate_system: CoordinateSystem,
    pub(super) mode: PassMode,
    /// The slots `compile()` has been through.
    compiled: RefCell<HashSet<usize>>,
}

impl ShadowScene {
    pub(super) fn new(
        scene: &Scene,
        subtree: Option<&ObjectRef>,
        camera: &dyn RenderCamera,
        mode: PassMode,
    ) -> Self {
        Self {
            root: Some(subtree.unwrap_or(&scene.node).clone()),
            scene_id: Some(scene.node.borrow().id),
            layers: camera.layers(),
            coordinate_system: camera.coordinate_system(),
            mode,
            compiled: RefCell::default(),
        }
    }

    fn empty() -> Self {
        Self {
            root: None,
            scene_id: None,
            layers: Layers::default(),
            coordinate_system: CoordinateSystem::WebGpu,
            mode: PassMode::Draw,
            compiled: RefCell::default(),
        }
    }
}

impl Renderer {
    /// Replacing a scene light's depth texture invalidates the VSM passes that read it.
    pub(super) fn scene_shadow_targets(
        &mut self,
        index: usize,
        depth: Option<&DepthTexture>,
    ) -> Rc<ShadowTargets> {
        let targets = self.shadow_targets.entry(index).or_default();
        if targets.light_depth.as_ref().map(DepthTexture::id) != depth.map(DepthTexture::id) {
            *targets = Rc::new(ShadowTargets {
                light_depth: depth.cloned(),
                ..ShadowTargets::default()
            });
        }
        targets.clone()
    }

    /// `ShadowNode.updateBefore()`. A quad has no scene of its own to cast
    /// shadows, so it reads the map as a scene render left it.
    pub(crate) fn render_slot_shadow(&mut self, slot: &LightSlot) {
        let scene = self.shadow_scene.clone();
        // Both the pipeline walk and the material update can request a slot.
        if scene.as_ref().is_some_and(|scene| {
            scene.mode == PassMode::Compile && !scene.compiled.borrow_mut().insert(slot.index)
        }) {
            return;
        }
        let targets = self.slot_targets.of(slot);
        let cube_depth = {
            let object = slot.light.borrow();
            let light = object.light().expect("three-rs: a slot holds a light");
            slot.with_shadow(light.shadow.as_deref(), |shadow| {
                shadow
                    .filter(|_| light.kind == LightKind::Point)
                    .map(|shadow| targets.cube_depth(shadow.map_size))
            })
        };
        if scene.is_none() && self.reuse_slot_depth(slot, &targets, cube_depth.as_ref()) {
            return;
        }
        let scene = scene.unwrap_or_else(|| ShadowScene::empty().into());
        self.render_light_shadow(
            slot.index,
            &slot.light,
            slot.own_shadow.as_ref(),
            cube_depth,
            &targets,
            &scene,
        );
    }

    /// A quad can switch filters without a scene draw. Its VSM passes must
    /// then blur the last depth image, even if an older pair of moments exists.
    fn reuse_slot_depth(
        &mut self,
        slot: &LightSlot,
        targets: &ShadowTargets,
        cube: Option<&CubeDepthTexture>,
    ) -> bool {
        let shadow_type = self.shadow_map_type.resolved();
        let filter = depth_filter(shadow_type);
        if let Some(depth) = cube {
            depth.set_filters(filter, filter);
            return targets.cube.borrow().is_some();
        }
        let Some(previous) = targets.planar_draw.get() else {
            return false;
        };
        let target = targets
            .planar
            .borrow()
            .clone()
            .expect("a drawn shadow has a target");
        let depth = target.depth_texture().expect("a planar shadow has depth");
        depth.set_filters(filter, filter);
        if shadow_type == ShadowMapType::Vsm && previous != ShadowMapType::Vsm {
            let mut shadow = {
                let object = slot.light.borrow();
                let light = object.light().expect("three-rs: a slot holds a light");
                slot.with_shadow(light.shadow.as_deref(), |shadow| shadow.cloned())
                    .expect("three-rs: a shadow slot has a shadow")
            };
            let (width, height) = target.size();
            shadow.map_size.set(f64::from(width), f64::from(height));
            self.render_vsm_passes(
                slot.index,
                &slot.light,
                &depth,
                &shadow,
                targets,
                PassMode::Draw,
            );
            targets.planar_draw.set(Some(shadow_type));
        }
        true
    }

    /// [`compile`](Self::compile)'s half: the casters' programs for every map
    /// `reads` owns.
    pub(super) fn compile_slot_shadows(&mut self, reads: &[LightRead]) {
        for read in reads.iter().filter(|read| read.own_map) {
            self.render_slot_shadow(&read.slot);
        }
    }
}

/// The uniforms of every light `reads` names by its slot.
pub(super) fn slot_states(reads: &[LightRead], camera_view: &Matrix4) -> Vec<(usize, LightState)> {
    reads
        .iter()
        .filter(|read| read.own_index)
        .map(|LightRead { slot, own_map, .. }| {
            let mut object = slot.light.borrow_mut();
            // Only spot lights project without a shadow draw. Refreshing a
            // point light here would overwrite the cube translation mid-pass.
            let project = !own_map && object.light().is_some_and(|light| light.kind.is_spot());
            let own = slot.own_shadow.as_ref().map(RefCell::borrow);
            let state = light_state(&mut object, own.as_deref(), camera_view, project);
            (slot.index, state)
        })
        .collect()
}
