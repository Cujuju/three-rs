//! One viewport node read by a pass and by a render nested inside it.
//!
//! `ViewportTextureNode.getTextureForReference()` keeps a texture for each
//! render target the node is drawn into, and `updateReference()` returns that
//! texture, so neither render sees the other's copy or its once-a-render guard.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::nodes::display::viewport_texture;
use three_rs::nodes::{NodeRef, Type};
use three_rs::{
    pass, plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PassNode, Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 16;
const RED: u32 = 0xff0000;
const GREEN: u32 = 0x00ff00;

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    camera
}

/// A plane at `z` that covers the frame.
fn quad(material: MeshBasicNodeMaterial, z: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.z = z;
    mesh
}

fn flat(color: u32) -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial::line(Color::from_hex(color))
}

fn reading(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node.to(Type::Vec3));
    material.transparent = true;
    material
}

/// A pass whose frame is green, drawn through `node`.
fn nested_pass(node: NodeRef, resolution_scale: f64) -> PassNode {
    let scene = Scene::new();
    scene.add(&quad(flat(GREEN), 0.0));
    scene.add(&quad(reading(node), 1.0));
    let pass = pass(
        Rc::new(RefCell::new(scene)),
        Rc::new(RefCell::new(camera())),
    );
    pass.set_resolution_scale(resolution_scale);
    pass
}

/// The middle pixel of a frame that is red, then half red and half the nested
/// pass's green, then — with `later_reader` — the same node once more.
fn middle(resolution_scale: f64, later_reader: bool) -> [u8; 3] {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));

    let node = viewport_texture().xyz();
    let nested = nested_pass(node.clone(), resolution_scale);
    let nested = nested.texture_node("output").xyz();
    let scene = Scene::new();
    scene.add(&quad(flat(RED), 0.0));
    scene.add(&quad(
        reading(node.clone().mul(0.5).add(nested.mul(0.5))),
        1.0,
    ));
    if later_reader {
        scene.add(&quad(reading(node), 2.0));
    }
    // Twice: the second frame reuses the destinations.
    let mut camera = camera();
    renderer.render(&scene, &mut camera);
    renderer.render(&scene, &mut camera);

    let (_, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let at = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
fn a_nested_render_has_its_own_copy() {
    // 0.5 in the output colour space.
    for scale in [1.0, 0.5] {
        let [r, g, b] = middle(scale, false);
        assert!(
            r.abs_diff(188) <= 1 && g.abs_diff(188) <= 1 && b == 0,
            "scale {scale}: {:?}",
            [r, g, b]
        );
    }
}

/// The later reader is behind the guard the outer render's copy took.
#[test]
fn a_nested_render_leaves_the_outer_guard() {
    for scale in [1.0, 0.5] {
        assert_eq!(middle(scale, true), [255, 0, 0], "scale {scale}");
    }
}
