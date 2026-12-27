//! `three.js/src/nodes/lighting/ShadowBaseNode.js`, as the hook an addon's
//! shadow node needs: a class that takes over a light's shadow but builds it
//! from ordinary `ShadowNode`s of its own.

use super::shadow_filter::{ShadowFilter, ShadowFilterMap};
use crate::cameras::RenderCamera;
use crate::core::ObjectRef;
use crate::materials::phong;
use crate::nodes::tsl::shadow_intensity;
use crate::nodes::NodeRef;
use crate::textures::DepthTexture;

/// One `ShadowNode` a [`ShadowBaseNode`] owns, set up and ready to be read:
/// the statements `shadowNode.setup()` leaves in the enclosing stack (its
/// `shadowPositionWorld` assignment) and the `float` factor it returns.
///
/// Three builds the node where it is first read, so inside an `If()` its
/// statements land in that block. Push `statements` into the block that reads
/// `node`.
pub struct ShadowSetup {
    /// What the shadow node assigns before its factor is read.
    pub statements: Vec<NodeRef>,
    /// The shadow factor, 1 where the light reaches.
    pub node: NodeRef,
    /// What the methods read; `None` for a point light's shadow, which has no
    /// planar coordinate.
    pub(crate) planar: Option<PlanarShadow>,
}

/// The map of one spot or directional light's shadow, and how it is read.
#[derive(Clone, Debug)]
pub(crate) struct PlanarShadow {
    pub index: usize,
    pub map: ShadowFilterMap,
    pub filter: ShadowFilter,
}

impl ShadowSetup {
    fn planar(&self) -> &PlanarShadow {
        self.planar
            .as_ref()
            .expect("three-rs: a point light's shadow has no shadow coordinate")
    }

    /// `shadowNode.setupShadowCoord( builder, shadowPosition )`: the uv and
    /// the depth, with this shadow's `bias`, of a position a shadow matrix has
    /// projected.
    pub fn setup_shadow_coord(&self, shadow_position: &NodeRef) -> NodeRef {
        phong::shadow_coord(self.planar().index, shadow_position)
    }

    /// `shadowNode.setupShadowFilter( builder, { …, shadowCoord, depthLayer } )`:
    /// the shadow's filter at `shadow_coord`, 1 outside the map. `depth_layer`
    /// is the layer to read when the map is a depth array
    /// ([`ShadowBaseNode::depth_array`]).
    pub fn setup_shadow_filter(
        &self,
        shadow_coord: &NodeRef,
        depth_layer: Option<NodeRef>,
    ) -> NodeRef {
        let shadow = self.planar();
        phong::shadow_filter(
            shadow.index,
            &shadow.map,
            &shadow.filter,
            shadow_coord,
            depth_layer,
        )
    }
}

/// The `reference( …, light.shadow )` nodes of the light a
/// [`ShadowBaseNode`] belongs to.
pub struct ShadowReferences {
    pub(crate) index: usize,
}

impl ShadowReferences {
    /// `lightShadowMatrix( light ).mul( vec4( shadowPositionWorld.add(
    /// normalWorld.mul( normalBias ) ), 1 ) )`.
    ///
    /// The matrix is `light.shadow.matrix`, which nothing but
    /// [`update_before`](ShadowBaseNode::update_before) brings up to date: the
    /// owning light's own map is not rendered.
    pub fn shadow_position(&self) -> NodeRef {
        phong::shadow_position(self.index)
    }

    /// `reference( 'intensity', 'float', shadow )`.
    pub fn intensity(&self) -> NodeRef {
        shadow_intensity(self.index)
    }
}

/// A class extending three's `ShadowBaseNode`, assigned to
/// [`LightShadow::shadow_base_node`](super::LightShadow::shadow_base_node)
/// (three's `light.shadow.shadowNode`) to replace the light's own shadow.
///
/// Three's subclasses create `ShadowNode`s inside `setup()`, and each of those
/// renders its map from its own `updateBefore()`. The port renders every
/// shadow map before any material is built, so the two halves are asked for
/// separately: [`update_before`](Self::update_before) answers with the lights
/// to render, and [`setup`](Self::setup) receives a [`ShadowSetup`] for each,
/// in the same order.
pub trait ShadowBaseNode {
    /// `updateBefore( frame )`: places the lights whose shadow maps are
    /// rendered in place of the owning light's, and returns them. Called once
    /// per render that draws the light, with the camera of that render, before
    /// the maps are.
    ///
    /// The lights are the `LwLight`s of three's subclasses. Each must be a
    /// light object with `cast_shadow` set, a shadow of its own and a current
    /// world matrix, and none may be in the scene, where it would shine.
    fn update_before(&self, camera: &dyn RenderCamera) -> Vec<ObjectRef>;

    /// The depth array texture the lights share, one layer each, in place of a
    /// map each. All of them are then drawn by one render, through an
    /// `ArrayCamera` of their shadow cameras, with the culling that implies: a
    /// caster any of them sees is drawn into every layer.
    ///
    /// The renderer sizes the texture from the first light's `map_size` and
    /// sets its filters. It must have as many layers as
    /// [`update_before`](Self::update_before) returns lights, and every light
    /// a spot or directional one.
    fn depth_array(&self) -> Option<DepthTexture> {
        None
    }

    /// `setup( builder )`: the light's shadow factor, a `float` or `vec3`,
    /// from the factors of the lights [`update_before`](Self::update_before)
    /// returned. `shadow` reads the owning light's own shadow.
    /// `setupShadowPosition()` has already run; other statements go to `out`.
    fn setup(
        &self,
        shadow: &ShadowReferences,
        shadows: Vec<ShadowSetup>,
        out: &mut Vec<NodeRef>,
    ) -> NodeRef;

    /// What [`setup`](Self::setup) branches on, for the program key. A node
    /// that always builds the same graph can leave it at 0.
    fn cache_key(&self) -> u64 {
        0
    }
}
