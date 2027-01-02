//! A node, or a skeleton, that replaces a dropped one is not drawn as the
//! dropped one, though it is often given the same memory.
//!
//! Builds a `Renderer`, so it needs a GPU adapter.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::BufferAttribute;
use three_rs::nodes::tsl::{float, fog, vec3};
use three_rs::nodes::NodeRef;
use three_rs::objects::{Bone, Skeleton, SkinnedMesh};
use three_rs::{
    plane_geometry, Background, Mesh, MeshBasicNodeMaterial, OrthographicCamera, RenderTarget,
    Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 16;
/// Enough replacements that some get a dropped one's memory.
const ROUNDS: usize = 40;
/// Each channel is 0 or 1, which the output transfer function leaves alone.
const COLORS: [[u8; 3]; 4] = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 1, 0]];

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE.into(), SIZE.into());
    renderer
}

fn camera() -> OrthographicCamera {
    let half = f64::from(SIZE) / 2.0;
    OrthographicCamera::new(-half, half, half, -half, -1.0, 1.0)
}

/// The middle pixel's colour, as zeros and ones.
fn middle(pixels: &[u8]) -> [u8; 3] {
    let at = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    [0, 1, 2].map(|channel| pixels[at + channel] / 255)
}

/// Draws `scene` with each colour in turn, `set` replacing the last one's
/// node, and checks the middle of the canvas.
fn each_is_drawn(mut scene: Scene, set: impl Fn(&mut Scene, Option<NodeRef>)) {
    let mut renderer = renderer();
    for round in 0..ROUNDS {
        let color = COLORS[round % COLORS.len()];
        set(&mut scene, None);
        let [r, g, b] = color.map(f64::from);
        set(&mut scene, Some(vec3(r, g, b)));
        renderer.render(&scene, &mut camera());
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        assert_eq!(middle(&pixels), color, "round {round}");
    }
}

#[test]
fn a_replaced_fog_node() {
    let scene = Scene::new();
    let size = f64::from(SIZE);
    let geometry = Rc::new(plane_geometry(size, size, 1, 1));
    scene.add(&Mesh::new(geometry, MeshBasicNodeMaterial::new()));
    each_is_drawn(scene, |scene, color| {
        scene.fog_node = color.map(|color| fog(color, float(1.0)));
    });
}

#[test]
fn a_replaced_background_node() {
    each_is_drawn(Scene::new(), |scene, color| {
        scene.background = color.map(Background::Node);
    });
}

/// Renders to a target are all part of one frame, and a skeleton is updated
/// once a frame.
#[test]
fn a_replaced_skeleton() {
    let mut renderer = renderer();
    let target = RenderTarget::new(SIZE, SIZE);
    renderer.set_render_target(Some(target.clone()));
    for round in 0..ROUNDS {
        let size = f64::from(SIZE);
        let mut geometry = plane_geometry(size, size, 1, 1);
        geometry.set_attribute("skinIndex", BufferAttribute::uint32(vec![0; 16], 4, false));
        let weights = [1.0, 0.0, 0.0, 0.0].repeat(4);
        geometry.set_attribute("skinWeight", BufferAttribute::new(weights, 4));
        let mesh = SkinnedMesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new());
        let bone = Bone::new();
        mesh.add(&bone);
        let skeleton = Skeleton::new(vec![bone], None);
        SkinnedMesh::bind(&mesh, Rc::new(RefCell::new(skeleton)), None);
        let scene = Scene::new();
        scene.add(&mesh);
        renderer.render(&scene, &mut camera());
        let (_, _, pixels) = renderer.read_target_pixels(&target).unwrap();
        assert_eq!(middle(&pixels), [1, 1, 1], "round {round}");
    }
}
