//! `LightShadow.autoUpdate` and `LightShadow.needsUpdate`, as
//! `ShadowBaseNode.updateBefore()` reads them: a light that gave up updating
//! by itself keeps its map until it is asked for a new one.

use std::rc::Rc;

use three_rs::{
    box_geometry, plane_geometry, Color, DirectionalLight, Mesh, MeshStandardNodeMaterial,
    ObjectRef, OrthographicCamera, Renderer, RendererParameters, Scene,
};

struct Page {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
    caster: ObjectRef,
    light: ObjectRef,
}

/// A box over a white plane, seen from above the plane, with the light at an
/// angle so that its shadow falls beside it.
fn page() -> Page {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);
    renderer.shadow_map_enabled = true;

    let scene = Scene::new();
    let white = || MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let floor = Mesh::new(Rc::new(plane_geometry(8.0, 8.0, 1, 1)), white());
    floor.borrow_mut().receive_shadow = true;
    scene.add(&floor);
    let caster = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), white());
    caster.borrow_mut().cast_shadow = true;
    caster.borrow_mut().position.set(-1.0, 0.0, 1.0);
    scene.add(&caster);

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    light.borrow_mut().cast_shadow = true;
    light.borrow_mut().position.set(3.0, 0.0, 3.0);
    scene.add(&light);

    let mut camera = OrthographicCamera::new(-4.0, 4.0, 4.0, -4.0, 0.1, 20.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    Page {
        renderer,
        scene,
        camera,
        caster,
        light,
    }
}

impl Page {
    fn frame(&mut self) -> Vec<u8> {
        self.renderer.render(&self.scene, &mut self.camera);
        self.renderer.read_canvas_pixels().unwrap().2
    }

    fn set_flags(&self, auto_update: bool, needs_update: bool) {
        let mut light = self.light.borrow_mut();
        let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.auto_update = auto_update;
        shadow.needs_update = needs_update;
    }

    fn needs_update(&self) -> bool {
        let mut light = self.light.borrow_mut();
        let light = light.light_mut().unwrap();
        light.shadow.as_ref().unwrap().needs_update
    }
}

/// How many pixels differ by more than rounding.
fn differ(a: &[u8], b: &[u8]) -> usize {
    let pixels = |v: &[u8]| v.iter().step_by(4).copied().collect::<Vec<_>>();
    pixels(a)
        .iter()
        .zip(pixels(b))
        .filter(|(a, b)| a.abs_diff(*b) > 8)
        .count()
}

#[test]
fn a_shadow_that_does_not_update_itself_waits_to_be_asked() {
    let mut page = page();
    // The first frame draws a map whatever the flags say.
    page.set_flags(false, false);
    let first = page.frame();
    page.set_flags(true, false);
    assert_eq!(differ(&first, &page.frame()), 0);

    page.set_flags(false, false);
    page.caster.borrow_mut().position.y = 2.0;
    let stale = page.frame();
    page.set_flags(false, true);
    let fresh = page.frame();
    assert!(!page.needs_update(), "the frame clears the request");
    let moved = differ(&stale, &fresh);
    assert!(moved > 20, "the asked-for map moved {moved} pixels");

    // Served once: the next move is not drawn either.
    page.caster.borrow_mut().position.y = -2.0;
    let stale = page.frame();
    page.set_flags(true, false);
    let moved = differ(&stale, &page.frame());
    assert!(moved > 20, "autoUpdate moved {moved} pixels");
}
