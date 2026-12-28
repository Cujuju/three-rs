//! What a draw reads before three has brought it up to date.
//!
//! Three updates a light's shadow matrix from the `ShadowNode` of the first
//! item drawn that has one, and starts decoding `bayer16`'s image while the
//! first frame that uses it renders. The port does both up front, so it keeps
//! the old value for the draws that three makes earlier. `webgpu_volume_lighting`
//! grades one arrangement of each on its first frame; these are the others.
//!
//! Builds a `Renderer`, so it needs a GPU adapter and is listed in
//! `tests/gpu_only`.

use std::rc::Rc;

use three_rs::core::ObjectRef;
use three_rs::geometries::plane_geometry;
use three_rs::materials::{MeshBasicNodeMaterial, MeshStandardNodeMaterial};
use three_rs::nodes::display::bayer16;
use three_rs::nodes::tsl::screen_coordinate;
use three_rs::{
    Color, Mesh, OrthographicCamera, Renderer, RendererParameters, Scene, SpotLight, Texture,
};

fn renderer() -> Renderer {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(32.0, 32.0);
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-4.0, 4.0, 4.0, -4.0, 0.1, 100.0);
    camera.object.position.set(0.0, 0.0, 10.0);
    camera
}

fn pixel(renderer: &mut Renderer, x: usize, y: usize) -> [u8; 3] {
    let (width, _, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = (y * width as usize + x) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// A white 2×2 quad facing the camera.
fn quad(x: f64, render_order: f64, receive_shadow: bool) -> ObjectRef {
    let material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let quad = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    {
        let mut quad = quad.borrow_mut();
        quad.position.set(x, 0.0, 0.0);
        quad.render_order = render_order;
        quad.receive_shadow = receive_shadow;
    }
    quad
}

/// Three frames of a quad at x = -2 that receives no shadow, under a white
/// spot light with a red map: whether each frame showed the map on it. With
/// the identity for a shadow matrix the quad's own position is its map
/// coordinate, which is outside the map, so it is lit white.
fn mapped(receivers: &[ObjectRef]) -> [bool; 3] {
    let (mut renderer, mut camera) = (renderer(), camera());
    renderer.shadow_map_enabled = true;
    let scene = Scene::new();

    let light = SpotLight::new(Color::from_hex(0xffffff), 200.0);
    {
        let mut light = light.borrow_mut();
        light.position.set(0.0, 0.0, 8.0);
        light.cast_shadow = true;
        light.light_mut().unwrap().map = Some(Texture::new(1, 1, Some(vec![255, 0, 0, 255])));
    }
    scene.add(&light);
    scene.add(&quad(-2.0, 0.0, false));
    for receiver in receivers {
        scene.add(receiver);
    }

    std::array::from_fn(|_| {
        renderer.render(&scene, &mut camera);
        let [r, g, _] = pixel(&mut renderer, 8, 16);
        assert!(r > 50, "the quad is lit");
        g < 10
    })
}

/// `lightShadowMatrix()` on a draw with no `ShadowNode` of its own.
#[test]
fn a_spot_light_map_waits_for_a_shadow_receiver() {
    // The receiver is drawn second: its `ShadowNode` updates the matrix after
    // the quad has read it, so the quad is a frame behind.
    assert_eq!(mapped(&[quad(2.0, 1.0, true)]), [false, true, true]);
    // Drawn first, it is in time.
    assert_eq!(mapped(&[quad(2.0, -1.0, true)]), [true, true, true]);
    // Nothing receives, so three never renders the shadow and never updates
    // the matrix.
    assert_eq!(mapped(&[]), [false, false, false]);
    // A later draw that shares the quad's render group has it rewritten after
    // the receiver's nested render, before the pass is submitted.
    assert_eq!(
        mapped(&[quad(2.0, 1.0, true), quad(0.0, 2.0, false)]),
        [true, true, true]
    );
}

#[test]
fn bayer16_reads_zero_until_the_frame_after_its_first() {
    let (mut renderer, mut camera) = (renderer(), camera());
    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(bayer16(screen_coordinate()).xyz());
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(20.0, 20.0, 1, 1)),
        material,
    ));

    let mut frame = || {
        renderer.render(&scene, &mut camera);
        renderer.read_canvas_pixels().unwrap().2
    };
    let lit = |pixels: &[u8]| pixels.chunks(4).filter(|p| p[0] > 0).count();

    let first = frame();
    assert_eq!(lit(&first), 0);
    let second = frame();
    assert!(lit(&second) > 900, "{} of 1024 pixels lit", lit(&second));
    assert_eq!(frame(), second);
    // The matrix repeats every 16 pixels.
    let at = |x: usize, y: usize| second[(y * 32 + x) * 4];
    for (x, y) in [(0, 0), (3, 7), (15, 15)] {
        assert_eq!(at(x, y), at(x + 16, y + 16));
    }
}
