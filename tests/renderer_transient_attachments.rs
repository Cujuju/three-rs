//! `RendererParameters::transient_attachments`: multisampled colour and depth
//! attachments discard at pass end (and use `TRANSIENT_ATTACHMENT` where the
//! adapter saves memory), while producing identical output, promoting split
//! passes automatically, keeping single-sample `viewportDepthTexture()`
//! working, and panicking deterministically if a caller tries to reload a
//! discarded MSAA target.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::nodes::display::{viewport_depth_texture, viewport_texture};
use three_rs::nodes::tsl::vec3_join;
use three_rs::{
    Color, DirectRenderPipeline, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const W: u32 = 32;
const H: u32 = 32;

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();
    camera
}

fn two_depth_tested_quads() -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x102030));

    let geom = Rc::new(plane_geometry(1.5, 1.5, 1, 1));
    let mut near_mat = MeshBasicNodeMaterial::new();
    near_mat.color = Color::new(0.0, 1.0, 0.0);
    let near = Mesh::new(geom.clone(), near_mat);
    near.borrow_mut().position.set(-0.2, 0.0, 0.5);
    scene.add(&near);

    let mut far_mat = MeshBasicNodeMaterial::new();
    far_mat.color = Color::new(1.0, 0.0, 0.0);
    let far = Mesh::new(geom, far_mat);
    far.borrow_mut().position.set(0.2, 0.0, -0.5);
    scene.add(&far);

    scene
}

fn render_pixels(antialias: bool, transient: bool, direct: bool, scene: &mut Scene) -> Vec<u8> {
    let mut params = RendererParameters::default();
    params.antialias = antialias;
    params.transient_attachments = transient;
    let mut renderer = Renderer::new(params).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(W), f64::from(H));

    let mut camera = camera();
    if direct {
        let pipeline = DirectRenderPipeline::new();
        pipeline.render(&mut renderer, scene, &mut camera);
    } else {
        renderer.render(scene, &mut camera);
    }
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w, h), (W, H));
    pixels
}

#[test]
fn transient_attachments_match_stored_on_direct_and_standard_paths() {
    for direct in [false, true] {
        let mut stored_scene = two_depth_tested_quads();
        let mut transient_scene = two_depth_tested_quads();
        let stored = render_pixels(true, false, direct, &mut stored_scene);
        let transient = render_pixels(true, true, direct, &mut transient_scene);
        assert_eq!(
            stored, transient,
            "transient MSAA pixels must match stored MSAA pixels (direct={direct})"
        );
    }
}

#[test]
fn transient_attachments_promote_split_passes_and_keep_depth_copy() {
    // Split pass via `viewport_texture()` under MSAA must promote to stored
    // attachments automatically and match the non-transient render.
    let make_split_scene = || {
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        let geom = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
        let mut back = MeshBasicNodeMaterial::new();
        back.color = Color::new(1.0, 0.0, 0.0);
        scene.add(&Mesh::new(geom.clone(), back));

        let mut reader = MeshBasicNodeMaterial::new();
        reader.color_node = Some(viewport_texture().rgb());
        reader.transparent = true;
        let front = Mesh::new(geom, reader);
        front.borrow_mut().position.z = 0.5;
        scene.add(&front);
        scene
    };
    let stored = render_pixels(true, false, false, &mut make_split_scene());
    let transient = render_pixels(true, true, false, &mut make_split_scene());
    assert_eq!(stored, transient);

    // Single-sample `viewportDepthTexture()` still needs COPY_SRC on depth.
    let mut depth_scene = Scene::new();
    let geom = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
    depth_scene.add(&Mesh::new(
        geom.clone(),
        MeshBasicNodeMaterial::line(Color::from_hex(0xff0000)),
    ));
    let mut reader = MeshBasicNodeMaterial::new();
    let d = viewport_depth_texture();
    reader.color_node = Some(vec3_join(vec![d.clone(), d.clone(), d]));
    reader.transparent = true;
    let front = Mesh::new(geom, reader);
    front.borrow_mut().position.z = 1.0;
    depth_scene.add(&front);

    let pixels = render_pixels(false, true, false, &mut depth_scene);
    assert!(
        pixels[0] == pixels[1] && pixels[1] == pixels[2] && pixels[0] > 0 && pixels[0] < 255,
        "viewportDepthTexture should still copy single-sample depth, got {:?}",
        &pixels[..3]
    );
}

#[test]
#[should_panic(expected = "transient_attachments")]
fn transient_attachments_reject_reloading_across_passes() {
    let mut params = RendererParameters::default();
    params.antialias = true;
    params.transient_attachments = true;
    let mut renderer = Renderer::new(params).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(W), f64::from(H));

    let mut camera = camera();
    let scene = Scene::new();
    renderer.auto_clear = false;
    renderer.render(&scene, &mut camera);
}
