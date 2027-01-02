//! `viewportMipTexture()` and `viewportOpaqueMipTexture()`, read back from
//! the frame.

use std::rc::Rc;

use three_rs::nodes::display::{
    viewport_mip_texture, viewport_mip_texture_level, viewport_opaque_mip_texture,
    viewport_opaque_mip_texture_level,
};
use three_rs::nodes::tsl::{float, screen_uv};
use three_rs::nodes::NodeRef;
use three_rs::{
    plane_geometry, AmbientLight, Color, Mesh, MeshBasicNodeMaterial, ObjectRef,
    OrthographicCamera, Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 16;
const RED: u32 = 0xff0000;
const GREEN: u32 = 0x00ff00;
/// 0.5 in the output colour space.
const HALF: u8 = 188;

/// A 2x2 plane at `( x, z )`; at `x = 0` it covers the frame.
fn quad(material: MeshBasicNodeMaterial, x: f64, z: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.x = x;
    mesh.borrow_mut().position.z = z;
    mesh
}

fn flat(color: u32) -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial::line(Color::from_hex(color))
}

fn reading(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node);
    material.transparent = true;
    material
}

/// The middle pixel of `objects`' second frame.
fn middle(objects: Vec<ObjectRef>) -> [u8; 3] {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();

    let scene = Scene::new();
    for object in &objects {
        scene.add(object);
    }
    renderer.render(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let at = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// The last level is the average of the frame: half red, half green.
#[test]
fn the_last_level_averages_the_frame() {
    let last_level = || float(f64::from(SIZE.ilog2()));
    for node in [
        viewport_mip_texture_level(screen_uv(), last_level()),
        viewport_opaque_mip_texture_level(screen_uv(), last_level()),
    ] {
        let [r, g, b] = middle(vec![
            quad(flat(RED), -1.0, 0.0),
            quad(flat(GREEN), 1.0, 0.0),
            quad(reading(node.xyz()), 0.0, 1.0),
        ]);
        assert!(
            r.abs_diff(HALF) <= 1 && g.abs_diff(HALF) <= 1 && b == 0,
            "{:?}",
            [r, g, b]
        );
    }
}

/// Every `viewportOpaqueMipTexture()` reads the one copy the first made; each
/// `viewportMipTexture()` makes its own.
#[test]
fn opaque_readers_share_one_copy() {
    let frame = |first: NodeRef, second: NodeRef| {
        middle(vec![
            quad(flat(RED), 0.0, 0.0),
            quad(reading(first.xyz().mul(0.5)), 0.0, 1.0),
            quad(reading(second.xyz()), 0.0, 2.0),
        ])
    };
    let opaque = frame(viewport_opaque_mip_texture(), viewport_opaque_mip_texture());
    assert_eq!(opaque, [255, 0, 0]);
    let own = frame(viewport_mip_texture(), viewport_mip_texture());
    assert!(own[0].abs_diff(HALF) <= 1, "{own:?}");
}

/// `PhysicalLightingModel` samples `viewportOpaqueMipTexture()` too, so a
/// reader behind a lit transmissive surface in the list does not see it. An
/// unlit one has no lighting model and takes no copy.
#[test]
fn a_transmissive_surface_shares_the_copy() {
    let frame = |lit: bool| {
        let mut glass = MeshBasicNodeMaterial::physical(Color::from_hex(0x0000ff), 0.0, 0.0);
        glass.transmission = 1.0;
        let mut objects = vec![
            quad(flat(RED), 0.0, 0.0),
            quad(glass, 0.0, 1.0),
            quad(reading(viewport_opaque_mip_texture().xyz()), 0.0, 2.0),
        ];
        if lit {
            objects.push(AmbientLight::new(Color::from_hex(0xffffff), 1.0));
        }
        middle(objects)
    };
    assert_eq!(frame(true), [255, 0, 0]);
    assert_eq!(frame(false), [0, 0, 255]);
}
