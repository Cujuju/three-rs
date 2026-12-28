//! `LensflareMesh` over frames. `webgpu_lensflares`'s rung draws one frame of
//! flares that nothing hides, and this checks what makes them flares:
//!
//! * the pixels the flare tests are put back exactly;
//! * a flare is as bright as the part of its point the scene leaves in view,
//!   and follows it from frame to frame;
//! * a flare off the screen or behind the camera draws nothing;
//! * a light's colour is converted once, by the first draw, as upstream.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::addons::objects::{LensflareColor, LensflareElement, LensflareMesh};
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, PointLight, Renderer,
    RendererParameters, Scene, Texture,
};

const WIDTH: usize = 128;
const HEIGHT: usize = 96;

fn frame(renderer: &mut Renderer, scene: &Scene, camera: &mut PerspectiveCamera) -> Vec<u8> {
    renderer.render(scene, camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels
}

fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = (y * WIDTH + x) * 4;
    [frame[at], frame[at + 1], frame[at + 2]]
}

fn basic(hex: u32) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(hex);
    material
}

#[test]
fn a_flare_is_as_bright_as_its_point_is_visible() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x204060));
    let mut camera = PerspectiveCamera::new(60.0, WIDTH as f64 / HEIGHT as f64, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    // Something with edges under the point.
    let striped = Mesh::new(Rc::new(plane_geometry(0.3, 0.7, 1, 1)), basic(0xd0a030));
    striped.borrow_mut().position.z = -1.0;
    scene.add(&striped);
    let plain = frame(&mut renderer, &scene, &mut camera);

    // The test pixels are put back: an element that adds nothing leaves the
    // frame as it was, bit for bit.
    let white = Texture::new(1, 1, Some(vec![255; 4]));
    let light = PointLight::new(Color::from_hex(0xffffff), 1.0, 0.0);
    scene.add(&light);
    let nothing = LensflareMesh::new();
    nothing.add_element(LensflareElement {
        color: LensflareColor::Color(Color::from_hex(0x000000)),
        ..LensflareElement::new(white.clone(), 40.0, 0.0)
    });
    light.add(&nothing.mesh);
    assert_eq!(plain, frame(&mut renderer, &scene, &mut camera), "restored");
    light.remove(&nothing.mesh);

    // A quarter grey light, whose flare is 40 pixels wide around the point.
    let grey = Color::new(0.25, 0.25, 0.25);
    light.borrow_mut().light_mut().unwrap().light.color = grey;
    let lensflare = LensflareMesh::new();
    lensflare.add_element(LensflareElement {
        color: LensflareColor::Light(light.clone()),
        ..LensflareElement::new(white, 40.0, 0.0)
    });
    light.add(&lensflare.mesh);

    let visible = frame(&mut renderer, &scene, &mut camera);
    let converted = light.borrow().light().unwrap().light.color;
    let mut expected = grey;
    expected.convert_srgb_to_linear();
    assert_eq!(converted, expected, "the first draw converts the light's");
    assert_eq!(visible, frame(&mut renderer, &scene, &mut camera), "steady");
    assert_eq!(light.borrow().light().unwrap().light.color, expected);

    // Beside the point, inside the flare; and outside it.
    let (inside, outside) = ((WIDTH / 2 + 16, HEIGHT / 2), (WIDTH / 2 + 24, HEIGHT / 2));
    let added = |frame: &[u8]| {
        i32::from(pixel(frame, inside.0, inside.1)[0])
            - i32::from(pixel(&plain, inside.0, inside.1)[0])
    };
    let full = added(&visible);
    assert!(full > 20, "the flare adds {full}");
    assert_eq!(
        pixel(&visible, outside.0, outside.1),
        pixel(&plain, outside.0, outside.1)
    );

    // Hidden behind a small card of the colour that is there already, then
    // half behind it, then in view again.
    let card = Mesh::new(Rc::new(plane_geometry(0.6, 0.6, 1, 1)), basic(0x204060));
    card.borrow_mut().position.z = 2.0;
    scene.add(&card);
    let hidden = frame(&mut renderer, &scene, &mut camera);
    assert_eq!(added(&hidden), 0, "hidden");

    card.borrow_mut().position.x = 0.3;
    let half = added(&frame(&mut renderer, &scene, &mut camera));
    assert!(0 < half && half < full, "half hidden: {half} of {full}");

    card.borrow_mut().visible = false;
    assert_eq!(visible, frame(&mut renderer, &scene, &mut camera), "back");

    // Off the screen, and behind the camera.
    light.borrow_mut().position.set(10.0, 0.0, 0.0);
    assert_eq!(plain, frame(&mut renderer, &scene, &mut camera), "off");
    light.borrow_mut().position.set(0.0, 0.0, 9.0);
    assert_eq!(plain, frame(&mut renderer, &scene, &mut camera), "behind");
}
