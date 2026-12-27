//! Port of `examples/jsm/tsl/utils/SoftParticles.js`: an opacity that fades
//! a sprite out where it meets the scene behind it, after the "Soft
//! Particles" white paper (NVIDIA, Tristan Lorach). Gated through
//! `webgpu_particles_soft`'s smoke (`soft_particles_match_three` in
//! `tests/nodes_display_wgsl.rs`).

use std::rc::Rc;

use super::{
    block, call, camera_far, camera_near, depth_to_view_z_deferred, float, inline_fn,
    position_view, shader_fn, to_const,
};
use crate::nodes::builder::current_context;
use crate::nodes::display::viewport_depth_texture;
use crate::nodes::node::{FnDef, Lazy, NodeRef, Type};

/// The parameters of [`soft_particles`], three's defaults in [`Default`].
#[derive(Clone)]
pub struct SoftParticlesOptions {
    /// `opacity`: the sprite's base opacity, which the fade multiplies.
    /// `float( 1 )`.
    pub opacity: NodeRef,
    /// `distance`: how far in front of the scene, in world units, the sprite
    /// is opaque again. `1`.
    pub distance: NodeRef,
    /// `contrast`: the power of the fade curve. `1` is linear, higher values
    /// sharpen the transition. `2`.
    pub contrast: NodeRef,
    /// `viewportDepth`: the opaque scene's depth, which the sprite fades
    /// against. `viewportDepthTexture()`.
    pub viewport_depth: NodeRef,
}

impl Default for SoftParticlesOptions {
    fn default() -> Self {
        Self {
            opacity: float(1.0),
            distance: float(1.0),
            contrast: float(2.0),
            viewport_depth: viewport_depth_texture(),
        }
    }
}

/// `contrastCurve( value, power )`: a contrast curve on `[0, 1]`, symmetric
/// about one half. A `Fn()` with a layout, so it is a WGSL function.
fn contrast_curve(value: NodeRef, power: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("value", Type::F32), ("power", Type::F32)],
                Type::F32,
                |args| {
                    let (value, power) = (args[0].clone(), args[1].clone());
                    let above_half = to_const(None, value.greater_than(0.5));
                    let folded = to_const(None, above_half.select(value.one_minus(), value));
                    let output =
                        to_const(None, folded.clone().mul(2.0).saturate().pow(power).mul(0.5));
                    // `toConst()` in a `Fn()` is a statement of its stack, so
                    // all three are declared ahead of the second branch.
                    block(
                        vec![above_half.clone(), folded, output.clone()],
                        above_half.select(output.one_minus(), output),
                    )
                },
            )
        })
    });
    call(&def, vec![value, power])
}

/// `softParticles( { opacity, distance, contrast, viewportDepth } )`: the node
/// for a sprite's `opacityNode`.
///
/// The gap between the fragment and the opaque scene behind it, both in view
/// space, over `distance`, clamped and put through the contrast curve. The
/// material has to be in the transparent list, as an `opacityNode` puts it,
/// for the depth it reads to be the finished opaque scene's.
pub fn soft_particles(options: SoftParticlesOptions) -> NodeRef {
    let SoftParticlesOptions {
        opacity,
        distance,
        contrast,
        viewport_depth,
    } = options;

    let scene_view_z = to_const(
        None,
        depth_to_view_z_deferred(viewport_depth, camera_near(), camera_far(), || {
            current_context(|cx| cx.orthographic_camera)
        }),
    );
    // `positionView` is a `Fn()`, so it is the billboarded one of the sprite
    // that reads it: resolved when that material is built, not here.
    let position_view = call(
        &inline_fn(0, Type::F32, |_| position_view().z()),
        Vec::new(),
    );
    let depth_delta = position_view.sub(scene_view_z).div(distance).saturate();

    opacity.mul(contrast_curve(depth_delta, contrast))
}
