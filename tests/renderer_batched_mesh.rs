//! A `BatchedMesh` drawn against the same boxes as separate meshes: in a
//! directional and a point light's shadow pass, as a wireframe, without an
//! index, and with every instance culled. `webgpu_mesh_batch` covers none of
//! these.
//!
//! One `#[test]` on purpose: each render builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::core::BufferGeometry;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::{AmbientLight, DirectionalLight, PointLight};
use three_rs::materials::{MeshBasicNodeMaterial, MeshLambertNodeMaterial};
use three_rs::objects::BatchedMesh;
use three_rs::{
    Color, Matrix4, Mesh, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Vector3,
};

const SIZE: f64 = 256.0;

fn at(x: f64, y: f64, z: f64) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix.make_translation(x, y, z);
    matrix
}

/// `positions` as one batch, or as one mesh each.
fn boxes(
    batch: bool,
    geometry: &BufferGeometry,
    material: &MeshBasicNodeMaterial,
    positions: &[Vector3],
) -> Vec<ObjectRef> {
    let objects = if batch {
        let mesh = BatchedMesh::new(positions.len(), 100, 100, material.clone());
        {
            let mut object = mesh.borrow_mut();
            let batched = object.payload.batched_mesh_mut().unwrap();
            let id = batched.add_geometry(geometry);
            for p in positions {
                let instance = batched.add_instance(id);
                batched.set_matrix_at(instance, &at(p.x, p.y, p.z));
            }
            // The packed geometry's own bounds say nothing about the instances.
            object.frustum_culled = false;
        }
        vec![mesh]
    } else {
        positions
            .iter()
            .map(|p| {
                let mesh = Mesh::new(Rc::new(geometry.clone()), material.clone());
                mesh.borrow_mut().position.set(p.x, p.y, p.z);
                mesh
            })
            .collect()
    };
    for object in &objects {
        object.borrow_mut().cast_shadow = true;
    }
    objects
}

fn render(scene: &Scene) -> (Vec<u8>, u64) {
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE, SIZE);
    renderer.shadow_map_enabled = true;
    renderer.render(scene, &mut camera);
    let calls = renderer.info().render.calls;
    (renderer.read_canvas_pixels().unwrap().2, calls)
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 2))
        .count()
}

/// A wall behind the boxes, lit so they throw their shadows on it. The second
/// box is behind the camera: only the light sees it, so its shadow is missing
/// if the shadow pass draws the main camera's instances.
fn shadow_scene(point: bool, casters: Option<bool>) -> Scene {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 0.3));

    let light = if point {
        PointLight::new(Color::from_hex(0xffffff), 400.0, 0.0)
    } else {
        DirectionalLight::new(Color::from_hex(0xffffff), 2.0)
    };
    {
        let mut object = light.borrow_mut();
        object.position.set(0.0, 0.0, 18.0);
        object.cast_shadow = true;
    }
    scene.add(&light);

    let material = MeshLambertNodeMaterial::lambert(Color::from_hex(0x808080));
    let wall = Mesh::new(Rc::new(plane_geometry(20.0, 20.0, 1, 1)), material.clone());
    {
        let mut object = wall.borrow_mut();
        object.position.set(0.0, 0.0, -2.0);
        object.receive_shadow = true;
    }
    scene.add(&wall);

    if let Some(batch) = casters {
        let positions = [Vector3::new(-2.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 13.0)];
        for object in boxes(
            batch,
            &box_geometry(1.0, 1.0, 1.0, 1, 1, 1),
            &material,
            &positions,
        ) {
            scene.add(&object);
        }
    }
    scene
}

#[test]
fn a_batch_draws_what_its_meshes_do() {
    for point in [false, true] {
        let (bare, _) = render(&shadow_scene(point, None));
        let (meshes, _) = render(&shadow_scene(point, Some(false)));
        let (batch, _) = render(&shadow_scene(point, Some(true)));
        // The far caster's shadow is right of the centre, the near box left.
        let right = |a: &[u8], b: &[u8]| {
            let half = |p: &[u8]| -> Vec<u8> {
                p.chunks(SIZE as usize * 4)
                    .flat_map(|row| row[SIZE as usize * 2..].to_vec())
                    .collect()
            };
            differing(&half(a), &half(b))
        };
        assert!(
            right(&bare, &meshes) > 100,
            "point = {point}: the caster behind the camera throws no shadow"
        );
        assert_eq!(differing(&meshes, &batch), 0, "point = {point}");
    }

    let positions = [Vector3::new(-1.5, 0.0, 0.0), Vector3::new(1.5, 0.5, 0.0)];
    let indexed = box_geometry(1.0, 1.0, 1.0, 1, 1, 1);
    let plain = |batch: bool, geometry: &BufferGeometry, wireframe: bool, positions: &[Vector3]| {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::from_hex(0xffffff);
        material.wireframe = wireframe;
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x000000));
        for object in boxes(batch, geometry, &material, positions) {
            scene.add(&object);
        }
        render(&scene)
    };
    let black = |pixels: &[u8]| pixels.chunks(4).all(|p| p[..3] == [0, 0, 0]);
    for (what, geometry, wireframe) in [
        ("indexed", indexed.clone(), false),
        ("wireframe", indexed.clone(), true),
        ("non-indexed", indexed.to_non_indexed(), false),
    ] {
        let (meshes, mesh_calls) = plain(false, &geometry, wireframe, &positions);
        let (batch, batch_calls) = plain(true, &geometry, wireframe, &positions);
        assert!(!black(&meshes), "{what}");
        assert_eq!(differing(&meshes, &batch), 0, "{what}");
        // The two instances share a range, so they merge into one draw.
        assert_eq!(batch_calls + 1, mesh_calls, "{what}");
    }

    // All instances behind the camera: no draw, rather than the whole buffer.
    let (culled, culled_calls) = plain(true, &indexed, false, &[Vector3::new(0.0, 0.0, 30.0)]);
    let (_, one_call) = plain(true, &indexed, false, &positions);
    assert!(black(&culled));
    assert_eq!(culled_calls + 1, one_call);
}
