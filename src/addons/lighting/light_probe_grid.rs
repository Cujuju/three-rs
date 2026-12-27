//! Port of `three.js/examples/jsm/lighting/LightProbeGrid.js`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::core::ObjectRef;
use crate::error::Error;
use crate::lights::{light_probe_grid, LightProbeGridNode, LightProbeGridState, ATLAS_PADDING};
use crate::math::{Box3, Vector3};
use crate::renderer::{RenderTarget, RenderTargetOptions};
use crate::textures::{Data3DTexture, TextureType};

use super::light_probe_grid_bake::BakeResources;

/// `class LightProbeGrid extends Light` — a 3D grid of L2 spherical harmonic
/// irradiance probes, whose nine coefficients per probe are packed into one
/// RGBA half-float 3D atlas.
///
/// This is a handle: the light itself is [`object`](Self::object), which is
/// what goes into the scene, and cloning the handle is cloning the JavaScript
/// reference. `intensity` is the light's own field.
///
/// `width`, `height`, `depth` and `resolution` are fixed at construction, as
/// they are in three.js where the atlas is only ever allocated once.
#[derive(Clone, Debug)]
pub struct LightProbeGrid(pub(super) Rc<Inner>);

pub(super) struct Inner {
    object: ObjectRef,
    size: Vector3,
    pub(super) state: Rc<LightProbeGridState>,
    node: LightProbeGridNode,
    render_target: RenderTarget,
    pub(super) bake: RefCell<BakeResources>,
}

/// The grid's own fields; what a bake keeps is scratch.
impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LightProbeGrid")
            .field("size", &self.size)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl LightProbeGrid {
    /// `new LightProbeGrid( width, height, depth )`: one probe per world unit
    /// along each axis, and at least one.
    pub fn new(width: f64, height: f64, depth: f64) -> Result<Self, Error> {
        let probes = |size: f64| (size + 0.5).floor().max(1.0) as u32;
        Self::with_resolution(
            width,
            height,
            depth,
            (probes(width), probes(height), probes(depth)),
        )
    }

    /// `new LightProbeGrid( width, height, depth, widthProbes, heightProbes,
    /// depthProbes )`.
    ///
    /// # Errors
    ///
    /// If an axis has no probe, or the atlas is larger than a render target
    /// can be.
    pub fn with_resolution(
        width: f64,
        height: f64,
        depth: f64,
        resolution: (u32, u32, u32),
    ) -> Result<Self, Error> {
        let (nx, ny, nz) = resolution;
        // `_ensureTextures()`. Atlas depth: 7 sub-volumes, each with
        // ATLAS_PADDING slices at both ends.
        let atlas_depth = 7 * (nz + 2 * ATLAS_PADDING);
        let render_target = RenderTarget::new_3d(
            nx,
            ny,
            atlas_depth,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                depth_buffer: false,
                ..Default::default()
            },
        )?;
        let texture = render_target
            .texture_3d()
            .expect("three-rs: a 3D render target has a volume");
        let state = Rc::new(LightProbeGridState {
            bounding_box: Cell::new(Box3::default()),
            resolution,
            priority: Cell::new(0.0),
            intensity: Cell::new(1.0),
            texture,
        });
        let node = LightProbeGridNode::new(state.clone());
        let grid = Self(Rc::new(Inner {
            object: light_probe_grid(node.clone()),
            size: Vector3::new(width, height, depth),
            state,
            node,
            render_target,
            bake: RefCell::default(),
        }));
        grid.update_bounding_box();
        Ok(grid)
    }

    /// The light: what is added to the scene, positioned and hidden.
    pub fn object(&self) -> ObjectRef {
        self.0.object.clone()
    }

    /// The node materials are lit through.
    pub fn node(&self) -> LightProbeGridNode {
        self.0.node.clone()
    }

    /// `( grid.width, grid.height, grid.depth )`.
    pub fn size(&self) -> Vector3 {
        self.0.size
    }

    /// `grid.resolution`.
    pub fn resolution(&self) -> (u32, u32, u32) {
        self.0.state.resolution
    }

    /// `grid.boundingBox`: the world-space bounds, updated by
    /// [`update_bounding_box`](Self::update_bounding_box).
    pub fn bounding_box(&self) -> Box3 {
        self.0.state.bounding_box.get()
    }

    /// `grid.priority`: where grids overlap, the one with the higher priority
    /// lights the fragment, and the most recently created one on a tie.
    pub fn priority(&self) -> f64 {
        self.0.state.priority.get()
    }

    /// `grid.priority = value`.
    pub fn set_priority(&self, priority: f64) {
        self.0.state.priority.set(priority);
    }

    /// `grid.texture`: the packed SH atlas.
    pub fn texture(&self) -> Data3DTexture {
        self.0.state.texture.clone()
    }

    /// `grid._renderTarget`.
    pub(crate) fn render_target(&self) -> &RenderTarget {
        &self.0.render_target
    }

    /// `getProbePosition( ix, iy, iz )`: the world-space position of a probe.
    pub fn get_probe_position(&self, ix: u32, iy: u32, iz: u32) -> Vector3 {
        let position = self.0.object.borrow().position;
        let (nx, ny, nz) = self.resolution();
        let size = self.0.size;
        let along = |center: f64, size: f64, index: u32, count: u32| {
            center - size / 2.0 + (f64::from(index) + 0.5) * size / f64::from(count)
        };
        Vector3::new(
            along(position.x, size.x, ix, nx),
            along(position.y, size.y, iy, ny),
            along(position.z, size.z, iz, nz),
        )
    }

    /// `updateBoundingBox()`: call it after moving the grid.
    pub fn update_bounding_box(&self) {
        let position = self.0.object.borrow().position;
        let mut bounding_box = Box3::default();
        bounding_box.set_from_center_and_size(&position, &self.0.size);
        self.0.state.bounding_box.set(bounding_box);
    }
}
