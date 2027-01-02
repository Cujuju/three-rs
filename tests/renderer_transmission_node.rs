//! A `transmissionNode` alone makes a material transmissive: it is drawn after
//! the opaque objects and refracts them.

use std::rc::Rc;

use three_rs::nodes::tsl::float;
use three_rs::{
    plane_geometry, AmbientLight, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const SIZE: u32 = 16;

#[test]
fn a_transmission_node_shows_what_is_behind() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));

    let scene = Scene::new();
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));
    let plane = Rc::new(plane_geometry(2.0, 2.0, 1, 1));

    let mut glass = MeshBasicNodeMaterial::physical(Color::from_hex(0xffffff), 0.0, 0.0);
    glass.transmission_node = Some(float(1.0));
    let front = Mesh::new(plane.clone(), glass);
    front.borrow_mut().position.z = 1.0;
    scene.add(&front);

    let mut green = MeshBasicNodeMaterial::new();
    green.color = Color::from_hex(0x00ff00);
    scene.add(&Mesh::new(plane, green));

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 20.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    renderer.render(&scene, &mut camera);
    let (width, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let at = ((SIZE / 2 * width + width / 2) * 4) as usize;
    let [r, g, b] = [pixels[at], pixels[at + 1], pixels[at + 2]];
    assert!(
        g > 200 && r < 120 && b < 120,
        "the green behind, not {r} {g} {b}"
    );
}
