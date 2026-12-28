//! `BundleGroup`: what a render bundle draws, when it is recorded again, and
//! what the renderer no longer looks at below it.
//!
//! One `#[test]` on purpose: each renderer builds its own device, and cargo
//! runs test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::{
    box_geometry, plane_geometry, BundleGroup, Color, DirectionalLight, Group, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef, OrthographicCamera,
    PerspectiveCamera, RenderTarget, Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 64;

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const BLACK: [u8; 3] = [0, 0, 0];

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
        sample(&pixels)
    }

    /// The last frame's draw calls, but for the output pass's one.
    fn calls(&self) -> u64 {
        self.renderer.info().render.calls - 1
    }
}

fn sample(pixels: &[u8]) -> [[u8; 3]; 2] {
    [SIZE / 4, SIZE * 3 / 4].map(|x| {
        let at = ((SIZE / 2 * SIZE + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    })
}

fn square(color: u32, x: f64) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(color);
    let mesh = Mesh::new(Rc::new(plane_geometry(0.8, 0.8, 1, 1)), material);
    mesh.borrow_mut().position.x = x;
    mesh
}

fn paint(mesh: &ObjectRef, color: u32) {
    let mut object = mesh.borrow_mut();
    object.payload.material_mut().unwrap().color = Color::from_hex(color);
}

fn update(group: &ObjectRef) {
    let mut object = group.borrow_mut();
    object
        .payload
        .bundle_group_mut()
        .unwrap()
        .set_needs_update();
}

/// A lit scene with a shadow, a transparent double-sided box and two meshes
/// that share a material, below `group`.
fn lit(group: ObjectRef) -> Vec<u8> {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x8899aa));
    let light = DirectionalLight::new(Color::new(1., 1., 1.), 3.);
    light.borrow_mut().position.set(1., 3., 2.);
    light.borrow_mut().cast_shadow = true;
    scene.add(&light);

    let geometry = Rc::new(box_geometry(1., 1., 1., 1, 1, 1));
    let mut material = MeshStandardNodeMaterial::new();
    material.color = Color::from_hex(0xcc8844);
    for x in [-0.8, 0.8] {
        let mesh = Mesh::new(geometry.clone(), material.clone());
        mesh.borrow_mut().position.set(x, 0.6, 0.);
        mesh.borrow_mut().cast_shadow = true;
        group.add(&mesh);
    }
    let floor = Mesh::new(
        Rc::new(box_geometry(6., 0.1, 6., 1, 1, 1)),
        material.clone(),
    );
    floor.borrow_mut().receive_shadow = true;
    group.add(&floor);
    let mut glass = MeshStandardNodeMaterial::new();
    glass.transparent = true;
    glass.opacity = 0.5;
    glass.side = three_rs::materials::Side::Double;
    let glass = Mesh::new(geometry, glass);
    glass.borrow_mut().position.set(0., 0.7, 1.);
    group.add(&glass);
    scene.add(&group);

    let mut camera = PerspectiveCamera::new(50., 1., 0.1, 100.);
    camera.node.borrow_mut().position.set(0., 2., 5.);
    camera.look_at(&three_rs::Vector3::new(0., 0.5, 0.));
    let mut last = Vec::new();
    for frame in 0..3 {
        renderer.render(&scene, &mut camera);
        let pixels = renderer.read_canvas_pixels().unwrap().2;
        assert!(frame == 0 || pixels == last, "the replay is the recording");
        last = pixels;
    }
    last
}

#[test]
fn a_bundle_group_is_recorded_once_and_replayed() {
    let mut stage = Stage::new();
    let group = BundleGroup::new();
    let mesh = square(0xff0000, -0.5);
    group.add(&mesh);
    // Nothing below the group is culled.
    group.add(&square(0xff0000, 40.));
    stage.scene.add(&group);
    assert!(group.borrow().is_group && group.borrow().is_static);

    assert_eq!(stage.halves(), [RED, BLACK]);
    assert_eq!(stage.calls(), 2, "both squares are recorded");
    // An executed bundle is no `info.update()`.
    assert_eq!(stage.halves(), [RED, BLACK]);
    assert_eq!(stage.calls(), 0, "nothing is recorded");

    // Static: a transform, a material setting, `visible` and a new child wait
    // for the next version.
    mesh.borrow_mut().position.x = 0.5;
    paint(&mesh, 0x0000ff);
    let hidden = square(0xff0000, -0.5);
    group.add(&hidden);
    assert_eq!(stage.halves(), [RED, BLACK]);
    update(&group);
    assert_eq!(stage.halves(), [RED, BLUE]);
    assert_eq!(stage.calls(), 3);
    hidden.borrow_mut().visible = false;
    assert_eq!(stage.halves(), [RED, BLUE]);
    update(&group);
    assert_eq!(stage.halves(), [BLACK, BLUE]);
    assert_eq!(stage.calls(), 2);

    // The camera is the render's.
    stage.camera.object.position.x = 1.;
    assert_eq!(stage.halves(), [BLUE, BLACK]);
    assert_eq!(stage.calls(), 0);
    stage.camera.object.position.x = 0.;

    // `visible` on the group itself is read by the walk.
    group.borrow_mut().visible = false;
    assert_eq!(stage.halves(), [BLACK, BLACK]);
    group.borrow_mut().visible = true;
    assert_eq!(stage.halves(), [BLACK, BLUE]);

    // Not static: the objects move in the same bundle, but the list is the
    // recorded one.
    group.borrow_mut().is_static = false;
    mesh.borrow_mut().position.x = -0.5;
    hidden.borrow_mut().visible = true;
    hidden.borrow_mut().position.x = 0.5;
    assert_eq!(stage.halves(), [BLUE, BLACK]);
    assert_eq!(stage.calls(), 0, "moving an object records nothing");
    mesh.borrow_mut().position.x = 0.5;
    assert_eq!(stage.halves(), [BLACK, BLUE]);
    group.borrow_mut().is_static = true;
    stage.halves();
    mesh.borrow_mut().position.x = -0.5;
    assert_eq!(stage.halves(), [BLACK, BLUE]);

    // Another output has a bundle of its own.
    let target = RenderTarget::new(SIZE, SIZE);
    stage.renderer.set_render_target(Some(target.clone()));
    stage.renderer.render(&stage.scene, &mut stage.camera);
    let (_, _, pixels) = stage.renderer.read_target_pixels(&target).unwrap();
    assert_eq!(sample(&pixels), [BLUE, RED]);

    // Bundles come after the pass's other draws, whatever the render order.
    let mut stage = Stage::new();
    let flat = |color: u32| {
        let mesh = square(color, -0.5);
        let mut object = mesh.borrow_mut();
        object.payload.material_mut().unwrap().depth_test = false;
        drop(object);
        mesh
    };
    let group = BundleGroup::new();
    group.add(&flat(0xff0000));
    stage.scene.add(&group);
    let above = flat(0x0000ff);
    above.borrow_mut().render_order = 10.;
    stage.scene.add(&above);
    assert_eq!(stage.halves(), [RED, BLACK]);
    assert_eq!(stage.halves(), [RED, BLACK]);

    // A lit, shadowed, multisampled scene is the same below either group.
    let plain = lit(Group::new());
    let bundled = lit(BundleGroup::new());
    assert!(plain == bundled, "a bundle changes no pixel");
}
