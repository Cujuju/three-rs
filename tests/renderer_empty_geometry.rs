//! A geometry without vertices draws nothing and leaves the rest of the scene
//! alone, as in three.js: an `EdgesGeometry` that found no edge, a surface
//! that has not appeared yet.

use std::rc::Rc;

use three_rs::core::{BufferAttribute, Index};
use three_rs::geometries::plane_geometry;
use three_rs::{
    BufferGeometry, Color, LineSegments, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Points,
    Renderer, RendererParameters, Scene,
};

const SIZE: usize = 16;

fn empty(indexed: bool) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(Vec::new(), 3));
    if indexed {
        geometry.set_index_attribute(Index::U16(Vec::new()));
    }
    Rc::new(geometry)
}

#[test]
fn an_empty_geometry_draws_nothing() {
    let mut renderer = Renderer::new(RendererParameters::default()).expect("a GPU adapter");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    let scene = Scene::new();
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.set(0.0, 0.0, 5.0);

    let green = MeshBasicNodeMaterial {
        color: Color::new(0.0, 1.0, 0.0),
        ..MeshBasicNodeMaterial::new()
    };
    let wireframe = MeshBasicNodeMaterial {
        wireframe: true,
        ..MeshBasicNodeMaterial::new()
    };
    let line = MeshBasicNodeMaterial::line(Color::new(1.0, 0.0, 0.0));
    for indexed in [false, true] {
        scene.add(&Mesh::new(empty(indexed), MeshBasicNodeMaterial::new()));
        scene.add(&Mesh::new(empty(indexed), wireframe.clone()));
        scene.add(&LineSegments::new(empty(indexed), line.clone()));
    }
    scene.add(&Points::new(empty(false), MeshBasicNodeMaterial::new()));
    scene.add(&Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), green));

    for _ in 0..2 {
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        assert!(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 255, 0, 255]));
    }
}
