//! Port of `three.js/src/nodes/accessors/LODTransition.js`.

use super::{abs, frag_coord, interleaved_gradient_noise, uniform, Lazy, NodeRef};
use crate::core::Object3D;
use crate::nodes::node::ObjectUpdate;
use crate::nodes::{Type, UniformGroup, UniformSource};

/// `lodTransitionState` — the crossfade state of the level of the nearest
/// [`Lod`](crate::objects::Lod) above the object: the progress of the
/// transition while the level fades in, the progress minus one while it fades
/// out (the current level), and 1 when it is drawn alone or outside a `LOD`.
pub fn lod_transition_state() -> NodeRef {
    // One node, as upstream's module constant is: it is one uniform however
    // often a material reads it.
    thread_local! { static CELL: Lazy<NodeRef> = const { Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            uniform(
                UniformSource::ObjectUpdate(ObjectUpdate::new(|object| vec![state_of(object)])),
                Type::F32,
                UniformGroup::Object,
                Some("lodTransition"),
            )
        })
    })
}

/// The `onObjectUpdate` callback of `lodTransitionState`.
fn state_of(object: &Object3D) -> f64 {
    let mut level = object.id;
    let mut parent = object.parent.as_ref().and_then(|p| p.upgrade());
    while let Some(node) = parent {
        let node = node.borrow();
        if let Some(lod) = node.payload.lod() {
            let progress = lod.transition_progress();
            if progress == 0.0 {
                return 1.0;
            }
            let current = lod.levels().get(lod.current_level());
            let fades_out = current.is_some_and(|l| l.object.borrow().id == level);
            return if fades_out { progress - 1.0 } else { progress };
        }
        level = node.id;
        parent = node.parent.as_ref().and_then(|p| p.upgrade());
    }
    1.0
}

/// `lodTransition` — the opacity of the level of detail the object draws, from
/// 0 to 1: the levels of a [`Lod`](crate::objects::Lod) with `transition`
/// crossfade over their hysteresis band, and the opacities of the two levels
/// add up to 1. 1 for an object outside a `LOD` and for a level drawn alone.
///
/// `material.opacity_node = Some( lod_transition() )`.
pub fn lod_transition() -> NodeRef {
    thread_local! { static CELL: Lazy<NodeRef> = const { Lazy::new() }; }
    CELL.with(|c| c.get(|| abs(lod_transition_state())))
}

/// `lodDither()` — whether the fragment of a level of detail is drawn during
/// the transition between two levels: a screen-door mask without blending. The
/// masks of the two levels are complementary, so one of them draws each pixel.
///
/// `material.mask_node = Some( lod_dither() )`.
pub fn lod_dither() -> NodeRef {
    lod_dither_with(interleaved_gradient_noise(frag_coord().xy()))
}

/// `lodDither( noise )` — [`lod_dither`] with the threshold of the fragment in
/// `[0, 1)`, which has to be the same for the two levels.
pub fn lod_dither_with(noise: NodeRef) -> NodeRef {
    let state = lod_transition_state();
    state.greater_than_equal(0.0).select(
        noise.less_than(state.clone()),
        noise.greater_than_equal(state.add(1.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cameras::{PerspectiveCamera, RenderCamera};
    use crate::objects::Lod;

    /// The level that fades out reads `progress - 1`, the one that fades in
    /// `progress`, at any depth below the level; 1 outside the band.
    #[test]
    fn the_state_follows_the_nearest_lod() {
        let object = || Object3D::default().into_node();
        let lod = Lod::new();
        let (high, low, inner) = (object(), object(), object());
        high.add(&inner);
        Lod::add_level(&lod, &high, 0.0, 0.0);
        Lod::add_level(&lod, &low, 50.0, 0.2);
        lod.borrow_mut().payload.lod_mut().unwrap().transition = true;

        let at = |distance: f64| {
            let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0);
            camera.node.borrow_mut().position.set(0.0, 0.0, distance);
            RenderCamera::update_matrix_world(&mut camera);
            Lod::update(&lod, &camera);
            [&high, &inner, &low].map(|o| state_of(&o.borrow()))
        };
        assert_eq!(at(30.0), [1.0, 1.0, 1.0]);
        assert_eq!(at(42.5), [-0.75, -0.75, 0.25]);
        assert_eq!(at(60.0), [1.0, 1.0, 1.0]);
        assert_eq!(state_of(&object().borrow()), 1.0);
    }
}
