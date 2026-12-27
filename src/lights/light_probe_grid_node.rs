//! Port of `three.js/examples/jsm/tsl/lighting/LightProbeGridNode.js`: the
//! light node that applies a [`LightProbeGrid`] to a scene.
//!
//! Three registers it from the addon (`LightProbeGrid.registerNode()`). It
//! lives beside the other lights here because `LightsNode`'s list is a list of
//! [`LightKind`](super::LightKind)s, not of open classes; the grid object
//! itself is in [`crate::addons::lighting`].
//!
//! [`LightProbeGrid`]: crate::addons::lighting::LightProbeGrid

use std::cell::Cell;
use std::rc::Rc;

use crate::math::Box3;
use crate::nodes::node::LiveValue;
use crate::nodes::tsl::{
    all, array, float, get_sh_irradiance_at_with, if_then, light_probe_irradiance,
    light_probe_priority, normal_world, position_world, step, texture_3d, to_const, uniform, vec3,
    vec3_join, vec3s, Texture3DNode,
};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};
use crate::textures::Data3DTexture;

/// Padding texels at each boundary of every atlas sub-volume.
pub const ATLAS_PADDING: u32 = 1;

/// The fields of a `LightProbeGrid` its node reads: the light and the node
/// share them, so the uniforms follow the grid without either owning the
/// other.
#[derive(Debug)]
pub(crate) struct LightProbeGridState {
    /// `grid.boundingBox`.
    pub bounding_box: Cell<Box3>,
    /// `grid.resolution`.
    pub resolution: (u32, u32, u32),
    /// `grid.priority`.
    pub priority: Cell<f64>,
    /// `grid.intensity`, which lives on the light itself:
    /// [`LightProbeGridNode::update`] copies it.
    pub intensity: Cell<f64>,
    /// `grid.texture` — the packed SH atlas.
    pub texture: Data3DTexture,
}

/// `class LightProbeGridNode extends AnalyticLightNode`. Cloning is a handle
/// copy: a grid has one node, whose uniforms every material shares.
#[derive(Clone, Debug)]
pub struct LightProbeGridNode(Rc<Inner>);

#[derive(Debug)]
struct Inner {
    /// `light.id`, which `LightsNode.customCacheKey()` hashes: from a
    /// never-reused counter, see [`LightProbeGridNode`]'s `Hash`.
    id: usize,
    state: Rc<LightProbeGridState>,
    min: NodeRef,
    max: NodeRef,
    resolution: NodeRef,
    intensity: NodeRef,
    priority: NodeRef,
}

/// By identity: the uniforms and the atlas a program binds are this node's.
///
/// The identity is a counter and not the node's address. A material keeps the
/// programs built for grids that are gone, and a later grid can be allocated
/// where one of those was: it would be drawn with the dead grid's atlas.
impl std::hash::Hash for LightProbeGridNode {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.id.hash(state);
    }
}

impl LightProbeGridNode {
    pub(crate) fn new(state: Rc<LightProbeGridState>) -> Self {
        let live = |ty, group, read: fn(&LightProbeGridState) -> Vec<f64>| {
            let state = state.clone();
            uniform(
                UniformSource::Live(LiveValue::new(move || read(&state))),
                ty,
                group,
                None,
            )
        };
        let min = live(Type::Vec3, UniformGroup::Object, |state| {
            let min = state.bounding_box.get().min;
            vec![min.x, min.y, min.z]
        });
        let max = live(Type::Vec3, UniformGroup::Object, |state| {
            let max = state.bounding_box.get().max;
            vec![max.x, max.y, max.z]
        });
        let resolution = live(Type::Vec3, UniformGroup::Object, |state| {
            let (x, y, z) = state.resolution;
            vec![f64::from(x), f64::from(y), f64::from(z)]
        });
        // Bounce grid intensity changes between bake passes within a frame.
        let intensity = live(Type::F32, UniformGroup::Render, |state| {
            vec![state.intensity.get()]
        });
        let priority = live(Type::F32, UniformGroup::Render, |state| {
            vec![state.priority.get()]
        });
        thread_local! {
            static GRID_ID: Cell<usize> = const { Cell::new(0) };
        }
        let id = GRID_ID.with(|next| next.replace(next.get() + 1));
        Self(Rc::new(Inner {
            id,
            state,
            min,
            max,
            resolution,
            intensity,
            priority,
        }))
    }

    /// `update()`, `NodeUpdateType.RENDER`. The box, the resolution and the
    /// priority are read from the shared state when the uniforms are written;
    /// the intensity is the light's own field.
    pub(crate) fn update(&self, intensity: f64) {
        self.0.state.intensity.set(intensity);
    }

    /// `setup( builder )`: the statements that make this grid's irradiance the
    /// fragment's, where the fragment is inside the grid and no grid of a
    /// higher priority has claimed it.
    pub(crate) fn setup(&self, out: &mut Vec<NodeRef>) {
        let Inner {
            state,
            min,
            max,
            resolution: res,
            intensity,
            priority,
            ..
        } = &*self.0;

        let spacing = max.sub(min.clone()).div(res.clone());

        // An axis with a single probe isn't offset along the normal, since
        // that offset would span the whole grid.
        let sample_pos = position_world().add(
            normal_world()
                .mul(spacing.clone())
                .mul(0.5)
                .mul(step(1.5, res.clone())),
        );

        // Grow the bounds by 1% of a cell, so fragments on the bounds aren't
        // left out by precision errors or samples outside of the triangle.
        let margin = spacing.mul(0.01);
        let inside = all(sample_pos.greater_than_equal(min.sub(margin.clone())))
            .and(all(sample_pos.less_than_equal(max.add(margin))));

        // `vec3().toVar( 'lightProbeIrradiance' )` and `INFINITY.negate()
        // .toVar( 'lightProbePriority' )`: `toVar()` puts each on the stack.
        // The second grid of a material finds them declared.
        out.push(light_probe_irradiance());
        out.push(light_probe_priority());

        let prioritized = priority.greater_than_equal(light_probe_priority());

        let irradiance = to_const(
            None,
            get_grid_irradiance(
                &state.texture,
                min,
                max,
                res,
                intensity,
                position_world(),
                normal_world(),
            ),
        );
        // Fragments can be located in multiple grids but only the one with the
        // highest priority defines the irradiance; on ties the most recently
        // created grid wins.
        out.push(if_then(
            inside.and(prioritized),
            vec![
                irradiance.clone(),
                light_probe_irradiance().assign(irradiance),
                light_probe_priority().assign(priority.clone()),
            ],
        ));
    }
}

/// `evaluateGridIrradiance( atlas, uvw, res, normal )`: samples the packed SH
/// atlas and evaluates L2 irradiance for the given normal.
///
/// The atlas stores the seven RGBA sub-volumes stacked along Z, each occupying
/// `( nz + 2 )` slices: one padding slice (a copy of the nearest edge slice) at
/// each end to prevent color bleeding when the hardware trilinear filter reads
/// across a sub-volume boundary. `atlas` is `texture3D( texture )` at level 0.
pub fn evaluate_grid_irradiance(
    atlas: &Texture3DNode,
    uvw: NodeRef,
    res: NodeRef,
    normal: NodeRef,
) -> NodeRef {
    let nz = res.z();
    let padded_slices = nz.add(2.0 * f64::from(ATLAS_PADDING));
    let atlas_depth = padded_slices.mul(7.0);
    let uv_z_base = uvw.z().mul(nz).add(f64::from(ATLAS_PADDING));

    let slice = |t: f64| {
        atlas.sample(vec3_join(vec![
            uvw.xy(),
            uv_z_base.add(padded_slices.mul(t)).div(atlas_depth.clone()),
        ]))
    };
    let s: Vec<NodeRef> = (0..7).map(|t| slice(f64::from(t))).collect();

    // Unpack 9 vec3 L2 SH coefficients and evaluate irradiance.
    let sh = array(vec![
        s[0].xyz(),
        vec3_join(vec![s[0].w(), s[1].xy()]),
        vec3_join(vec![s[1].zw(), s[2].x()]),
        s[2].swizzle("yzw"),
        s[3].xyz(),
        vec3_join(vec![s[3].w(), s[4].xy()]),
        vec3_join(vec![s[4].zw(), s[5].x()]),
        s[5].swizzle("yzw"),
        s[6].xyz(),
    ]);

    get_sh_irradiance_at_with(normal, |index| sh.element(index)).max(vec3(0.0, 0.0, 0.0))
}

/// `getGridIrradiance()`: the irradiance of a light probe grid at a
/// world-space position and normal.
fn get_grid_irradiance(
    texture: &Data3DTexture,
    min: &NodeRef,
    max: &NodeRef,
    res: &NodeRef,
    intensity: &NodeRef,
    position: NodeRef,
    normal: NodeRef,
) -> NodeRef {
    let range = max.sub(min.clone());
    let spacing = range.div(res.clone());

    // Offset along the normal by half a probe spacing. The bounds hold one
    // cell per probe, so they map directly to the probe grid; clamp to the
    // outermost texel centers.
    let sample_pos = position.add(normal.mul(spacing).mul(0.5));
    let half_texel = vec3s(0.5).div(res.clone());
    let uvw = sample_pos
        .sub(min.clone())
        .div(range)
        .clamp(half_texel.clone(), half_texel.one_minus());

    let atlas = texture_3d(texture, float(0.0));
    evaluate_grid_irradiance(&atlas, uvw, res.clone(), normal).mul(intensity.clone())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

    use crate::addons::lighting::LightProbeGrid;

    /// Each grid is dropped before the next is made, so the allocator is free
    /// to hand its address on; the program cache must still tell them apart.
    #[test]
    fn a_later_grid_never_hashes_as_a_dropped_one() {
        let hasher = BuildHasherDefault::<DefaultHasher>::default();
        let hashes: HashSet<u64> = (0..64)
            .map(|_| {
                let grid = LightProbeGrid::with_resolution(1.0, 1.0, 1.0, (2, 2, 2)).unwrap();
                hasher.hash_one(grid.node())
            })
            .collect();
        assert_eq!(hashes.len(), 64);
    }
}
