//! Keep one renderer alive across a complete terrain scene lifetime.
#[path = "../examples/terrain/mod.rs"]
mod terrain;

use std::rc::Rc;
use terrain::App;
use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

const WIDTH: usize = 320;
const ROW: usize = WIDTH * 4;

fn draw(renderer: &mut Renderer, app: &mut App, seconds: f64) -> Vec<u8> {
    app.render(renderer, seconds);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    renderer.read_canvas_pixels().unwrap().2
}

fn half(pixels: &[u8], east: bool) -> Vec<u8> {
    pixels
        .as_chunks::<ROW>()
        .0
        .iter()
        .flat_map(|row| {
            let (left, right) = row.split_at(ROW / 2);
            if east {
                right
            } else {
                left
            }
        })
        .copied()
        .collect()
}

fn check_chunks(renderer: &mut Renderer, app: &mut App) {
    assert!(!app.east.borrow().visible);
    let hidden = draw(renderer, app, 0.0);
    app.east.borrow_mut().visible = true;
    let both = draw(renderer, app, 0.0);
    assert!(hidden != both, "hidden chunk did not appear");
    let east = app.east.borrow().geometry().unwrap().clone();
    let coarse = east.draw_range.get();
    let low = east.compute_bounding_box().unwrap();
    let triangles = renderer.info().render.triangles;
    app.mesher.grow(renderer);
    assert!(both == draw(renderer, app, 0.0), "growth lost a chunk");

    app.remesh(renderer, 1.8);
    let raised = draw(renderer, app, 0.0);
    assert!(renderer.info().render.triangles > triangles);
    assert!(east.draw_range.get().start > coarse.start);
    assert!(east.compute_bounding_box().unwrap().max.y > low.max.y);
    // The camera faces along -Z and sunlight travels east.
    assert!(half(&both, false) == half(&raised, false), "west changed");
    assert!(half(&both, true) != half(&raised, true), "east unchanged");

    let range = east.draw_range.get();
    east.set_draw_range(range.start, 0);
    assert!(
        draw(renderer, app, 0.0) == hidden,
        "zero range drew terrain"
    );
    east.draw_range.set(range);
    let mut bounds = east.compute_bounding_box().unwrap();
    let mut sphere = east.compute_bounding_sphere().unwrap();
    let original = (bounds, sphere);
    const OUTSIDE_FRUSTUM: f64 = 100.0;
    bounds.min.x += OUTSIDE_FRUSTUM;
    bounds.max.x += OUTSIDE_FRUSTUM;
    sphere.center.x += OUTSIDE_FRUSTUM;
    east.set_bounds(Some((bounds, sphere)));
    assert!(
        draw(renderer, app, 0.0) == hidden,
        "offscreen bounds drew terrain"
    );
    east.set_bounds(Some(original));
    assert!(
        draw(renderer, app, 0.0) == raised,
        "restored bounds stayed culled"
    );
}

/// The eastern half, less the shared edge where both open sheets cast.
fn past_seam(pixels: &[u8]) -> Vec<u8> {
    const SEAM_PIXELS: usize = 2;
    half(pixels, true)
        .as_chunks::<{ ROW / 2 }>()
        .0
        .iter()
        .flat_map(|row| &row[SEAM_PIXELS * 4..])
        .copied()
        .collect()
}

fn check_shadow(renderer: &mut Renderer, app: &mut App) {
    // Only a shadow can carry the western summit past the seam.
    let shadowed = past_seam(&draw(renderer, app, 0.0));
    app.west.borrow_mut().cast_shadow = false;
    let lit = past_seam(&draw(renderer, app, 0.0));
    assert!(shadowed != lit, "decoded western summit cast no shadow");
    app.west.borrow_mut().cast_shadow = true;
    let west = app.west.borrow().geometry().unwrap().clone();
    app.mesher
        .dispatch(renderer, &west, false, terrain::SEABED, false);
    assert!(
        past_seam(&draw(renderer, app, 0.0)) == lit,
        "stale summit shadow"
    );
}

#[test]
fn warm_up_remesh_repaint_animate_and_release() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    let mut app = App::new(&mut renderer, WIDTH as f64, 240.0);
    let vertices = Rc::downgrade(&app.mesher.data);
    let palette = three_rs::testing::array_texture_owner(&app.ground.palette);
    app.warm_up(&mut renderer);
    check_chunks(&mut renderer, &mut app);
    check_shadow(&mut renderer, &mut app);
    let before = draw(&mut renderer, &mut app, 0.0);
    app.ground.expose_rock(&renderer, 0.0);
    let rock = draw(&mut renderer, &mut app, 0.0);
    assert!(before != rock, "palette layer");
    app.ground.expose_rock(&renderer, 1.0);
    let unlit = draw(&mut renderer, &mut app, 0.0);
    assert!(rock != unlit, "palette alpha did not change output shading");
    app.ground.snow_patch(&renderer);
    let snow = draw(&mut renderer, &mut app, 0.0);
    assert!(unlit != snow, "mask region");
    app.water_specular.set(vec![0.0, 1.0, 1.0]);
    let tinted = draw(&mut renderer, &mut app, 0.0);
    assert!(
        snow.iter()
            .step_by(4)
            .zip(tinted.iter().step_by(4))
            .any(|(before, after)| before > after),
        "removing red from the water specular colour left every highlight unchanged"
    );
    assert!(tinted != draw(&mut renderer, &mut app, 1.0), "water clock");

    drop(app);
    let empty = Scene::new();
    let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 30.0);
    const CACHE_GRACE_FRAMES: usize = 4;
    for _ in 0..=2 * (CACHE_GRACE_FRAMES + 1) {
        renderer.render(&empty, &mut camera);
    }
    let remaining = &renderer.info().memory;
    const SHARED_DFG_LUT: usize = 1;
    // The canvas colour conversion still draws its fullscreen triangle.
    const OUTPUT_PASS: usize = 1;
    assert_eq!(remaining.geometries, OUTPUT_PASS);
    assert_eq!(remaining.textures, SHARED_DFG_LUT);
    assert_eq!(remaining.programs, OUTPUT_PASS);
    assert!(vertices.upgrade().is_none(), "packed buffer retained");
    assert!(palette.upgrade().is_none(), "palette retained");
}
