//! Keep one renderer alive across a complete terrain scene lifetime.
#[path = "../examples/terrain/mod.rs"]
mod terrain;

use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

#[test]
fn warm_up_remesh_repaint_animate_and_release() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    let mut app = terrain::App::new(&mut renderer, 320.0, 240.0);
    app.remesh(&renderer, 0.5);
    app.warm_up(&mut renderer);
    app.render(&mut renderer, 0.0);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    let live = renderer.info().memory;
    let mut previous = renderer.read_canvas_pixels().unwrap().2;
    let mut draw_change = |renderer: &mut Renderer, app: &mut terrain::App, time, label| {
        app.render(renderer, time);
        let current = renderer.read_canvas_pixels().unwrap().2;
        assert!(previous != current, "{label} had no visible effect");
        assert_eq!(renderer.info().build.pipelines_built, 0);
        assert_eq!(renderer.info().memory.geometries, live.geometries);
        previous = current;
    };
    app.remesh(&renderer, 1.8);
    draw_change(&mut renderer, &mut app, 0.0, "remesh");
    app.ground.expose_rock(&renderer);
    draw_change(&mut renderer, &mut app, 0.0, "palette layer");
    app.ground.snow_patch(&renderer);
    draw_change(&mut renderer, &mut app, 0.0, "mask region");
    draw_change(&mut renderer, &mut app, 1.0, "water clock");

    drop(app);
    let empty = Scene::new();
    let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 30.0);
    const CACHE_GRACE_FRAMES: usize = 4;
    // Evict material states, then the programs they named.
    for _ in 0..2 * (CACHE_GRACE_FRAMES + 1) {
        renderer.render(&empty, &mut camera);
    }
    let remaining = &renderer.info().memory;
    assert_eq!(remaining.geometries, live.geometries - 2, "terrain and sea");
    assert_eq!(remaining.textures, 0, "mask");
    assert!(remaining.programs < live.programs);
}
