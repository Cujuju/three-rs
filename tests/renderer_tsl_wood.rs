//! `webgpu_tsl_wood`'s GUI: the values it edits are properties the grain's
//! uniforms read before each draw, so one wood changes and forty do not.

use three_rs::Color;

#[path = "../examples/webgpu_tsl_wood.rs"]
#[allow(dead_code)]
mod page;

fn frame(app: &mut page::App) -> Vec<u8> {
    page::animate(app);
    app.renderer.read_canvas_pixels().unwrap().2
}

/// How many pixels are more than 8 apart in some channel.
fn changed(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 8))
        .count()
}

fn set_roughness(app: &page::App, roughness: f64) {
    let mut cube = app.custom_cube.borrow_mut();
    cube.payload.material_mut().unwrap().clearcoat_roughness = roughness;
}

#[test]
fn editing_the_custom_wood_leaves_the_presets_alone() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    let teak = *app.custom.borrow();
    let initial = frame(&mut app);

    app.custom.borrow_mut().dark_grain_color = Color::from_hex(0x12a800);
    app.custom.borrow_mut().light_grain_color = Color::from_hex(0x12ff00);
    let green = frame(&mut app);
    // The custom block alone, about 45 x 55 pixels.
    let count = changed(&initial, &green);
    assert!(
        (1000..6000).contains(&count),
        "{count} of 400000 pixels changed with the custom wood's colours"
    );

    // The coat's roughness is the material's own property.
    set_roughness(&app, 1.0);
    let matte = frame(&mut app);
    let count = changed(&green, &matte);
    assert!(
        (100..6000).contains(&count),
        "{count} of 400000 pixels changed with the custom wood's coat"
    );

    set_roughness(&app, 0.2);
    *app.custom.borrow_mut() = teak;
    assert_eq!(changed(&initial, &frame(&mut app)), 0);
}
