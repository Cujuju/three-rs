//! What `reference()`, `reference_buffer()` and `renderer_reference()` read,
//! drawn: per object and after a change between two frames.
//! `tests/nodes_references.rs` checks the shaders.
//!
//! Builds a `Renderer`, so it needs a GPU adapter. Every channel is 0 or 1, so
//! the output transfer function leaves it alone.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::nodes::reference::RendererProperty;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, Renderer,
    RendererParameters, Scene, ToneMapping,
};

/// Two objects side by side, each a square of this many pixels.
const SIDE: usize = 16;

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
    objects: [ObjectRef; 2],
}

impl Stage {
    /// Both objects share the program of `color`.
    fn new(color: NodeRef) -> Self {
        let mut renderer =
            Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(2.0 * SIDE as f64, SIDE as f64);
        renderer.tone_mapping = ToneMapping::None;
        let scene = Scene::new();
        let side = SIDE as f64;
        let geometry = Rc::new(plane_geometry(side, side, 1, 1));
        let objects = [-0.5, 0.5].map(|x| {
            let mut material = MeshBasicNodeMaterial::new();
            material.fragment_node = Some(vec4_join(vec![color.clone(), float(1.0)]));
            let mesh = Mesh::new(geometry.clone(), material);
            mesh.borrow_mut().position.x = x * side;
            scene.add(&mesh);
            mesh
        });
        let camera = OrthographicCamera::new(-side, side, side / 2.0, -side / 2.0, -1.0, 1.0);
        Self {
            renderer,
            scene,
            camera,
            objects,
        }
    }

    /// The colour at the middle of each object.
    fn draw(&mut self) -> [[u8; 3]; 2] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (width, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        [SIDE / 2, 3 * SIDE / 2].map(|x| {
            let at = (SIDE / 2 * width as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }

    fn set_user_data(&self, object: usize, key: &str, value: serde_json::Value) {
        let mut object = self.objects[object].borrow_mut();
        object.user_data.insert(key.into(), value);
    }
}

#[test]
fn each_object_shows_its_own_property() {
    let mut stage = Stage::new(reference("userData.look.tint", Type::Vec3));
    stage.set_user_data(0, "look", serde_json::json!({ "tint": [1, 0, 0] }));
    assert_eq!(stage.draw(), [RED, BLACK], "a missing one is zero");
    stage.set_user_data(1, "look", serde_json::json!({ "tint": [0, 1, 0] }));
    assert_eq!(stage.draw(), [RED, GREEN]);

    let mut stage = Stage::new(reference("material.color", Type::Vec3));
    for (object, color) in stage.objects.iter().zip([0x0000ff, 0xffffff]) {
        let mut object = object.borrow_mut();
        object.payload.material_mut().unwrap().color = Color::from_hex(color);
    }
    assert_eq!(stage.draw(), [BLUE, WHITE]);
}

#[test]
fn each_object_shows_its_own_array() {
    let tints = reference_buffer("userData.tints", Type::Vec3, 2);
    let mut stage = Stage::new(tints.element(1));
    stage.set_user_data(0, "tints", serde_json::json!([[1, 1, 1], [1, 0, 0]]));
    stage.set_user_data(1, "tints", serde_json::json!([[1, 1, 1], [0, 1, 0]]));
    assert_eq!(stage.draw(), [RED, GREEN]);
    stage.set_user_data(1, "tints", serde_json::json!([[1, 1, 1]]));
    assert_eq!(stage.draw(), [RED, BLACK]);
}

#[test]
fn an_object_of_the_application_is_read_every_frame() {
    let settings = Rc::new(RefCell::new(serde_json::json!({ "tints": [[1, 0, 0]] })));
    let tints = reference_array("tints", Type::Vec3, settings.clone());
    let mut stage = Stage::new(tints.element(0));
    assert_eq!(stage.draw(), [RED, RED]);
    settings.borrow_mut()["tints"] = serde_json::json!([[0, 0, 1]]);
    assert_eq!(stage.draw(), [BLUE, BLUE]);
}

#[test]
fn the_renderer_s_properties() {
    let exposure = renderer_reference(RendererProperty::ToneMappingExposure);
    let sort = renderer_reference(RendererProperty::SortObjects);
    let mut stage = Stage::new(vec3_join(vec![exposure.clone(), sort, float(0.0)]));
    stage.renderer.tone_mapping_exposure = 1.0;
    stage.renderer.sort_objects = false;
    assert_eq!(stage.draw(), [RED, RED]);
    stage.renderer.tone_mapping_exposure = 0.0;
    stage.renderer.sort_objects = true;
    assert_eq!(stage.draw(), [GREEN, GREEN]);

    stage.renderer.tone_mapping_exposure = 2.5;
    let out = instanced_array(1, Type::F32);
    let kernel = ComputeFlow::new(vec![out.element(instance_index()).assign(exposure)], 1);
    stage.renderer.compute(&kernel).unwrap();
    assert_eq!(stage.renderer.read_storage_buffer(&out).unwrap(), [2.5]);
}
