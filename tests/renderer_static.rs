//! `Object3D.static`: what the renderer no longer looks at once a static
//! object has been drawn, and what it looks at all the same.
//!
//! One `#[test]` on purpose: each renderer builds its own device, and cargo
//! runs test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::nodes::tsl::vec4;
use three_rs::{
    plane_geometry, Color, InstancedMesh, Matrix4, Mesh, MeshBasicNodeMaterial, ObjectRef,
    OrthographicCamera, RenderTarget, Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 64;

struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
}

impl Stage {
    fn new() -> Self {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_size(SIZE as f64, SIZE as f64);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0));
        let mut camera = OrthographicCamera::new(-1., 1., 1., -1., 0., 2.);
        camera.object.position.z = 1.;
        Self {
            renderer,
            scene,
            camera,
        }
    }

    /// The colour in the middle of each half of the canvas, left then right.
    fn halves(&mut self) -> [[u8; 3]; 2] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (_, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        self.sample(&pixels)
    }

    fn sample(&self, pixels: &[u8]) -> [[u8; 3]; 2] {
        [SIZE / 4, SIZE * 3 / 4].map(|x| {
            let at = ((SIZE / 2 * SIZE + x) * 4) as usize;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }
}

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const BLACK: [u8; 3] = [0, 0, 0];

fn square(color: u32) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(color);
    let mesh = Mesh::new(Rc::new(plane_geometry(0.8, 0.8, 1, 1)), material);
    mesh.borrow_mut().position.x = -0.5;
    mesh
}

fn paint(mesh: &ObjectRef, color: u32) {
    let mut object = mesh.borrow_mut();
    object.payload.material_mut().unwrap().color = Color::from_hex(color);
}

#[test]
fn a_static_object_is_drawn_as_it_was_first_drawn() {
    // The transform, a material setting and the geometry's own data stay.
    let mut stage = Stage::new();
    let mesh = square(0xff0000);
    mesh.borrow_mut().is_static = true;
    stage.scene.add(&mesh);
    assert_eq!(stage.halves(), [RED, BLACK]);
    mesh.borrow_mut().position.x = 0.5;
    paint(&mesh, 0x0000ff);
    assert_eq!(stage.halves(), [RED, BLACK]);
    // The camera is the render's, not the object's.
    stage.camera.object.position.x = -1.;
    assert_eq!(stage.halves(), [BLACK, RED]);
    stage.camera.object.position.x = 0.;
    // `visible` is the scene graph's.
    mesh.borrow_mut().visible = false;
    assert_eq!(stage.halves(), [BLACK, BLACK]);
    mesh.borrow_mut().visible = true;
    assert_eq!(stage.halves(), [RED, BLACK]);

    // A different output refreshes it: a render target it was not drawn to.
    let target = RenderTarget::new(SIZE, SIZE);
    stage.renderer.set_render_target(Some(target.clone()));
    stage.renderer.render(&stage.scene, &mut stage.camera);
    let (_, _, pixels) = stage.renderer.read_target_pixels(&target).unwrap();
    assert_eq!(stage.sample(&pixels), [BLACK, BLUE]);
    stage.renderer.set_render_target(None);

    // A new material version is a new program's draw.
    mesh.borrow_mut().position.x = -0.5;
    stage.halves();
    paint(&mesh, 0xff0000);
    assert_eq!(stage.halves(), [BLUE, BLACK]);
    mesh.borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .set_needs_update();
    assert_eq!(stage.halves(), [RED, BLACK]);

    // Dynamic again, it follows. Static again, it stays where it is now.
    mesh.borrow_mut().is_static = false;
    mesh.borrow_mut().position.x = 0.5;
    assert_eq!(stage.halves(), [BLACK, RED]);
    mesh.borrow_mut().is_static = true;
    mesh.borrow_mut().position.x = -0.5;
    assert_eq!(stage.halves(), [RED, BLACK]);
    mesh.borrow_mut().position.x = 0.5;
    assert_eq!(stage.halves(), [RED, BLACK]);
    // `copy()` copies it.
    assert!(mesh.borrow().clone().is_static);

    // `hasNode`: a node on the material may read anything, so a static object
    // with one is refreshed on every draw.
    let mut stage = Stage::new();
    let mesh = square(0xff0000);
    mesh.borrow_mut().payload.material_mut().unwrap().color_node = Some(vec4(1.0, 0.0, 0.0, 1.0));
    mesh.borrow_mut().is_static = true;
    stage.scene.add(&mesh);
    assert_eq!(stage.halves(), [RED, BLACK]);
    mesh.borrow_mut().position.x = 0.5;
    assert_eq!(stage.halves(), [BLACK, RED]);

    // Instance matrices are attributes, which are not looked at either.
    let mut stage = Stage::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff0000);
    let mesh = InstancedMesh::new(Rc::new(plane_geometry(0.8, 0.8, 1, 1)), material, 1);
    let place = |x: f64| {
        let mut matrix = Matrix4::identity();
        matrix.make_translation(x, 0., 0.);
        mesh.borrow_mut().set_matrix_at(0, &matrix);
    };
    place(-0.5);
    mesh.borrow_mut().is_static = true;
    stage.scene.add(&mesh);
    assert_eq!(stage.halves(), [RED, BLACK]);
    place(0.5);
    assert_eq!(stage.halves(), [RED, BLACK]);
    mesh.borrow_mut().is_static = false;
    assert_eq!(stage.halves(), [BLACK, RED]);
}
