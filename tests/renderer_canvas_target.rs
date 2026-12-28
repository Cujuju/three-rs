//! `renderer.setCanvasTarget()`: one renderer filling several canvases, each
//! with its own size, viewport and contents.

use std::rc::Rc;

use three_rs::{
    plane_geometry, CanvasTarget, Color, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef,
    OrthographicCamera, Renderer, RendererParameters, Scene,
};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const BLACK: [u8; 3] = [0, 0, 0];

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::new(
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    )
}

/// A quad that fills the view at depth `z`.
fn quad(rgb: [u8; 3], z: f64) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = color(rgb);
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.z = z;
    mesh
}

fn scene(rgb: [u8; 3]) -> Scene {
    let scene = Scene::new();
    scene.add(&quad(rgb, 0.0));
    scene
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();
    camera
}

/// The current canvas' size and its pixel at `( x, y )`.
fn read(renderer: &mut Renderer, x: u32, y: u32) -> ((u32, u32), [u8; 3]) {
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = ((y * width + x) * 4) as usize;
    let pixel = [pixels[at], pixels[at + 1], pixels[at + 2]];
    ((width, height), pixel)
}

#[test]
fn each_canvas_target_keeps_its_own_state_and_contents() {
    // Through the output pass, and straight to the canvas.
    // The output quad only covers the viewport, so the clear stays inside it.
    for (color_space, outside) in [(ColorSpace::Srgb, BLACK), (ColorSpace::LinearSrgb, BLUE)] {
        let mut camera = camera();
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_output_color_space(color_space);
        renderer.set_size(16.0, 16.0);
        let first = renderer.canvas_target();
        renderer.render(&scene(RED), &mut camera);

        let second = CanvasTarget::new(8.0, 4.0);
        second.set_pixel_ratio(2.0);
        second.set_viewport(0.0, 0.0, 4.0, 4.0);
        renderer.set_canvas_target(&second);
        assert_eq!(renderer.canvas_target(), second);
        assert_eq!(renderer.size(), (8.0, 4.0));
        assert_eq!(renderer.pixel_ratio(), 2.0);
        renderer.set_clear_color(color(BLUE), 1.0);
        renderer.render(&scene(GREEN), &mut camera);
        assert_eq!(read(&mut renderer, 1, 1), ((16, 8), GREEN));
        assert_eq!(
            read(&mut renderer, 12, 1).1,
            outside,
            "outside the viewport"
        );

        renderer.set_canvas_target(&first);
        assert_eq!(renderer.pixel_ratio(), 1.0);
        assert_eq!(read(&mut renderer, 1, 1), ((16, 16), RED), "kept");

        // Resized through its own handle, current or not.
        first.set_size(4.0, 4.0);
        assert_eq!(read(&mut renderer, 1, 1), ((4, 4), BLACK), "cleared");
        second.set_size(5.0, 5.0);
        renderer.set_canvas_target(&second);
        renderer.render(&scene(RED), &mut camera);
        assert_eq!(read(&mut renderer, 9, 9), ((10, 10), RED));
    }
}

#[test]
fn the_viewport_depth_range_orders_two_renders() {
    let mut camera = camera();
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    // A canvas render without an output pass, which is where the range applies.
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    renderer.set_size(4.0, 4.0);
    renderer.set_viewport_with_depth(0.0, 0.0, 4.0, 2.0, 0.0, 0.5);
    renderer.render(&scene(RED), &mut camera);

    // Nearer to the camera, and squeezed behind the first render.
    renderer.auto_clear = false;
    let near = Scene::new();
    near.add(&quad(GREEN, 4.0));
    renderer.set_viewport_with_depth(0.0, 0.0, 4.0, 2.0, 0.5, 1.0);
    renderer.render(&near, &mut camera);
    assert_eq!(read(&mut renderer, 1, 1).1, RED);

    // `renderContext.viewport` is false for the whole canvas, whose range is
    // then never set.
    renderer.set_viewport_with_depth(0.0, 0.0, 4.0, 4.0, 0.5, 1.0);
    renderer.render(&near, &mut camera);
    assert_eq!(read(&mut renderer, 1, 1).1, GREEN);
}
