//! `TileShadowNode` and `TileShadowNodeHelper` on a GPU, over the
//! `webgpu_shadowmap_array` page. Its shadows are faint on a bright ground, so
//! the rung alone would not notice them missing.

use three_rs::addons::shadows::{TileShadowNode, TileShadowParameters};
use three_rs::lights::ShadowMapType;

#[path = "../examples/webgpu_shadowmap_array.rs"]
#[allow(dead_code)]
mod page;

type Pixels = Vec<[u8; 4]>;

/// The page's scene with a `tiles_x` by `tiles_y` grid.
fn app(tiles_x: usize, tiles_y: usize) -> page::App {
    three_rs::testing::pin_time(Some(0.0));
    let app = page::init();
    let tiles = TileShadowNode::new(&app.dir_light, TileShadowParameters { tiles_x, tiles_y });
    app.dir_light
        .borrow_mut()
        .light_mut()
        .and_then(|light| light.shadow.as_mut())
        .unwrap()
        .shadow_base_node = Some(tiles);
    app
}

fn frame(app: &mut page::App) -> Pixels {
    app.renderer.render(&app.scene, &mut app.camera);
    let (_, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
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
fn every_tile_shadows_its_part_of_the_scene() {
    let mut whole = app(1, 1);
    let shadowed = frame(&mut whole);
    whole.dir_light.borrow_mut().cast_shadow = false;
    let unshadowed = frame(&mut whole);
    let in_shadow = lighter(&shadowed, &unshadowed);
    assert!(in_shadow > 2_000);

    // However the shadow is divided, it falls where the undivided one does; a
    // wrong layer or a wrong tile coordinate would move it. Only its edges
    // differ, by the texel size.
    for (tiles_x, tiles_y) in [(2, 2), (3, 1), (2, 3)] {
        let mut tiled = app(tiles_x, tiles_y);
        let frame = frame(&mut tiled);
        let moved = lighter(&shadowed, &frame) + lighter(&frame, &shadowed);
        assert!(moved < in_shadow / 5, "{tiles_x} x {tiles_y}: {moved}");
    }

    // PCF reads the same tiles, and VSM falls back to it.
    let pcf = [ShadowMapType::Pcf, ShadowMapType::Vsm].map(|shadow_map_type| {
        let mut tiled = app(2, 2);
        tiled.renderer.shadow_map_type = shadow_map_type;
        frame(&mut tiled)
    });
    assert!(lighter(&pcf[0], &unshadowed) > in_shadow * 4 / 5);
    assert!(pcf[0] == pcf[1]);
}

/// `ShadowBaseNode.updateBefore()` goes by the owning light's `autoUpdate` and
/// `needsUpdate`, not by the tiles' own.
#[test]
fn the_tiles_are_redrawn_when_the_light_asks() {
    let mut app = app(2, 2);
    let shadow = |app: &page::App, set: &dyn Fn(&mut three_rs::lights::LightShadow)| {
        let mut light = app.dir_light.borrow_mut();
        let light = light.light_mut().unwrap();
        set(light.shadow.as_mut().unwrap());
    };
    shadow(&app, &|shadow| shadow.auto_update = false);
    let first = frame(&mut app);

    app.dir_light.borrow_mut().position.x += 60.0;
    // The shading follows the light; the map and its matrix do not.
    let kept = frame(&mut app);
    shadow(&app, &|shadow| shadow.needs_update = true);
    let asked = frame(&mut app);
    shadow(&app, &|shadow| {
        assert!(!shadow.needs_update);
        shadow.auto_update = true;
    });
    let auto = frame(&mut app);
    assert!(first != kept);
    assert!(lighter(&kept, &asked) > 500, "{}", lighter(&kept, &asked));
    assert!(asked == auto);
}

#[test]
fn the_helper_shows_a_map_per_tile() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    app.tsm_helper.update();
    assert!(app.tsm_helper.debug_meshes.is_empty(), "no tiles yet");
    page::animate(&mut app);
    assert_eq!(app.tsm_helper.debug_meshes.len(), 4);
    assert_eq!(app.tsm_helper.shadow_cam_helpers.len(), 4);
    let shown = frame(&mut app);

    // `displaySize` is 0.4 of clip space: 100 by 100 pixels, the first at
    // ( 20, 12 ), with margins of 4 and 2.5. Each shows casters at depth under
    // 0.9, black, on its tint.
    let displays: Vec<Pixels> = [(20, 13), (124, 13), (20, 115), (124, 115)]
        .into_iter()
        .map(|(x, y)| {
            (y..y + 98)
                .flat_map(|y| (x + 1..x + 98).map(move |x| y * 800 + x))
                .map(|i| shown[i])
                .collect()
        })
        .collect();
    for (i, display) in displays.iter().enumerate() {
        let black = display.iter().filter(|p| p[..3] == [0, 0, 0]).count();
        assert!(black > 50 && black < 500, "tile {i}: {black}");
        assert!(displays[..i].iter().all(|other| other != display));
    }
}
