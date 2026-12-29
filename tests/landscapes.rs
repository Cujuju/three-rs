//! Run both examples on one device so a leaked scene survives into the next.
#[path = "../examples/landscapes/scene.rs"]
mod scene;

use three_rs::{Renderer, RendererParameters, Scene, Vector2, Vector3};

#[test]
fn pick_update_orbit_and_release() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    println!("adapter: {:?}", renderer.adapter_info());
    let empty = Scene::new();
    let mut camera = three_rs::PerspectiveCamera::new(45.0, 1.0, 0.1, 100.0);
    renderer.set_size(480.0, 360.0);
    renderer.render(&empty, &mut camera);
    let baseline = renderer.info().memory.geometries;
    for (mut app, site, mut point) in [
        (scene::city(), 40, Vector3::new(0.0, 4.0, 0.0)),
        (scene::planet(), 110, Vector3::new(0.214, -0.010, 2.089)),
    ] {
        app.resize(&mut renderer, 480.0, 360.0);
        app.update(0.0);
        let labels = app.render(&mut renderer, 0.0);
        assert!(labels[0].visible);
        assert!(renderer.info().memory.geometries > baseline);
        let before = renderer.read_canvas_pixels().unwrap().2;
        point.project(&app.camera);
        assert_eq!(app.pick(Vector2::new(point.x, point.y)), Some(site));
        assert_eq!(app.pick(Vector2::new(-1.0, 1.0)), None);
        if app.controls.auto_rotate {
            // Site 106 lies behind the globe, between two near-side pins.
            let mut rear = Vector3::new(0.153, 0.067, -2.093);
            rear.project(&app.camera);
            assert_eq!(app.pick(Vector2::new(rear.x, rear.y)), None);
        }
        app.update(std::f64::consts::PI);
        let moved = app.render(&mut renderer, 0.0);
        assert_ne!(labels[0].position, moved[0].position);
        let after = renderer.read_canvas_pixels().unwrap().2;
        assert!(before != after);
        let eye = app.camera.node.borrow().position;
        if !app.controls.auto_rotate {
            app.controls.rotate_left(&mut app.camera, 0.25);
        }
        app.select(None);
        let cleared = app.render(&mut renderer, 1.0);
        assert!(cleared.iter().all(|label| !label.visible));
        assert_ne!(eye, app.camera.node.borrow().position);
        drop((app, labels, moved, cleared));
        renderer.render(&empty, &mut camera);
        assert_eq!(renderer.info().memory.geometries, baseline);
    }
}
