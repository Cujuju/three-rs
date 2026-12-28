//! `CSMShadowNode` and `CSMHelper` on a GPU, over the `webgpu_shadowmap_csm`
//! page. The rung alone would not do: with every shadow missing, that page is
//! 115 of 100000 pixels off its reference, 15 over the limit.

use three_rs::addons::csm::CsmMode;
use three_rs::Renderer;

#[path = "../examples/webgpu_shadowmap_csm.rs"]
#[allow(dead_code)]
mod page;

type Pixels = Vec<[u8; 4]>;

fn frame(app: &mut page::App) -> Pixels {
    page::animate(app);
    read(&mut app.renderer)
}

fn read(renderer: &mut Renderer) -> Pixels {
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// How many pixels of `b` are lighter than they are in `a`.
fn lighter(a: &Pixels, b: &Pixels) -> usize {
    let sum = |p: &[u8; 4]| p[..3].iter().map(|&c| i32::from(c)).sum::<i32>();
    a.iter()
        .zip(b)
        .filter(|(a, b)| sum(b) > sum(a) + 15)
        .count()
}

#[test]
fn the_cascades_follow_the_camera_and_the_light() {
    let mut app = page::init();
    let shadowed = frame(&mut app);

    // One light per cascade, none of them in the scene.
    let csm = app.csm.clone();
    let lights = csm.lights();
    assert_eq!(lights.len(), 4);
    assert!(lights.iter().all(|light| light.borrow().parent.is_none()));

    // `csmDirectionalLight.castShadow = false`, and back. The renderer drops
    // the cascades' maps from the shader and picks them up again.
    app.csm_directional_light.borrow_mut().cast_shadow = false;
    let unshadowed = frame(&mut app);
    assert!(lighter(&shadowed, &unshadowed) > 20_000);
    app.csm_directional_light.borrow_mut().cast_shadow = true;
    assert_eq!(frame(&mut app), shadowed);

    // Every cascade covers part of the view: without one, fewer pixels are in
    // shadow.
    for light in &lights {
        let set = |intensity| {
            let mut object = light.borrow_mut();
            let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
            shadow.intensity = intensity;
        };
        set(0.0);
        assert!(lighter(&shadowed, &frame(&mut app)) > 100);
        set(1.0);
    }

    // `csm.fade = true` changes the shader, not where the shadows are.
    csm.fade.set(true);
    csm.update_frustums(&app.camera);
    let faded = frame(&mut app);
    let changed = shadowed
        .iter()
        .zip(&faded)
        .filter(|(a, b)| a[2].abs_diff(b[2]) > 8)
        .count();
    assert!(changed < 1_000, "{changed} pixels moved");
    assert!(lighter(&faded, &unshadowed) > 20_000);
    csm.fade.set(false);
    csm.update_frustums(&app.camera);
    assert_eq!(frame(&mut app), shadowed);

    // `csm.mode = 'uniform'` moves the splits once the frustums are refitted.
    let practical = csm.breaks();
    *csm.mode.borrow_mut() = CsmMode::Uniform;
    frame(&mut app);
    assert_eq!(csm.breaks(), practical);
    csm.update_frustums(&app.camera);
    assert_eq!(csm.breaks()[1], (0.1 + 999.9 * 0.5) / 1000.0);

    // The helper is empty until it is shown.
    let hidden = frame(&mut app);
    app.csm_helper.node.borrow_mut().visible = true;
    page::set_orthographic(&mut app, true);
    let ortho = frame(&mut app);
    app.csm_helper.node.borrow_mut().visible = false;
    let ortho_hidden = frame(&mut app);
    assert_ne!(ortho_hidden, hidden);
    assert_ne!(ortho_hidden, ortho);

    // The orthographic camera's shadows, at another size.
    page::resize(&mut app, 431.0, 263.0);
    let shadowed = frame(&mut app);
    assert_eq!(shadowed.len(), 431 * 263);
    app.csm_directional_light.borrow_mut().cast_shadow = false;
    assert!(lighter(&shadowed, &frame(&mut app)) > 2_000);
}
