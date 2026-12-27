//! How often `viewportSharedTexture()` copies for a transparent `DoubleSide`
//! material, read back from the frame.
//!
//! Three draws such a mesh twice, back faces then front faces, and builds the
//! material once for each. `ViewportSharedTextureNode.updateReference()`
//! returns the node, so a node both builds share copies once in a render, and
//! the front faces read the frame from before the back faces. `hashBlur()` is
//! an `Fn`: its body runs in each build and `sample()` clones the node there,
//! so the front faces' clones copy again and read the back faces.

use std::rc::Rc;

use three_rs::materials::Side;
use three_rs::nodes::display::{
    hash_blur_with, viewport_shared_texture, viewport_shared_texture_at, HashBlurOptions,
};
use three_rs::nodes::tsl::{float, screen_uv, vec4};
use three_rs::nodes::NodeRef;
use three_rs::{
    box_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const W: u32 = 16;
const H: u32 = 16;

/// The middle pixel's red after each of two frames of a double-sided box over
/// black, whose material adds 0.25 to `backdrop`.
fn frames(backdrop: NodeRef) -> [u8; 2] {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let mut material = MeshBasicNodeMaterial::new();
    material.backdrop_node = Some(backdrop.add(vec4(0.25, 0.25, 0.25, 0.0)));
    material.transparent = true;
    material.side = Side::Double;
    scene.add(&Mesh::new(
        Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1)),
        material,
    ));

    [(); 2].map(|()| {
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
        pixels[((H / 2 * W + W / 2) * 4) as usize]
    })
}

#[test]
fn the_front_faces_blur_the_back_faces() {
    let shared = frames(viewport_shared_texture());
    let blurred = frames(hash_blur_with(
        viewport_shared_texture_at,
        screen_uv(),
        float(0.0),
        HashBlurOptions::default(),
    ));
    // 0.25 and 0.5 in the output colour space.
    let near = |value: u8, want: u8| value.abs_diff(want) <= 1;
    assert!(shared.iter().all(|v| near(*v, 137)), "one copy: {shared:?}");
    assert!(
        blurred.iter().all(|v| near(*v, 188)),
        "a copy a side: {blurred:?}"
    );
}
