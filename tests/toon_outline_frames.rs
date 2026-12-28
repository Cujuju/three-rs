//! `toonOutlinePass()`, over frames. `webgpu_materials_toon` draws the
//! default outline on undisplaced spheres; what it does not reach is checked
//! here, with a black unlit toon box on green and a red outline:
//!
//! * without an alpha the rim is opaque: pure red;
//! * with one it blends over the background;
//! * a `positionNode` moves the rim with the box
//!   (`ToonOutlinePassNode._getOutlineMaterial()`), and beside a box without
//!   one both have theirs;
//! * a `wireframe` toon material has no rim.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::box_geometry;
use three_rs::nodes::display::ToonOutlinePassNode;
use three_rs::nodes::tsl::{float, position_local, vec3};
use three_rs::nodes::NodeRef;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, RenderPipeline, Renderer,
    RendererParameters, Scene,
};

const SIZE: usize = 64;

fn toon(offset: Option<f64>) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::toon(Color::from_hex(0xffffff), None);
    material.position_node = offset.map(|x| position_local().add(vec3(x, 0.0, 0.0)));
    material
}

/// The red and green of every pixel of the pass over `materials`' boxes.
fn frame(
    renderer: &mut Renderer,
    materials: Vec<MeshBasicNodeMaterial>,
    alpha: Option<NodeRef>,
) -> Vec<(u8, u8)> {
    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 1.0, 0.0));
    for material in materials {
        let mesh = Mesh::new(Rc::new(box_geometry(0.6, 0.6, 0.6, 1, 1, 1)), material);
        // Turned, so that the rim's face normals reach every side.
        mesh.borrow_mut().set_rotation(0.4, 0.0, 0.0);
        scene.add(&mesh);
    }
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 4.0;

    let pass = ToonOutlinePassNode::new(Color::new(1.0, 0.0, 0.0), float(0.08), alpha);
    let mut pipeline = RenderPipeline::new();
    pipeline.output_color_transform = false;
    pipeline.output_node = Some(pass.node());
    // Twice: the second frame draws from the program cache.
    for _ in 0..2 {
        pass.render(renderer, &mut scene, &mut camera);
        pipeline.render(renderer);
    }
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    pixels.chunks(4).map(|p| (p[0], p[1])).collect()
}

/// The mean column of the pixels `is` picks, and how many there are.
fn column(pixels: &[(u8, u8)], is: impl Fn(u8, u8) -> bool) -> (f64, usize) {
    let columns: Vec<usize> = pixels
        .iter()
        .enumerate()
        .filter(|(_, &(r, g))| is(r, g))
        .map(|(i, _)| i % SIZE)
        .collect();
    let sum: usize = columns.iter().sum();
    (sum as f64 / columns.len().max(1) as f64, columns.len())
}

fn is_rim(r: u8, _: u8) -> bool {
    r > 60
}

fn is_box(r: u8, g: u8) -> bool {
    r < 5 && g < 5
}

#[test]
fn toon_outlines_blend_and_follow_the_position_node() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    // Opaque.
    let plain = frame(&mut renderer, vec![toon(None)], None);
    let (x, rim) = column(&plain, is_rim);
    let (box_x, _) = column(&plain, is_box);
    assert!(rim > 30, "only {rim} rim pixels");
    assert!((x - box_x).abs() < 1.0, "rim at {x}, box at {box_x}");
    for &(r, g) in plain.iter().filter(|p| is_rim(p.0, p.1)) {
        assert_eq!((r, g), (255, 0), "an opaque rim");
    }

    // Blended: the same pixels, half background.
    let blended = frame(&mut renderer, vec![toon(None)], Some(float(0.5)));
    assert_eq!(column(&blended, is_rim).1, rim);
    for &(r, g) in blended.iter().filter(|p| is_rim(p.0, p.1)) {
        assert!(
            r.abs_diff(128) <= 1 && g.abs_diff(127) <= 1,
            "a half-transparent rim is ({r}, {g})"
        );
    }

    // Displaced: the rim is where the box is, and nowhere else.
    let moved = frame(&mut renderer, vec![toon(Some(0.8))], None);
    let (moved_x, moved_rim) = column(&moved, is_rim);
    let (moved_box_x, _) = column(&moved, is_box);
    assert!(moved_box_x > box_x + 8.0, "the positionNode moved nothing");
    assert!(
        moved_rim > 30 && (moved_x - moved_box_x).abs() < 2.0,
        "{moved_rim} rim pixels at {moved_x}, box at {moved_box_x}"
    );

    // Both kinds in one pass, on either side: the shared outline material and
    // the derived one do not stand in for each other.
    let both = frame(&mut renderer, vec![toon(None), toon(Some(1.0))], None);
    let (_, both_rim) = column(&both, is_rim);
    assert!(both_rim > rim + 30, "{both_rim} rim pixels for two boxes");

    // No outline on a wireframe.
    let mut wireframe = toon(None);
    wireframe.wireframe = true;
    let wireframe = frame(&mut renderer, vec![wireframe], None);
    assert!(column(&wireframe, is_box).1 > 20, "no wireframe was drawn");
    assert_eq!(column(&wireframe, is_rim).1, 0, "a wireframe has a rim");
}
