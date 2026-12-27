//! What `webgpu_vxgi`'s rung cannot see: the settings the page leaves at their
//! defaults. No upstream page dumps them, so there is nothing of three's to
//! compare with; each is checked against another path that must agree with it.
//!
//! The scene is the page's Cornell box: a red wall on the left, a green one
//! on the right, an emitter in the ceiling and two white boxes.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_vxgi.rs"]
#[allow(dead_code)]
mod webgpu_vxgi;

use three_rs::lights::{DirectionalLight, SpotLight};
use three_rs::math::Color;
use three_rs::ObjectRef;
use webgpu_vxgi::{animate, init, update_postprocessing, App, Output};

type Pixels = Vec<[u8; 4]>;

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;

fn frame(app: &mut App) -> Pixels {
    animate(app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));
    pixels.as_chunks::<4>().0.to_vec()
}

/// The mean of each channel over a rectangle.
fn mean(pixels: &Pixels, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> [f64; 3] {
    let count = f64::from((x.end - x.start) * (y.end - y.start));
    [0, 1, 2].map(|channel| {
        y.clone()
            .flat_map(|y| x.clone().map(move |x| (y * WIDTH + x) as usize))
            .map(|i| f64::from(pixels[i][channel]))
            .sum::<f64>()
            / count
    })
}

fn whole(pixels: &Pixels) -> f64 {
    mean(pixels, 0..WIDTH, 0..HEIGHT).iter().sum::<f64>() / 3.0
}

/// The mean absolute difference of two frames, over every channel.
fn distance(a: &Pixels, b: &Pixels) -> f64 {
    let sum: f64 = a
        .iter()
        .zip(b)
        .flat_map(|(a, b)| (0..3).map(move |i| f64::from(a[i].abs_diff(b[i]))))
        .sum();
    sum / (a.len() * 3) as f64
}

fn point_light(app: &App) -> ObjectRef {
    let mut found = None;
    let scene = app.scene.borrow();
    for child in scene.node.borrow().children.iter() {
        if child.borrow().object_type == "PointLight" {
            found = Some(child.clone());
        }
    }
    found.expect("the page's point light")
}

/// The voxels' radiance with `light` casting through its shadow map, and
/// again through a cone traced in the volume.
fn injected_both_ways(app: &mut App, light: &ObjectRef) -> (Pixels, Pixels) {
    light.borrow_mut().cast_shadow = true;
    app.gi_pass.set_lighting_needs_update(true);
    // The first frame draws the shadow map.
    frame(app);
    app.gi_pass.set_lighting_needs_update(true);
    let mapped = frame(app);
    light.borrow_mut().cast_shadow = false;
    app.gi_pass.set_lighting_needs_update(true);
    let traced = frame(app);
    (mapped, traced)
}

#[test]
fn the_settings_the_page_leaves_alone() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    app.gi_pass.set_use_temporal_filtering(false);
    update_postprocessing(&mut app, Output::Gi, 0);

    // The irradiance bleeds off the walls: the tall box's left face is lit
    // red, and the short box's right one green.
    let gi = frame(&mut app);
    let (red, green) = (mean(&gi, 270..320, 270..380), mean(&gi, 552..558, 360..430));
    println!("gi: tall box's left face {red:?}, short box's right {green:?}");
    assert!(red[0] > 1.2 * red[1], "no red off the left wall: {red:?}");
    assert!(
        green[1] > 1.2 * green[0],
        "no green off the right wall: {green:?}"
    );

    // A still scene is voxelized and lit once.
    let calls = app.renderer.info().compute.calls;
    let again = frame(&mut app);
    println!(
        "compute calls: {calls}, then {}",
        app.renderer.info().compute.calls
    );
    assert_eq!(app.renderer.info().compute.calls, calls, "lit again");
    // The TRAA still jitters the camera, which moves the picture this much.
    let jitter = distance(&gi, &again);
    println!("jitter: {jitter:.3}");
    assert!(jitter < 1.0, "a still frame moved: {jitter}");

    // Bounces in the volume only add light.
    app.gi_pass.set_bounces(0);
    let unbounced = whole(&frame(&mut app));
    app.gi_pass.set_bounces(3);
    let bounced = whole(&frame(&mut app));
    app.gi_pass.set_bounces(1);
    let restored = frame(&mut app);
    println!(
        "gi mean: 0 bounces {unbounced:.2}, 1 {:.2}, 3 {bounced:.2}",
        whole(&gi)
    );
    assert!(unbounced < whole(&gi) && whole(&gi) < bounced);
    let left = distance(&gi, &restored);
    assert!(left < 1.0, "bounces do not restore: {left}");

    // Directional radiance changes the coarser levels the cones read, not
    // what kind of light there is.
    app.gi_pass.set_directional_radiance(true);
    let directional = frame(&mut app);
    println!(
        "directional radiance: mean {:.2}, {:.2} away",
        whole(&directional),
        distance(&gi, &directional)
    );
    assert!(app.gi_pass.volume().directional_texture().is_some());
    assert!(distance(&gi, &directional) > 2.0 * jitter, "it did nothing");
    let ratio = whole(&directional) / whole(&gi);
    assert!(
        (0.6..1.4).contains(&ratio),
        "it changed the energy: {ratio}"
    );
    let red = mean(&directional, 270..320, 270..380);
    assert!(red[0] > 1.2 * red[1], "no red off the left wall: {red:?}");
    app.gi_pass.set_directional_radiance(false);
    let left = distance(&gi, &frame(&mut app));
    assert!(left < 1.0, "it does not restore: {left}");

    // The debug views march the voxels from the camera. A light's shadow map
    // and a cone traced through the voxels have to put its shadows in the
    // same places, or the map is addressed wrongly.
    update_postprocessing(&mut app, Output::Combined, 2);
    let opacity = mean(&frame(&mut app), 200..600, 150..450);
    println!("voxel opacity: {opacity:?}");
    assert!(opacity[0] > 60.0, "no voxels: {opacity:?}");

    update_postprocessing(&mut app, Output::Combined, 1);
    let point = point_light(&app);
    let (mapped, traced) = injected_both_ways(&mut app, &point);
    point.borrow_mut().visible = false;
    app.gi_pass.set_lighting_needs_update(true);
    let dark = frame(&mut app);
    let mut report = vec![(
        "point",
        distance(&mapped, &traced),
        distance(&mapped, &dark),
    )];

    // Through the open front of the box.
    let sun = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    {
        let mut object = sun.borrow_mut();
        object.position.set(8.0, 14.0, 30.0);
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_bounds(-20.0, 20.0, 20.0, -20.0);
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
    }
    app.scene.borrow().add(&sun);
    let (mapped, traced) = injected_both_ways(&mut app, &sun);
    report.push((
        "directional",
        distance(&mapped, &traced),
        distance(&mapped, &dark),
    ));
    sun.borrow_mut().visible = false;

    let spot = SpotLight::new(Color::from_hex(0xffffff), 3000.0);
    {
        let mut object = spot.borrow_mut();
        object.position.set(8.0, 12.0, 28.0);
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
    }
    app.scene.borrow().add(&spot);
    let (mapped, traced) = injected_both_ways(&mut app, &spot);
    report.push(("spot", distance(&mapped, &traced), distance(&mapped, &dark)));

    println!("light, map to cone, map to no light: {report:?}");
    for (light, apart, lit) in report {
        assert!(lit > 5.0, "{light}: the light is not injected: {lit}");
        assert!(apart < lit * 0.25, "{light}: {apart} apart of {lit}");
    }
}
