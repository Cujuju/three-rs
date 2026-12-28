//! `webgpu_geometry_loft`'s two switches: each changes the frame, and gives the
//! first one back when it is turned off.

#[allow(dead_code)]
#[path = "../examples/webgpu_geometry_loft.rs"]
mod page;

#[test]
fn section_and_wireframe_toggles_restore_the_exhibits() {
    three_rs::testing::pin_time(Some(0.));
    let mut app = page::init();
    assert_eq!(app.lofts.len(), 51);
    assert_eq!(app.skeleton.borrow().children.len(), app.lofts.len());
    let frame = |app: &mut page::App| {
        app.renderer.render(&app.scene, &mut app.camera);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    let changes = |a: &[u8], b: &[u8]| {
        a.iter()
            .zip(b)
            .filter(|(a, b)| a.abs_diff(**b) > 20)
            .count()
    };
    let original = frame(&mut app);
    app.set_sections(true);
    assert!(app.floor.borrow().visible && !app.liquid.borrow().visible);
    let lines = frame(&mut app);
    assert!(changes(&original, &lines) > 10000);
    app.set_sections(false);
    let bumps = |app: &page::App| {
        app.lofts
            .iter()
            .filter(|loft| {
                let loft = loft.borrow();
                let material = loft.mesh().unwrap().material.as_ref().unwrap();
                material.normal_node.is_some()
            })
            .count()
    };
    let bumped = bumps(&app);
    // The coffee set, the seven bumped pieces and the fourteen ropes, and no
    // bump map in a wireframe.
    assert_eq!(bumped, 3 + 7 + 14);
    app.set_wireframe(true);
    app.set_wireframe(true);
    assert_eq!(bumps(&app), 0);
    let wire = frame(&mut app);
    assert!(changes(&lines, &wire) > 10000);
    assert!(changes(&original, &wire) > 10000);
    app.set_wireframe(false);
    assert_eq!(bumps(&app), bumped);
    assert!(changes(&frame(&mut app), &original) < 100);
}
