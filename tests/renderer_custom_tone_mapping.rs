//! `CustomToneMapping`: the canvas through an operator of the application's
//! (`docs/nodes.md` §68).

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::{CustomToneMapping, MeshBasicNodeMaterial, ToneMapping};
use three_rs::nodes::tsl::vec3_join;
use three_rs::nodes::NodeRef;
use three_rs::objects::Mesh;
use three_rs::{Color, OrthographicCamera, Renderer, RendererParameters, Scene};

const SIZE: f64 = 16.0;

fn swap_red_and_blue(color: NodeRef, exposure: NodeRef) -> NodeRef {
    vec3_join(vec![color.z(), color.y(), color.x()]).mul(exposure)
}

fn invert(color: NodeRef, _exposure: NodeRef) -> NodeRef {
    color.one_minus()
}

/// The middle pixel of a canvas a red quad fills.
fn draw(renderer: &mut Renderer) -> [u8; 4] {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(1.0, 0.0, 0.0);
    let mesh = Mesh::new(Rc::new(plane_geometry(SIZE, SIZE, 1, 1)), material);
    mesh.borrow_mut().position.set(SIZE / 2.0, SIZE / 2.0, 0.0);
    let scene = Scene::new();
    scene.add(&mesh);
    let mut camera = OrthographicCamera::new(0.0, SIZE, SIZE, 0.0, -1.0, 1.0);
    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = ((height / 2 * width + width / 2) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn the_canvas_goes_through_the_operator() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE, SIZE);
    assert_eq!(draw(&mut renderer), [255, 0, 0, 255]);

    renderer.tone_mapping = ToneMapping::Custom(CustomToneMapping::new(swap_red_and_blue));
    assert_eq!(draw(&mut renderer), [0, 0, 255, 255]);
    renderer.tone_mapping_exposure = 0.0;
    assert_eq!(
        draw(&mut renderer),
        [0, 0, 0, 255],
        "the exposure reaches it"
    );

    // Another operator is another program.
    renderer.tone_mapping = ToneMapping::Custom(CustomToneMapping::new(invert));
    assert_eq!(draw(&mut renderer), [0, 255, 255, 255]);
}
