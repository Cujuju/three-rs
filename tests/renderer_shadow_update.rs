//! `LightShadow.autoUpdate` and `needsUpdate`, drawn: a box over a floor
//! under a spot light, or a point light, whose shadow map is kept while the
//! box moves away and rendered again when asked.
//!
//! One `#[test]`: each render builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::{PointLight, SpotLight};
use three_rs::{
    Color, Mesh, MeshStandardNodeMaterial, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Vector3,
};

const SIZE: usize = 200;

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
    let white = Color::from_hex(0xffffff);
    check("spot", SpotLight::new(white, 200.0));
    check("point", PointLight::new(white, 200.0, 0.0));
}
