//! `setClearColor( color, alpha )` reaches the target premultiplied:
//! `Background.update()` does it for a render, `WebGPUBackend.getClearColor()`
//! for a manual clear.

use std::rc::Rc;

use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, RenderTarget, Renderer,
    RendererParameters, Scene,
};

const SIZE: u32 = 4;
/// Halves in binary, so that the product is exact before it is stored.
const ALPHA: f64 = 0.5;

fn renderer() -> Renderer {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    renderer.set_clear_color(Color::new(1.0, 0.5, 0.0), ALPHA);
    renderer
}

/// Linear, so the bytes are the cleared values: 1 * 0.5, 0.5 * 0.5, 0 and 0.5.
#[track_caller]
fn assert_premultiplied(renderer: &mut Renderer, target: &RenderTarget, what: &str) {
    let (_, _, pixels) = renderer
        .read_target_pixels(target)
        .expect("target readback");
    for pixel in pixels.as_chunks::<4>().0 {
        for (got, want) in pixel.iter().zip([128_u8, 64, 0, 128]) {
            assert!(got.abs_diff(want) <= 1, "{what}: {pixel:?}");
        }
    }
}

#[test]
fn a_render_and_a_manual_clear_premultiply_the_clear_colour() {
    let mut renderer = renderer();
    let target = RenderTarget::new(SIZE, SIZE);
    renderer.set_render_target(Some(target.clone()));

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    renderer.render(&Scene::new(), &mut camera);
    assert_premultiplied(&mut renderer, &target, "render()");

    renderer.auto_clear = false;
    renderer.clear(true, true);
    assert_premultiplied(&mut renderer, &target, "clear()");

    let color = renderer.clear_color();
    assert_eq!(
        (color.r, color.g, color.b, renderer.clear_alpha()),
        (1.0, 0.5, 0.0, ALPHA),
        "the setting itself is unchanged"
    );
}

/// White at no alpha is nothing, so a translucent mesh over it keeps its own
/// colour: what a page shows through a transparent canvas.
#[test]
fn a_clear_to_no_alpha_adds_no_light_behind_a_translucent_mesh() {
    let mut renderer = renderer();
    renderer.set_clear_color(Color::new(1.0, 1.0, 1.0), 0.0);

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(0.0, 0.0, 1.0);
    material.transparent = true;
    material.opacity = ALPHA;
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        Some(material),
    ));
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 1.0;
    renderer.render(&scene, &mut camera);

    let (_, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    for pixel in pixels.as_chunks::<4>().0 {
        assert_eq!(pixel[..2], [0, 0], "{pixel:?}");
        assert!(
            pixel[2].abs_diff(128) <= 1 && pixel[3].abs_diff(128) <= 1,
            "{pixel:?}"
        );
    }
}
