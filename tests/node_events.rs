//! The `On*Update` and `On*RenderPipeline` events (`EventNode.js`) against
//! three.js' own log of them.
//!
//! `tests/fixtures/node_events/events.txt` is what `probe.html` beside it
//! logs in three: two frames, each rendering two meshes that share the event
//! nodes into a target and then to the canvas, then three pipeline renders.
//! The port runs the same page and has to log the same lines: which events
//! run, in what order, and for which object and material.
//!
//! Builds a `Renderer`, so it needs a GPU adapter. One `#[test]`: each
//! `Renderer::new` builds its own device.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::nodes::tsl::{
    on_after_object_update, on_after_render_pipeline, on_before_frame_update,
    on_before_material_update, on_before_object_update, on_before_render_pipeline, on_frame_update,
    on_material_update, on_object_update, vec4,
};
use three_rs::{
    box_geometry, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, RenderPipeline, RenderTarget,
    Renderer, RendererParameters, Scene,
};

#[test]
fn events_run_as_in_three() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(16.0, 16.0);

    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    // `( { object, material } ) => log.push( … )`; a material has no name
    // here, so its id is looked up among the two.
    let material_ids: Rc<RefCell<Vec<(usize, &'static str)>>> = Rc::default();
    let note = |event: &'static str| {
        let log = log.clone();
        let material_ids = material_ids.clone();
        move |renderer: &mut Renderer| {
            let frame = renderer.node_frame();
            let object = frame.object().expect("an object is being drawn");
            let current = frame.material().expect("with a material");
            let id = current.id.get();
            let source = object.borrow();
            assert_eq!(
                current.object.uuid(),
                source.material().unwrap().object.uuid()
            );
            let material = material_ids
                .borrow()
                .iter()
                .find(|(other, _)| *other == id)
                .map(|(_, name)| *name)
                .expect("the scene's own material");
            let object = object.borrow();
            log.borrow_mut()
                .push(format!("{event} {} {material}", object.name));
        }
    };
    let shared = vec4(1.0, 0.5, 0.25, 1.0)
        .bypass(on_before_frame_update(note("before-frame")))
        .bypass(on_before_material_update(note("before-material")))
        .bypass(on_before_object_update(note("before-object")))
        .bypass(on_frame_update(note("frame")))
        .bypass(on_material_update(note("material")))
        .bypass(on_object_update(note("object")))
        .bypass(on_after_object_update(note("after-object")));

    let scene = Scene::new();
    let geometry = Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1));
    for (name, material_name, x) in [
        ("left", "left-material", -0.75),
        ("right", "right-material", 0.75),
    ] {
        let mut material = MeshBasicNodeMaterial::new();
        material.fragment_node = Some(shared.clone());
        material_ids
            .borrow_mut()
            .push((material.id.get(), material_name));
        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut().name = name.to_string();
        mesh.borrow_mut().position.x = x;
        scene.add(&mesh);
    }
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 4.0;

    let target = RenderTarget::new(16, 16);
    for _ in 0..2 {
        log.borrow_mut().push("# frame".to_string());
        renderer.set_render_target(Some(target.clone()));
        renderer.render(&scene, &mut camera);
        renderer.set_render_target(None);
        renderer.render(&scene, &mut camera);
    }
    assert!(renderer.node_frame().object().is_none());
    assert!(renderer.node_frame().material().is_none());

    let push = |line: &'static str| {
        let log = log.clone();
        move |_: &mut Renderer| log.borrow_mut().push(line.to_string())
    };
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(
        vec4(1.0, 0.0, 0.0, 1.0)
            .bypass(on_before_render_pipeline(push("before-pipeline")))
            .bypass(on_after_render_pipeline(push("after-pipeline"))),
    );
    for _ in 0..3 {
        log.borrow_mut().push("# pipeline".to_string());
        pipeline.render(&mut renderer);
    }

    let theirs = include_str!("fixtures/node_events/events.txt");
    assert_eq!(log.borrow().join("\n"), theirs.trim_end());
}
