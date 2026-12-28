//! Port of `three.js/src/renderers/common/RendererUtils.js`, for an
//! application's own nested renders.
//!
//! Three fills a plain object the caller reuses between frames; here each
//! save returns a value and a restore borrows it. Inside the crate a nested
//! render uses the drop-restored scope of
//! [`renderer_state`](super::renderer_state), which cannot miss an exit.

use crate::materials::MeshBasicNodeMaterial;
use crate::objects::{Background, Scene};

use super::renderer_state::{HoldsRendererState, RendererState};
use super::Renderer;

/// The object [`save_renderer_state`] fills. Restoring it writes back three's
/// fields: tone mapping and exposure, output colour space, render target with
/// its face and mip level, render-object function, pixel ratio, MRT, clear
/// colour and alpha, `autoClear` and the scissor test.
#[derive(Clone)]
pub struct SavedRendererState(RendererState);

/// The object [`save_scene_state`] fills: the background, which in the port
/// is also `scene.backgroundNode`, and the override material.
#[derive(Clone)]
pub struct SavedSceneState {
    background: Option<Background>,
    override_material: Option<MeshBasicNodeMaterial>,
}

fn restore_listed(holder: &mut impl HoldsRendererState, saved: &RendererState) {
    let current = holder.renderer_state();
    holder.set_renderer_state(current.with_listed_fields_of(saved));
}

fn reset_listed(holder: &mut impl HoldsRendererState) -> RendererState {
    let saved = holder.renderer_state();
    let mut reset = saved.clone();
    reset.reset();
    holder.set_renderer_state(reset);
    saved
}

/// `saveRendererState( renderer )`.
pub fn save_renderer_state(renderer: &Renderer) -> SavedRendererState {
    SavedRendererState(renderer.renderer_state())
}

/// `resetRendererState( renderer )`: saves, then clears the MRT and the
/// render-object function, sets an opaque black clear colour and turns
/// `autoClear` on. The render target stays bound, as in three.
pub fn reset_renderer_state(renderer: &mut Renderer) -> SavedRendererState {
    SavedRendererState(reset_listed(renderer))
}

/// `restoreRendererState( renderer, state )`.
pub fn restore_renderer_state(renderer: &mut Renderer, state: &SavedRendererState) {
    restore_listed(renderer, &state.0);
}

/// `saveSceneState( scene )`.
pub fn save_scene_state(scene: &Scene) -> SavedSceneState {
    SavedSceneState {
        background: scene.background.clone(),
        override_material: scene.override_material.clone(),
    }
}

/// `resetSceneState( scene )`: saves, then clears both fields.
pub fn reset_scene_state(scene: &mut Scene) -> SavedSceneState {
    SavedSceneState {
        background: scene.background.take(),
        override_material: scene.override_material.take(),
    }
}

/// `restoreSceneState( scene, state )`.
pub fn restore_scene_state(scene: &mut Scene, state: &SavedSceneState) {
    scene.background = state.background.clone();
    scene.override_material = state.override_material.clone();
}

/// `saveRendererAndSceneState( renderer, scene )`.
pub fn save_renderer_and_scene_state(
    renderer: &Renderer,
    scene: &Scene,
) -> (SavedRendererState, SavedSceneState) {
    (save_renderer_state(renderer), save_scene_state(scene))
}

/// `resetRendererAndSceneState( renderer, scene )`.
pub fn reset_renderer_and_scene_state(
    renderer: &mut Renderer,
    scene: &mut Scene,
) -> (SavedRendererState, SavedSceneState) {
    (reset_renderer_state(renderer), reset_scene_state(scene))
}

/// `restoreRendererAndSceneState( renderer, scene, state )`.
pub fn restore_renderer_and_scene_state(
    renderer: &mut Renderer,
    scene: &mut Scene,
    (renderer_state, scene_state): &(SavedRendererState, SavedSceneState),
) {
    restore_renderer_state(renderer, renderer_state);
    restore_scene_state(scene, scene_state);
}

#[cfg(test)]
mod tests {
    use super::super::renderer_state::tests::{assert_same, outer, Holder};
    use super::*;
    use crate::math::{Color, ColorSpace};

    #[test]
    fn reset_then_restore_is_the_identity() {
        let start = outer();
        let mut holder = Holder(start.clone());
        let saved = reset_listed(&mut holder);
        let mut expected = start.clone();
        expected.reset();
        assert_same(&holder.0, &expected);
        restore_listed(&mut holder, &saved);
        assert_same(&holder.0, &start);
    }

    #[test]
    fn scene_state_resets_and_restores() {
        let mut scene = Scene::new();
        scene.background = Some(Color::from_hex(0x336699).into());
        scene.override_material = Some(MeshBasicNodeMaterial::default());

        let saved = reset_scene_state(&mut scene);
        assert!(scene.background.is_none());
        assert!(scene.override_material.is_none());

        restore_scene_state(&mut scene, &saved);
        assert!(
            matches!(scene.background, Some(Background::Color(c)) if c.get_hex(ColorSpace::Srgb) == 0x336699)
        );
        assert!(scene.override_material.is_some());

        // `saveSceneState()` alone changes nothing.
        save_scene_state(&scene);
        assert!(scene.background.is_some());
    }
}
