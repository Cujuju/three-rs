//! `LightShadow.autoUpdate` and `needsUpdate`, drawn: a box over a floor
//! under a spot light, or a point light, whose shadow map is kept while the
//! box moves away and rendered again when asked.
//!
//! Each test takes `GPU`: each render builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::{PointLight, SpotLight};
use three_rs::{
    Color, DirectionalLight, Mesh, MeshStandardNodeMaterial, OrthographicCamera, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Vector3,
};

const SIZE: usize = 200;

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shadow_flags(light: &ObjectRef, auto_update: bool, needs_update: bool) {
    let mut object = light.borrow_mut();
    let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
    shadow.auto_update = auto_update;
    shadow.needs_update = needs_update;
}

fn check(name: &str, light: ObjectRef) {
    // From straight above, so the box covers its shadow's middle only.
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 10.0, 0.01);
    camera.look_at(&Vector3::ZERO);

    let scene = Scene::new();
    let material = || MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let floor = Mesh::new(Rc::new(plane_geometry(20.0, 20.0, 1, 1)), material());
    {
        let mut floor = floor.borrow_mut();
        floor.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        floor.receive_shadow = true;
    }
    scene.add(&floor);
    let caster = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material());
    {
        let mut caster = caster.borrow_mut();
        caster.position.set(0.0, 2.0, 0.0);
        caster.cast_shadow = true;
    }
    scene.add(&caster);
    {
        let mut light = light.borrow_mut();
        light.position.set(3.0, 6.0, 0.0);
        light.cast_shadow = true;
    }
    scene.add(&light);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;

    // The floor where the shadow falls: the light at x = 3, y = 6 puts the
    // shadow of a box at y = 2 around x = -1.5.
    let mut shadow = || {
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        let x = SIZE / 2 - (1.5 / 10.0 / (30f64.to_radians()).tan() * SIZE as f64 / 2.0) as usize;
        pixels[(SIZE / 2 * SIZE + x) * 4]
    };

    let dark = shadow();
    shadow_flags(&light, false, false);
    caster.borrow_mut().position.z = 4.0;
    let kept = shadow();
    shadow_flags(&light, false, true);
    let updated = shadow();
    let needs_update = light
        .borrow()
        .light()
        .unwrap()
        .shadow
        .as_ref()
        .unwrap()
        .needs_update;
    caster.borrow_mut().position.z = 0.0;
    let kept_again = shadow();
    shadow_flags(&light, true, false);
    let automatic = shadow();

    println!("{name}: {dark} {kept} {updated} {kept_again} {automatic}");
    assert!(updated > dark + 40, "{name}: the box cast no shadow");
    assert_eq!(kept, dark, "{name}: autoUpdate = false rendered the map");
    assert!(!needs_update, "{name}: needsUpdate was not reset");
    assert_eq!(kept_again, updated, "{name}: needsUpdate rendered it twice");
    assert_eq!(automatic, dark, "{name}: autoUpdate = true kept the map");
}

#[test]
fn a_shadow_map_is_rendered_when_asked() {
    let _gpu = gpu();
    let white = Color::from_hex(0xffffff);
    check("spot", SpotLight::new(white, 200.0));
    check("point", PointLight::new(white, 200.0, 0.0));
}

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
    let _gpu = gpu();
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
