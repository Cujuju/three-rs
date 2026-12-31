use super::*;
#[test]
fn normal_follows_the_tilt_of_a_nonuniformly_scaled_leaf() {
    use three_rs::Vector3;
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let mut green = |angle| {
        let mut pose = Matrix4::identity();
        pose.make_rotation_x(angle)
            .scale(&Vector3::new(0.7, 1.3, 1.0))
            .set_position(0.0, 1.0, 2.0);
        app.canopy.place(&[pose]);
        draw(&mut renderer, &mut app).rgb(0.0, 0.7)[1]
    };
    // Light from +Y. Both front faces cover the lower half of the blade.
    let tilt = std::f64::consts::FRAC_PI_4;
    let toward = green(-tilt);
    let away = green(tilt);
    assert!(toward > 100 && away < toward / 2, "{toward} {away}");
}

#[test]
fn inverse_scale_corrects_a_sloped_leaf_normal() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    {
        let object = app.canopy.mesh.borrow();
        let normal = object
            .mesh()
            .unwrap()
            .geometry
            .get_attribute("normal")
            .unwrap();
        for v in normal.array_mut().as_chunks_mut::<3>().0 {
            *v = [
                0.0,
                -std::f32::consts::FRAC_1_SQRT_2,
                std::f32::consts::FRAC_1_SQRT_2,
            ];
        }
        normal.set_needs_update();
    }
    let mut green = |height| {
        app.canopy.place(&[plant(0.0, 1.0, 0.0, 1.0, height)]);
        draw(&mut renderer, &mut app).rgb(0.0, 0.8)[1]
    };
    // Inverse scaling gives (0,-1/height,1). Its dot with (0,5,4)
    // changes sign between these poses, with no rotation.
    let tall = green(2.5);
    let short = green(0.5);
    assert!(tall > 60 && short < tall / 2, "{tall} {short}");
}

#[test]
fn seeded_lines_move_fade_and_discard_independently() {
    use grove::streaks::{LENGTH, SPAN, TOP};
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let clear = draw(&mut renderer, &mut app);
    app.streaks.lines.borrow_mut().visible = true;
    let mut frame = |phase, fade, density| {
        app.streaks.set(phase, fade, density);
        draw(&mut renderer, &mut app)
    };
    // A one-pixel line on a pixel boundary can rasterize on either side.
    let blue = |image: &Frame, x: f64, y: f64| {
        let half_pixel = HALF_HEIGHT / SIZE as f64;
        image.rgb(x - half_pixel, y)[2].max(image.rgb(x + half_pixel, y)[2])
    };
    let start = frame(0.0, 1.0, 1.0);
    let y = TOP - LENGTH / 2.0;
    let next = y - SPAN / 4.0;
    let other = next - SPAN * 0.375;
    assert!(blue(&start, 0.0, y) > blue(&clear, 0.0, y));
    assert_eq!(blue(&start, 0.0, next), blue(&clear, 0.0, next));
    let moved = frame(0.25, 1.0, 1.0);
    assert_eq!(blue(&moved, 0.0, y), blue(&clear, 0.0, y));
    assert!(blue(&moved, 0.25, other) > blue(&clear, 0.25, other));
    let faded = frame(0.25, 0.25, 1.0);
    assert!(blue(&moved, 0.0, next) > blue(&faded, 0.0, next));
    assert!(blue(&faded, 0.0, next) > blue(&clear, 0.0, next));
    let sparse = frame(0.25, 1.0, 0.5);
    assert_eq!(blue(&sparse, 0.0, next), blue(&moved, 0.0, next));
    assert_eq!(blue(&sparse, 0.25, other), blue(&clear, 0.25, other));
    assert_eq!(frame(0.25, 1.0, 0.0).0, clear.0);
}

#[test]
fn alpha_hash_coverage_tracks_opacity() {
    use three_rs::nodes::{tsl::uniform_settable, Type};
    use three_rs::{geometries::plane_geometry, Color, Mesh, MeshBasicNodeMaterial};
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let clear = draw(&mut renderer, &mut app);
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(1.0, 0.0, 0.0);
    material.alpha_hash = true;
    let (opacity, value) = uniform_settable(Type::F32, vec![0.0]);
    material.opacity_node = Some(opacity);
    let quad = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), material);
    quad.borrow_mut().position.z = 1.0;
    app.scene.add(&quad);
    assert_eq!(draw(&mut renderer, &mut app).0, clear.0);
    let mut count = |alpha| {
        value.set(vec![alpha]);
        draw(&mut renderer, &mut app)
            .0
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[..3] == [255, 0, 0])
            .count()
    };
    let pixels = SIZE * SIZE;
    assert_eq!(count(1.0), pixels);
    // At 256², five binomial standard deviations are ~1%. Allow 5%
    // for spatial correlation between the two quantized hash scales.
    let fraction = count(0.5) as f64 / pixels as f64;
    assert!((fraction - 0.5).abs() < 0.05, "coverage {fraction}");
}
