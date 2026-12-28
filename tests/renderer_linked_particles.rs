//! `webgpu_tsl_vfx_linkedparticles` once its clock runs. In the graded frame no
//! particle has moved, none is linked and all are black.
//!
//! The first case is three's own result: `steps.json` is the 300 particles
//! spawned in 60 frames, read back from
//! `tools/dump-pages/linkedparticles_steps.html`. The second is worked out by
//! hand from the page's kernels.
//!
//! Kam's PR #367 tested the port of an earlier r-number this way; most of the
//! second case is from it.

#[path = "../examples/webgpu_tsl_vfx_linkedparticles.rs"]
#[allow(dead_code)]
mod example;

use three_rs::nodes::tsl::StorageArray;
use three_rs::testing::pin_time;

fn read(app: &mut example::App, data: impl Fn(&example::App) -> &StorageArray) -> Vec<[f32; 4]> {
    let data = data(app).clone();
    let buffer = app.renderer.read_storage_buffer(&data).unwrap();
    buffer.as_chunks::<4>().0.to_vec()
}

/// The largest difference of any component.
fn worst(actual: &[[f32; 4]], three: &[[f32; 4]]) -> f32 {
    actual
        .iter()
        .flatten()
        .zip(three.iter().flatten())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

fn distance(a: &[f32], b: &[f32]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

#[test]
fn after_60_frames_the_particles_are_where_three_has_them() {
    let three: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/webgpu_tsl_vfx_linkedparticles/steps.json"
    ))
    .unwrap();
    let three =
        |name: &str| -> Vec<[f32; 4]> { serde_json::from_value(three[name].clone()).unwrap() };

    pin_time(Some(0.0));
    let mut app = example::init();
    for frame in 0..60 {
        match frame {
            10 => _ = app.screen_pointer.set(0.5, 0.4),
            30 => _ = app.screen_pointer.set(-0.4, -0.2),
            _ => (),
        }
        pin_time(Some(f64::from(frame) * 1000.0 / 60.0));
        example::animate(&mut app);
    }

    let positions = read(&mut app, |app| &app.particles.positions);
    let velocities = read(&mut app, |app| &app.particles.velocities);
    // they were spawned along the pointer's way, and have aged by it
    assert!(positions[..300].iter().any(|p| p[0] > 1.0));
    assert!(positions[0][3] < positions[299][3]);
    assert!(positions[300..].iter().all(|p| p[3] == -1.0));

    let position = worst(&positions[..300], &three("positions"));
    // `velocity.w` is never written
    let velocity = worst(&velocities[..300], &three("velocities"));
    println!("largest difference: position {position}, velocity {velocity}");
    assert!(position < 1e-4 && velocity < 1e-4);

    // the far end of either quad, and the colour both have
    let vertices = read(&mut app, |app| &app.particles.links_vertices);
    let colors = read(&mut app, |app| &app.particles.links_colors);
    let ends: Vec<_> = (0..600).map(|i| vertices[i * 4 + 2]).collect();
    let colors: Vec<_> = (0..300).map(|i| colors[i * 8]).collect();
    let (three_ends, three_colors) = (three("linkEnds"), three("linkColors"));
    let color = colors
        .iter()
        .zip(&three_colors)
        .flat_map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()))
        .fold(0.0, f32::max);
    let far = |limit: f32| {
        let pairs = ends.iter().zip(&three_ends);
        pairs.filter(|(a, b)| distance(*a, *b) > limit).count()
    };
    println!("largest difference of a link's colour {color}");
    println!("ends off by 1e-4: {}, by 0.02: {}", far(1e-4), far(0.02));
    assert!(color < 1e-4);
    // A particle reads the others while the same dispatch moves them, so an
    // end may lag by a step, and now and then belong to another neighbour.
    assert!(far(0.02) < 30);
}

#[test]
fn spawned_particles_move_link_and_expire() {
    pin_time(Some(0.0));
    let mut app = example::init();
    example::animate(&mut app);

    let lit = |app: &mut example::App| {
        let (_, _, rgba) = app.renderer.read_canvas_pixels().unwrap();
        let pixels = rgba.as_chunks::<4>().0.iter();
        pixels.filter(|p| p[..3].iter().any(|&v| v > 100)).count()
    };
    assert_eq!(lit(&mut app), 0);

    // `Spawn` ran after `Update`: five particles on a sphere of 0.01
    let spawned = read(&mut app, |app| &app.particles.positions);
    let velocity = read(&mut app, |app| &app.particles.velocities);
    for (i, p) in spawned.iter().enumerate() {
        assert_eq!(p[3], if i < 5 { 1.0 } else { -1.0 });
    }
    for i in 0..5 {
        assert!((distance(&spawned[i], &[0.0; 3]) - 0.01).abs() < 1e-6);
        assert!((distance(&velocity[i], &[0.0; 3]) - 5.0).abs() < 1e-3);
    }
    let colors = read(&mut app, |app| &app.particles.links_colors);
    assert!(colors.iter().flatten().all(|&c| c == 0.0));

    // Without turbulence a step is friction alone. `deltaTime * 0.1` is 0.01.
    let uniforms = &app.particles.uniforms;
    uniforms.turb_amplitude.set(vec![0.0]);
    pin_time(Some(100.0));
    example::animate(&mut app);
    let moved = read(&mut app, |app| &app.particles.positions);
    for i in 0..5 {
        for c in 0..3 {
            let expected = spawned[i][c] + velocity[i][c] * 0.99 * 0.01;
            assert!((moved[i][c] - expected).abs() < 1e-6);
        }
        // half a second of lifetime
        assert!((moved[i][3] - 0.98).abs() < 1e-6);
        assert_eq!(moved[i + 5][3], 1.0);
    }

    // Two quads per particle, each from the particle to one of the living, the
    // ends `linksWidth` above and below. The other end is where the kernel saw
    // that particle, and it may have moved it already or not.
    let vertices = read(&mut app, |app| &app.particles.links_vertices);
    let colors = read(&mut app, |app| &app.particles.links_colors);
    let above = |p: &[f32; 4], width: f32| [p[0], p[1] + width, p[2]];
    for i in 0..5 {
        let mut linked = Vec::new();
        for quad in vertices[i * 8..(i + 1) * 8].as_chunks::<4>().0 {
            assert!(distance(&quad[0], &above(&moved[i], 0.005)) < 1e-6);
            assert!(distance(&quad[1], &above(&moved[i], -0.005)) < 1e-6);
            assert!((quad[3][1] - quad[2][1] - 0.01).abs() < 1e-6);
            let end = above(&quad[2], 0.005);
            linked.extend((0..5).filter(|&j| {
                distance(&end, &moved[j]) < 1e-6 || distance(&end, &spawned[j]) < 1e-6
            }));
        }
        assert_eq!(linked.len(), 2);
        assert!(linked[0] != linked[1] && !linked.contains(&i));
        for vertex in &colors[i * 8..(i + 1) * 8] {
            assert!((vertex[3] - 0.98f32.powf(0.8)).abs() < 1e-5);
            assert_eq!(vertex, &colors[i * 8]);
        }
    }
    // the five spawned after the links were laid have none
    assert!(colors[40..].iter().flatten().all(|&c| c == 0.0));

    // aged, they are drawn
    pin_time(Some(600.0));
    example::animate(&mut app);
    let lit = lit(&mut app);
    println!("{lit} pixels lit");
    assert!(lit > 0);

    // The dead keep their place and their links' opacity: `Update` does not
    // touch a particle whose life is over, nor does the page clear its links.
    app.particles.uniforms.particle_lifetime.set(vec![0.01]);
    pin_time(Some(900.0));
    example::animate(&mut app);
    let dead = read(&mut app, |app| &app.particles.positions);
    let links = read(&mut app, |app| &app.particles.links_colors);
    assert!(dead[..15].iter().all(|p| p[3] < 0.0));
    pin_time(Some(1000.0));
    example::animate(&mut app);
    assert_eq!(
        read(&mut app, |app| &app.particles.positions)[..15],
        dead[..15]
    );
    assert_eq!(
        read(&mut app, |app| &app.particles.links_colors)[..15 * 8],
        links[..15 * 8]
    );
}
