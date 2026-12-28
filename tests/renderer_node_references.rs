//! What `reference()`, `materialReference()`, `rendererReference()`,
//! `uniformArray()` and `bufferAttribute()` upload, read back from the canvas:
//! per object, per material and after a change between two frames.
//!
//! The shaders themselves are compared in `nodes_foundation.rs`. Every colour
//! channel here is 0 or 1, so the output transfer function leaves it alone.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::{BufferAttribute, InterleavedBuffer};
use three_rs::geometries::plane_geometry;
use three_rs::materials::{CustomToneMapping, ToneMapping};
use three_rs::nodes::tsl::*;
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Texture;
use three_rs::{
    Color, InstancedMesh, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const WIDTH: usize = 64;
const HEIGHT: usize = 32;
const HALF: f64 = WIDTH as f64 / 2.0;

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

/// A canvas whose left and right halves a test draws and reads apart.
struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
}

impl Stage {
    fn new() -> Self {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(WIDTH as f64, HEIGHT as f64);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        let camera = OrthographicCamera::new(0.0, WIDTH as f64, HEIGHT as f64, 0.0, -1.0, 1.0);
        Self {
            renderer,
            scene,
            camera,
        }
    }

    /// The colours at the middle of the left and right halves.
    fn draw(&mut self) -> [[u8; 3]; 2] {
        self.renderer.render(&self.scene, &mut self.camera);
        let (width, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        [WIDTH / 4, 3 * WIDTH / 4].map(|x| {
            let at = (HEIGHT / 2 * width as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }
}

fn material(color: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![color, float(1.0)]));
    material
}

/// `vec3( value, 0, 0 )`.
fn red(value: NodeRef) -> NodeRef {
    vec3_join(vec![value, float(0.0), float(0.0)])
}

/// A mesh over the left (0) or right (1) half.
fn half(side: usize, material: MeshBasicNodeMaterial) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(HALF, HEIGHT as f64, 1, 1)), material);
    mesh.borrow_mut()
        .position
        .set(HALF * (side as f64 + 0.5), HEIGHT as f64 / 2.0, 0.0);
    mesh
}

/// One mesh over both halves: 1 x 1 segments, so four vertices.
fn whole(material: MeshBasicNodeMaterial) -> ObjectRef {
    let mesh = Mesh::new(
        Rc::new(plane_geometry(WIDTH as f64, HEIGHT as f64, 1, 1)),
        material,
    );
    mesh.borrow_mut()
        .position
        .set(HALF, HEIGHT as f64 / 2.0, 0.0);
    mesh
}

fn texel(color: [u8; 3]) -> Texture {
    let [r, g, b] = color;
    Texture::data_rgba8(1, 1, vec![r, g, b, 255])
}

fn check_buffer_attributes() {
    let mut stage = Stage::new();
    let fixed = Rc::new(BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    let dynamic = Rc::new(BufferAttribute::new([1.0, 0.0, 0.0].repeat(4), 3));
    stage
        .scene
        .add(&half(0, material(buffer_attribute(&fixed))));
    stage
        .scene
        .add(&half(1, material(dynamic_buffer_attribute(&dynamic))));
    assert_eq!(stage.draw(), [RED, RED]);

    // Without a version bump only the dynamic one uploads again.
    let green = [0.0f32, 1.0, 0.0].repeat(4);
    fixed.array_mut().copy_from_slice(&green);
    dynamic.array_mut().copy_from_slice(&green);
    assert_eq!(stage.draw(), [RED, GREEN]);
    fixed.set_needs_update();
    assert_eq!(stage.draw(), [GREEN, GREEN]);
}

fn check_interleaved_views() {
    let mut stage = Stage::new();
    // Per vertex: red and green, one unused element, blue.
    let data = Rc::new(InterleavedBuffer::new([1.0f32, 0.0, 9.0, 0.0].repeat(4), 4));
    let view = |item_size, offset| {
        buffer_attribute(&Rc::new(BufferAttribute::interleaved(
            data.clone(),
            item_size,
            offset,
            false,
        )))
    };
    stage
        .scene
        .add(&whole(material(vec3_join(vec![view(2, 0), view(1, 3)]))));
    assert_eq!(stage.draw(), [RED, RED]);
    data.array_mut()
        .copy_from_slice(&[0.0, 0.0, 9.0, 1.0].repeat(4));
    data.set_needs_update();
    assert_eq!(stage.draw(), [BLUE, BLUE]);
}

fn check_instanced_attribute() {
    let mut stage = Stage::new();
    let colors = Rc::new(BufferAttribute::new(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3));
    let mesh = InstancedMesh::new(
        Rc::new(plane_geometry(HALF, HEIGHT as f64, 1, 1)),
        material(instanced_dynamic_buffer_attribute(&colors)),
        2,
    );
    for i in 0..2 {
        let mut matrix = three_rs::math::Matrix4::default();
        matrix.make_translation(HALF * (i as f64 + 0.5), HEIGHT as f64 / 2.0, 0.0);
        mesh.borrow_mut().set_matrix_at(i, &matrix);
    }
    stage.scene.add(&mesh);
    assert_eq!(stage.draw(), [RED, GREEN]);
    colors.array_mut()[..3].copy_from_slice(&[0.0, 0.0, 1.0]);
    assert_eq!(stage.draw(), [BLUE, GREEN]);
}

/// Integer elements are written as integers: a float's bits would compare
/// unequal.
fn check_uniform_arrays() {
    let mut stage = Stage::new();
    let ints = uniform_array(Type::I32, vec![0.0, -2.0]);
    let uints = uniform_array(Type::U32, vec![0.0, 3.0]);
    let is = |value: NodeRef, wanted: NodeRef| red(value.equal(wanted).select(1.0, 0.0));
    stage
        .scene
        .add(&half(0, material(is(ints.element(1), int(-2)))));
    stage
        .scene
        .add(&half(1, material(is(uints.element(1), uint(3)))));
    assert_eq!(stage.draw(), [RED, RED]);
    ints.set_values(vec![-2.0, 0.0]);
    assert_eq!(stage.draw(), [BLACK, RED]);
}

/// One material on two meshes: `reference()` without an object reads the mesh
/// being drawn.
fn check_object_references() {
    let mut stage = Stage::new();
    let colors = reference_buffer("userData.colors", Type::Vec3, 2);
    let shared = material(
        colors
            .element(1)
            .mul(reference("userData.level", Type::F32)),
    );
    let meshes = [half(0, shared.clone()), half(1, shared)];
    for (mesh, color) in meshes.iter().zip([[1, 0, 0], [0, 1, 0]]) {
        let mut object = mesh.borrow_mut();
        let colors = serde_json::json!([[0, 0, 0], color]);
        object.user_data.insert("colors".into(), colors);
        object.user_data.insert("level".into(), 1.into());
        drop(object);
        stage.scene.add(mesh);
    }
    assert_eq!(stage.draw(), [RED, GREEN]);
    meshes[1]
        .borrow_mut()
        .user_data
        .insert("level".into(), 0.into());
    assert_eq!(stage.draw(), [RED, BLACK]);
}

fn check_explicit_references() {
    let mut stage = Stage::new();
    let settings = Rc::new(RefCell::new(serde_json::json!({
        "tint": { "r": 1, "g": 0, "b": 0 },
        "weights": [0, 1],
    })));
    stage.scene.add(&half(
        0,
        material(reference_of("tint", Type::Vec3, settings.clone())),
    ));
    let weights = reference_array("weights", Type::F32, settings.clone());
    stage.scene.add(&half(1, material(red(weights.element(1)))));
    assert_eq!(stage.draw(), [RED, RED]);
    settings.borrow_mut()["tint"]["b"] = 1.into();
    settings.borrow_mut()["tint"]["r"] = 0.into();
    settings.borrow_mut()["weights"][1] = 0.into();
    assert_eq!(stage.draw(), [BLUE, BLACK]);
}

/// One node on two materials reads each material's own colour and map.
fn check_material_references() {
    let mut stage = Stage::new();
    let color = material_reference("color", Type::Vec3);
    let map = material_reference_texture("map").xyz();
    let with = |node: &NodeRef, color: [u8; 3]| {
        let mut material = material(node.clone());
        let [r, g, b] = color.map(|channel| f64::from(channel) / 255.0);
        material.color = Color::new(r, g, b);
        material.map = Some(texel(color));
        material
    };
    for node in [&color, &map] {
        let meshes = [half(0, with(node, RED)), half(1, with(node, GREEN))];
        for mesh in &meshes {
            stage.scene.add(mesh);
        }
        assert_eq!(stage.draw(), [RED, GREEN]);
        for mesh in &meshes {
            stage.scene.remove(mesh);
        }
    }
}

fn check_renderer_reference() {
    let mut stage = Stage::new();
    let exposure = renderer_reference("toneMappingExposure", Type::F32);
    stage.scene.add(&whole(material(red(exposure))));
    assert_eq!(stage.draw(), [RED, RED]);
    stage.renderer.tone_mapping_exposure = 0.0;
    assert_eq!(stage.draw(), [BLACK, BLACK]);
}

fn check_custom_tone_mapping() {
    fn swap_red_and_blue(color: NodeRef, exposure: NodeRef) -> NodeRef {
        vec3_join(vec![color.z(), color.y(), color.x()]).mul(exposure)
    }
    let mut stage = Stage::new();
    let mut basic = MeshBasicNodeMaterial::new();
    basic.color = Color::new(1.0, 0.0, 0.0);
    stage.scene.add(&half(0, basic));
    let mut untouched = MeshBasicNodeMaterial::new();
    untouched.color = Color::new(1.0, 1.0, 1.0);
    stage.scene.add(&half(1, untouched));
    assert_eq!(stage.draw(), [RED, WHITE]);
    stage.renderer.tone_mapping = ToneMapping::Custom(CustomToneMapping::new(swap_red_and_blue));
    assert_eq!(stage.draw(), [BLUE, WHITE]);
}

#[test]
fn node_values_reach_the_gpu() {
    check_buffer_attributes();
    check_interleaved_views();
    check_instanced_attribute();
    check_uniform_arrays();
    check_object_references();
    check_explicit_references();
    check_material_references();
    check_renderer_reference();
    check_custom_tone_mapping();
}
